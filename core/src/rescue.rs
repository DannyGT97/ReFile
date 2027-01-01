//! Copia de un disco entero antes de formatearlo, para poder devolver lo que había.
//!
//! No se parece a un punto de restauración de los de ordenar, que solo recuerda de dónde salió cada archivo:
//! aquí el original va a desaparecer, así que se copia todo y se relee archivo por archivo. Si uno solo falla no
//! hay copia, y sin copia no se formatea.

use crate::checkpoint::{BACKUP_DIRS, CopyError, copy_file, write_durable};
use crate::format::Drive;
use crate::transfer::{Clash, TransferReport, parallel, transfer, workers};
use crate::winfs::{self, explain, identity};
use crate::{Job, guard::key};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Cómo se llama todo en el disco, según el idioma en que se hizo la copia.
struct Names { place: &'static str, prefix: &'static str, note: &'static str, data: &'static str }
static NAMES: [Names; 2] = [
    Names { place: BACKUP_DIRS[0], prefix: "formateo-", note: "copia.json", data: "datos" },
    Names { place: BACKUP_DIRS[1], prefix: "format-", note: "backup.json", data: "files" },
];

/// Los nombres de una copia por su carpeta. Nada si no es de las que hace `make`.
fn names_of(dir: &Path) -> Option<&'static Names> {
    let (name, place) = (dir.file_name()?.to_str()?, dir.parent()?.file_name()?);
    NAMES.iter().find(|n| place.eq_ignore_ascii_case(n.place) && name.starts_with(n.prefix))
}
/// Sitio que se deja libre en el disco de la copia.
pub const MARGIN: u64 = 512 << 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rescue {
    pub id: String,
    pub created_ms: i64,
    pub drive: Drive,
    pub files: u64,
    pub bytes: u64,
    /// Resumen de nombres, tamaños y fechas: dice si el disco ha cambiado desde la copia.
    pub print: String,
    /// Solo cuando está entera y comprobada.
    pub done: bool,
    /// Dónde está. No se guarda: se sabe al leerla.
    #[serde(default, skip_deserializing)]
    pub dir: PathBuf,
}

struct Found {
    /// Ruta dentro del disco.
    rel: PathBuf,
    size: u64,
    attributes: u32,
}

/// Lo de Windows, que no es del usuario y de todas formas no se deja leer.
fn skipped(name: &str) -> bool {
    ["$recycle.bin", "system volume information"].contains(&name.to_lowercase().as_str())
}

/// Todo lo que hay, carpetas primero que lo de dentro. Con algo que no se pueda leer, no vale.
fn walk(root: &Path, job: &Job) -> Result<(Vec<Found>, Vec<Found>, String), String> {
    let (mut dirs, mut files, mut pending) = (vec![], vec![], vec![PathBuf::new()]);
    let mut lines = vec![];
    while let Some(at) = pending.pop() {
        let bad = |p: &Path, e: std::io::Error| format!("No se puede copiar {}: {}", p.display(), explain(&e));
        for e in fs::read_dir(root.join(&at)).map_err(|e| bad(&at, e))? {
            if job.cancelled() {
                return Err("Cancelado".into());
            }
            let e = e.map_err(|e| bad(&at, e))?;
            let name = e.file_name();
            if at.as_os_str().is_empty() && skipped(&name.to_string_lossy()) {
                continue;
            }
            let rel = at.join(&name);
            let m = e.metadata().map_err(|e| bad(&rel, e))?;
            let a = m.file_attributes();
            if a & 0x400 != 0 {
                return Err(format!("{} es un enlace o está solo en la nube, y no se puede guardar en una copia", rel.display()));
            }
            let dir = a & 0x10 != 0;
            lines.push(format!("{}|{}|{}", key(&rel), if dir { 0 } else { m.len() }, if dir { 0 } else { m.last_write_time() }));
            let found = Found { rel: rel.clone(), size: m.len(), attributes: a };
            if dir { dirs.push(found); pending.push(rel) } else { files.push(found) }
        }
    }
    lines.sort_unstable();
    Ok((dirs, files, blake3::hash(lines.join("\n").as_bytes()).to_hex().to_string()))
}

