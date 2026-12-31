//! Operaciones del explorador: buscar, medir, renombrar en lote y deshacer.

use crate::winfs::{self, explain, move_no_replace, occupied};
use crate::{Job, bin, guard::key};
use serde::Serialize;
use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    pub size: u64,
    pub mtime_ms: i64,
    pub hidden: bool,
}

pub fn item(e: &std::fs::DirEntry) -> Option<Item> {
    let m = e.metadata().ok()?;
    Some(Item {
        name: e.file_name().to_string_lossy().into_owned(),
        path: e.path(),
        // Los enlaces a carpetas también se abren como carpeta.
        dir: m.is_dir() || m.file_attributes() & 0x10 != 0,
        size: m.len(),
        mtime_ms: winfs::filetime_ms(m.last_write_time()),
        hidden: m.file_attributes() & 0x6 != 0,
    })
}

/// Recorre lo que cuelga de `root` sin entrar en enlaces. `visit` devuelve `false` para parar.
fn walk(root: &Path, job: &Job, mut visit: impl FnMut(Item) -> bool) {
    let mut pending = std::collections::VecDeque::from([root.to_path_buf()]);
    while let Some(d) = pending.pop_front() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if job.cancelled() {
                return;
            }
            let link = e.file_type().is_ok_and(|t| t.is_symlink());
            let Some(i) = item(&e) else { continue };
            if i.dir && !link {
                pending.push_back(i.path.clone());
            }
            if !visit(i) {
                return;
            }
        }
    }
}

/// Lo más cercano primero. Tienen que aparecer todas las palabras, en cualquier orden.
pub fn search(root: &Path, text: &str, limit: usize, job: &Job) -> Vec<Item> {
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(String::from).collect();
    let mut out = vec![];
    if !words.is_empty() {
        walk(root, job, |i| {
            let name = i.name.to_lowercase();
            if words.iter().all(|w| name.contains(w)) {
                out.push(i);
            }
            out.len() < limit
        });
    }
    out
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Weight {
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
}

pub fn measure(root: &Path, job: &Job) -> Weight {
    let mut w = Weight::default();
    walk(root, job, |i| {
        if i.dir { w.folders += 1 } else { w.files += 1; w.bytes += i.size }
        true
    });
    w
}

/// Un nombre suelto, sin barras ni caracteres que Windows no admite.
pub fn child(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim().trim_end_matches(['.', ' ']);
    if !dir.is_absolute() || name.is_empty() || name.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)) {
        return Err(r#"El nombre no puede estar vacío ni llevar < > : " / \ | ? *"#.into());
    }
    Ok(dir.join(name))
}

/// Renombra todos o ninguno. Admite cadenas e intercambios (a→b, b→a).
pub fn rename_many(list: &[(PathBuf, String)]) -> Result<Vec<Action>, String> {
    let mut plan = vec![];
    let (mut sources, mut targets) = (HashSet::new(), HashSet::new());
    for (from, name) in list {
        let to = child(from.parent().ok_or("Un disco no se puede renombrar aquí")?, name)?;
        sources.insert(key(from));
        if !targets.insert(key(&to)) {
            return Err(format!("Dos elementos acabarían llamándose «{name}»"));
        }
        if to != *from {
            plan.push((from.clone(), to));
        }
    }
    if let Some((_, to)) = plan.iter().find(|(_, to)| !sources.contains(&key(to)) && occupied(to)) {
        return Err(format!("Ya existe «{}»", to.file_name().unwrap_or_default().to_string_lossy()));
    }
    // Si algún nombre lo ocupa ahora otro del lote, se pasa por nombres provisionales.
    let shuffle = plan.iter().any(|(from, to)| key(from) != key(to) && sources.contains(&key(to)));
    let mut steps: Vec<(PathBuf, PathBuf)> = vec![];
    if shuffle {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let temp: Vec<PathBuf> = plan.iter().enumerate().map(|(n, (f, _))| f.with_file_name(format!(".refile-{stamp}-{n}"))).collect();
        steps.extend(plan.iter().zip(&temp).map(|((f, _), t)| (f.clone(), t.clone())));
        steps.extend(plan.iter().zip(&temp).map(|((_, to), t)| (t.clone(), to.clone())));
    } else {
        steps.extend(plan.iter().cloned());
    }
    for (n, (from, to)) in steps.iter().enumerate() {
        if let Err(e) = move_no_replace(from, to) {
            for (from, to) in steps[..n].iter().rev() {
                let _ = move_no_replace(to, from);
            }
            return Err(format!("{}: {}. No se ha cambiado ningún nombre", from.file_name().unwrap_or_default().to_string_lossy(), explain(&e)));
        }
    }
    Ok(steps.into_iter().rev().map(|(from, to)| Action::Move { from: to, to: from }).collect())
}

