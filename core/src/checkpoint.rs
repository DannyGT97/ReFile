//! Puntos de restauración: aplicar una propuesta y volver atrás.
//!
//! Cada punto es una carpeta con `plan.json` (inmutable, escrito antes de mover nada) y
//! `registro.jsonl` (lo que va ocurriendo). Si el programa muere a medias, el plan y la
//! identidad NTFS de cada archivo bastan para encontrarlo todo.

use crate::lang::pick;
use crate::plan::{Kind, Op, Plan};
use crate::winfs::{self, explain, identity, move_no_replace, occupied};
use crate::{Job, guard, transfer};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Las copias van con nombre en el idioma del programa. Las del otro idioma siguen valiendo.
pub const BACKUP_DIRS: [&str; 2] = ["ReFile-copias", "ReFile-backups"];
pub const QUARANTINE_DIR: &str = ".refile-cuarentena";
/// Como se llamaban antes las dos anteriores: lo que ya esté guardado ahí sigue valiendo.
const OLD_NAMES: [&str; 2] = ["Ordena-copias", ".ordena-cuarentena"];

/// ¿Es una carpeta donde guardamos copias o cuarentena?
pub fn is_ours(name: &std::ffi::OsStr) -> bool {
    BACKUP_DIRS.iter().chain(&[QUARANTINE_DIR]).chain(&OLD_NAMES).any(|n| name.eq_ignore_ascii_case(n))
}
/// Espacio que se deja libre en el disco de la copia.
const MARGIN: u64 = 512 << 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Checkpoint {
    pub version: u32,
    pub id: String,
    pub created_ms: i64,
    pub root: PathBuf,
    pub quarantine: PathBuf,
    /// Carpeta con la copia de los archivos, si se pidió.
    pub backup: Option<PathBuf>,
    #[serde(default)]
    pub auto: bool,
    pub ops: Vec<Op>,
}

impl Checkpoint {
    pub fn source(&self, op: &Op) -> PathBuf {
        self.root.join(&op.from)
    }
    pub fn target(&self, op: &Op) -> PathBuf {
        match op.kind {
            Kind::Move => self.root.join(&op.to),
            Kind::Quarantine => self.quarantine.join(&op.to),
        }
    }
    fn backup_of(&self, op: &Op) -> Option<PathBuf> {
        self.backup.as_ref().map(|b| b.join(&op.from))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "e", rename_all = "snake_case")]
