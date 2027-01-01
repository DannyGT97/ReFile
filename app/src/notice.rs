//! Avisos de Windows cuando se ordena algo y la ventana no está delante.

use crate::{Core, background, log};
use std::path::{Path, PathBuf};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use refile_core::lang::pick;
use tauri::{AppHandle, Emitter, Manager};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};
use windows::core::{HSTRING, IInspectable, Interface};

/// Varios archivos seguidos van en un solo aviso.
const CALM: Duration = Duration::from_secs(3);

/// Lo colocado en una carpeta que aún no se ha contado.
pub struct Waiting {
    pub root: PathBuf,
    pub points: Vec<String>,
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub last: Instant,
}

/// Mientras el aviso esté a la vista tiene que seguir vivo para enterarse de los clics.
static SHOWN: Mutex<Vec<ToastNotification>> = Mutex::new(vec![]);

pub fn add(list: &mut Vec<Waiting>, root: &Path, point: String, moved: &[(PathBuf, PathBuf)]) {
    let (point, now) = (vec![point], Instant::now());
    match list.iter_mut().find(|w| w.root == root) {
        Some(w) => {
            w.points.extend(point);
            w.moved.extend_from_slice(moved);
            w.last = now;
        }
        None => list.push(Waiting { root: root.into(), points: point, moved: moved.to_vec(), last: now }),
    }
}

/// Enseña lo que ya lleva un rato quieto.
pub fn flush(app: &AppHandle, list: &mut Vec<Waiting>) {
    let ready: Vec<Waiting> = list.extract_if(.., |w| w.last.elapsed() >= CALM).collect();
    let core = app.state::<Arc<Core>>();
    // En las pruebas, la ventana escondida puede quedarse con el foco al cerrarse otra.
    let looking = !crate::unseen() && app.webview_windows().values().any(|w| w.is_focused().unwrap_or(false));
    if looking || !core.settings.lock().notify {
        return;
    }
    for w in ready {
        if let Err(e) = tidied(app, w) {
            log::note(&format!("No se ha podido avisar: {}", e.message()));
        }
    }
}

fn base(p: &Path) -> String {
    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned()
}

fn tidied(app: &AppHandle, w: Waiting) -> windows::core::Result<()> {
    let folder = background::place_name(&w.root);
    let first = &w.moved[0].1;
    let there = first.parent().unwrap_or(first);
    let (title, text) = if w.moved.len() == 1 {
        (base(&w.moved[0].0), format!("{} {folder} › {}", pick("Colocado en", "Filed in"), there.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join(" › ")))
    } else {
        let names: Vec<String> = w.moved.iter().take(3).map(|m| base(&m.0)).collect();
        let more = w.moved.len() - names.len();
        (format!("{} {} {folder}", w.moved.len(), pick("archivos colocados en", "files tidied in")), format!("{}{}", names.join(", "), if more > 0 { format!(" {} {more} {}", pick("y", "and"), pick("más", "more")) } else { String::new() }))
    };
    let target = if w.moved.len() == 1 { w.root.join(there) } else { w.root.clone() };
    let act = move |app: &AppHandle, what: &str| match what {
        "deshacer" => {
            let (app, points) = (app.clone(), w.points.clone());
            std::thread::spawn(move || {
                let core = app.state::<Arc<Core>>().inner().clone();
                let text = match background::undo_tidy(&core, &points, true) {
                    Ok(r) if r.failed.is_empty() => pick("Todo ha vuelto a su sitio.", "Everything is back in place.").to_string(),
                    Ok(r) => format!("{} {}", r.failed.len(), pick("no han podido volver. Mira Puntos de restauración.", "could not go back. See Restore points.")),
                    Err(e) => e,
                };
                let _ = app.emit("devuelto", ());
                let _ = show(&app, pick("Deshecho", "Undone"), &text, &[], |_, _| {});
            });
        }
        _ => background::show_at(app, crate::folders::Place::Dir { path: target.clone(), pick: vec![] }),
    };
    show(app, &title, &text, &[(pick("Deshacer", "Undo"), "deshacer"), (pick("Ver", "View"), "ver")], act)
}

