#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Ventana de ReFile. La interfaz solo manda números de operación: las rutas que se mueven
//! salen siempre de la propuesta guardada aquí, nunca de lo que diga la página.

mod background;
mod folders;
mod format;
mod glass;
mod log;
mod notice;
mod select;
mod shell;
mod updates;
mod verb;
mod window;
mod wmi;

use refile_core::bin::{self, Emptied, Trashed};
use refile_core::archive::{self, Change, Failure, Format, Shelf};
use refile_core::auto::Auto;
use refile_core::checkpoint::{ApplyReport, Kept as Leftover, Past, Problem, RestoreReport, Store, Summary, write_durable};
use refile_core::files::{self, Action, History, Item, Undone, Weight};
use refile_core::guard::Guard;
use refile_core::plan::{Kind, Options, Plan, build};
use refile_core::rules::{Rule, RuleBook, defaults};
use refile_core::scan::Kept;
use refile_core::transfer::{Clash, Taken, TransferReport, clashes, sweep, transfer};
use refile_core::usage::{self as space, Big, Kind as FileKind, Pulse, Repeated, Usage, View};
use refile_core::{Job, winfs};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

struct Core {
    store: Store,
    guard: Guard,
    cancel: AtomicBool,
    /// Una operación larga cada vez.
    busy: Mutex<()>,
    plan: Mutex<Option<(u32, Plan)>>,
    auto: Mutex<Auto>,
    /// Carpetas con orden automático y sus reglas guardadas.
    watched: Mutex<Vec<(PathBuf, Vec<Rule>)>>,
    paused: AtomicBool,
    history: Mutex<History>,
    shelf: Shelf,
    /// Últimas mediciones, la más reciente al final: volver a un disco no obliga a esperar.
    usage: Mutex<Vec<Measured>>,
    /// Hay una medición en segundo plano.
    measuring: AtomicBool,
    /// Imágenes ISO abiertas; al soltarlas (o al salir) Windows las expulsa.
    discs: Mutex<Vec<shell::Disc>>,
    /// Cancela lo que solo lee, que no ocupa el turno de `busy`.
    reading: AtomicBool,
    /// Apaga la búsqueda en marcha cuando empieza otra.
    searching: Mutex<Arc<AtomicBool>>,
    started: Instant,
    /// Lo mismo en hora de reloj, para compararlo con la fecha del programa en el disco.
    since: std::time::SystemTime,
    settings: Mutex<background::Settings>,
    updates: updates::Updates,
    /// Sitios que hay que enseñar al abrir la ventana: los pide un aviso o Windows.
    bound: Mutex<Vec<folders::Place>>,
    window: window::State,
    /// Arrancó sin ventana, con Windows.
    hidden: bool,
}
type Shared<'a> = State<'a, Arc<Core>>;

impl Core {
    fn settings_path(&self) -> PathBuf {
        self.store.dir.join("ajustes.json")
    }
    /// Lo que se acaba de devolver a su sitio no es nuevo: el orden automático no debe llevárselo.
    fn absorb_all(&self) {
        let mut auto = self.auto.lock();
        for (root, _) in self.watched.lock().iter() {
            auto.absorb(root);
        }
    }
    /// Copias de lo que se mira dentro de un comprimido. Se vacía al arrancar.
    fn temp(&self) -> PathBuf {
        self.store.dir.join("temporal")
    }
    /// ¿Sigue en marcha sin ventana?
    fn stays(&self) -> bool {
        self.hidden || self.settings.lock().stay
    }
    /// Pone al día la vigilancia con las reglas guardadas.
    fn follow(&self, book: &RuleBook) {
        let list: Vec<_> = book.folders.iter().filter(|f| f.auto).map(|f| (f.path.clone(), f.rules.clone())).collect();
        let folders: Vec<PathBuf> = list.iter().map(|f| f.0.clone()).collect();
        // Primero se da por visto lo que hay y después se empieza a vigilar.
        self.auto.lock().sync(&folders);
        *self.watched.lock() = list;
    }
    fn rules_path(&self) -> PathBuf {
        self.store.dir.join("reglas.json")
    }
    fn rules(&self) -> Result<RuleBook, String> {
        let first = || demo().into_iter().chain(dirs::download_dir()).chain(dirs::desktop_dir());
        match std::fs::read(self.rules_path()) {
            Ok(b) => RuleBook::parse(&b, first()).map_err(|e| format!("El archivo de reglas está dañado ({e}). Restablécelas en «Reglas»")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(RuleBook::new(first(), defaults())),
            Err(e) => Err(winfs::explain(&e)),
        }
    }
}

/// Da a `work` un trabajo que va contando el avance a la ventana.
fn counted<T>(app: &AppHandle, cancel: &AtomicBool, work: impl FnOnce(&Job) -> T) -> T {
    cancel.store(false, Ordering::Relaxed);
    let last = Mutex::new((Instant::now() - Duration::from_secs(1), String::new()));
    let progress = |what: &str, done: u64, total: u64| {
        let mut l = last.lock();
        if l.0.elapsed() > Duration::from_millis(60) || l.1 != what {
            *l = (Instant::now(), what.to_string());
            let _ = app.emit("avance", (what, done, total));
        }
    };
    work(&Job { progress: &progress, cancel })
}

/// Trabajo que cambia archivos: uno cada vez y fuera del hilo de la ventana.
async fn heavy<T: Send + 'static>(
    app: AppHandle, core: Arc<Core>, work: impl FnOnce(&Core, &Job) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _one = core.busy.try_lock().ok_or("Ya hay una operación en marcha")?;
        counted(&app, &core.cancel, |job| work(&core, job)).inspect_err(|e| log::note(e))
    })
    .await
    .map_err(|e| format!("La operación se ha interrumpido: {e}"))?
}

async fn quick<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// Nombre en castellano (el que conoce la interfaz), dónde está y nombre en inglés.
fn known_folders() -> [(&'static str, Option<PathBuf>, &'static str); 6] {
    [
        ("Descargas", dirs::download_dir(), "Downloads"), ("Escritorio", dirs::desktop_dir(), "Desktop"), ("Documentos", dirs::document_dir(), "Documents"),
        ("Imágenes", dirs::picture_dir(), "Pictures"), ("Vídeos", dirs::video_dir(), "Videos"), ("Música", dirs::audio_dir(), "Music"),
    ]
}

