//! Copiar y mover archivos deprisa, con las mismas promesas que el resto: no se sobrescribe
//! nada y un original no desaparece hasta que su copia está entera. Reemplazar es mandar a la
//! papelera lo que había, y solo cuando lo nuevo ya está completo.

use crate::winfs::{self, explain, free_name, identity, move_no_replace, occupied};
use crate::{Job, bin, guard, mark};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

#[derive(Debug, Default, Serialize)]
pub struct TransferReport {
    pub files: usize,
    pub bytes: u64,
    pub failed: Vec<crate::checkpoint::Problem>,
    /// Elementos copiados enteros a otro disco: su original ya se puede mandar a la papelera.
    pub finished: Vec<PathBuf>,
    /// Lo creado en destino: (origen, destino) de cada elemento.
    pub made: Vec<(PathBuf, PathBuf)>,
    /// Destinos en los que había algo, que ahora está en la papelera.
    pub replaced: Vec<PathBuf>,
    /// Se han dejado sin tocar porque su nombre ya estaba ocupado.
    pub skipped: usize,
    /// Carpetas de origen juntadas con otra: si se quedan vacías al mover, sobran.
    pub merged: Vec<PathBuf>,
    pub cancelled: bool,
}

/// Qué hacer si en el destino ya hay algo con ese nombre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clash {
    /// Conservar los dos: lo que llega cambia de nombre.
    #[default]
    Keep,
    Replace,
    Skip,
}

#[derive(Debug, Serialize)]
pub struct Side {
    pub size: u64,
    pub mtime_ms: i64,
}

/// Un nombre que ya está ocupado en el destino.
#[derive(Debug, Serialize)]
pub struct Taken {
    pub name: String,
    /// Dos carpetas: se juntarían.
    pub dirs: bool,
    pub new: Side,
    pub old: Side,
}

/// Lo que chocaría al llevar `items` a `dest`, sin mirar dentro de las carpetas.
pub fn clashes(items: &[PathBuf], dest: &Path) -> Vec<Taken> {
    let side = |i: &winfs::Identity| Side { size: i.size, mtime_ms: winfs::filetime_ms(i.mtime) };
    items.iter().filter_map(|from| {
        let name = from.file_name()?;
        let to = dest.join(name);
        let (new, old) = (identity(from).ok()?, identity(&to).ok()?);
        (guard::key(from) != guard::key(&to)).then(|| Taken {
            name: name.to_string_lossy().into_owned(), dirs: new.is_dir() && old.is_dir(), new: side(&new), old: side(&old),
        })
    }).collect()
}

/// Un archivo o carpeta que se lleva entero.
struct Unit {
    from: PathBuf,
    to: PathBuf,
    /// En `to` hay un archivo que hay que retirar.
    old: bool,
}

struct Plan<'a> {
    moving: bool,
    clash: Clash,
    units: Vec<Unit>,
    /// Destinos ya prometidos: dos elementos con el mismo nombre no pueden ir al mismo sitio.
    taken: HashSet<String>,
    report: &'a mut TransferReport,
}

