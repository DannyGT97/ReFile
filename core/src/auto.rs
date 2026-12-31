//! Orden automático: qué archivos acaban de llegar y ya están terminados.
//!
//! Se recuerda cada archivo ya atendido por su identidad NTFS. Así no se toca lo que había al
//! activarlo, y lo que el usuario devuelve a su sitio no se vuelve a mover.

use crate::scan::{is_partial, scan};
use crate::winfs::{Identity, identity};
use crate::{Job, checkpoint::write_durable, guard::key};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Tiempo sin cambios para dar un archivo por terminado. Cuanto más claro está que lo está, menos.
/// Un navegador ha dicho que ha acabado: ha quitado el nombre provisional o ha puesto su marca.
pub const FINISHED: Duration = Duration::from_secs(1);
/// Ha llegado de golpe, sin que se sepa quién lo ha traído.
pub const ARRIVED: Duration = Duration::from_secs(3);
/// Se le ha visto crecer o no se dejó mover: quien lo escribe puede volver a abrirlo.
pub const GROWING: Duration = Duration::from_secs(10);

struct Pending {
    path: PathBuf,
    ident: Identity,
    since: Instant,
    wait: Duration,
}

#[derive(Default)]
struct Live {
    /// Fecha de la carpeta: NTFS la cambia al entrar o salir algo, y ahorra volver a leerla.
    stamp: u64,
    pending: HashMap<u64, Pending>,
    /// Descargas a medias que había en la última mirada: al acabar solo cambian de nombre.
    partial: HashSet<u64>,
    /// Qué archivo tenía cada nombre en la última mirada.
    names: HashMap<PathBuf, u64>,
}

pub struct Auto {
    file: PathBuf,
    seen: BTreeMap<String, BTreeSet<u64>>,
    live: HashMap<String, Live>,
}

fn present(root: &Path) -> std::io::Result<Vec<(PathBuf, Identity)>> {
    let quiet = Job { progress: &|_, _, _| {}, cancel: &Default::default() };
    // `scan` ya aparta ocultos, enlaces, descargas a medias y lo que solo está en la nube.
    Ok(scan(root, false, &quiet)?.files.into_iter().map(|e| (e.path, e.ident)).collect())
}

fn partials(root: &Path) -> HashSet<u64> {
    let list = std::fs::read_dir(root).into_iter().flatten().flatten();
    list.filter(|e| is_partial(&e.file_name().to_string_lossy())).filter_map(|e| Some(identity(&e.path()).ok()?.index)).collect()
}

impl Auto {
    pub fn open(file: PathBuf) -> Self {
        let seen = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Auto { file, seen, live: HashMap::new() }
    }

    fn save(&self) {
        if let Ok(json) = serde_json::to_vec(&self.seen) {
            let _ = write_durable(&self.file, &json);
        }
    }

    /// Ajusta las carpetas vigiladas. En una recién activada, lo que ya hay se da por visto.
    pub fn sync(&mut self, folders: &[PathBuf]) {
        let wanted: HashSet<String> = folders.iter().map(|f| key(f)).collect();
        self.seen.retain(|k, _| wanted.contains(k));
        self.live.retain(|k, _| wanted.contains(k));
        for f in folders {
            // Si no se puede leer (disco desconectado) se intentará en `ready`.
            if !self.seen.contains_key(&key(f)) {
                self.absorb(f);
            }
        }
        self.save();
    }

    /// Da por visto todo lo que hay ahora en la carpeta, si es de las vigiladas.
    pub fn absorb(&mut self, root: &Path) {
        if let Ok(files) = present(root) {
            self.seen.entry(key(root)).or_default().extend(files.iter().map(|f| f.1.index));
            self.live.remove(&key(root));
        }
    }

    pub fn watches(&self, root: &Path) -> bool {
        self.seen.contains_key(&key(root))
    }

