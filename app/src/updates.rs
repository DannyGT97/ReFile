//! Versiones nuevas desde las releases de GitHub. Es lo único del programa que usa la red.
//!
//! Lo descargado solo se usa si lleva la firma de quien publica ReFile y si esa firma es de la
//! versión anunciada: así nadie puede colar otro programa ni una versión vieja.

use crate::{Core, background, shell};
use refile_core::winfs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, UpdaterBuilder, UpdaterExt};

const DAY: Duration = Duration::from_secs(24 * 3600);
const RETRY: Duration = Duration::from_secs(3600);

/// Por dónde llegan las versiones nuevas.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Lo que sale de `main`: probado del todo.
    Stable,
    /// Lo que sale de `experimental`, además de lo estable: gana lo más nuevo.
    Experimental,
}

impl Channel {
    /// El elegido. Si no se ha elegido, el de la versión que se usa: las de prueba llevan «-beta.N».
    pub fn of(chosen: Option<Channel>, version: &semver::Version) -> Channel {
        chosen.unwrap_or(if version.pre.is_empty() { Channel::Stable } else { Channel::Experimental })
    }

    /// Las fichas que mirar. La de `latest` no incluye nunca las preliminares de GitHub; la experimental está
    /// siempre en el mismo sitio y la cambia `publicar.ps1`.
    fn sheets(self) -> &'static [&'static str] {
        match self {
            Channel::Stable => &["latest/download"],
            Channel::Experimental => &["latest/download", "download/experimental"],
        }
    }
}

fn channel(app: &AppHandle) -> Channel {
    Channel::of(app.state::<Arc<Core>>().settings.lock().channel, &app.package_info().version)
}

/// Dónde están las versiones. En las pruebas se puede dar otro sitio.
fn releases() -> String {
    let here = crate::demo().and_then(|_| std::env::var("REFILE_VERSIONES").ok());
    here.unwrap_or_else(|| "https://github.com/DannyGT97/ReFile/releases".into())
}

/// La más nueva de las que han contestado. Que un canal no tenga nada publicado no es un fallo si lo tiene otro.
fn newest<T>(found: Vec<Result<Option<T>, Error>>, version: impl Fn(&T) -> Option<semver::Version>) -> Result<Option<T>, Error> {
    let (mut best, mut wrong, mut answered) = (None, None, false);
    for f in found {
        match f {
            Ok(Some(u)) => {
                answered = true;
                if best.as_ref().is_none_or(|b| version(&u) > version(b)) {
                    best = Some(u);
                }
            }
            Ok(None) => answered = true,
            // Un fallo de verdad se dice antes que «no hay nada publicado».
            Err(Error::ReleaseNotFound) if wrong.is_some() => {}
            Err(e) => wrong = Some(e),
        }
    }
    match wrong {
        Some(e) if best.is_none() && !(answered && matches!(e, Error::ReleaseNotFound)) => Err(e),
        _ => Ok(best),
    }
}

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    /// Aún no se ha mirado.
    #[default]
    Idle,
    Checking,
    Latest,
    /// El repositorio aún no tiene releases: no es un fallo.
    Unpublished,
    Downloading,
    /// Descargada y comprobada: falta reiniciar.
    Ready,
    Failed,
}

/// Lo que se enseña en Ajustes.
#[derive(Clone, Default, Serialize)]
pub struct Report {
    phase: Phase,
    version: Option<String>,
    notes: Option<String>,
    error: Option<String>,
    checked_ms: Option<i64>,
    percent: Option<u64>,
    portable: bool,
    /// Falso si se compiló sin la clave que comprueba las firmas.
    able: bool,
}