impl Plan<'_> {
    fn add(&mut self, from: PathBuf, to: PathBuf, old: bool) {
        self.taken.insert(guard::key(&to));
        self.units.push(Unit { from, to, old });
    }

    fn settle(&mut self, from: PathBuf, to: PathBuf) {
        let same = guard::key(&from) == guard::key(&to);
        if same && self.moving {
            return; // pegar en el mismo sitio lo que se cortó: nada que hacer
        }
        let promised = self.taken.contains(&guard::key(&to));
        if !promised && !occupied(&to) {
            return self.add(from, to, false);
        }
        let ids = identity(&from).ok().zip(identity(&to).ok());
        let plain = ids.filter(|(a, b)| !a.is_reparse() && !b.is_reparse()).map(|(a, b)| (a.is_dir(), b.is_dir()));
        // Con dos cosas distintas (carpeta y archivo), o si una está dentro de la otra, solo cabe conservar ambas.
        let clash = if promised || same || guard::within(&from, &to) { Clash::Keep } else { self.clash };
        match (clash, plain) {
            (Clash::Skip, Some((true, true))) | (Clash::Replace, Some((true, true))) => {
                let list: Vec<_> = match std::fs::read_dir(&from).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
                    Ok(l) => l,
                    Err(e) => return self.report.failed.push(crate::checkpoint::Problem { path: from, why: explain(&e) }),
                };
                self.report.merged.push(from);
                for e in list {
                    self.settle(e.path(), to.join(e.file_name()));
                }
            }
            (Clash::Skip, _) => self.report.skipped += 1,
            (Clash::Replace, Some((false, false))) => self.add(from, to, true),
            _ => {
                let free = free_name(&to, None, |p| self.taken.contains(&guard::key(p)) || occupied(p));
                self.add(from, free, false);
            }
        }
    }
}

/// Quita las carpetas juntadas que hayan quedado vacías. Devuelve las que ha quitado.
pub fn sweep(merged: &[PathBuf]) -> Vec<PathBuf> {
    // Cada una se apuntó antes que las de dentro.
    let mut gone: Vec<PathBuf> = merged.iter().rev().filter(|d| std::fs::remove_dir(d).is_ok()).cloned().collect();
    gone.reverse();
    gone
}

const BIG: u64 = 8 << 20;

struct Task {
    from: PathBuf,
    to: PathBuf,
    size: u64,
    /// Elemento de la selección al que pertenece.
    top: usize,
}