#[derive(Serialize)]
struct Place { name: String, path: PathBuf }

#[derive(Serialize)]
struct Places { discs: Vec<char>, folders: Vec<Place>, pins: Vec<Place>, volumes: Vec<winfs::Volume> }

#[tauri::command]
async fn places(core: Shared<'_>) -> Result<Places, String> {
    let pins = core.settings.lock().pins.clone();
    let discs = core.discs.lock().iter().map(|d| d.letter).collect();
    quick(move || {
        let mut folders: Vec<Place> = known_folders()
            .into_iter()
            .filter_map(|(n, p, _)| Some(Place { name: n.into(), path: p.filter(|p| p.is_dir())? }))
            .collect();
        if let Some(d) = demo() {
            folders.insert(0, Place { name: "Demostración".into(), path: d });
        }
        let name = |p: &PathBuf| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
        let pins = pins.into_iter().map(|p| Place { name: name(&p), path: p }).collect();
        Ok(Places { discs, folders, pins, volumes: winfs::volumes() })
    })
    .await
}

/// Lo que se está viendo es el interior de un comprimido.
#[derive(Serialize)]
struct Inside { file: PathBuf, inner: PathBuf, refused: usize, locked: bool }

#[derive(Serialize)]
struct Listing { stamp: String, archive: Option<Inside>, path: PathBuf, parent: Option<PathBuf>, items: Vec<files::Row>, refuse: Option<String> }

#[tauri::command]
async fn list_dir(core: Shared<'_>, path: PathBuf) -> Result<Listing, String> {
    let core = core.inner().clone();
    quick(move || {
        if !path.is_absolute() {
            return Err("Escribe una ruta completa, por ejemplo D:\\Fotos".into());
        }
        if let Some((file, inner)) = archive::split(&path) {
            let o = core.shelf.get(&file).map_err(|f| tell(&file, f))?;
            let items = o.list(&inner);
            if items.is_empty() && !inner.as_os_str().is_empty() {
                return Err(format!("{} no existe dentro del comprimido", inner.display()));
            }
            let archive = Some(Inside { file, inner, refused: o.refused, locked: o.locked().is_err() });
            return Ok(Listing { stamp: String::new(), archive, refuse: Some("Está dentro de un comprimido".into()), parent: path.parent().map(Path::to_path_buf), items: files::in_order(items.into_iter().map(Into::into).collect()), path });
        }
        // Antes de leerla: si cambia mientras tanto, la siguiente mirada lo notará.
        let stamp = winfs::identity(&path).map_or(String::new(), |i| i.mtime.to_string());
        let items = files::read(&path).map_err(|e| format!("No se puede abrir {}: {}", path.display(), winfs::explain(&e)))?;
        Ok(Listing { stamp, archive: None, refuse: core.guard.refuse(&path), parent: path.parent().map(Path::to_path_buf), items, path })
    })
    .await
}