struct Package {
    /// La ficha tal como llegó: de ella se vuelve a sacar todo al instalar.
    sheet: serde_json::Value,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Updates {
    report: Mutex<Report>,
    package: Mutex<Option<Package>>,
    working: AtomicBool,
    /// Cuándo toca volver a mirar.
    next: Mutex<Option<Instant>>,
}

/// El instalador deja al lado su desinstalador. Sin él, es el portable.
pub fn portable() -> bool {
    std::env::current_exe().is_ok_and(|e| !installed(&e))
}

/// ¿Es ese programa uno instalado?
pub fn installed(exe: &Path) -> bool {
    exe.is_absolute() && exe.is_file() && exe.with_file_name("uninstall.exe").is_file()
}

fn able(app: &AppHandle) -> bool {
    app.config().plugins.0.get("updater").and_then(|u| u["pubkey"].as_str()).is_some_and(|k| !k.is_empty())
}

fn builder(app: &AppHandle) -> UpdaterBuilder {
    app.updater_builder()
        .target(if portable() { "windows-x86_64-portable" } else { "windows-x86_64" })
        .configure_client(|c| c.connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(30)))
}

fn explain(e: Error) -> String {
    match e {
        Error::TargetNotFound(_) | Error::TargetsNotFound(_) => "Hay una versión nueva, pero sin archivo para este equipo".into(),
        Error::Reqwest(_) | Error::Network(_) => "No se ha podido conectar con GitHub. Comprueba tu conexión".into(),
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) | Error::MissingSignedVersion { .. } | Error::SignedVersionMismatch { .. } =>
            "La descarga no lleva la firma de ReFile, así que se ha descartado".into(),
        e => format!("No se ha podido actualizar: {e}"),
    }
}

fn change(app: &AppHandle, edit: impl FnOnce(&mut Report)) -> Report {
    let core = app.state::<Arc<Core>>();
    let mut r = core.updates.report.lock();
    edit(&mut r);
    (r.portable, r.able) = (portable(), able(app));
    let now = r.clone();
    drop(r);
    let _ = app.emit("actualizacion", &now);
    now
}

/// Mira si hay versión nueva y, si la hay, la descarga y comprueba. No instala nada.
async fn look(app: &AppHandle) -> Report {
    let core = app.state::<Arc<Core>>().inner().clone();
    if !able(app) || core.updates.package.lock().is_some() || core.updates.working.swap(true, Ordering::Relaxed) {
        return change(app, |_| {});
    }
    let from = channel(app);
    change(app, |r| *r = Report { phase: Phase::Checking, ..Default::default() });
    let result = fetch(app, from).await;
    // Han cambiado de canal mientras tanto: lo que haya llegado es del otro.
    if channel(app) != from {
        core.updates.working.store(false, Ordering::Relaxed);
        return Box::pin(look(app)).await;
    }
    let wait = if result.is_ok() { DAY } else { RETRY };
    *core.updates.next.lock() = Some(Instant::now() + wait);
    let report = change(app, |r| {
        r.checked_ms = Some(std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as i64));
        match result {
            Ok(Some(p)) => { r.phase = Phase::Ready; *core.updates.package.lock() = Some(p); }
            Ok(None) => r.phase = Phase::Latest,
            Err(Error::ReleaseNotFound) => r.phase = Phase::Unpublished,
            Err(e) => { r.phase = Phase::Failed; r.error = Some(explain(e)); }
        }
    });
    core.updates.working.store(false, Ordering::Relaxed);
    report
}

async fn fetch(app: &AppHandle, from: Channel) -> Result<Option<Package>, Error> {
    let mut found = vec![];
    for at in from.sheets() {
        let sheet = format!("{}/{at}/latest.json", releases()).parse().expect("es una dirección");
        found.push(async { builder(app).endpoints(vec![sheet])?.build()?.check().await }.await);
    }
    let Some(update) = newest(found, |u| u.version.parse().ok())? else { return Ok(None) };
    change(app, |r| {
        r.phase = Phase::Downloading;
        r.version = Some(update.version.clone());
        r.notes = update.body.clone();
    });
    let (mut got, mut shown) = (0u64, 0);
    let bytes = update.download(|n, total| {
        got += n as u64;
        if let Some(now) = total.filter(|t| *t > 0).map(|t| (got * 100 / t).min(100)).filter(|p| *p != shown) {
            shown = now;
            change(app, |r| r.percent = Some(now));
        }
    }, || {}).await?;
    Ok(Some(Package { sheet: update.raw_json, bytes }))
}