fn save(r: &Rescue) -> Result<(), String> {
    write_durable(&r.dir.join(r.names().note), &serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?).map_err(|e| explain(&e))
}

/// Copia `root` en `place`, que es la raíz de otro disco. `free` es lo que queda libre allí.
pub fn make(drive: &Drive, root: &Path, place: &Path, free: u64, job: &Job) -> Result<Rescue, String> {
    make_as(&NAMES[usize::from(crate::lang::english())], drive, root, place, free, job)
}

fn make_as(names: &Names, drive: &Drive, root: &Path, place: &Path, free: u64, job: &Job) -> Result<Rescue, String> {
    (job.progress)("Mirando el disco", 0, 0);
    let (dirs, files, print) = walk(root, job)?;
    let bytes: u64 = files.iter().map(|f| f.size).sum();
    if bytes + MARGIN > free {
        return Err("No cabe en ese disco".into());
    }
    let now = chrono::Local::now();
    let parent = place.join(names.place);
    fs::create_dir_all(&parent).map_err(|e| explain(&e))?;
    let dir = (0..100).map(|n| parent.join(format!("{}{}{}", names.prefix, now.format("%Y%m%d-%H%M%S"), if n == 0 { String::new() } else { format!("-{n}") })))
        .find(|d| fs::create_dir(d).is_ok()).ok_or("No se puede crear la carpeta de la copia")?;
    let id = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut r = Rescue { id, created_ms: now.timestamp_millis(), drive: drive.clone(), files: files.len() as u64, bytes, print, done: false, dir };
    // Se apunta antes de copiar: si se corta, se ve que está a medias y se puede quitar.
    save(&r)?;
    let data = r.data();
    fs::create_dir(&data).map_err(|e| explain(&e))?;
    for d in &dirs {
        fs::create_dir(data.join(&d.rel)).map_err(|e| explain(&e))?;
    }
    let (sent, stop, wrong) = (AtomicU64::new(0), AtomicBool::new(false), Mutex::new(None::<String>));
    let slow = [root, place].iter().any(|p| winfs::drive_letter(p).is_some_and(winfs::seeks));
    parallel(&files, workers(slow), |f| {
        if stop.load(Ordering::Relaxed) || job.cancelled() {
            return;
        }
        let tick = |n: u64| {
            let all = sent.fetch_add(n, Ordering::Relaxed) + n;
            (job.progress)("Copiando y comprobando el disco", all.min(bytes), bytes);
        };
        let why = match copy_file(&root.join(&f.rel), &data.join(&f.rel), &tick, job) {
            Ok(_) => return,
            Err(CopyError::Source(why)) => why,
            Err(CopyError::Dest(e)) => explain(&e),
        };
        stop.store(true, Ordering::Relaxed);
        wrong.lock().unwrap().get_or_insert(format!("No se puede copiar {}: {why}", f.rel.display()));
    });
    if job.cancelled() {
        return Err("Cancelado".into());
    }
    if let Some(why) = wrong.into_inner().unwrap() {
        return Err(why);
    }
    // Ocultos, de sistema o solo lectura: al final, que si no estorban al copiar.
    for f in files.iter().chain(&dirs).filter(|f| f.attributes & 0x7 != 0) {
        winfs::set_attributes(&data.join(&f.rel), f.attributes & 0x7).map_err(|e| explain(&e))?;
    }
    if walk(root, job)?.2 != r.print {
        return Err("El disco ha cambiado mientras se copiaba. Cierra lo que lo esté usando y repite".into());
    }
    r.done = true;
    save(&r)?;
    Ok(r)
}