#[tauri::command]
async fn open_path(path: PathBuf) -> Result<(), String> {
    quick(move || {
        if !path.is_absolute() || !path.exists() {
            return Err(format!("{} no existe", path.display()));
        }
        tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn reveal(path: PathBuf) -> Result<(), String> {
    quick(move || folders::reveal(&path)).await
}

#[tauri::command]
async fn new_folder(core: Shared<'_>, dir: PathBuf, name: String) -> Result<PathBuf, String> {
    let core = core.inner().clone();
    quick(move || {
        let path = files::child(&dir, &name)?;
        std::fs::create_dir(&path).map_err(|e| winfs::explain(&e))?;
        core.history.lock().push("Carpeta nueva", vec![Action::RemoveDir(path.clone())]);
        Ok(path)
    })
    .await
}

#[tauri::command]
async fn rename(core: Shared<'_>, items: Vec<(PathBuf, String)>) -> Result<(), String> {
    let core = core.inner().clone();
    quick(move || {
        let steps = files::rename_many(&items)?;
        core.history.lock().push("Cambio de nombre", steps);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn recycle(core: Shared<'_>, paths: Vec<PathBuf>) -> Result<(), String> {
    let core = core.inner().clone();
    quick(move || {
        shell::recycle(&paths)?;
        core.history.lock().push("Envío a la papelera", paths.into_iter().map(Action::Unrecycle).collect());
        Ok(())
    })
    .await
}

#[tauri::command]
async fn clip_files(paths: Vec<PathBuf>, cut: bool) -> Result<(), String> {
    quick(move || shell::clip_files(&paths, cut)).await
}

/// Copia o mueve y lo apunta para poder deshacerlo.
fn carry(core: &Core, items: &[PathBuf], dest: &Path, moving: bool, clash: Clash, job: &Job) -> Result<TransferReport, String> {
    let mut report = transfer(items, dest, moving, clash, &shell::recycle, job)?;
    // Mover a otro disco: los originales con copia completa van a la papelera, no se borran.
    if !report.finished.is_empty() && let Err(why) = shell::recycle(&report.finished) {
        let path = std::mem::take(&mut report.finished).swap_remove(0);
        report.failed.push(Problem { path, why: format!("Copiado, pero el original sigue en su sitio: {why}") });
    }
    let finished: HashSet<&PathBuf> = report.finished.iter().collect();
    let replaced: HashSet<&PathBuf> = report.replaced.iter().collect();
    let mut steps: Vec<Action> = if moving { sweep(&report.merged).into_iter().map(Action::MakeDir).collect() } else { vec![] };
    for (from, to) in &report.made {
        let back = replaced.contains(to).then(|| Action::Unrecycle(to.clone()));
        if moving && !finished.contains(from) && !winfs::occupied(from) {
            steps.push(Action::Move { from: to.clone(), to: from.clone() });
            steps.extend(back);
            continue;
        }
        if let Some(back) = back {
            // Primero se aparta lo nuevo con otro nombre: si no, de la papelera volvería él y no lo anterior.
            let aside = winfs::free_name(to, Some("nuevo"), winfs::occupied);
            steps.extend([Action::Move { from: to.clone(), to: aside.clone() }, back, Action::Recycle(aside)]);
        } else {
            steps.push(Action::Recycle(to.clone()));
        }
        if finished.contains(from) {
            steps.push(Action::Unrecycle(from.clone()));
        }
    }
    core.history.lock().push(if moving { "Movimiento" } else { "Copia" }, steps);
    Ok(report)
}

#[tauri::command]
async fn paste(app: AppHandle, core: Shared<'_>, dest: PathBuf, clash: Clash) -> Result<TransferReport, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let (items, cut) = shell::clipped()?;
        if items.is_empty() {
            return Err("No hay archivos en el portapapeles".into());
        }
        let report = carry(core, &items, &dest, cut, clash, job)?;
        if cut && !report.cancelled {
            shell::clip_clear();
        }
        Ok(report)
    })
    .await
}

/// Arrastrar, duplicar y llevar al otro panel.
#[tauri::command]
async fn transfer_to(app: AppHandle, core: Shared<'_>, items: Vec<PathBuf>, dest: PathBuf, moving: bool, clash: Clash) -> Result<TransferReport, String> {
    heavy(app, core.inner().clone(), move |core, job| carry(core, &items, &dest, moving, clash, job)).await
}

/// Nombres que ya están ocupados en el destino. Sin `items`, los del portapapeles.
#[tauri::command]
async fn taken(items: Option<Vec<PathBuf>>, dest: PathBuf) -> Result<Vec<Taken>, String> {
    quick(move || Ok(clashes(&match items { Some(i) => i, None => shell::clipped()?.0 }, &dest))).await
}

/// Arrastrar hacia otros programas. Lo lleva Windows, con el botón del ratón aún pulsado.
#[tauri::command]
async fn drag_out(app: AppHandle, paths: Vec<PathBuf>) -> Result<(), String> {
    app.run_on_main_thread(move || {
        if let Err(e) = shell::drag_out(&paths) {
            log::note(&format!("Arrastrar hacia fuera: {}", e.message()));
        }
    })
    .map_err(|e| e.to_string())
}

/// En las pruebas solo se ve lo que salió de su carpeta: la papelera del usuario ni se enseña ni se toca.
fn trashed() -> Vec<Trashed> {
    let mut list = bin::list(&bin::own());
    if let Some(d) = demo() {
        list.retain(|t| refile_core::guard::within(&t.from, &d));
    }
    list
}

#[tauri::command]
async fn bin_list() -> Result<Vec<Trashed>, String> {
    quick(|| Ok(trashed())).await
}

/// Los pedidos, o todos los borrados hasta `until`: lo que haya llegado después de verla no se pierde.
fn chosen(ids: Option<Vec<PathBuf>>, until: i64) -> Vec<PathBuf> {
    let wanted: Option<HashSet<PathBuf>> = ids.map(|i| i.into_iter().collect());
    trashed().into_iter().filter(|t| wanted.as_ref().map_or(t.deleted_ms <= until, |w| w.contains(&t.id))).map(|t| t.id).collect()
}

#[tauri::command]
async fn bin_restore(app: AppHandle, core: Shared<'_>, ids: Vec<PathBuf>) -> Result<Emptied, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let done = bin::put_back(&bin::own(), &chosen(Some(ids), 0), job);
        core.absorb_all();
        shell::refresh_bin(&bin::own());
        Ok(done)
    })
    .await
}

#[tauri::command]
async fn bin_erase(app: AppHandle, core: Shared<'_>, ids: Option<Vec<PathBuf>>, until: i64) -> Result<Emptied, String> {
    heavy(app, core.inner().clone(), move |_, job| {
        let done = bin::erase(&bin::own(), &chosen(ids, until), job);
        shell::refresh_bin(&bin::own());
        Ok(done)
    })
    .await
}

#[tauri::command]
async fn undo(app: AppHandle, core: Shared<'_>, redo: bool) -> Result<Option<Undone>, String> {
    heavy(app, core.inner().clone(), move |core, _| {
        let done = core.history.lock().step(redo, shell::recycle);
        core.absorb_all();
        Ok(done)
    })
    .await
}

#[tauri::command]
async fn search(core: Shared<'_>, root: PathBuf, text: String) -> Result<Vec<Item>, String> {
    if let Some((file, inner)) = archive::split(&root) {
        let o = core.shelf.get(&file).map_err(|f| tell(&file, f))?;
        return Ok(o.search(&inner, &text, 5000));
    }
    let stop = Arc::new(AtomicBool::new(false));
    std::mem::replace(&mut *core.searching.lock(), stop.clone()).store(true, Ordering::Relaxed);
    quick(move || Ok(files::search(&root, &text, 5000, &Job { progress: &|_, _, _| {}, cancel: &stop }))).await
}

#[tauri::command]
async fn stop_search(core: Shared<'_>) -> Result<(), String> {
    core.searching.lock().store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
async fn measure(path: PathBuf) -> Result<Weight, String> {
    quick(move || Ok(files::measure(&path, &Job { progress: &|_, _, _| {}, cancel: &AtomicBool::new(false) }))).await
}

/// Fechas de unas carpetas: cambian cuando entra o sale algo.
#[tauri::command]
async fn stamps(paths: Vec<PathBuf>) -> Result<Vec<String>, String> {
    quick(move || Ok(paths.iter().map(|p| winfs::identity(p).map_or(String::new(), |i| i.mtime.to_string())).collect())).await
}

#[tauri::command]
async fn read_text(path: PathBuf) -> Result<Option<String>, String> {
    quick(move || files::read_text(&path, 256 << 10).map_err(|e| winfs::explain(&e))).await
}

#[tauri::command]
async fn properties(app: AppHandle, path: PathBuf) -> Result<(), String> {
    // En el hilo de la ventana: la hoja de propiedades vive mientras él atiende mensajes.
    app.run_on_main_thread(move || shell::properties(&path)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_with(path: PathBuf) -> Result<(), String> {
    quick(move || shell::open_with(&path)).await
}

#[tauri::command]
async fn terminal(path: PathBuf) -> Result<(), String> {
    quick(move || shell::terminal(&path)).await
}

/// La interfaz reconoce el principio y pide la contraseña.
fn tell(file: &Path, f: Failure) -> String {
    match f {
        Failure::Password(wrong) => format!("#clave {} {}", if wrong { "mal" } else { "falta" }, file.display()),
        Failure::Other(why) => why,
    }
}

#[tauri::command]
async fn unlock(core: Shared<'_>, file: PathBuf, password: String) -> Result<(), String> {
    let core = core.inner().clone();
    quick(move || core.shelf.unlock(&file, &password).map_err(|f| tell(&file, f))).await
}

#[derive(Serialize)]
struct Unpacked { made: Vec<PathBuf>, files: usize, bytes: u64 }

/// `items` son rutas de dentro del comprimido; vacío es todo. Con `folder`, en una carpeta con su nombre.
#[tauri::command]
async fn extract(app: AppHandle, core: Shared<'_>, file: PathBuf, items: Vec<PathBuf>, dest: PathBuf, folder: bool) -> Result<Unpacked, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let wanted: Vec<PathBuf> = items.iter().filter_map(|i| i.strip_prefix(&file).ok()).map(Path::to_path_buf).collect();
        if wanted.len() != items.len() || wanted.iter().any(|w| w.as_os_str().is_empty()) {
            return Err("Esos archivos no son de este comprimido".into());
        }
        let stem = archive::stem(&file);
        let o = core.shelf.get(&file).map_err(|f| tell(&file, f))?;
        let r = o.extract(&wanted, &dest, folder.then_some(stem.as_str()), job).map_err(|f| tell(&file, f))?;
        core.history.lock().push("Extracción", r.made.iter().cloned().map(Action::Recycle).collect());
        Ok(Unpacked { made: r.made, files: r.files, bytes: r.bytes })
    })
    .await
}

/// Saca un archivo a la carpeta temporal de ReFile para verlo o abrirlo.
#[tauri::command]
async fn peek_inside(core: Shared<'_>, path: PathBuf) -> Result<PathBuf, String> {
    let core = core.inner().clone();
    quick(move || {
        let (file, inner) = archive::split(&path).ok_or("Ya no está en el comprimido")?;
        let id = winfs::identity(&file).map_err(|e| winfs::explain(&e))?;
        let name = inner.file_name().ok_or("Ruta no válida")?;
        // Una carpeta por comprimido y ruta: volver a mirarlo no lo extrae otra vez.
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (id.volume, id.index, id.mtime, id.size, &inner).hash(&mut h);
        let dir = core.temp().join(format!("{:016x}", h.finish()));
        let out = dir.join(name);
        if !out.is_file() {
            std::fs::create_dir_all(&dir).map_err(|e| winfs::explain(&e))?;
            let o = core.shelf.get(&file).map_err(|f| tell(&file, f))?;
            let quiet = Job { progress: &|_, _, _| {}, cancel: &AtomicBool::new(false) };
            o.extract(std::slice::from_ref(&inner), &dir, None, &quiet).map_err(|f| tell(&file, f))?;
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
async fn compress(app: AppHandle, core: Shared<'_>, items: Vec<PathBuf>, format: Format) -> Result<PathBuf, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let first = items.first().ok_or("No hay nada seleccionado")?;
        let dir = first.parent().ok_or("Un disco entero no se puede comprimir")?;
        // Uno solo da su nombre; varios, el de la carpeta donde están.
        let name = if items.len() > 1 { dir.file_name() } else if first.is_dir() { first.file_name() } else { first.file_stem() };
        let name = name.unwrap_or("Comprimido".as_ref()).to_string_lossy();
        let made = archive::compress(&items, &dir.join(format!("{name}.{}", if format == Format::Zip { "zip" } else { "7z" })), format, job)?;
        core.history.lock().push("Compresión", vec![Action::Recycle(made.clone())]);
        Ok(made)
    })
    .await
}

/// Cambia un ZIP o un 7z por dentro. El anterior va a la papelera, y Ctrl+Z lo recupera.
fn alter(core: &Core, file: &Path, change: &Change, job: &Job) -> Result<(), String> {
    let old = core.shelf.get(file).map_err(|f| tell(file, f))?.edit(change, job)?;
    core.shelf.forget(file);
    let steps = match shell::recycle(std::slice::from_ref(&old)) {
        Ok(()) => vec![Action::Recycle(file.into()), Action::Unrecycle(old.clone()), Action::Move { from: old, to: file.into() }],
        // Si no cabe en la papelera se queda al lado, con otro nombre.
        Err(_) => vec![Action::Recycle(file.into()), Action::Move { from: old, to: file.into() }],
    };
    core.history.lock().push("Cambio en el comprimido", steps);
    Ok(())
}

fn inside(file: &Path, items: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    items.iter().map(|i| i.strip_prefix(file).ok().filter(|r| !r.as_os_str().is_empty()).map(Path::to_path_buf).ok_or_else(|| "Esos archivos no son de este comprimido".to_string())).collect()
}

#[tauri::command]
async fn archive_remove(app: AppHandle, core: Shared<'_>, file: PathBuf, items: Vec<PathBuf>) -> Result<(), String> {
    heavy(app, core.inner().clone(), move |core, job| alter(core, &file, &Change::Remove(inside(&file, &items)?), job)).await
}

#[tauri::command]
async fn archive_rename(app: AppHandle, core: Shared<'_>, file: PathBuf, item: PathBuf, name: String) -> Result<(), String> {
    heavy(app, core.inner().clone(), move |core, job| alter(core, &file, &Change::Rename(inside(&file, &[item])?.remove(0), name), job)).await
}

/// Mete archivos en la carpeta `into` del comprimido. Sin `items`, los del portapapeles.
#[tauri::command]
async fn archive_add(app: AppHandle, core: Shared<'_>, file: PathBuf, into: PathBuf, items: Option<Vec<PathBuf>>) -> Result<usize, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let items = match items { Some(i) => i, None => shell::clipped()?.0 };
        if items.is_empty() {
            return Err("No hay archivos en el portapapeles".into());
        }
        let n = items.len();
        let into = into.strip_prefix(&file).map_err(|_| "Ese sitio no es de este comprimido")?.to_path_buf();
        alter(core, &file, &Change::Add(items, into), job)?;
        Ok(n)
    })
    .await
}

/// Abre una imagen ISO como un disco de solo lectura y devuelve su raíz.
#[tauri::command]
async fn mount(core: Shared<'_>, path: PathBuf) -> Result<PathBuf, String> {
    let core = core.inner().clone();
    quick(move || {
        let mut discs = core.discs.lock();
        if let Some(d) = discs.iter().find(|d| d.file == path) {
            return Ok(d.root());
        }
        let d = shell::Disc::open(&path)?;
        let root = d.root();
        refile_core::mark::drive(d.letter, Some(&d.file));
        discs.push(d);
        Ok(root)
    })
    .await
}

#[tauri::command]
async fn eject(core: Shared<'_>, letter: char) -> Result<(), String> {
    core.discs.lock().retain(|d| d.letter != letter);
    refile_core::mark::drive(letter, None);
    Ok(())
}

#[tauri::command]
async fn repeated(app: AppHandle, core: Shared<'_>, root: PathBuf) -> Result<Repeated, String> {
    let core = core.inner().clone();
    quick(move || counted(&app, &core.reading, |job| space::repeated(&root, &core.guard.trees, job))).await
}

#[derive(serde::Deserialize)]
struct Spare { keep: PathBuf, extra: Vec<PathBuf> }

#[derive(Serialize)]
struct Spared { sent: Vec<PathBuf>, failed: Vec<Problem> }

/// Manda copias repetidas a la papelera, comprobando antes que la que se queda sigue ahí y es idéntica.
#[tauri::command]
async fn recycle_spares(app: AppHandle, core: Shared<'_>, groups: Vec<Spare>) -> Result<Spared, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let (mut ready, mut failed) = (vec![], vec![]);
        for (n, g) in groups.iter().enumerate() {
            if job.cancelled() {
                return Err("Cancelado. No se ha borrado nada".into());
            }
            (job.progress)("Comprobando las copias", n as u64, groups.len() as u64);
            if g.extra.iter().any(|e| core.guard.trees.iter().any(|t| refile_core::guard::within(e, t))) {
                failed.push(Problem { path: g.keep.clone(), why: "Está en una carpeta de Windows o de tus programas".into() });
                continue;
            }
            match space::spare(&g.keep, &g.extra) {
                Ok(()) => ready.extend(g.extra.iter().cloned()),
                Err(why) => failed.push(Problem { path: g.keep.clone(), why }),
            }
        }
        if !ready.is_empty() {
            shell::recycle(&ready)?;
            core.history.lock().push("Envío de copias a la papelera", ready.iter().cloned().map(Action::Unrecycle).collect());
        }
        Ok(Spared { sent: ready, failed })
    })
    .await
}

#[derive(Serialize)]
struct Report { measuring: bool, turn: u64, seconds: u64, view: View, denied: u64, kinds: Vec<FileKind>, biggest: Vec<Big>, volume: Option<winfs::Volume> }

/// Una medición y lo necesario para saber si sigue valiendo.
struct Measured {
    usage: Usage,
    pulse: Pulse,
    /// Cambia cada vez que cambian los números: la ventana sabe así que tiene que repintar.
    turn: u64,
    /// Se ha pedido medir otra vez, aunque el espacio libre no haya cambiado.
    stale: bool,
}

fn free_space(root: &Path) -> u64 {
    winfs::drive_letter(root).and_then(winfs::volume).map_or(0, |v| v.free)
}

fn take_measure(root: &Path, job: &Job) -> Result<Measured, String> {
    static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let (free, start) = (free_space(root), Instant::now());
    let usage = Usage::measure(root, job)?;
    // Mil por medición: los retoques entre dos mediciones suman de uno en uno.
    Ok(Measured { usage, pulse: Pulse::new(free, start.elapsed(), Instant::now()), turn: TURN.fetch_add(1, Ordering::Relaxed) * 1000, stale: false })
}

fn report(m: &Measured, path: &Path) -> Option<Report> {
    let u = &m.usage;
    let id = u.find(path);
    // En la raíz de un disco se compara con lo que Windows dice que hay ocupado.
    let volume = (id == 0 && u.root.parent().is_none()).then(|| winfs::drive_letter(&u.root).and_then(winfs::volume)).flatten();
    let biggest = u.biggest.iter().filter(|b| b.path.exists()).cloned().collect();
    Some(Report { measuring: m.stale, turn: m.turn, seconds: m.pulse.when.elapsed().as_secs(), view: u.view(id)?, denied: u.denied, kinds: u.kinds.iter().take(30).cloned().collect(), biggest, volume })
}

fn known<'a>(list: &'a mut [Measured], root: &Path) -> Option<&'a mut Measured> {
    list.iter_mut().find(|m| m.usage.root == root)
}