enum Event {
    BackedUp { op: u32, hash: String },
    Moving,
    Dir { path: PathBuf },
    Moved { op: u32 },
    Skipped { op: u32, why: String },
    Applied,
    Aborted { why: String },
    RestoreBegin,
    Restored { op: u32 },
    RestoreFailed { op: u32, why: String },
    RestoreEnd,
    /// Lo retirado está en la papelera de Windows, no borrado.
    Discarded { what: Kept },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kept {
    Quarantine,
    Backup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Se cortó o se canceló antes de mover nada.
    Untouched,
    Interrupted,
    Applied,
    PartlyRestored,
    Restored,
}

#[derive(Default)]
struct Log {
    hashes: HashMap<u32, String>,
    dirs: Vec<PathBuf>,
    moved: HashSet<u32>,
    restored: HashSet<u32>,
    failed: HashSet<u32>,
    moving: bool,
    applied: bool,
    restore_begun: bool,
    restore_ended: bool,
    emptied: bool,
}

impl Log {
    fn status(&self) -> Status {
        match self {
            Log { moving: false, .. } => Status::Untouched,
            Log { restore_begun: true, restore_ended: true, failed, .. } if failed.is_empty() => Status::Restored,
            Log { restore_begun: true, .. } => Status::PartlyRestored,
            Log { applied: true, .. } => Status::Applied,
            _ => Status::Interrupted,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    pub path: PathBuf,
    pub why: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ApplyReport {
    pub id: String,
    pub moved: usize,
    pub skipped: Vec<Problem>,
    /// Debe estar siempre vacío: archivos que no aparecen ni en origen ni en destino.
    pub missing: Vec<PathBuf>,
    /// Carpetas que se han quitado porque esta limpieza las ha dejado vacías. Al volver atrás se crean de nuevo.
    pub emptied: Vec<PathBuf>,
    pub cancelled: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RestoreReport {
    pub restored: usize,
    pub from_backup: usize,
    /// Volvieron con otro nombre porque el suyo estaba ocupado.
    pub renamed: Vec<Problem>,
    pub failed: Vec<Problem>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub id: String,
    pub created_ms: i64,
    pub root: PathBuf,
    pub status: Status,
    pub moved: usize,
    pub quarantined: usize,
    /// Movidos que aún no han vuelto, y de ellos los que se intentó devolver y no se pudo.
    pub left: usize,
    pub stuck: usize,
    pub backup: Option<PathBuf>,
    pub quarantine: PathBuf,
    /// Lo que ocupan ahora mismo en el disco.
    pub auto: bool,
    /// Primer archivo y su destino, para reconocer la limpieza de un vistazo.
    pub sample: Option<(PathBuf, PathBuf)>,
    pub quarantine_size: u64,
    pub quarantine_files: usize,
    pub backup_size: u64,
}

/// Todo lo ordenado en una carpeta.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Past {
    pub root: PathBuf,
    /// Archivos que volverían, desde cuándo, y los de la última vez.
    pub files: usize,
    /// De ellos, los que ya se intentó devolver sin éxito: se borraron o se movieron a mano.
    pub stuck: usize,
    pub since_ms: i64,
    pub last_files: usize,
    pub last_ms: i64,
    pub quarantine_files: usize,
    pub quarantine_size: u64,
    pub backup_size: u64,
    /// Carpeta con las cuarentenas, para abrirla.
    pub quarantine: Option<PathBuf>,
    /// Puntos que guardan algo, para poder vaciarlo.
    pub with_quarantine: Vec<String>,
    pub with_backup: Vec<String>,
}

impl Summary {
    /// Todavía se puede deshacer.
    pub fn active(&self) -> bool {
        !matches!(self.status, Status::Restored | Status::Untouched)
    }
}

pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(dir.join("puntos"))?;
        Ok(Store { dir })
    }

    fn folder(&self, id: &str) -> PathBuf {
        self.dir.join("puntos").join(id)
    }

    /// Impide que dos copias del programa muevan archivos a la vez.
    fn lock(&self) -> Result<File, String> {
        OpenOptions::new()
            .create(true).truncate(false).write(true).share_mode(0)
            .open(self.dir.join("en-uso.lock"))
            .map_err(|_| "ReFile ya está moviendo archivos en otra ventana".into())
    }

    fn quarantine_for(&self, root: &Path, id: &str) -> PathBuf {
        self.quarantine_named(QUARANTINE_DIR, root, id)
    }

    fn quarantine_named(&self, folder: &str, root: &Path, id: &str) -> PathBuf {
        // Mismo volumen que los archivos: así mandar algo a la cuarentena es un cambio de nombre, no una copia.
        let volume = |p: &Path| identity(p).map(|i| i.volume).ok();
        match winfs::drive_letter(root) {
            Some(d) if volume(root) != volume(&self.dir) => PathBuf::from(format!("{d}:\\{folder}")).join(id),
            _ => self.dir.join("cuarentena").join(id),
        }
    }

    pub fn load(&self, id: &str) -> Result<Checkpoint, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit() || c == '-') {
            return Err("Punto de restauración no válido".into());
        }
        let text = fs::read(self.folder(id).join("plan.json")).map_err(|e| format!("No se puede leer el punto {id}: {e}"))?;
        serde_json::from_slice(&text).map_err(|e| format!("El punto {id} está dañado: {e}"))
    }

    fn log(&self, id: &str) -> Log {
        let mut l = Log::default();
        let text = fs::read(self.folder(id).join("registro.jsonl")).unwrap_or_default();
        // La última línea puede estar cortada si se fue la luz: se ignora.
        for e in text.split(|b| *b == b'\n').filter_map(|s| serde_json::from_slice::<Event>(s).ok()) {
            match e {
                Event::BackedUp { op, hash } => { l.hashes.insert(op, hash); }
                Event::Moving => l.moving = true,
                Event::Dir { path } => l.dirs.push(path),
                Event::Moved { op } => { l.moved.insert(op); }
                Event::Applied => l.applied = true,
                Event::RestoreBegin => { l.restore_begun = true; l.restore_ended = false; l.failed.clear(); }
                Event::Restored { op } => { l.restored.insert(op); }
                Event::RestoreFailed { op, .. } => { l.failed.insert(op); }
                Event::RestoreEnd => l.restore_ended = true,
                Event::Discarded { what } => l.emptied |= what == Kept::Quarantine,
                Event::Skipped { .. } | Event::Aborted { .. } => {}
            }
        }
        l
    }

