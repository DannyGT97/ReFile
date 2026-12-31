//! La ventana: solo una, creada fuera de la vista y enseñada cuando ya ha pintado.
//!
//! Cerrarla la destruye. Si Windows abre las carpetas con ReFile, se prepara otra enseguida y espera
//! oculta: crearla cuesta medio segundo o más, y enseñar una lista, nada.

use crate::{Core, folders, log, shell};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    None,
    /// Creada y tapada: aún no ha pintado.
    Loading,
    Ready,
}

#[derive(Default)]
pub struct State {
    stage: Mutex<Stage>,
    /// El usuario quiere verla. Sin esto, la que haya está preparada y oculta.
    wanted: AtomicBool,
    /// Cuántas se han creado, para no tomar una por otra.
    count: AtomicU32,
}

fn state(app: &AppHandle) -> Arc<Core> {
    app.state::<Arc<Core>>().inner().clone()
}

/// ¿Tiene el usuario la ventana abierta?
pub fn open(app: &AppHandle) -> bool {
    state(app).window.wanted.load(SeqCst)
}

/// Enseña la ventana, creándola si hace falta.
pub fn show(app: &AppHandle) {
    state(app).window.wanted.store(true, SeqCst);
    make(app);
}

/// Deja una lista para la próxima vez, si merece la pena la memoria que gasta.
pub fn prepare(app: &AppHandle) {
    if state(app).stays() && folders::state().open {
        make(app);
    }
}

fn make(app: &AppHandle) {
    let app = app.clone();
    // En otro hilo: crear una ventana dentro de un evento bloquea la aplicación en Windows.
    std::thread::spawn(move || {
        let core = state(&app);
        {
            // Mirar y apuntar van juntos: con dos peticiones a la vez saldrían dos ventanas.
            let mut stage = core.window.stage.lock();
            match *stage {
                Stage::Loading => return, // ya se enseñará
                Stage::Ready => {
                    drop(stage);
                    return present(&app);
                }
                Stage::None => *stage = Stage::Loading,
            }
        }
        let mine = core.window.count.fetch_add(1, SeqCst) + 1;
        if let Err(e) = create(&app) {
            log::note(&format!("No se ha podido crear la ventana: {e}"));
            *core.window.stage.lock() = Stage::None;
            return;
        }
        // Si la interfaz fallara al arrancar, que al menos haya una ventana que cerrar.
        std::thread::sleep(Duration::from_secs(4));
        if core.window.count.load(SeqCst) == mine {
            painted(&app);
        }
    });
}

fn create(app: &AppHandle) -> tauri::Result<()> {
    let config = app.config().app.windows.first().expect("está en tauri.conf.json");
    // Con su tema desde el principio, para que no parpadee al abrir.
    let theme = state(app).settings.lock().theme;
    let w = tauri::WebviewWindowBuilder::from_config(app, config)?
        .theme(theme.into()).visible(false).focused(!crate::unseen()).skip_taskbar(crate::unseen()).build()?;
    let h = w.hwnd()?.0 as isize;
    let app2 = app.clone();
    app.run_on_main_thread(move || {
        shell::hush_autoplay(h);
        // Abierta pero tapada, y no oculta: una ventana oculta no pinta nada.
        if *state(&app2).window.stage.lock() == Stage::Loading {
            shell::cloak(h, true);
            shell::show_quietly(h);
        }
    })
}

fn painted(app: &AppHandle) {
    let core = state(app);
    {
        let mut stage = core.window.stage.lock();
        if *stage != Stage::Loading {
            return;
        }
        *stage = Stage::Ready;
    }
    present(app);
}

/// Pone la ventana como toca: a la vista si alguien la quiere, y si no, oculta y gastando lo mínimo.
fn present(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let Some(w) = app.get_webview_window("main") else { return };
        let Ok(h) = w.hwnd().map(|h| h.0 as isize) else { return };
        let seen = open(&app);
        rest(&w, !seen);
        if !seen {
            shell::hide(h);
            shell::cloak(h, false);
            return;
        }
        shell::refresh_backdrop(h); // recién creada también puede salir con el fondo del otro tema
        // Las pruebas, fuera de la pantalla y sin foco: el usuario puede estar usando el PC.
        if crate::unseen() {
            shell::show_far_away(h);
            shell::cloak(h, false);
        } else {
            shell::cloak(h, false);
            let _ = w.unminimize().and_then(|()| w.show()).and_then(|()| w.set_focus());
        }
    });
}

/// Mientras espera oculta, el navegador de dentro deja de pintar y suelta la memoria que pueda.
fn rest(w: &WebviewWindow, on: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::Interface;
    let _ = w.with_webview(move |v| {
        // SAFETY: en el hilo principal, que es el dueño del navegador, y mientras existe.
        unsafe {
            let controller = v.controller();
            let _ = controller.SetIsVisible(!on);
            if let Ok(web) = controller.CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
                let _ = web.SetMemoryUsageTargetLevel(if on { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL });
            }
        }
    });
}

/// El usuario ha cerrado la ventana.
pub fn closing(app: &AppHandle) {
    state(app).window.wanted.store(false, SeqCst);
}

/// Ya no existe. Si mientras se cerraba han pedido verla otra vez, se hace otra.
pub fn gone(app: &AppHandle) {
    *state(app).window.stage.lock() = Stage::None;
    if open(app) { make(app) } else { prepare(app) }
}

/// La interfaz ya tiene algo pintado.
#[tauri::command]
pub async fn ready(app: AppHandle) {
    painted(&app);
}