/// Guarda una medición en lugar de la anterior de esa carpeta. Como mucho tres: un disco lleno ocupa decenas de MB.
fn keep(core: &Core, new: Measured) {
    let mut list = core.usage.lock();
    list.retain(|m| m.usage.root != new.usage.root);
    list.push(new);
    let extra = list.len().saturating_sub(3);
    list.drain(..extra);
}

/// Mide en segundo plano. Una medición cada vez: si ya hay otra en marcha, se intentará en el próximo aviso.
fn remeasure(core: &Arc<Core>, root: &Path) {
    if core.measuring.swap(true, Ordering::Relaxed) {
        return;
    }
    let (core, root) = (core.clone(), root.to_path_buf());
    std::thread::spawn(move || {
        let quiet = Job { progress: &|_, _, _| {}, cancel: &AtomicBool::new(false) };
        match take_measure(&root, &quiet) {
            Ok(new) => keep(&core, new),
            // Se ha desconectado el disco, por ejemplo: vale lo que había.
            Err(_) => if let Some(m) = known(&mut core.usage.lock(), &root) { m.stale = false },
        }
        core.measuring.store(false, Ordering::Relaxed);
    });
}

/// ¿Hay ya una medición de `root` que enseñar mientras se hace otra?
#[tauri::command]
async fn usage_known(core: Shared<'_>, root: PathBuf) -> Result<bool, String> {
    Ok(known(&mut core.usage.lock(), &root).is_some())
}

