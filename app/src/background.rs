//! Vida sin ventana: icono junto al reloj, orden automático y arranque con Windows.

use crate::folders::{self, Asked, Place};
use crate::{Core, log, notice, shell};
use refile_core::Job;
use refile_core::plan::{Options, build};
use refile_core::checkpoint::{RestoreReport, write_durable};
use refile_core::guard::key;
use refile_core::lang::{self, pick};
use refile_core::winfs;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

/// Con este argumento arranca sin abrir la ventana.
pub const HIDDEN: &str = "--segundo-plano";

/// Enseña la ventana, creándola si hace falta: cerrada no existe, y así no gasta memoria.
/// Nace tapada y la destapa `reveal` cuando la interfaz ya ha pintado: si no, se vería un rato transparente.
pub fn show(app: &AppHandle) {
    let app = app.clone();
    // En otro hilo: crear una ventana dentro de un evento bloquea la aplicación en Windows.
    std::thread::spawn(move || {
        let core = app.state::<Arc<Core>>();
        if let Some(w) = app.get_webview_window("main") {
            if !core.painted.load(Ordering::Relaxed) {
                return; // se está abriendo: ya se enseñará
            }
            let _ = w.unminimize().and_then(|()| w.show()).and_then(|()| w.set_focus());
        } else if let Some(c) = app.config().app.windows.first() {
            // Con su tema desde el principio, para que no parpadee al abrir.
            let theme = core.settings.lock().theme;
            core.painted.store(false, Ordering::Relaxed);
            let made = tauri::WebviewWindowBuilder::from_config(&app, c).and_then(|b| {
                b.theme(theme.into()).visible(false).focused(!crate::unseen()).skip_taskbar(crate::unseen()).build()
            });
            if let Ok(h) = made.and_then(|w| w.hwnd()) {
                let h = h.0 as isize;
                let _ = app.run_on_main_thread(move || {
                    shell::hush_autoplay(h);
                    // Abierta pero tapada, y no oculta: una ventana oculta no pinta nada.
                    shell::cloak(h, true);
                    shell::show_quietly(h);
                });
            }
            // Si la interfaz fallara al arrancar, que al menos haya una ventana que cerrar.
            std::thread::sleep(Duration::from_secs(4));
            reveal(&app);
        }
    });
}

fn reveal(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    if app.state::<Arc<Core>>().painted.swap(true, Ordering::Relaxed) {
        return;
    }
    let Ok(h) = w.hwnd().map(|h| h.0 as isize) else { return };
    let _ = app.run_on_main_thread(move || {
        shell::refresh_backdrop(h); // recién creada también puede salir con el fondo del otro tema
        // Las pruebas, fuera de la pantalla y sin foco: el usuario puede estar usando el PC.
        if crate::unseen() {
            shell::show_far_away(h);
            shell::cloak(h, false);
        } else {
            shell::cloak(h, false);
            let _ = w.show().and_then(|()| w.set_focus());
        }
    });
}

/// La interfaz ya tiene algo pintado.
#[tauri::command]
pub async fn ready(app: AppHandle) {
    reveal(&app);
}

/// Han vuelto a abrir el programa. Si en el disco hay ya una versión más nueva que la que está en
/// marcha, le deja el sitio; si no, enseña la ventana, en la carpeta que se haya pedido.
pub fn called_again(app: &AppHandle, args: Vec<String>, cwd: &str) {
    let core = app.state::<Arc<Core>>();
    let exe = std::env::current_exe().ok();
    let newer = exe.as_ref().and_then(|e| e.metadata().ok()?.modified().ok()).is_some_and(|m| m > core.since);
    let Some(exe) = exe.filter(|_| newer) else {
        return match folders::asked(&args, Path::new(cwd)) {
            Some(Asked::Place(p)) => {
                folders::listen(app, &p);
                show_at(app, p);
            }
            _ => show(app), // lo que no es una carpeta ya se lo ha dado al Explorador el otro proceso
        };
    };
    let cwd = PathBuf::from(cwd);
    let app = app.clone();
    std::thread::spawn(move || {
        let core = app.state::<Arc<Core>>().inner().clone();
        // Lo que esté a medias se termina antes: aquí nadie ha pedido cancelarlo.
        let _end = core.busy.lock();
        tauri_plugin_single_instance::destroy(&app);
        match std::process::Command::new(exe).args(args.iter().skip(1)).current_dir(cwd).spawn() {
            Ok(_) => app.exit(0),
            Err(_) => show(&app),
        }
    });
}

fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let paused = app.state::<Arc<Core>>().paused.load(Ordering::Relaxed);
    Menu::with_items(app, &[
        &MenuItem::with_id(app, "abrir", pick("Abrir ReFile", "Open ReFile"), true, None::<&str>)?,
        &CheckMenuItem::with_id(app, "pausa", pick("Pausar el orden automático", "Pause automatic tidying"), true, paused, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?, &MenuItem::with_id(app, "salir", pick("Salir", "Quit"), true, None::<&str>)?,
    ])
}

pub fn tray(app: &AppHandle) -> tauri::Result<()> {
    if crate::unseen() {
        return Ok(());
    }
    let menu = tray_menu(app)?;
    let mut tray = TrayIconBuilder::with_id("reloj").tooltip("ReFile").menu(&menu).show_menu_on_left_click(false);
    if let Some(i) = app.default_window_icon() {
        tray = tray.icon(i.clone());
    }
    tray.on_menu_event(move |app, e| match e.id().as_ref() {
        "abrir" => show(app),
        // Windows ya ha cambiado la marca del menú: aquí se cambia lo mismo.
        "pausa" => { app.state::<Arc<Core>>().paused.fetch_xor(true, Ordering::Relaxed); }
        "salir" => quit(app),
        _ => {}
    })
    .on_tray_icon_event(|t, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show(t.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}

/// Sale sin cortar una operación a medias: la cancela y espera a que cierre bien su registro.
fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let core = app.state::<Arc<Core>>().inner().clone();
        core.cancel.store(true, Ordering::Relaxed);
        let _end = core.busy.lock();
        app.exit(0);
    });
}

#[derive(Clone, Serialize)]
struct Tidied { root: PathBuf, moved: Vec<(PathBuf, PathBuf)>, point: String }

/// Nombre de una carpeta tal como se ve en el lateral: «Descargas» y no «Downloads».
pub fn place_name(path: &Path) -> String {
    let known = crate::known_folders().into_iter().find(|(_, p, _)| p.as_ref().is_some_and(|p| key(p) == key(path)));
    known.map(|k| pick(k.0, k.2).to_string()).unwrap_or_else(|| path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned())
}

/// Enseña la ventana en ese sitio.
pub fn show_at(app: &AppHandle, place: Place) {
    let open = !app.webview_windows().is_empty();
    app.state::<Arc<Core>>().bound.lock().push(place);
    show(app);
    if open {
        let _ = app.emit("ir", ());
    }
}

/// Devuelve lo que colocaron esas pasadas automáticas, de la última a la primera.
pub fn undo_tidy(core: &Core, points: &[String], wait: bool) -> Result<RestoreReport, String> {
    let _one = if wait { core.busy.lock() } else { core.busy.try_lock().ok_or("Ya hay una operación en marcha")? };
    core.cancel.store(false, Ordering::Relaxed);
    let job = Job { progress: &|_, _, _| {}, cancel: &core.cancel };
    let mut all = RestoreReport::default();
    let mut result = Ok(());
    for id in points.iter().rev() {
        match core.store.restore(id, &job) {
            Ok(r) => {
                all.restored += r.restored;
                all.failed.extend(r.failed);
            }
            Err(e) => result = Err(e),
        }
    }
    core.absorb_all();
    core.history.lock().clear(); // sus rutas ya no valen
    result.map(|()| all)
}

#[tauri::command]
pub async fn undo_tidied(core: tauri::State<'_, Arc<Core>>, points: Vec<String>) -> Result<RestoreReport, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || undo_tidy(&core, &points, false)).await.map_err(|e| e.to_string())?
}

/// Sitios que se ha pedido ver desde fuera, una sola vez.
#[tauri::command]
pub async fn bound(core: tauri::State<'_, Arc<Core>>) -> Result<Vec<Place>, String> {
    Ok(std::mem::take(&mut *core.bound.lock()))
}

pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let core = app.state::<Arc<Core>>().inner().clone();
        let mut news: Vec<notice::Waiting> = vec![];
        let mut alone = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if !core.paused.load(Ordering::Relaxed) {
                // En una línea aparte: dentro del `for`, el cerrojo seguiría cogido durante todo el bucle.
                let list = core.watched.lock().clone();
                for (root, _) in list {
                    // Un archivo que haga fallar algo no puede dejar sin orden a los demás.
                    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tidy(&core, &root)));
                    if let Ok(Some((point, moved))) = done {
                        notice::add(&mut news, &root, point.clone(), &moved);
                        let _ = app.emit("ordenado", Tidied { root, moved, point });
                    }
                }
            }
            notice::flush(&app, &mut news);
            crate::updates::tick(&app, &core);
            // Sin ventana un rato, las mediciones del disco solo gastarían memoria.
            if !app.webview_windows().is_empty() {
                alone = Instant::now();
            } else if alone.elapsed() > Duration::from_secs(300) {
                *core.usage.lock() = vec![];
            }
            // Se cerró la ventana a media operación y no tenía que quedarse: al acabar, se va.
            if app.webview_windows().is_empty() && core.started.elapsed() > Duration::from_secs(20)
                && !core.stays() && core.busy.try_lock().is_some()
            {
                app.exit(0);
            }
        }
    });
}