/// Lleva `items` a la carpeta `dest`. En el mismo volumen, mover es solo cambiar el nombre.
/// `recycle` manda a la papelera.
pub fn transfer(
    items: &[PathBuf], dest: &Path, moving: bool, clash: Clash, recycle: &dyn Fn(&[PathBuf]) -> Result<(), String>, job: &Job,
) -> Result<TransferReport, String> {
    let mut report = TransferReport::default();
    let home = identity(dest).map_err(|e| format!("No se puede abrir {}: {}", dest.display(), explain(&e)))?;
    if !home.is_dir() || !dest.is_absolute() {
        return Err("El destino no es una carpeta".into());
    }
    let mut plan = Plan { moving, clash, units: vec![], taken: HashSet::new(), report: &mut report };
    for from in items {
        let mut fail = |why: &str| plan.report.failed.push(crate::checkpoint::Problem { path: from.clone(), why: why.into() });
        let (Some(name), Ok(id)) = (from.file_name().filter(|_| from.is_absolute()), identity(from)) else {
            fail("Ya no está donde estaba");
            continue;
        };
        if id.is_dir() && guard::within(dest, from) {
            fail("No se puede meter una carpeta dentro de sí misma");
            continue;
        }
        plan.settle(from.clone(), dest.join(name));
    }
    let units = plan.units;
    let problem = |path: &Path, why: String| crate::checkpoint::Problem { path: path.to_path_buf(), why };

    let (near, far): (Vec<usize>, Vec<usize>) =
        (0..units.len()).partition(|i| moving && identity(&units[*i].from).is_ok_and(|f| f.volume == home.volume));
    let mut cleared = clear(&units, &near, recycle);
    for i in near {
        let u = &units[i];
        let result = match cleared.remove(&i) {
            Some(Err(why)) => Err(why),
            _ => move_no_replace(&u.from, &u.to).map_err(|e| {
                if u.old {
                    let _ = bin::restore(&u.to);
                }
                explain(&e)
            }),
        };
        match result {
            Ok(()) => {
                report.files += 1;
                report.made.push((u.from.clone(), u.to.clone()));
                if u.old {
                    report.replaced.push(u.to.clone());
                }
            }
            Err(why) => report.failed.push(problem(&u.from, why)),
        }
    }

    let mut tasks: Vec<Task> = vec![];
    let mut broken: HashSet<usize> = HashSet::new();
    // Lo que va a reemplazar algo se copia antes al lado, con otro nombre.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let landing = |i: usize| if units[i].old { units[i].to.with_file_name(format!(".refile-nuevo-{stamp}-{i}")) } else { units[i].to.clone() };
    for &i in &far {
        if let Err((path, why)) = collect(&units[i].from, &landing(i), i, &mut tasks) {
            broken.insert(i);
            report.failed.push(crate::checkpoint::Problem { path, why });
        }
    }

    let total: u64 = tasks.iter().map(|t| t.size).sum();
    if let Some(v) = winfs::drive_letter(dest).and_then(winfs::volume)
        && !tasks.is_empty() && v.free < total.saturating_add(64 << 20) {
            return Err(format!("No cabe en {}: faltan {} MB", v.letter, (total + (64 << 20) - v.free) >> 20));
        }
    let sources: HashSet<char> = items.iter().filter_map(|p| winfs::drive_letter(p)).collect();
    let spinning = sources.into_iter().chain(winfs::drive_letter(dest)).any(winfs::seeks);
    // Los grandes primero: si uno queda para el final, los demás hilos esperan parados. Los pequeños,
    // uno de cada carpeta por turnos: NTFS bloquea la carpeta al crear, y dos hilos en la misma se estorban
    // (idea del motor de RustyFiles).
    let mut seen: HashMap<PathBuf, u32> = HashMap::new();
    tasks.sort_by_cached_key(|t| {
        let turn = seen.entry(t.to.parent().unwrap_or(dest).to_path_buf()).or_default();
        *turn += 1;
        if t.size >= BIG { (0, u64::MAX - t.size) } else { (1, *turn as u64) }
    });
    let (done, files) = (AtomicU64::new(0), AtomicUsize::new(0));
    let problems = Mutex::new((vec![], broken));
    parallel(&tasks, workers(spinning), |t| {
        if job.cancelled() {
            problems.lock().unwrap().1.insert(t.top);
            return;
        }
        let mut last = 0;
        let mut tick = |now: u64| {
            let new = now.saturating_sub(last);
            last = last.max(now);
            let sum = done.fetch_add(new, Ordering::Relaxed) + new;
            (job.progress)("Copiando archivos", sum, total);
        };
        // Un `CopyFileExW` por archivo y muchos a la vez. Se probó leer y escribir a mano los pequeños:
        // salía de 1,5 a 2 veces más lento, seguramente porque el antivirus revisa cada archivo nuevo.
        match winfs::copy_no_replace(&t.from, &t.to, &mut tick, job.cancel).and_then(|()| pass_mark(&t.from, &t.to)) {
            Ok(()) => {
                files.fetch_add(1, Ordering::Relaxed);
                tick(t.size); // los archivos vacíos no avisan
            }
            Err(e) => {
                let mut p = problems.lock().unwrap();
                p.1.insert(t.top);
                if !job.cancelled() {
                    p.0.push(crate::checkpoint::Problem { path: t.from.clone(), why: explain(&e) });
                }
            }
        }
    });
    let (failed, broken) = problems.into_inner().unwrap();
    report.failed.extend(failed);
    report.files += files.into_inner();
    report.bytes = done.into_inner();
    report.cancelled = job.cancelled();
    // Última mirada antes de dar por bueno un original: la copia mide lo mismo y él no ha cambiado.
    let bad: HashSet<usize> = tasks
        .iter()
        .filter(|t| !(size_of(&t.to) == Some(t.size) && size_of(&t.from) == Some(t.size)))
        .map(|t| t.top)
        .collect();
    let sound: Vec<usize> = far.iter().copied().filter(|i| !broken.contains(i) && !bad.contains(i)).collect();
    let mut cleared = clear(&units, &sound, recycle);
    for i in far {
        let u = &units[i];
        let good = sound.contains(&i);
        if u.old {
            let temp = landing(i);
            let result = match cleared.remove(&i) {
                Some(Ok(())) => move_no_replace(&temp, &u.to).map_err(|e| { let _ = bin::restore(&u.to); explain(&e) }),
                Some(Err(why)) => Err(why),
                None => Err(String::new()), // no se copió bien: ya está apuntado
            };
            if let Err(why) = result {
                let _ = std::fs::remove_file(&temp); // copia nuestra
                if !why.is_empty() {
                    report.failed.push(problem(&u.from, why));
                }
                continue;
            }
            report.replaced.push(u.to.clone());
        }
        if occupied(&u.to) {
            report.made.push((u.from.clone(), u.to.clone()));
        }
        if moving && good {
            report.finished.push(u.from.clone());
        }
    }
    Ok(report)
}