/// Uso de `path`, dentro de lo medido desde `root`. Si ya se midió, contesta con eso al momento; con
/// `again`, además vuelve a medir por detrás. Solo lee: no espera turno ni para el orden automático.
#[tauri::command]
async fn usage(app: AppHandle, core: Shared<'_>, root: PathBuf, path: PathBuf, again: bool) -> Result<Report, String> {
    let core = core.inner().clone();
    quick(move || {
        let mut seen = None;
        if let Some(m) = known(&mut core.usage.lock(), &root) {
            m.stale |= again;
            seen = report(m, &path);
        }
        if let Some(r) = seen {
            if again {
                remeasure(&core, &root);
            }
            return Ok(r);
        }
        let m = counted(&app, &core.reading, |job| take_measure(&root, job))?;
        let r = report(&m, &path).ok_or("No se ha podido medir")?;
        keep(&core, m);
        Ok(r)
    })
    .await
}

#[derive(Serialize)]
struct Tick { turn: u64, measuring: bool }

/// La ventana pregunta cada poco mientras enseña el mapa. Lo que falta en la carpeta a la vista se quita
/// al momento; si el espacio libre ha cambiado, se mide otra vez en segundo plano.
#[tauri::command]
async fn usage_tick(core: Shared<'_>, root: PathBuf, path: PathBuf) -> Result<Option<Tick>, String> {
    let core = core.inner().clone();
    quick(move || {
        let free = free_space(&root);
        let (turn, due) = {
            let mut list = core.usage.lock();
            let Some(m) = known(&mut list, &root) else { return Ok(None) };
            let id = m.usage.find(&path);
            if m.usage.prune(id) {
                m.turn += 1;
            }
            let total = m.usage.total();
            m.stale |= m.pulse.due(free, total, Instant::now());
            (m.turn, m.stale)
        };
        if due {
            remeasure(&core, &root);
        }
        Ok(Some(Tick { turn, measuring: due }))
    })
    .await
}

