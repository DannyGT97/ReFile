//! Registro local de fallos. No se manda a ningún sitio: lo abre el usuario desde «Acerca de».

use std::io::Write;
use std::path::{Path, PathBuf};
use parking_lot::Mutex;
use std::sync::OnceLock;

const MAX: u64 = 512 << 10;
static FILE: OnceLock<PathBuf> = OnceLock::new();
static TURN: Mutex<()> = parking_lot::const_mutex(());

/// Empieza a apuntar, también los fallos que cierran el programa.
pub fn start(dir: &Path, version: &str) {
    let file = dir.join("registro.txt");
    if file.metadata().is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&file, dir.join("registro-anterior.txt")); // los dos son nuestros
    }
    let _ = FILE.set(file);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let what = info.payload();
        let text = what.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| what.downcast_ref::<String>().cloned()).unwrap_or_default();
        note(&format!("FALLO en {place} ({}): {text}", std::thread::current().name().unwrap_or("sin nombre")));
        before(info);
    }));
    note(&format!("ReFile {version} arranca"));
}

/// Traza de tiempos, solo en las pruebas y si se pide con `REFILE_TRAZA=<archivo>`. El ReFile normal no la tiene.
pub fn trace(text: &str) {
    static TRACE: OnceLock<Option<(Mutex<std::fs::File>, std::time::Instant)>> = OnceLock::new();
    let open = || {
        let path = std::env::var_os("REFILE_TRAZA").filter(|_| crate::demo().is_some())?;
        Some((Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(path).ok()?), std::time::Instant::now()))
    };
    if let Some((file, start)) = TRACE.get_or_init(open) {
        let _ = writeln!(file.lock(), "{} {:>8.1} ms  {text}", chrono::Local::now().format("%H:%M:%S%.3f"), start.elapsed().as_secs_f64() * 1000.0);
    }
}

/// Lo mismo desde la interfaz.
#[tauri::command]
pub async fn trace_page(text: String) {
    trace(&format!("interfaz: {text}"));
}

pub fn path() -> Option<&'static PathBuf> {
    FILE.get()
}

pub fn note(text: &str) {
    let Some(file) = FILE.get() else { return };
    let _one = TURN.lock();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let line: String = text.chars().take(4000).collect::<String>().replace('\n', "\r\n    ");
        let _ = writeln!(f, "{} {line}\r", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}