    fn writer(&self, id: &str) -> io::Result<Writer> {
        let mut f = OpenOptions::new().create(true).append(true).open(self.folder(id).join("registro.jsonl"))?;
        f.write_all(b"\n")?; // cierra una posible línea cortada
        Ok(Writer(f))
    }

    /// Los más recientes primero.
    pub fn list(&self) -> Vec<Summary> {
        let mut ids: Vec<String> = fs::read_dir(self.dir.join("puntos"))
            .into_iter().flatten().flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        ids.sort();
        ids.reverse();
        // Abrir cada archivo cuesta unos milisegundos con el antivirus mirando: de uno en uno, 300 puntos son segundos.
        together(&ids, |id| {
            let id = id.clone();
            let cp = self.load(&id).ok()?;
            let log = self.log(&id);
            let count = |k| cp.ops.iter().filter(|o| o.kind == k && log.moved.contains(&o.id)).count();
            let (quarantine_files, quarantine_size) = weigh(&cp.quarantine);
            let backup_size = cp.backup.as_deref().map_or(0, |b| weigh(b).1);
            Some(Summary {
                quarantine_files, quarantine_size, backup_size, auto: cp.auto,
                sample: cp.ops.first().map(|o| (o.from.clone(), o.to.clone())),
                left: log.moved.difference(&log.restored).count(), stuck: log.failed.len(),
                status: log.status(), moved: count(Kind::Move), quarantined: count(Kind::Quarantine),
                id, created_ms: cp.created_ms, root: cp.root, backup: cp.backup, quarantine: cp.quarantine,
            })
        })
    }

    /// Mueve los `selected` de la propuesta. `backup` es la carpeta raíz donde copiar antes.
    pub fn apply(&self, plan: &Plan, selected: &HashSet<u32>, backup: Option<&Path>, job: &Job) -> Result<ApplyReport, String> {
        self.run(plan, selected, backup, false, job)
    }

    /// Como `apply`, pero sin usuario delante: su punto se deshace por separado.
    pub fn apply_auto(&self, plan: &Plan, selected: &HashSet<u32>, job: &Job) -> Result<ApplyReport, String> {
        self.run(plan, selected, None, true, job)
    }