#[tauri::command]
async fn usage_forget(core: Shared<'_>, path: PathBuf, bytes: u64) -> Result<(), String> {
    for m in core.usage.lock().iter_mut().filter(|m| path.starts_with(&m.usage.root)) {
        m.usage.forget(&path, bytes);
        m.turn += 1;
    }
    Ok(())
}

#[derive(Serialize)]
struct OpView { id: u32, quarantine: bool, from: PathBuf, folder: PathBuf, name: String, renamed: bool, reason: String, size: u64 }

#[derive(Serialize)]
struct BackupTarget { letter: char, label: String, free: u64, same_disk: bool }

#[derive(Serialize)]
struct Proposal { id: u32, root: PathBuf, ops: Vec<OpView>, kept: Vec<Kept>, cancelled: bool, backups: Vec<BackupTarget>, own_rules: bool, rules_on: usize }

fn backup_targets(root: &Path) -> Vec<BackupTarget> {
    let Some(own) = winfs::drive_letter(root) else { return vec![] };
    let disks = winfs::physical_disks(own);
    let mut v: Vec<BackupTarget> = winfs::volumes()
        .into_iter()
        .filter(|v| v.letter != own && !v.remote && v.free > 0)
        .map(|v| BackupTarget {
            same_disk: winfs::physical_disks(v.letter).iter().any(|d| disks.contains(d)),
            letter: v.letter, label: v.label, free: v.free,
        })
        .collect();
    v.sort_by_key(|t| (t.same_disk, std::cmp::Reverse(t.free)));
    v
}

#[tauri::command]
async fn analyze(app: AppHandle, core: Shared<'_>, path: PathBuf, recursive: bool, duplicates: bool) -> Result<Proposal, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        if let Some(why) = core.guard.refuse(&path) {
            return Err(why);
        }
        let book = core.rules()?;
        let (rules, own_rules) = book.for_root(&path);
        let plan = build(&path, rules, &Options { recursive, duplicates }, job).map_err(|e| winfs::explain(&e))?;
        let ops = plan.ops.iter().map(|o| {
            let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            OpView {
                id: o.id, quarantine: o.kind == Kind::Quarantine, from: o.from.clone(),
                folder: o.to.parent().unwrap_or(Path::new("")).to_path_buf(), renamed: name(&o.from) != name(&o.to),
                name: name(&o.to), reason: o.reason.clone(), size: o.ident.size,
            }
        }).collect();
        let mut slot = core.plan.lock();
        let id = slot.as_ref().map_or(0, |p| p.0) + 1;
        let view = Proposal { id, root: path.clone(), ops, kept: plan.kept.clone(), cancelled: plan.cancelled, backups: backup_targets(&path), own_rules, rules_on: rules.iter().filter(|r| r.enabled).count() };
        *slot = Some((id, plan));
        Ok(view)
    })
    .await
}

#[tauri::command]
async fn apply(app: AppHandle, core: Shared<'_>, plan: u32, ops: HashSet<u32>, backup: Option<char>) -> Result<ApplyReport, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let mut slot = core.plan.lock();
        let (_, p) = slot.as_ref().filter(|p| p.0 == plan && !p.1.cancelled).ok_or("La propuesta ya no vale: vuelve a analizar la carpeta")?;
        if let Some(why) = core.guard.refuse(&p.root) {
            return Err(why);
        }
        let dest = match backup {
            Some(l) if !backup_targets(&p.root).iter().any(|t| t.letter == l) => return Err(format!("El disco {l}: no sirve para la copia")),
            l => l.map(|l| PathBuf::from(format!("{l}:\\"))),
        };
        let report = core.store.apply(p, &ops, dest.as_deref(), job)?;
        core.history.lock().clear(); // sus rutas ya no valen; esto se deshace en Puntos de restauración
        *slot = None; // una propuesta se aplica una sola vez
        Ok(report)
    })
    .await
}