    /// Archivos nuevos que llevan un rato quietos y que nadie tiene abiertos.
    pub fn ready(&mut self, root: &Path, now: Instant) -> HashSet<u64> {
        let k = key(root);
        let Ok(folder) = identity(root) else { return HashSet::new() };
        if !self.seen.contains_key(&k) {
            self.absorb(root);
            self.save();
            return HashSet::new();
        }
        let live = self.live.entry(k.clone()).or_default();
        if live.stamp != folder.mtime {
            let Ok(files) = present(root) else { return HashSet::new() };
            // La hora de la carpeta va a saltos: otro cambio en el mismo instante no la movería. Mientras sea
            // tan reciente no se da por buena y se vuelve a mirar.
            let age = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as i64) - crate::winfs::filetime_ms(folder.mtime);
            live.stamp = if age.abs() < 1000 { 0 } else { folder.mtime };
            let mut old = std::mem::take(&mut live.pending);
            let was_partial = std::mem::replace(&mut live.partial, partials(root));
            let names = files.iter().map(|f| (f.0.clone(), f.1.index)).collect();
            let before = std::mem::replace(&mut live.names, names);
            let seen = self.seen.get_mut(&k).unwrap();
            let mut replaced = false;
            for (path, ident) in files {
                if seen.contains(&ident.index) {
                    continue;
                }
                // Muchos programas guardan en un archivo nuevo y lo ponen en lugar del anterior: es
                // el documento que ya estaba, no uno que acabe de llegar.
                if before.get(&path).is_some_and(|i| seen.contains(i)) {
                    seen.insert(ident.index);
                    replaced = true;
                    continue;
                }
                let p = match old.remove(&ident.index) {
                    Some(p) if p.path == path => p, // si ha cambiado se ve abajo
                    _ => {
                        let wait = if was_partial.contains(&ident.index) { FINISHED } else { ARRIVED };
                        Pending { path, ident, since: now, wait }
                    }
                };
                live.pending.insert(ident.index, p);
            }
            if replaced {
                self.save();
            }
        }
        let live = self.live.entry(k).or_default();
        let mut out = HashSet::new();
        live.pending.retain(|index, p| {
            let Ok(current) = identity(&p.path) else { return false };
            if !current.unchanged(&p.ident) {
                if current.size != p.ident.size && p.wait == ARRIVED {
                    p.wait = GROWING;
                }
                (p.ident, p.since) = (current, now);
                return true;
            }
            let still = now.duration_since(p.since);
            // Los vacíos esperan: Firefox crea uno con el nombre final antes de descargar.
            let quiet = still >= p.wait || (p.wait == ARRIVED && still >= FINISHED && marked(&p.path));
            if current.size > 0 && quiet && free(&p.path) {
                out.insert(*index);
            }
            true
        });
        out
    }

    pub fn done(&mut self, root: &Path, files: impl IntoIterator<Item = u64>) {
        let k = key(root);
        for f in files {
            self.seen.entry(k.clone()).or_default().insert(f);
            if let Some(l) = self.live.get_mut(&k) {
                l.pending.remove(&f);
            }
        }
        self.save();
    }

    /// No se pudo mover: se reintenta pasado otro rato.
    pub fn postpone(&mut self, root: &Path, files: impl IntoIterator<Item = u64>, now: Instant) {
        if let Some(l) = self.live.get_mut(&key(root)) {
            for f in files {
                l.pending.entry(f).and_modify(|p| (p.since, p.wait) = (now, GROWING));
            }
        }
    }
}

/// Los navegadores marcan de dónde viene un archivo cuando terminan de bajarlo.
fn marked(path: &Path) -> bool {
    let mut mark = path.as_os_str().to_owned();
    mark.push(":Zone.Identifier");
    identity(Path::new(&mark)).is_ok()
}

/// Nadie lo está escribiendo y se deja mover.
fn free(path: &Path) -> bool {
    const DELETE: u32 = 0x0001_0000;
    const SHARE_READ_DELETE: u32 = 1 | 4;
    std::fs::OpenOptions::new().access_mode(DELETE).share_mode(SHARE_READ_DELETE).open(path).is_ok()
}