/// Coloca lo nuevo de una carpeta. `None` si no había nada o no era el momento.
fn tidy(core: &Core, root: &PathBuf) -> Option<(String, Vec<(PathBuf, PathBuf)>)> {
    // Mirar no coge el turno: si no, una operación pedida justo ahora se rechazaría por nada.
    if core.auto.lock().ready(root, Instant::now()).is_empty() {
        return None;
    }
    let _one = core.busy.try_lock()?;
    // Con el turno cogido se vuelve a mirar: puede que acaben de apagarla o de cambiar sus reglas.
    let rules = core.watched.lock().iter().find(|w| w.0 == *root)?.1.clone();
    let mut auto = core.auto.lock();
    let now = Instant::now();
    let ready = auto.ready(root, now);
    if ready.is_empty() || core.guard.refuse(root).is_some() {
        return None;
    }
    core.cancel.store(false, Ordering::Relaxed);
    let job = Job { progress: &|_, _, _| {}, cancel: &core.cancel };
    // Sin buscar repetidos: que algo recién bajado desaparezca a la cuarentena desconcertaría.
    let plan = build(root, &rules, &Options { recursive: false, duplicates: false }, &job).ok()?;
    let ops: Vec<_> = plan.ops.iter().filter(|o| ready.contains(&o.ident.index)).collect();
    if ops.is_empty() {
        auto.done(root, ready); // ninguna regla los reconoce: se quedan y no se vuelve a preguntar
        return None;
    }
    let chosen: HashSet<u32> = ops.iter().map(|o| o.id).collect();
    let report = match core.store.apply_auto(&plan, &chosen, &job) {
        Ok(r) => r,
        Err(e) => {
            log::note(&format!("Orden automático: {e}"));
            auto.postpone(root, ready, now);
            return None;
        }
    };
    let failed: HashSet<u64> = ops.iter().filter(|o| report.skipped.iter().any(|s| s.path == o.from)).map(|o| o.ident.index).collect();
    auto.postpone(root, failed.iter().copied(), now);
    auto.done(root, ready.difference(&failed).copied());
    let moved: Vec<_> = ops.iter().filter(|o| !failed.contains(&o.ident.index)).map(|o| (o.from.clone(), o.to.clone())).collect();
    (!moved.is_empty()).then_some((report.id, moved))
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// El que tenga Windows, y cambia con él.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tongue {
    #[default]
    System,
    Es,
    En,
}

impl Tongue {
    /// Pone el idioma en marcha. Castellano también para quien usa Windows en otra lengua de España.
    pub fn apply(self) {
        lang::set_english(match self {
            Tongue::Es => false,
            Tongue::En => true,
            Tongue::System => !shell::spanish(),
        });
    }
}