/// Manda a la papelera lo que estorba a `which`. Solo devuelve los que tenían algo delante.
fn clear(units: &[Unit], which: &[usize], recycle: &dyn Fn(&[PathBuf]) -> Result<(), String>) -> HashMap<usize, Result<(), String>> {
    let old: Vec<usize> = which.iter().copied().filter(|i| units[*i].old).collect();
    if old.is_empty() {
        return HashMap::new();
    }
    // Todos de una vez, que es mucho más rápido. Si algo falla se mira uno a uno qué se ha ido.
    let result = recycle(&old.iter().map(|i| units[*i].to.clone()).collect::<Vec<_>>());
    let why = result.err().unwrap_or_else(|| "No se ha podido retirar el que había".into());
    old.into_iter().map(|i| (i, if occupied(&units[i].to) { Err(why.clone()) } else { Ok(()) })).collect()
}

/// Lo que sale de una imagen descargada queda marcado como ella. Windows ya copia la marca de los demás.
fn pass_mark(from: &Path, to: &Path) -> io::Result<()> {
    let Some(m) = mark::inherited(from) else { return Ok(()) };
    let time = std::fs::metadata(to)?.modified()?;
    mark::put(to, &m)?;
    let _ = std::fs::OpenOptions::new().write(true).open(to).and_then(|f| f.set_modified(time));
    Ok(())
}

fn size_of(p: &Path) -> Option<u64> {
    std::fs::symlink_metadata(p).ok().map(|m| m.len())
}

/// Apunta los archivos de un elemento y crea sus carpetas en destino.
fn collect(from: &Path, to: &Path, top: usize, out: &mut Vec<Task>) -> Result<(), (PathBuf, String)> {
    let err = |p: &Path, e: io::Error| (p.to_path_buf(), explain(&e));
    let first = std::fs::symlink_metadata(from).map_err(|e| err(from, e))?;
    let mut pending = vec![(from.to_path_buf(), to.to_path_buf(), first)];
    while let Some((from, to, meta)) = pending.pop() {
        if meta.is_symlink() {
            return Err((from, "Contiene un enlace a otra carpeta o archivo, y no se sigue".into()));
        }
        if !meta.is_dir() {
            out.push(Task { from, to, size: meta.len(), top });
            continue;
        }
        std::fs::create_dir(&to).map_err(|e| err(&to, e))?;
        for e in std::fs::read_dir(&from).map_err(|e| err(&from, e))? {
            let e = e.map_err(|e| err(&from, e))?;
            // Estos datos ya vienen con el listado: no hay que abrir cada archivo.
            let meta = e.metadata().map_err(|x| err(&e.path(), x))?;
            pending.push((e.path(), to.join(e.file_name()), meta));
        }
    }
    Ok(())
}

/// En un disco de platos, leer dos cosas a la vez es más lento que leerlas en fila.
pub fn workers(spinning: bool) -> usize {
    if spinning { 1 } else { std::thread::available_parallelism().map_or(8, |n| n.get()).clamp(4, 16) }
}

pub fn parallel<T: Sync>(work: &[T], threads: usize, each: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads.min(work.len()) {
            s.spawn(|| {
                while let Some(t) = work.get(next.fetch_add(1, Ordering::Relaxed)) {
                    each(t);
                }
            });
        }
    });
}
