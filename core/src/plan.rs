//! La propuesta: qué se movería y por qué. Aquí no se toca nada.

use crate::rules::{Action, Rule, expand};
use crate::scan::{Entry, Kept, scan};
use crate::winfs::{self, Identity};
use crate::{Job, guard};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Move,
    Quarantine,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Op {
    pub id: u32,
    pub kind: Kind,
    /// Relativas a la raíz (origen) y a la raíz o la cuarentena (destino).
    pub from: PathBuf,
    pub to: PathBuf,
    pub reason: String,
    pub ident: Identity,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub root: PathBuf,
    pub ops: Vec<Op>,
    pub kept: Vec<Kept>,
    pub cancelled: bool,
}

pub struct Options {
    pub recursive: bool,
    pub duplicates: bool,
}

pub fn build(root: &Path, rules: &[Rule], opt: &Options, job: &Job) -> io::Result<Plan> {
    let found = scan(root, opt.recursive, job)?;
    let mut kept = found.kept;
    let now = chrono::Local::now();
    let ruled: Vec<(Entry, Option<&Rule>)> = found
        .files
        .into_iter()
        .map(|e| {
            let r = rules.iter().find(|r| r.matches(&e, now));
            (e, r)
        })
        .collect();

    let repeated = if opt.duplicates {
        let candidates: Vec<&Entry> =
            ruled.iter().filter(|(_, r)| !matches!(r, Some(Rule { action: Action::Keep, .. }))).map(|(e, _)| e).collect();
        duplicates(&candidates, job)
    } else {
        HashMap::new()
    };

    let mut ops: Vec<Op> = vec![];
    let mut planned: HashSet<String> = HashSet::new();
    for (e, rule) in &ruled {
        let mut push = |kind, to: PathBuf, reason: String| {
            ops.push(Op { id: ops.len() as u32, kind, from: e.rel.clone(), to, reason, ident: e.ident });
        };
        if let Some(original) = repeated.get(&e.rel) {
            push(Kind::Quarantine, e.rel.clone(), format!("Copia idéntica de {}", original.display()));
            continue;
        }
        match rule {
            Some(Rule { action: Action::Move { folder }, name, .. }) => {
                let wanted = root.join(expand(folder, e)).join(&e.name);
                if guard::key(&wanted) == guard::key(&e.path) {
                    kept.push(Kept { rel: e.rel.clone(), size: e.ident.size, reason: "Ya está en su sitio".into(), is_dir: false });
                    continue;
                }
                let to = winfs::free_name(&wanted, None, |p| planned.contains(&guard::key(p)) || winfs::occupied(p));
                planned.insert(guard::key(&to));
                push(Kind::Move, to.strip_prefix(root).unwrap_or(&to).to_path_buf(), name.clone());
            }
            Some(Rule { action: Action::Quarantine, name, .. }) => push(Kind::Quarantine, e.rel.clone(), name.clone()),
            Some(Rule { action: Action::Keep, name, .. }) => {
                kept.push(Kept { rel: e.rel.clone(), size: e.ident.size, reason: format!("Regla «{name}»"), is_dir: false })
            }
            None => kept.push(Kept { rel: e.rel.clone(), size: e.ident.size, reason: "Ninguna regla lo reconoce".into(), is_dir: false }),
        }
    }
    Ok(Plan { root: root.to_path_buf(), ops, kept, cancelled: job.cancelled() })
}

/// Copia repetida → la que se conserva. Solo cuenta como repetido lo idéntico byte a byte.
fn duplicates(files: &[&Entry], job: &Job) -> HashMap<PathBuf, PathBuf> {
    let mut by_size: HashMap<u64, Vec<&Entry>> = HashMap::new();
    let mut seen = HashSet::new();
    for e in files.iter().filter(|e| e.ident.size > 0) {
        // Dos nombres del mismo archivo (enlace duro) no son una copia: no ocupan el doble.
        if seen.insert((e.ident.volume, e.ident.index)) {
            by_size.entry(e.ident.size).or_default().push(e);
        }
    }
    let work: Vec<&Entry> = by_size.into_values().filter(|g| g.len() > 1).flatten().collect();
    let next = AtomicUsize::new(0);
    type BySizeAndHash<'a> = HashMap<(u64, [u8; 32]), Vec<&'a Entry>>;
    let groups: Mutex<BySizeAndHash> = Mutex::default();
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(e) = work.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if job.cancelled() {
                        return;
                    }
                    if let Ok(h) = hash_file(&e.path) {
                        groups.lock().unwrap().entry((e.ident.size, *h.as_bytes())).or_default().push(e);
                    }
                    (job.progress)("Buscando repetidos", next.load(Ordering::Relaxed).min(work.len()) as u64, work.len() as u64);
                }
            });
        }
    });
    let mut out = HashMap::new();
    for mut g in groups.into_inner().unwrap().into_values() {
        // Se queda el más antiguo; a igual fecha, el de nombre más corto («foto.jpg» y no «foto (1).jpg»).
        g.sort_by_key(|e| (e.ident.mtime, e.name.chars().count(), e.rel.clone()));
        for e in &g[1..] {
            out.insert(e.rel.clone(), g[0].rel.clone());
        }
    }
    out
}

pub fn hash_file(path: &Path) -> io::Result<blake3::Hash> {
    let mut f = std::fs::File::open(path)?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match f.read(&mut buf)? {
            0 => return Ok(h.finalize()),
            n => h.update(&buf[..n]),
        };
    }
}