impl From<Look> for Option<tauri::Theme> {
    fn from(l: Look) -> Self {
        match l {
            Look::System => None,
            Look::Light => Some(tauri::Theme::Light),
            Look::Dark => Some(tauri::Theme::Dark),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Look,
    pub language: Tongue,
    /// Al cerrar la ventana, seguir junto al reloj.
    pub stay: bool,
    /// Volver a abrir las pestañas de la última vez.
    pub remember: bool,
    /// Buscar versiones nuevas en GitHub una vez al día.
    pub updates: bool,
    /// Avisar con una notificación de Windows de lo que se ordena solo.
    pub notify: bool,
    /// Carpetas ancladas por el usuario en el lateral.
    pub pins: Vec<PathBuf>,
    /// Pestañas abiertas; solo la interfaz sabe lo que significan.
    pub session: serde_json::Value,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { theme: Look::System, language: Tongue::System, stay: true, remember: true, updates: true, notify: true, pins: vec![], session: serde_json::Value::Null }
    }
}

impl Settings {
    pub fn read(file: &Path) -> Self {
        std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
}

/// Cambia un ajuste: primero en disco y después en memoria.
fn change(core: &Core, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let mut now = core.settings.lock();
    let mut new = now.clone();
    edit(&mut new);
    let json = serde_json::to_vec_pretty(&new).map_err(|e| e.to_string())?;
    write_durable(&core.settings_path(), &json).map_err(|e| format!("No se pueden guardar los ajustes: {}", winfs::explain(&e)))?;
    *now = new;
    Ok(())
}

#[derive(Serialize)]
pub struct Status { theme: Look, language: Tongue, stay: bool, remember: bool, updates: bool, notify: bool, session: serde_json::Value, autostart: bool, blocked: bool, version: String }

#[tauri::command]
pub async fn get_settings(app: AppHandle, core: tauri::State<'_, Arc<Core>>) -> Result<Status, String> {
    let s = core.settings.lock().clone();
    let session = if s.remember { s.session } else { serde_json::Value::Null };
    Ok(Status { theme: s.theme, language: s.language, stay: s.stay, remember: s.remember, updates: s.updates, notify: s.notify, session, autostart: shell::autostart(), blocked: shell::autostart_blocked(), version: app.package_info().version.to_string() })
}

#[tauri::command]
pub async fn set_stay(core: tauri::State<'_, Arc<Core>>, on: bool) -> Result<(), String> {
    change(&core, |s| s.stay = on)
}

#[tauri::command]
pub async fn set_theme(app: AppHandle, core: tauri::State<'_, Arc<Core>>, theme: Look) -> Result<(), String> {
    change(&core, |s| s.theme = theme)?;
    // Se lee el ajuste al aplicarlo, no antes: con varios cambios seguidos, manda siempre el último.
    let app2 = app.clone();
    app.run_on_main_thread(move || {
        let theme = app2.state::<Arc<Core>>().settings.lock().theme;
        app2.set_theme(theme.into());
        // La ventana recuerda aparte el tema con el que se creó, y manda sobre el de la aplicación.
        for w in app2.webview_windows().values() {
            let _ = w.set_theme(theme.into());
        }
    })
    .map_err(|e| e.to_string())
}

/// El tema de la ventana ha cambiado, por el ajuste o porque ha cambiado el de Windows.
pub fn theme_changed(window: &tauri::Window) {
    if let Ok(h) = window.hwnd() {
        let h = h.0 as isize;
        let _ = window.run_on_main_thread(move || shell::refresh_backdrop(h));
    }
}

#[tauri::command]
pub async fn set_notify(core: tauri::State<'_, Arc<Core>>, on: bool) -> Result<(), String> {
    change(&core, |s| s.notify = on)
}

/// La interfaz también apunta sus fallos.
#[tauri::command]
pub async fn note(text: String) {
    log::note(&format!("Interfaz: {text}"));
}

#[tauri::command]
pub async fn open_log() -> Result<(), String> {
    let file = log::path().filter(|p| p.exists()).ok_or("Todavía no hay registro")?;
    tauri_plugin_opener::open_path(file, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_language(app: AppHandle, core: tauri::State<'_, Arc<Core>>, language: Tongue) -> Result<(), String> {
    change(&core, |s| s.language = language)?;
    language.apply();
    if let Some(t) = app.tray_by_id("reloj") {
        let menu = tray_menu(&app).map_err(|e| e.to_string())?;
        t.set_menu(Some(menu)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Idioma en el que hay que pintar la ventana.
#[tauri::command]
pub async fn language() -> &'static str {
    pick("es", "en")
}

#[tauri::command]
pub async fn set_updates(core: tauri::State<'_, Arc<Core>>, on: bool) -> Result<(), String> {
    change(&core, |s| s.updates = on)
}

#[tauri::command]
pub async fn set_remember(core: tauri::State<'_, Arc<Core>>, on: bool) -> Result<(), String> {
    change(&core, |s| {
        s.remember = on;
        if !on {
            s.session = serde_json::Value::Null;
        }
    })
}

#[tauri::command]
pub async fn save_session(core: tauri::State<'_, Arc<Core>>, session: serde_json::Value) -> Result<(), String> {
    if !core.settings.lock().remember {
        return Ok(());
    }
    change(&core, |s| s.session = session)
}

#[tauri::command]
pub async fn pin(core: tauri::State<'_, Arc<Core>>, path: PathBuf, on: bool) -> Result<(), String> {
    change(&core, |s| {
        s.pins.retain(|p| key(p) != key(&path));
        if on {
            s.pins.push(path);
        }
    })
}

#[tauri::command]
pub async fn set_autostart(on: bool) -> Result<(), String> {
    shell::set_autostart(on)
}

/// Abre una página concreta de la Configuración de Windows o de la web del proyecto.
#[tauri::command]
pub async fn open_page(page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "inicio" => "ms-settings:startupapps",
        "iconos" => "ms-settings:taskbar",
        "proyecto" => "https://github.com/DannyGT97/ReFile",
        "versiones" => "https://github.com/DannyGT97/ReFile/releases",
        "licencia" => "https://github.com/DannyGT97/ReFile/blob/main/LICENSE",
        _ => return Err("Página desconocida".into()),
    };
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}