    fn run(&self, plan: &Plan, selected: &HashSet<u32>, backup: Option<&Path>, auto: bool, job: &Job) -> Result<ApplyReport, String> {
        let _lock = self.lock()?;
        let ops: Vec<Op> = plan.ops.iter().filter(|o| selected.contains(&o.id)).cloned().collect();
        if ops.is_empty() {
            return Err("No hay nada seleccionado".into());
        }
        let created_ms = chrono::Local::now().timestamp_millis();
        let io_err = |what: &str| { let what = what.to_string(); move |e: io::Error| format!("{what}: {}. No se ha movido nada", explain(&e)) };

        // Identificador nuevo aunque dos limpiezas caigan en el mismo milisegundo.
        let id = loop {
            let id = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
            match fs::create_dir(self.folder(&id)) {
                Ok(()) => break id,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => std::thread::sleep(std::time::Duration::from_millis(2)),
                Err(e) => return Err(io_err("No se puede crear el punto de restauración")(e)),
            }
        };
        let cp = Checkpoint {
            version: 1, auto, created_ms, root: plan.root.clone(), quarantine: self.quarantine_for(&plan.root, &id),
            backup: backup.map(|b| b.join(pick(BACKUP_DIRS[0], BACKUP_DIRS[1])).join(&id).join(pick("archivos", "files"))), ops, id: id.clone(),
        };
        let json = serde_json::to_vec_pretty(&cp).map_err(|e| e.to_string())?;
        write_durable(&self.folder(&id).join("plan.json"), &json).map_err(io_err("No se puede guardar el punto de restauración"))?;
        let mut log = self.writer(&id).map_err(io_err("No se puede abrir el registro"))?;
        let mut report = ApplyReport { id, ..Default::default() };
        let mut skip: HashSet<u32> = HashSet::new();

        if let Some(dest) = &cp.backup {
            if let Err(why) = self.back_up(&cp, dest, &json, &mut log, &mut skip, &mut report, job) {
                let _ = log.put(&Event::Aborted { why: why.clone() });
                return Err(why);
            }
            if job.cancelled() {
                let _ = log.put(&Event::Aborted { why: "Cancelado".into() });
                report.cancelled = true;
                return Ok(report);
            }
        }

        log.put_durable(&Event::Moving).map_err(io_err("No se puede escribir el registro"))?;
        let mut made: HashSet<PathBuf> = HashSet::new();
        let mut left: HashSet<PathBuf> = HashSet::new();
        for (n, op) in cp.ops.iter().enumerate() {
            if job.cancelled() {
                report.cancelled = true;
                break;
            }
            if n % 16 == 0 {
                (job.progress)("Moviendo archivos", n as u64, cp.ops.len() as u64);
            }
            if skip.contains(&op.id) {
                continue;
            }
            let (from, to) = (cp.source(op), cp.target(op));
            let step = (|| -> Result<(), String> {
                if !identity(&from).map_err(|e| explain(&e))?.unchanged(&op.ident) {
                    return Err("Ha cambiado desde que se hizo la propuesta".into());
                }
                let parent = to.parent().ok_or("Destino no válido")?;
                if made.insert(parent.to_path_buf()) {
                    make_dirs(parent, &mut log).map_err(|e| explain(&e))?;
                }
                move_no_replace(&from, &to).map_err(|e| explain(&e))?;
                left.extend(from.parent().map(Path::to_path_buf));
                Ok(())
            })();
            // Si el registro falla (disco lleno) se para: lo ya movido se encuentra por el plan.
            let noted = match step {
                Ok(()) => { report.moved += 1; log.put(&Event::Moved { op: op.id }) }
                Err(why) => {
                    report.skipped.push(Problem { path: op.from.clone(), why: why.clone() });
                    log.put(&Event::Skipped { op: op.id, why })
                }
            };
            if noted.is_err() {
                report.cancelled = true;
                break;
            }
        }
        let _ = log.put_durable(&Event::Applied);
        if !cp.quarantine.starts_with(&self.dir)
            && let Some(top) = cp.quarantine.parent().filter(|p| p.is_dir()) {
                winfs::hide(top);
            }

        report.emptied = drop_empty(&cp.root, left);

        // Recuento final: cada archivo tiene que estar en uno de los dos sitios.
        report.missing = cp.ops.iter()
            .filter(|o| ![cp.source(o), cp.target(o)].iter().any(|p| identity(p).is_ok_and(|i| i.same_file(&o.ident))))
            .filter(|o| !report.skipped.iter().any(|s| s.path == o.from))
            .map(|o| o.from.clone())
            .collect();
        (job.progress)("Moviendo archivos", cp.ops.len() as u64, cp.ops.len() as u64);
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    fn back_up(&self, cp: &Checkpoint, dest: &Path, json: &[u8], log: &mut Writer, skip: &mut HashSet<u32>, report: &mut ApplyReport, job: &Job) -> Result<(), String> {
        let fail = |e: io::Error| format!("No se pudo hacer la copia de seguridad: {}. No se ha movido nada", explain(&e));
        let total: u64 = cp.ops.iter().map(|o| o.ident.size).sum();
        if let Some(v) = winfs::drive_letter(dest).and_then(winfs::volume)
            && v.free < total.saturating_add(MARGIN) {
                return Err(format!("No cabe la copia de seguridad en {}:. No se ha movido nada", v.letter));
            }
        fs::create_dir_all(dest).map_err(fail)?;
        // La copia se entiende sola aunque se pierda el disco del programa.
        write_durable(&dest.with_file_name("plan.json"), json).map_err(fail)?;
        let done = AtomicU64::new(0);
        let spinning = [&cp.root, dest].into_iter().filter_map(winfs::drive_letter).any(winfs::seeks);
        let shared = Mutex::new((log, skip, report, None::<String>));
        // Un fallo del disco de destino para a todos los hilos: sin copia completa no se mueve nada.
        let halt = AtomicBool::new(false);
        transfer::parallel(&cp.ops, transfer::workers(spinning), |op| {
            if job.cancelled() || halt.load(Ordering::Relaxed) {
                return;
            }
            let bytes = |n: u64| {
                let sum = done.fetch_add(n, Ordering::Relaxed) + n;
                (job.progress)("Copiando y comprobando", sum.min(total), total);
            };
            let copied = copy_verified(&cp.source(op), &dest.join(&op.from), op, &bytes, job);
            let mut guard = shared.lock().unwrap();
            let (log, skip, report, error) = &mut *guard;
            let event = match copied {
                Ok(Some(hash)) => Event::BackedUp { op: op.id, hash },
                Ok(None) => return, // cancelado
                Err(CopyError::Source(why)) => {
                    // Sin copia no se mueve.
                    skip.insert(op.id);
                    report.skipped.push(Problem { path: op.from.clone(), why: why.clone() });
                    Event::Skipped { op: op.id, why }
                }
                Err(CopyError::Dest(e)) => {
                    halt.store(true, Ordering::Relaxed);
                    error.get_or_insert(fail(e));
                    return;
                }
            };
            if let Err(e) = log.put(&event) {
                halt.store(true, Ordering::Relaxed);
                error.get_or_insert(fail(e));
            }
        });
        if let Some(why) = shared.into_inner().unwrap().3 {
            return Err(why);
        }
        Ok(())
    }

    /// Retira la cuarentena o la copia de un punto. `recycle` las manda a la papelera: aquí no se borra nada.
    pub fn discard(&self, id: &str, what: Kept, recycle: impl FnOnce(&[PathBuf]) -> Result<(), String>) -> Result<(), String> {
        let _lock = self.lock()?;
        let cp = self.load(id)?;
        let dir = match what {
            Kept::Quarantine => cp.quarantine.clone(),
            Kept::Backup => cp.backup.as_deref().and_then(Path::parent).ok_or("Este punto no tiene copia")?.to_path_buf(),
        };
        // La ruta sale de un archivo que alguien podría haber tocado: solo vale si tiene la forma de las nuestras.
        let name = |p: Option<&Path>| p.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let ours = match what {
            Kept::Quarantine => [QUARANTINE_DIR, OLD_NAMES[1]].iter().any(|n| dir == self.quarantine_named(n, &cp.root, id)),
            Kept::Backup => BACKUP_DIRS.iter().chain(&OLD_NAMES[..1]).any(|n| *n == name(dir.parent())),
        };
        if !ours || name(Some(&dir)) != id || std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_symlink()) {
            return Err("La carpeta de este punto no es la que creó ReFile: no se toca".into());
        }
        let items: Vec<PathBuf> = match what {
            // Uno a uno, para que en la papelera se reconozcan por su nombre.
            Kept::Quarantine => fs::read_dir(&dir).map_err(|e| explain(&e))?.flatten().map(|e| e.path()).collect(),
            Kept::Backup => vec![dir.clone()],
        };
        if !items.is_empty() {
            let result = recycle(&items);
            let mut log = self.writer(id).map_err(|e| explain(&e))?;
            log.put_durable(&Event::Discarded { what }).map_err(|e| explain(&e))?;
            result?;
        }
        let _ = fs::remove_dir(&dir); // solo si ha quedado vacía
        Ok(())
    }