impl Rescue {
    fn names(&self) -> &'static Names {
        names_of(&self.dir).unwrap_or(&NAMES[0])
    }

    pub fn data(&self) -> PathBuf {
        self.dir.join(self.names().data)
    }

    /// ¿Sigue el disco como cuando se copió? Hay que mirarlo justo antes de formatear.
    pub fn current(&self, root: &Path, job: &Job) -> bool {
        self.done && walk(root, job).is_ok_and(|w| w.2 == self.print)
    }

    /// Devuelve todo a `dest`, sin quitarlo de la copia y sin pisar nada que ya esté allí.
    pub fn give_back(&self, dest: &Path, recycle: &dyn Fn(&[PathBuf]) -> Result<(), String>, job: &Job) -> Result<TransferReport, String> {
        if !self.done {
            return Err("Esta copia se quedó a medias".into());
        }
        let items: Vec<PathBuf> = fs::read_dir(self.data()).map_err(|e| explain(&e))?.flatten().map(|e| e.path()).collect();
        transfer(&items, dest, false, Clash::Keep, recycle, job)
    }
}

/// Una copia por su carpeta. Solo vale si es una de las que hace `make`.
pub fn load(dir: &Path) -> Result<Rescue, String> {
    let no = || "Esa copia ya no está".to_string();
    let names = names_of(dir).ok_or_else(no)?;
    if !identity(dir).is_ok_and(|i| i.is_dir() && i.attributes & 0x400 == 0) {
        return Err(no());
    }
    let mut r: Rescue = serde_json::from_slice(&fs::read(dir.join(names.note)).map_err(|_| no())?).map_err(|_| no())?;
    (r.id, r.dir) = (dir.file_name().unwrap_or_default().to_string_lossy().into(), dir.into());
    Ok(r)
}