/// Paso para deshacer algo. Ejecutarlo devuelve el paso contrario, que sirve para rehacer.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Move { from: PathBuf, to: PathBuf },
    /// Solo si está vacía.
    RemoveDir(PathBuf),
    MakeDir(PathBuf),
    Recycle(PathBuf),
    /// Saca de la papelera lo que estaba en esta ruta.
    Unrecycle(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub label: String,
    pub actions: Vec<Action>,
}

/// Deshacer y rehacer de esta sesión.
#[derive(Default)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
}

#[derive(Debug, Serialize)]
pub struct Undone {
    pub label: String,
    pub failed: Vec<crate::checkpoint::Problem>,
}

impl History {
    pub fn push(&mut self, label: impl Into<String>, actions: Vec<Action>) {
        if !actions.is_empty() {
            self.undo.push(Entry { label: label.into(), actions });
            self.redo.clear();
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
    }
    pub fn clear(&mut self) {
        (self.undo, self.redo) = (vec![], vec![]);
    }

    /// `None` si no queda nada. `recycle` manda a la papelera.
    pub fn step(&mut self, redo: bool, recycle: impl Fn(&[PathBuf]) -> Result<(), String>) -> Option<Undone> {
        let entry = if redo { self.redo.pop() } else { self.undo.pop() }?;
        let (mut back, mut failed) = (vec![], vec![]);
        for a in entry.actions {
            let result = match &a {
                Action::Move { from, to } => {
                    let there = to.parent().is_none_or(|p| p.is_dir() || std::fs::create_dir_all(p).is_ok());
                    if there { move_no_replace(from, to).map_err(|e| explain(&e)) } else { Err("Su carpeta ya no existe".into()) }
                        .map(|()| Action::Move { from: to.clone(), to: from.clone() })
                }
                Action::RemoveDir(p) => std::fs::remove_dir(p).map(|()| Action::MakeDir(p.clone())).map_err(|e| match e.raw_os_error() {
                    Some(145) => "Ya no está vacía".into(),
                    _ => explain(&e),
                }),
                Action::MakeDir(p) => std::fs::create_dir(p).map(|()| Action::RemoveDir(p.clone())).map_err(|e| explain(&e)),
                Action::Recycle(p) => recycle(std::slice::from_ref(p)).map(|()| Action::Unrecycle(p.clone())),
                Action::Unrecycle(p) => bin::restore(p).map(|()| Action::Recycle(p.clone())),
            };
            match result {
                Ok(r) => back.push(r),
                Err(why) => {
                    let (Action::Move { from: path, .. } | Action::RemoveDir(path) | Action::MakeDir(path) | Action::Recycle(path) | Action::Unrecycle(path)) = a;
                    failed.push(crate::checkpoint::Problem { path, why });
                }
            }
        }
        if !back.is_empty() {
            back.reverse();
            let e = Entry { label: entry.label.clone(), actions: back };
            if redo { self.undo.push(e) } else { self.redo.push(e) }
        }
        Some(Undone { label: entry.label, failed })
    }
}

/// Principio de un archivo de texto, o nada si no lo es.
pub fn read_text(path: &Path, max: usize) -> std::io::Result<Option<String>> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(path)?.take(max as u64).read_to_end(&mut b)?;
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    Ok(match b.as_slice() {
        [0xFF, 0xFE, ..] => Some(wide(&b, u16::from_le_bytes)),
        [0xFE, 0xFF, ..] => Some(wide(&b, u16::from_be_bytes)),
        _ if b.contains(&0) => None,
        _ => {
            let s = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
            Some(match std::str::from_utf8(s) {
                Ok(t) => t.into(),
                // Cortado a media letra al final sigue siendo UTF-8; si falla antes, es el ANSI de toda la vida.
                Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&s[..e.valid_up_to()]).into(),
                Err(_) => s.iter().map(|c| *c as char).collect(),
            })
        }
    })
}