    /// Limpiezas que hay que deshacer para volver al estado anterior a `id`, de la última a la primera.
    pub fn chain(&self, id: &str) -> Result<Vec<Summary>, String> {
        let first = self.load(id)?;
        let root = &first.root;
        // Una limpieza automática se deshace sola, salvo que otra posterior moviera esos mismos archivos.
        let mine: HashSet<u64> = first.ops.iter().map(|o| o.ident.index).collect();
        let related = |s: &Summary| {
            !first.auto || s.id == id || self.load(&s.id).is_ok_and(|c| c.ops.iter().any(|o| mine.contains(&o.ident.index)))
        };
        Ok(self.list().into_iter()
            .filter(|s| s.id.as_str() >= id && !matches!(s.status, Status::Restored | Status::Untouched))
            .filter(|s| guard::within(&s.root, root) || guard::within(root, &s.root))
            .filter(related)
            .collect())
    }

    /// Deja la carpeta como estaba antes de `id`. Se puede repetir sin peligro.
    pub fn restore(&self, id: &str, job: &Job) -> Result<RestoreReport, String> {
        let _lock = self.lock()?;
        let mut report = RestoreReport::default();
        for s in self.chain(id)? {
            self.restore_one(&self.load(&s.id)?, &mut report, job)?;
        }
        Ok(report)
    }