/// Las copias que hay en esos discos, la más reciente primero.
pub fn list(places: &[PathBuf]) -> Vec<Rescue> {
    let mut all: Vec<Rescue> = places.iter().flat_map(|p| NAMES.iter().map(|n| p.join(n.place))).filter_map(|p| fs::read_dir(p).ok()).flatten().flatten().filter_map(|e| load(&e.path()).ok()).collect();
    all.sort_by_key(|r| std::cmp::Reverse(r.created_ms));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(cancel: &AtomicBool) -> Job<'_> {
        Job { progress: &|_, _, _| {}, cancel }
    }

    #[test]
    fn copia_todo_y_lo_devuelve_sin_pisar() {
        let t = tempfile::tempdir().unwrap();
        let (disk, other) = (t.path().join("disco"), t.path().join("otro"));
        for d in ["Fotos/año 2026", "vacía", "$RECYCLE.BIN"] {
            fs::create_dir_all(disk.join(d)).unwrap();
        }
        fs::create_dir(&other).unwrap();
        for (p, x) in [("Fotos/año 2026/a.jpg", "aaa"), ("raíz.txt", "r"), ("vacío.txt", ""), ("$RECYCLE.BIN/x", "no"), (".oculto", "o")] {
            fs::write(disk.join(p), x).unwrap();
        }
        winfs::set_attributes(&disk.join(".oculto"), 2).unwrap();
        let (cancel, full) = (AtomicBool::new(false), 10 << 30);
        let r = make(&Drive::default(), &disk, &other, full, &job(&cancel)).unwrap();
        assert!(r.done && r.files == 4 && r.bytes == 5 && r.current(&disk, &job(&cancel)));
        assert!(!r.data().join("$RECYCLE.BIN").exists() && r.data().join("vacía").is_dir());
        assert_eq!(fs::metadata(r.data().join(".oculto")).unwrap().file_attributes() & 2, 2);
        assert_eq!(list(&[other.clone()]).len(), 1);

        // Cambia el original: esa copia ya no basta para formatear.
        fs::write(disk.join("nuevo.txt"), "n").unwrap();
        assert!(!r.current(&disk, &job(&cancel)));

        // «Formateado», con algo puesto después que se llama igual.
        fs::remove_dir_all(&disk).unwrap();
        fs::create_dir(&disk).unwrap();
        fs::write(disk.join("raíz.txt"), "de ahora").unwrap();
        let back = load(&r.dir).unwrap().give_back(&disk, &|_| Ok(()), &job(&cancel)).unwrap();
        assert!(back.failed.is_empty());
        assert_eq!(fs::read_to_string(disk.join("raíz.txt")).unwrap(), "de ahora");
        assert_eq!(fs::read_to_string(disk.join("Fotos/año 2026/a.jpg")).unwrap(), "aaa");
        assert!(disk.join("vacía").is_dir() && disk.join("vacío.txt").exists());
        assert!(fs::read_dir(&disk).unwrap().flatten().any(|e| fs::read_to_string(e.path()).is_ok_and(|x| x == "r")), "la antigua vuelve con otro nombre");
        assert!(r.data().join("raíz.txt").exists(), "la copia se queda");
    }

    #[test]
    fn en_los_dos_idiomas_a_la_vez() {
        let t = tempfile::tempdir().unwrap();
        let (disk, other) = (t.path().join("disco"), t.path().join("otro"));
        for d in [&disk, &other] {
            fs::create_dir(d).unwrap();
        }
        fs::write(disk.join("a.txt"), "a").unwrap();
        let cancel = AtomicBool::new(false);
        for (names, place, prefix) in [(&NAMES[0], "ReFile-copias", "formateo-"), (&NAMES[1], "ReFile-backups", "format-")] {
            let r = make_as(names, &Drive::default(), &disk, &other, 10 << 30, &job(&cancel)).unwrap();
            assert_eq!(r.dir.parent().unwrap(), other.join(place));
            assert!(r.id.starts_with(prefix) && r.done && load(&r.dir).unwrap().current(&disk, &job(&cancel)));
            assert!(crate::checkpoint::is_ours(place.as_ref()), "ni se ordena ni se formatea ese disco");
            let back = other.join(format!("vuelta {prefix}"));
            fs::create_dir(&back).unwrap();
            assert!(load(&r.dir).unwrap().give_back(&back, &|_| Ok(()), &job(&cancel)).unwrap().failed.is_empty());
            assert_eq!(fs::read(back.join("a.txt")).unwrap(), b"a");
        }
        assert_eq!(list(&[other.clone()]).len(), 2, "se ven las dos, esté como esté el programa");
        // Un nombre de un idioma dentro de la carpeta del otro no es de las nuestras.
        let mixed = other.join("ReFile-backups").join("formateo-20270101-000000");
        fs::create_dir(&mixed).unwrap();
        assert!(load(&mixed).is_err());
    }

    #[test]
    fn si_algo_falla_no_hay_copia() {
        let t = tempfile::tempdir().unwrap();
        let (disk, other) = (t.path().join("disco"), t.path().join("otro"));
        fs::create_dir(&disk).unwrap();
        fs::create_dir(&other).unwrap();
        for i in 0..20 {
            fs::write(disk.join(format!("{i}.txt")), "x").unwrap();
        }
        let cancel = AtomicBool::new(false);
        assert!(make(&Drive::default(), &disk, &other, 1000, &job(&cancel)).unwrap_err().contains("No cabe"));
        assert!(list(&[other.clone()]).is_empty(), "sin sitio no deja nada");
        // Un archivo que otro programa tiene cogido.
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(disk.join("7.txt")).unwrap();
        let why = make(&Drive::default(), &disk, &other, 10 << 30, &job(&cancel)).unwrap_err();
        assert!(why.contains("7.txt"), "{why}");
        drop(held);
        let half = list(&[other.clone()]).remove(0);
        assert!(!half.done && !half.current(&disk, &job(&cancel)) && half.give_back(&disk, &|_| Ok(()), &job(&cancel)).is_err(), "a medias no vale para nada");
        cancel.store(true, Ordering::Relaxed);
        assert!(make(&Drive::default(), &disk, &other, 10 << 30, &job(&cancel)).is_err());
        assert!(load(&disk).is_err() && load(&other.join(BACKUP_DIRS[0])).is_err(), "solo las nuestras");
    }
}