/// Cierra ReFile, pone la versión descargada y vuelve a abrirlo. Solo vuelve si algo falla.
fn install(app: &AppHandle) -> Result<(), String> {
    let core = app.state::<Arc<Core>>().inner().clone();
    // Con el turno cogido hasta salir: no se corta ninguna operación ni empieza otra.
    let _one = core.busy.try_lock().ok_or("Hay una operación en marcha. Espera a que termine")?;
    let package = core.updates.package.lock().take().ok_or("No hay ninguna versión descargada")?;
    let hidden = !crate::window::open(app);
    let mut args = vec!["/R"];
    if hidden {
        args = vec!["/S", "/R", "/ARGS", background::HIDDEN];
    }
    let result = (|| {
        let updater = builder(app).restart_after_install(false).installer_args(args).build().map_err(explain)?;
        let update = updater.restore_update(package.sheet).map_err(explain)?.ok_or("Ya tienes esa versión")?;
        if !portable() {
            return update.install(&package.bytes).map_err(explain);
        }
        update.verify(&package.bytes).map_err(explain)?;
        let exe = std::env::current_exe().map_err(|e| winfs::explain(&e))?;
        swap(&exe, &package.bytes)?;
        if crate::single() {
            tauri_plugin_single_instance::destroy(app);
        }
        app.cleanup_before_exit();
        let mut next = std::process::Command::new(&exe);
        if hidden {
            next.arg(background::HIDDEN);
        }
        next.spawn().map_err(|e| format!("La versión nueva ya está puesta, pero no se ha podido abrir: {}", winfs::explain(&e)))?;
        std::process::exit(0)
    })();
    if let Err(why) = &result {
        change(app, |r| (r.phase, r.error) = (Phase::Failed, Some(why.clone())));
    }
    result
}