    /// Lo ordenado en cada carpeta, junto: cuánto hay que devolver y qué ocupa lo guardado.
    pub fn past(&self) -> Vec<Past> {
        let mut all: Vec<Past> = vec![];
        for s in self.list() {
            let files = if s.active() { s.left } else { 0 };
            if files == 0 && s.quarantine_files == 0 && s.backup_size == 0 {
                continue;
            }
            let at = all.iter().position(|p| guard::key(&p.root) == guard::key(&s.root)).unwrap_or_else(|| {
                all.push(Past { root: s.root.clone(), ..Default::default() });
                all.len() - 1
            });
            let p = &mut all[at];
            if files > 0 {
                if p.files == 0 {
                    (p.last_files, p.last_ms) = (files, s.created_ms);
                }
                p.files += files;
                p.stuck += s.stuck;
                p.since_ms = s.created_ms; // vienen de la más reciente a la más antigua
            }
            p.quarantine_files += s.quarantine_files;
            p.quarantine_size += s.quarantine_size;
            p.backup_size += s.backup_size;
            if s.quarantine_files > 0 {
                p.with_quarantine.push(s.id.clone());
                p.quarantine = s.quarantine.parent().map(Path::to_path_buf);
            }
            if s.backup_size > 0 {
                p.with_backup.push(s.id);
            }
        }
        all
    }

    /// Deja la carpeta como antes de ordenarla nunca, o como antes de la última vez. Una sola pasada: deshacer
    /// punto por punto leería todos los demás en cada uno.
    pub fn undo_folder(&self, root: &Path, only_last: bool, job: &Job) -> Result<RestoreReport, String> {
        let _lock = self.lock()?;
        let here = |s: &Summary| guard::key(&s.root) == guard::key(root);
        let all: Vec<Summary> = self.list().into_iter().filter(|s| s.active() && s.left > 0).collect();
        let mut wanted: HashSet<String> = all.iter().filter(|s| here(s)).take(if only_last { 1 } else { usize::MAX }).map(|s| s.id.clone()).collect();
        // Ordenar después una carpeta de dentro o de fuera pudo llevarse esos mismos archivos más lejos: también se deshace.
        let Some(first) = wanted.iter().min().cloned() else { return Err("En esta carpeta no hay nada que devolver".into()) };
        let known: HashMap<String, Checkpoint> = together(&wanted.iter().cloned().collect::<Vec<_>>(), |id| Some((id.clone(), self.load(id).ok()?))).into_iter().collect();
        let mine: HashSet<u64> = known.values().flat_map(|c| c.ops.iter().map(|o| o.ident.index)).collect();
        for s in all.iter().filter(|s| !here(s) && s.id > first && (guard::within(&s.root, root) || guard::within(root, &s.root))) {
            if self.load(&s.id).is_ok_and(|c| c.ops.iter().any(|o| mine.contains(&o.ident.index))) {
                wanted.insert(s.id.clone());
            }
        }
        let mut report = RestoreReport::default();
        for s in all.iter().filter(|s| wanted.contains(&s.id)) {
            match known.get(&s.id) {
                Some(cp) => self.restore_one(cp, &mut report, job)?,
                None => self.restore_one(&self.load(&s.id)?, &mut report, job)?,
            }
        }
        Ok(report)
    }

    fn restore_one(&self, cp: &Checkpoint, report: &mut RestoreReport, job: &Job) -> Result<(), String> {
        let past = self.log(&cp.id);
        let mut log = self.writer(&cp.id).map_err(|e| format!("No se puede abrir el registro: {}", explain(&e)))?;
        log.put_durable(&Event::RestoreBegin).map_err(|e| explain(&e))?;
        for (n, op) in cp.ops.iter().rev().enumerate() {
            if n % 16 == 0 {
                (job.progress)("Devolviendo archivos a su sitio", n as u64, cp.ops.len() as u64);
            }
            if past.restored.contains(&op.id) {
                continue;
            }
            let event = match self.bring_back(cp, op, &past, report) {
                Ok(true) => Event::Restored { op: op.id },
                Ok(false) => continue,
                Err(why) => {
                    report.failed.push(Problem { path: cp.source(op), why: why.clone() });
                    Event::RestoreFailed { op: op.id, why }
                }
            };
            log.put(&event).map_err(|e| format!("No se puede escribir el registro: {}. Puedes repetir la restauración", explain(&e)))?;
        }
        // Solo las carpetas que creó la limpieza y solo si han quedado vacías (`remove_dir` falla si no).
        for d in past.dirs.iter().rev() {
            let _ = fs::remove_dir(d);
        }
        log.put_durable(&Event::RestoreEnd).map_err(|e| explain(&e))
    }