#[tauri::command]
fn cancel(core: Shared<'_>) {
    core.cancel.store(true, Ordering::Relaxed);
    core.reading.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn restore_chain(core: Shared<'_>, id: String) -> Result<Vec<Summary>, String> {
    let core = core.inner().clone();
    quick(move || core.store.chain(&id)).await
}

#[tauri::command]
async fn restore(app: AppHandle, core: Shared<'_>, id: String) -> Result<RestoreReport, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let report = core.store.restore(&id, job);
        core.absorb_all();
        core.history.lock().clear(); // sus rutas ya no valen
        report
    })
    .await
}

/// Lo ordenado en cada carpeta, junto.
#[tauri::command]
async fn folder_pasts(core: Shared<'_>) -> Result<Vec<Past>, String> {
    let core = core.inner().clone();
    quick(move || Ok(core.store.past())).await
}

/// Deja una carpeta como antes de ordenarla, o como antes de la última vez.
#[tauri::command]
async fn undo_folder(app: AppHandle, core: Shared<'_>, root: PathBuf, last: bool) -> Result<RestoreReport, String> {
    heavy(app, core.inner().clone(), move |core, job| {
        let report = core.store.undo_folder(&root, last, job);
        core.absorb_all();
        core.history.lock().clear(); // sus rutas ya no valen
        report
    })
    .await
}

/// Cuarentena o copia de varios puntos, a la papelera.
#[tauri::command]
async fn discard(app: AppHandle, core: Shared<'_>, ids: Vec<String>, what: Leftover) -> Result<(), String> {
    heavy(app, core.inner().clone(), move |core, _| ids.iter().try_for_each(|id| core.store.discard(id, what, shell::recycle))).await
}

#[tauri::command]
async fn get_rules(core: Shared<'_>) -> Result<RuleBook, String> {
    core.rules()
}

/// Selector de carpetas de Windows. Devuelve la carpeta y, si no se puede ordenar, el motivo.
#[tauri::command]
async fn pick_folder(window: tauri::WebviewWindow, core: Shared<'_>) -> Result<Option<(PathBuf, Option<String>)>, String> {
    let core = core.inner().clone();
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    quick(move || Ok(shell::pick_folder(owner)?.map(|p| { let why = core.guard.refuse(&p); (p, why) }))).await
}

#[tauri::command]
async fn default_rules() -> Vec<Rule> {
    defaults()
}

#[tauri::command]
async fn save_rules(core: Shared<'_>, mut rules: RuleBook) -> Result<RuleBook, String> {
    rules.check()?;
    let json = serde_json::to_vec_pretty(&rules).map_err(|e| e.to_string())?;
    write_durable(&core.rules_path(), &json).map_err(|e| format!("No se pueden guardar las reglas: {}", winfs::explain(&e)))?;
    core.follow(&rules);
    Ok(rules)
}

/// Ajuste de pruebas, solo en desarrollo: del entorno o puesto al compilar. Lo segundo hace falta al
/// probar el instalador, que vuelve a abrir el programa sin el entorno de la prueba.
fn given(name: &str, built: Option<&str>) -> Option<PathBuf> {
    if cfg!(debug_assertions) { std::env::var_os(name).or(built.map(Into::into)).map(PathBuf::from) } else { None }
}

/// Solo en compilaciones de desarrollo: carpeta de pruebas que se salta las protecciones.
fn demo() -> Option<PathBuf> {
    given("REFILE_DEMO", option_env!("REFILE_DEMO"))
}

/// Carpeta de pruebas sin `REFILE_VISIBLE`: la ventana no se enseña.
fn unseen() -> bool {
    demo().is_some() && std::env::var_os("REFILE_VISIBLE").is_none()
}

/// ¿Un solo ReFile a la vez? Las pruebas no, porque se encontrarían con el del usuario;
/// `REFILE_UNICA` es para probar esto mismo.
fn single() -> bool {
    demo().is_none() || std::env::var_os("REFILE_UNICA").is_some()
}