fn beside(exe: &Path, end: &str) -> PathBuf {
    let mut name = exe.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// Pone `bytes` en el sitio de `exe`. Windows deja cambiar de nombre un programa abierto, pero no
/// sobrescribirlo: el de ahora queda al lado como `.anterior` hasta el próximo arranque.
fn swap(exe: &Path, bytes: &[u8]) -> Result<(), String> {
    let (new, old) = (beside(exe, ".nueva"), beside(exe, ".anterior"));
    let fail = |e: std::io::Error| format!("No se puede cambiar el programa en su carpeta: {}", winfs::explain(&e));
    let _ = std::fs::remove_file(&new);
    let _ = std::fs::remove_file(&old);
    std::fs::OpenOptions::new().write(true).create_new(true).open(&new)
        .and_then(|mut f| { std::io::Write::write_all(&mut f, bytes)?; f.sync_all() }).map_err(fail)?;
    let done = winfs::move_no_replace(exe, &old).and_then(|()| {
        winfs::move_no_replace(&new, exe).inspect_err(|_| { let _ = winfs::move_no_replace(&old, exe); })
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done.map_err(fail)
}

/// Quita la versión anterior del portable. Puede tardar un poco en cerrarse del todo.
pub fn tidy_up() {
    let Ok(exe) = std::env::current_exe() else { return };
    let old = beside(&exe, ".anterior");
    std::thread::spawn(move || {
        for _ in 0..20 {
            if !old.exists() || std::fs::remove_file(&old).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// Lo llama la vigilancia cada poco: mira una vez al día e instala cuando no se molesta a nadie.
pub fn tick(app: &AppHandle, core: &Core) {
    if !core.settings.lock().updates || !able(app) {
        return;
    }
    if core.updates.package.lock().is_some() {
        // Con la ventana abierta decide el usuario; sin ella, nadie nota el cambio.
        if !crate::window::open(app) {
            let _ = install(app);
        }
        return;
    }
    let first = Duration::from_secs(if crate::demo().is_some() { 3 } else { 60 });
    let due = core.updates.next.lock().unwrap_or(core.started + first);
    if Instant::now() >= due && !core.updates.working.load(Ordering::Relaxed) {
        *core.updates.next.lock() = Some(Instant::now() + RETRY);
        let app = app.clone();
        tauri::async_runtime::spawn(async move { look(&app).await });
    }
}

#[tauri::command]
pub async fn update_state(app: AppHandle) -> Result<Report, String> {
    Ok(change(&app, |_| {}))
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Report, String> {
    Ok(look(&app).await)
}

/// Cambia de canal. Lo descargado del otro ya no vale; y de una de prueba no se baja a una estable anterior:
/// se espera a la siguiente.
#[tauri::command]
pub async fn set_channel(app: AppHandle, channel: Channel) -> Result<(), String> {
    let core = app.state::<Arc<Core>>().inner().clone();
    background::change(&core, |s| s.channel = Some(channel))?;
    *core.updates.package.lock() = None;
    *core.updates.next.lock() = Some(Instant::now());
    if !core.updates.working.load(Ordering::Relaxed) {
        change(&app, |r| *r = Report::default());
    }
    Ok(())
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || install(&app)).await.map_err(|e| e.to_string())?
}

/// Al estrenar nombre: el arranque con Windows apuntaba al programa antiguo.
pub fn adopt_old_name() {
    if shell::forget_old_autostart() {
        let _ = shell::set_autostart(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_canal_recibe_lo_suyo() {
        let v = |t: &str| t.parse::<semver::Version>().unwrap();
        // Sin elegir nada, cada versión sigue en su canal.
        assert_eq!(Channel::of(None, &v("0.2.1")), Channel::Stable);
        assert_eq!(Channel::of(None, &v("0.3.0-beta.3")), Channel::Experimental);
        assert_eq!(Channel::of(Some(Channel::Stable), &v("0.3.0-beta.3")), Channel::Stable);
        // La estable no mira nunca la ficha experimental.
        assert!(Channel::Stable.sheets().iter().all(|s| !s.contains("experimental")));
        assert!(Channel::Experimental.sheets().len() == 2);
        // Gana la más nueva, venga de donde venga: la oficial es posterior a sus «-beta».
        let best = |a: &str, b: &str| newest(vec![Ok(Some(v(a))), Ok(Some(v(b)))], |x| Some(x.clone())).unwrap().unwrap();
        assert_eq!(best("0.2.1", "0.3.0-beta.3"), v("0.3.0-beta.3"));
        assert_eq!(best("0.3.0", "0.3.0-beta.10"), v("0.3.0"));
        assert_eq!(best("0.2.1", "0.3.0-beta.10"), v("0.3.0-beta.10"));
        assert!(v("0.3.0-beta.10") > v("0.3.0-beta.9"));
        let none = || Err::<Option<semver::Version>, _>(Error::ReleaseNotFound);
        let of = |x: &semver::Version| Some(x.clone());
        assert!(newest(vec![Ok(None), none()], of).unwrap().is_none(), "sin experimentales publicadas no es un fallo");
        assert!(matches!(newest(vec![none(), none()], of), Err(Error::ReleaseNotFound)));
        assert_eq!(newest(vec![Err(Error::EmptyEndpoints), Ok(Some(v("1.0.0")))], of).unwrap(), Some(v("1.0.0")));
        assert!(matches!(newest(vec![Err(Error::EmptyEndpoints), none()], of), Err(Error::EmptyEndpoints)));
    }

    #[test]
    fn cambiar_el_portable_en_marcha() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("ReFile.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        // Restos de una vez anterior no estorban.
        std::fs::write(beside(&exe, ".nueva"), "resto").unwrap();
        std::fs::write(beside(&exe, ".anterior"), "resto").unwrap();
        // En marcha de verdad, que es cuando Windows no deja sobrescribirlo.
        let mut run = std::process::Command::new(&exe).args(["--ignored", "--exact", "updates::tests::dormir"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(std::fs::write(&exe, "x").is_err());
        swap(&exe, b"la nueva").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"la nueva");
        assert!(beside(&exe, ".anterior").exists() && !beside(&exe, ".nueva").exists());
        run.kill().unwrap();
        run.wait().unwrap();
    }

    #[test]
    #[ignore = "solo la usa la prueba anterior"]
    fn dormir() {
        std::thread::sleep(Duration::from_secs(20));
    }
}