    /// `Ok(false)`: este archivo nunca llegó a moverse.
    fn bring_back(&self, cp: &Checkpoint, op: &Op, past: &Log, report: &mut RestoreReport) -> Result<bool, String> {
        let (from, to) = (cp.source(op), cp.target(op));
        let moved = past.moved.contains(&op.id);
        let same = |p: &Path| identity(p).is_ok_and(|i| i.same_file(&op.ident));
        if same(&from) {
            return Ok(false);
        }
        // Muchos programas guardan escribiendo un archivo nuevo encima: cambia la identidad, no el sitio.
        // Por eso, si consta que lo movimos, vale lo que haya con ese nombre.
        let here = same(&to) || (moved && identity(&to).is_ok_and(|i| !i.is_dir()));
        let copy = cp.backup_of(op).filter(|_| past.hashes.contains_key(&op.id)).filter(|p| p.is_file());
        if !here && copy.is_none() {
            return if moved && past.emptied && op.kind == Kind::Quarantine {
                Err("Vaciaste la cuarentena: recupéralo de la papelera de Windows y repite".into())
            } else if moved {
                Err(format!("No está en {}: lo moviste o borraste después, y no hay copia de seguridad", to.display()))
            } else {
                Ok(false)
            };
        }
        if let Some(p) = from.parent() {
            fs::create_dir_all(p).map_err(|e| explain(&e))?;
        }
        let goal = winfs::free_name(&from, Some("restaurado"), occupied);
        if here {
            move_no_replace(&to, &goal).map_err(|e| explain(&e))?;
        } else if let Some(copy) = copy {
            let never = std::sync::atomic::AtomicBool::new(false);
            let quiet = Job { progress: &|_, _, _| {}, cancel: &never };
            let hash = copy_file(&copy, &goal, &|_| {}, &quiet).map_err(|e| match e {
                CopyError::Source(w) => format!("La copia de seguridad no se puede leer: {w}"),
                CopyError::Dest(e) => explain(&e),
            })?;
            if hash.as_ref() != past.hashes.get(&op.id) {
                report.renamed.push(Problem { path: goal.clone(), why: "La copia de seguridad no coincide con el original: revísalo".into() });
            }
            report.from_backup += 1;
        }
        if goal != from {
            report.renamed.push(Problem { path: goal, why: format!("Ya había otro archivo llamado {}", op.from.display()) });
        }
        report.restored += 1;
        Ok(true)
    }
}

/// Hace algo con cada uno a la vez y devuelve los resultados en el mismo orden.
fn together<T: Sync, R: Send>(items: &[T], each: impl Fn(&T) -> Option<R> + Sync) -> Vec<R> {
    let done = std::sync::Mutex::new(Vec::with_capacity(items.len()));
    let numbered: Vec<(usize, &T)> = items.iter().enumerate().collect();
    crate::transfer::parallel(&numbered, crate::transfer::workers(false), |(i, t)| {
        if let Some(r) = each(t) {
            done.lock().unwrap().push((*i, r));
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Archivos y bytes que hay dentro, sin seguir enlaces.
fn weigh(dir: &Path) -> (usize, u64) {
    let (mut files, mut bytes, mut pending) = (0, 0, vec![dir.to_path_buf()]);
    while let Some(d) = pending.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => pending.push(e.path()),
                Ok(m) => { files += 1; bytes += m.len(); }
                Err(_) => {}
            }
        }
    }
    (files, bytes)
}

struct Writer(File);

impl Writer {
    fn put(&mut self, e: &Event) -> io::Result<()> {
        let mut line = serde_json::to_vec(e)?;
        line.push(b'\n');
        self.0.write_all(&line)
    }
    fn put_durable(&mut self, e: &Event) -> io::Result<()> {
        self.put(e)?;
        self.0.sync_all()
    }
}

/// Escribe a un lado y renombra: nunca queda un archivo a medias con el nombre bueno.
pub fn write_durable(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, path)
}