fn show(app: &AppHandle, title: &str, text: &str, buttons: &[(&str, &str)], act: impl Fn(&AppHandle, &str) + Send + Sync + 'static) -> windows::core::Result<()> {
    let xml = xml(title, text, buttons);
    if crate::demo().is_some() {
        // En las pruebas el aviso se escribe en un archivo: no debe saltar en la pantalla de nadie.
        let _ = std::fs::write(app.state::<Arc<Core>>().store.dir.join("aviso.xml"), xml);
        return Ok(());
    }
    let toast = build(&xml)?;
    let app2 = app.clone();
    toast.Activated(&TypedEventHandler::new(move |_, args: windows::core::Ref<IInspectable>| {
        let what = args.as_ref().and_then(|a| a.cast::<ToastActivatedEventArgs>().ok()?.Arguments().ok()).unwrap_or_default();
        act(&app2, &what.to_string());
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&app.config().identifier))?.Show(&toast)?;
    let mut shown = SHOWN.lock();
    shown.push(toast);
    let extra = shown.len().saturating_sub(20);
    shown.drain(..extra);
    Ok(())
}

fn build(xml: &str) -> windows::core::Result<ToastNotification> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    ToastNotification::CreateToastNotification(&doc)
}

/// Los nombres de archivo van escapados: no pueden meter botones ni imágenes en el aviso.
fn xml(title: &str, text: &str, buttons: &[(&str, &str)]) -> String {
    let safe = |s: &str| {
        s.chars().filter(|c| !c.is_control()).fold(String::new(), |mut o, c| {
            match c {
                '&' => o += "&amp;",
                '<' => o += "&lt;",
                '>' => o += "&gt;",
                '"' => o += "&quot;",
                c => o.push(c),
            }
            o
        })
    };
    let actions: String = buttons.iter().map(|(name, id)| format!(r#"<action content="{}" arguments="{id}"/>"#, safe(name))).collect();
    format!(
        r#"<toast launch="ver"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><actions>{actions}</actions><audio silent="true"/></toast>"#,
        safe(title), safe(text)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_aviso_es_valido_aunque_el_nombre_sea_raro() {
        let x = xml(r#"a & b <image src="x"/> "c".png"#, "Colocado en Descargas › Imágenes", &[("Deshacer", "deshacer")]);
        let doc = XmlDocument::new().unwrap();
        doc.LoadXml(&HSTRING::from(&x)).unwrap();
        assert_eq!(doc.GetElementsByTagName(&HSTRING::from("image")).unwrap().Length().unwrap(), 0);
        assert_eq!(doc.GetElementsByTagName(&HSTRING::from("action")).unwrap().Length().unwrap(), 1);
        build(&x).unwrap();
    }

    /// Manda un aviso de verdad pero sin que salte en pantalla, y lo retira. A mano:
    /// `cargo test -p refile -- --ignored aviso_de_verdad`
    #[test]
    #[ignore = "usa las notificaciones de Windows"]
    fn aviso_de_verdad() {
        let id = "io.github.dannygt97.refile.prueba";
        crate::shell::name_notices(id, &std::env::temp_dir());
        let toast = build(&xml("Prueba", "No debería verse", &[("Deshacer", "deshacer")])).unwrap();
        toast.SetSuppressPopup(true).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        toast.Failed(&TypedEventHandler::new(move |_, e: windows::core::Ref<windows::UI::Notifications::ToastFailedEventArgs>| {
            let _ = tx.send(e.as_ref().and_then(|e| e.ErrorCode().ok()));
            Ok(())
        })).unwrap();
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id)).unwrap().Show(&toast).unwrap();
        let failed = rx.recv_timeout(Duration::from_secs(2));
        let history = ToastNotificationManager::History().unwrap();
        let there = history.GetHistoryWithId(&HSTRING::from(id)).unwrap().Size().unwrap();
        history.ClearWithId(&HSTRING::from(id)).unwrap();
        assert!(failed.is_err(), "{failed:?}");
        assert_eq!(there, 1);
    }
}