fn main() {
    shell::only_system_libraries();
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    // Antes que nada de la aplicación: este proceso tiene permisos de administrador y hace una sola cosa.
    if let Some(code) = format::by_command(&args) {
        std::process::exit(code);
    }
    if let Some(code) = folders::by_command(&args) {
        std::process::exit(code);
    }
    let asked = folders::asked(&args, &std::env::current_dir().unwrap_or_default());
    if let Some(folders::Asked::Foreign(what)) = &asked {
        let _ = folders::explorer().arg(what).spawn();
        return;
    }
    let bound = if let Some(folders::Asked::Place(p)) = asked { vec![p] } else { vec![] };
    let dir = given("REFILE_DATOS", option_env!("REFILE_DATOS")).unwrap_or_else(|| {
        let base = dirs::data_local_dir().expect("Windows siempre tiene LOCALAPPDATA");
        // El programa se llamó Ordena: sus puntos de restauración guardan rutas completas, así que
        // esa carpeta se sigue usando donde está. La nueva no se llama solo «ReFile» porque ahí va
        // el programa al instalarlo.
        Some(base.join("Ordena")).filter(|d| d.is_dir()).unwrap_or_else(|| base.join("ReFile-datos"))
    });
    let _ = std::fs::create_dir_all(&dir);
    log::start(&dir, env!("CARGO_PKG_VERSION"));
    let mut guard = Guard::system(&dir);
    if let Some(d) = demo() {
        guard.trees.retain(|t| !refile_core::guard::within(&d, t));
        guard.inboxes.push(d);
    }
    let auto = Auto::open(dir.join("automatico.json"));
    let settings = background::Settings::read(&dir.join("ajustes.json"));
    settings.language.apply(); // antes de crear las reglas de fábrica
    let settings = Mutex::new(settings);
    let hidden = std::env::args().any(|a| a == background::HIDDEN);
    let errand = std::env::args().any(|a| a == verb::SERVER);
    let core = Core {
        settings, hidden, updates: Default::default(), bound: Mutex::new(bound), window: Default::default(),
        store: Store::open(dir).expect("no se puede crear la carpeta de datos"), guard,
        cancel: AtomicBool::new(false), busy: Mutex::new(()), plan: Mutex::new(None),
        auto: Mutex::new(auto), watched: Mutex::default(), paused: AtomicBool::new(false), history: Mutex::default(), shelf: Shelf::default(), usage: Mutex::default(), measuring: AtomicBool::new(false), discs: Mutex::default(), reading: AtomicBool::new(false), searching: Mutex::default(), started: Instant::now(), since: std::time::SystemTime::now(),
    };
    if let Ok(book) = core.rules() {
        core.follow(&book);
    }
    // Aparte: un vídeo que tarde no puede dejar sin icono a los demás.
    let (thumbs, icons) = (shell::Painter::new(4), shell::Painter::new(3));
    let mut context = tauri::generate_context!();
    if demo().is_some() {
        // Otra identidad: así ni comparte datos web ni se cruza con el que tenga abierto el usuario.
        context.config_mut().identifier = "io.github.dannygt97.refile.prueba".into();
    }
    let mut builder = tauri::Builder::default();
    // Abrirlo otra vez enseña la ventana del que ya está en marcha.
    if single() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| background::called_again(app, args, &cwd)));
    }
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        // http://miniatura.localhost/<t|i>/<lado>/<ruta>: miniatura o icono de un archivo.
        // Con g y una extensión, el icono de esos archivos; con c, el de las carpetas.
        .register_asynchronous_uri_scheme_protocol("miniatura", move |_, request, responder| {
            let path = request.uri().path().trim_start_matches('/').to_string();
            let mut parts = path.splitn(3, '/');
            let kind = parts.next().unwrap_or("").to_string();
            let size = parts.next().and_then(|s| s.parse().ok()).unwrap_or(32).clamp(16, 1600);
            let file = percent_encoding::percent_decode_str(parts.next().unwrap_or("")).decode_utf8_lossy().into_owned();
            let answer = move |body: Option<Vec<u8>>| {
                let reply = tauri::http::Response::builder()
                    .status(if body.is_some() { 200 } else { 204 }) // sin icono propio no es un error
                    .header("Content-Type", "image/bmp")
                    .header("Cache-Control", if body.is_some() { "max-age=600" } else { "no-store" });
                responder.respond(reply.body(body.unwrap_or_default()).expect("cabeceras fijas"));
            };
            match kind.as_str() {
                "c" => return icons.ask(shell::Picture::Kind(None), Box::new(answer)),
                // La extensión la pone el nombre de un archivo cualquiera: solo letras y números.
                "g" => return icons.ask(shell::Picture::Kind(Some(file.chars().filter(|c| c.is_alphanumeric()).take(16).collect())), Box::new(answer)),
                _ => {}
            }
            let file = PathBuf::from(file);
            // Nada de rutas de red: solo pedir la miniatura ya mandaría credenciales a otro equipo.
            if winfs::drive_letter(&file).is_some() && file.is_absolute() {
                if kind == "i" { icons.ask(shell::Picture::Icon(file, size), Box::new(answer)) } else { thumbs.ask(shell::Picture::Thumb(file, size), Box::new(answer)) }
            } else {
                answer(None);
            }
        })
        .on_window_event(|window, event| {
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    if window::closing(window.app_handle()) {
                        api.prevent_close();
                    }
                }
                tauri::WindowEvent::Destroyed => window::gone(window.app_handle()),
                _ => {}
            }
        })
        .manage(Arc::new(core))
        .invoke_handler(tauri::generate_handler![
            places, list_dir, open_path, reveal, new_folder, rename, recycle, clip_files, paste, transfer_to, taken, drag_out, bin_list, bin_restore, bin_erase, undo, search, stop_search, measure, stamps, read_text, properties, open_with, terminal, unlock, extract, peek_inside, compress, usage, usage_known, usage_tick, usage_forget, archive_remove, archive_rename, archive_add, mount, eject, repeated, recycle_spares, analyze, apply, cancel, restore_chain, restore, folder_pasts, undo_folder, discard, get_rules, pick_folder, background::get_settings, background::set_stay, background::set_remember, background::save_session, background::pin, background::set_autostart, background::open_page, folders::folders_state, folders::set_folders, folders::set_folder_menu, folders::open_installed, background::set_updates, background::set_notify, background::note, background::open_log, background::undo_tidied, background::bound, window::ready, window::window_open, log::trace_page, background::set_theme, background::set_glass, background::set_language, background::language, updates::update_state, updates::update_check, updates::update_install, updates::set_channel, default_rules, save_rules, format::format_drives, format::format_drive, format::rescue_drive, format::rescues, format::rescue_back, format::rescue_drop
        ])
        .setup(move |app| {
            let temp = app.state::<Arc<Core>>().temp();
            let _ = std::fs::remove_dir_all(temp); // solo hay copias nuestras
            background::tray(app.handle())?;
            updates::tidy_up();
            let theme = app.state::<Arc<Core>>().settings.lock().theme;
            app.handle().set_theme(theme.into());
            background::watch(app.handle().clone());
            if cfg!(not(debug_assertions)) {
                updates::adopt_old_name();
                shell::name_notices(&app.config().identifier, &app.state::<Arc<Core>>().store.dir);
            }
            // En las pruebas escribe en su propia rama del registro.
            if cfg!(not(debug_assertions)) || demo().is_some() {
                folders::heal();
            }
            // Si el programa se ha movido de carpeta, Windows tiene que buscarlo en la nueva.
            if cfg!(not(debug_assertions)) && shell::autostart_line().is_some_and(|l| folders::may_take(&l)) {
                let _ = shell::set_autostart(true);
            }
            // En las pruebas también, pero con otros nombres.
            verb::listen(app.handle());
            // Si lo arranca Windows para darle un recado, la ventana la abrirá el recado.
            if errand {
            } else if !hidden {
                for p in app.state::<Arc<Core>>().bound.lock().iter() {
                    folders::listen(app.handle(), p);
                }
                window::show(app.handle());
            } else {
                // Arrancando con Windows no hay prisa: que pasen antes los demás.
                let app = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(8));
                    window::prepare(&app);
                });
            }
            Ok(())
        })
        .build(context)
        .expect("no se pudo iniciar ReFile")
        .run(|app, event| {
            // Cerrar la ventana no es salir si queda trabajo o se eligió seguir junto al reloj.
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
                let core = app.state::<Arc<Core>>();
                if core.stays() || core.busy.try_lock().is_none() {
                    api.prevent_exit();
                }
            }
        });
}