/// Quita las carpetas de las que se acaba de sacar algo si han quedado vacías, y las de encima si solo las tenían a
/// ellas. Nunca `root` ni nada de fuera, ni un enlace, ni una con algo dentro aunque esté oculto: además de mirarlo
/// antes, Windows se niega a quitar una carpeta que no esté vacía.
fn drop_empty(root: &Path, left: HashSet<PathBuf>) -> Vec<PathBuf> {
    let mut gone = vec![];
    for start in left {
        for dir in start.ancestors() {
            let inside = dir != root && dir.starts_with(root);
            let plain = || identity(dir).is_ok_and(|i| i.is_dir() && i.attributes & 0x400 == 0);
            let empty = || fs::read_dir(dir).is_ok_and(|mut d| d.next().is_none());
            if !inside || !plain() || !empty() || fs::remove_dir(dir).is_err() {
                break;
            }
            gone.push(dir.strip_prefix(root).unwrap_or(dir).to_path_buf());
        }
    }
    gone.sort();
    gone
}

/// Crea lo que falte anotándolo antes, para poder quitarlo al restaurar.
fn make_dirs(dir: &Path, log: &mut Writer) -> io::Result<()> {
    let missing: Vec<&Path> = dir.ancestors().take_while(|p| !p.is_dir()).collect();
    for p in missing.into_iter().rev() {
        log.put(&Event::Dir { path: p.to_path_buf() })?;
        fs::create_dir(p)?;
    }
    Ok(())
}

pub(crate) enum CopyError {
    Source(String),
    Dest(io::Error),
}

/// Copia, relee la copia del disco y compara. `None` si se canceló.
fn copy_verified(from: &Path, to: &Path, op: &Op, bytes: &dyn Fn(u64), job: &Job) -> Result<Option<String>, CopyError> {
    let src = |e: io::Error| CopyError::Source(explain(&e));
    let changed = || CopyError::Source("Ha cambiado desde que se hizo la propuesta".into());
    if !identity(from).map_err(src)?.unchanged(&op.ident) {
        return Err(changed());
    }
    if let Some(p) = to.parent() {
        fs::create_dir_all(p).map_err(CopyError::Dest)?;
    }
    let Some(hash) = copy_file(from, to, bytes, job)? else { return Ok(None) };
    if !identity(from).map_err(src)?.unchanged(&op.ident) {
        let _ = fs::remove_file(to); // nuestra copia, recién hecha y ya inútil
        return Err(changed());
    }
    Ok(Some(hash))
}

/// Copia, relee del disco lo copiado y compara. `None` si se canceló.
pub(crate) fn copy_file(from: &Path, to: &Path, bytes: &dyn Fn(u64), job: &Job) -> Result<Option<String>, CopyError> {
    let src = |e: io::Error| CopyError::Source(explain(&e));
    let dst = CopyError::Dest;
    let mut input = File::open(from).map_err(src)?;
    let modified = input.metadata().and_then(|m| m.modified()).ok();
    let mut tmp = to.as_os_str().to_owned();
    tmp.push(".refile-parcial");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut out = OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(dst)?;
        let (mut h, mut buf) = (blake3::Hasher::new(), vec![0u8; 1 << 20]);
        loop {
            if job.cancelled() {
                return Ok(None);
            }
            let got = input.read(&mut buf).map_err(src)?;
            if got == 0 {
                break;
            }
            h.update(&buf[..got]);
            out.write_all(&buf[..got]).map_err(dst)?;
            bytes(got as u64);
        }
        if let Some(m) = crate::mark::of(from) {
            crate::mark::put(&tmp, &m).map_err(dst)?;
        }
        if let Some(t) = modified {
            let _ = out.set_modified(t);
        }
        out.sync_all().map_err(dst)?;
        drop(out);
        let hash = h.finalize();
        if crate::plan::hash_file(&tmp).map_err(dst)? != hash {
            return Err(CopyError::Dest(io::Error::other("la copia no coincide con el original")));
        }
        move_no_replace(&tmp, to).map_err(dst)?;
        Ok(Some(hash.to_hex().to_string()))
    })();
    if !matches!(result, Ok(Some(_))) {
        let _ = fs::remove_file(&tmp); // solo nuestro archivo a medias
    }
    result
}
