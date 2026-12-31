//! Qué archivos sueltos hay y cuáles es mejor no tocar.

use crate::{Job, guard, winfs};
use crate::winfs::Identity;
use serde::Serialize;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_SYSTEM,
};

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub rel: PathBuf,
    pub name: String,
    /// En minúsculas y sin punto.
    pub ext: String,
    pub ident: Identity,
}

#[derive(Clone, Debug, Serialize)]
pub struct Kept {
    pub rel: PathBuf,
    pub size: u64,
    pub reason: String,
    pub is_dir: bool,
}

#[derive(Default)]
pub struct Scan {
    pub files: Vec<Entry>,
    pub kept: Vec<Kept>,
}

/// ¿Está solo en la nube (OneDrive y similares)? Leerlo lo descargaría.
pub fn in_cloud(attributes: u32) -> bool {
    attributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE) != 0
}

const PARTIAL: &[&str] = &["crdownload", "part", "partial", "download", "tmp", "opdownload", "!ut", "!qb", "aria2"];

/// Nombre de algo que todavía se está descargando o guardando.
pub fn is_partial(name: &str) -> bool {
    let low = name.to_lowercase();
    low.starts_with("~$") || PARTIAL.contains(&low.rsplit_once('.').map_or("", |x| x.1))
}

pub fn scan(root: &Path, recursive: bool, job: &Job) -> std::io::Result<Scan> {
    let mut out = Scan::default();
    // El propio programa, si es el portable: moverlo dejaría sin sitio su arranque y sus versiones nuevas.
    let own = std::env::current_exe().and_then(|e| winfs::identity(&e)).ok();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if job.cancelled() {
            break;
        }
        let rel_of = |p: &Path| p.strip_prefix(root).unwrap_or(p).to_path_buf();
        let list = match std::fs::read_dir(&dir) {
            Ok(l) => l,
            Err(e) if dir == root => return Err(e),
            Err(e) => {
                out.kept.push(Kept { rel: rel_of(&dir), size: 0, reason: winfs::explain(&e), is_dir: true });
                continue;
            }
        };
        let mut names = vec![];
        for item in list {
            names.push(item?);
        }
        let folders: std::collections::HashSet<String> = names
            .iter()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name().to_string_lossy().to_lowercase())
            .collect();
        for item in names {
            let path = item.path();
            let rel = rel_of(&path);
            let is_dir = item.file_type().is_ok_and(|t| t.is_dir());
            let ident = match winfs::identity(&path) {
                Ok(i) => i,
                Err(e) => {
                    out.kept.push(Kept { rel, size: 0, reason: winfs::explain(&e), is_dir });
                    continue;
                }
            };
            let mut keep = |reason: &str| {
                out.kept.push(Kept { rel: rel.clone(), size: if is_dir { 0 } else { ident.size }, reason: reason.into(), is_dir })
            };
            let name = item.file_name().to_string_lossy().into_owned();
            let low = name.to_lowercase();
            if ident.attributes & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 || name.starts_with('.') {
                keep("Oculto o del sistema");
            } else if own.as_ref().is_some_and(|o| o.same_file(&ident)) {
                keep("Es ReFile, que está en marcha");
            } else if item.file_type().is_ok_and(|t| t.is_symlink()) {
                keep("Es un enlace");
            } else if ident.is_dir() {
                if crate::checkpoint::is_ours(&item.file_name()) {
                    keep("Copias de seguridad de ReFile");
                } else if !recursive {
                    keep("Carpeta: no se mira dentro");
                } else if let Some(m) = guard::block_marker(&path) {
                    keep(&format!("Proyecto o programa (contiene {m}): se deja entero"));
                } else {
                    pending.push(path);
                }
            } else {
                let (stem, ext) = low.rsplit_once('.').unwrap_or((&low, ""));
                let page = |s: &str| folders.contains(&format!("{stem}{s}"));
                if in_cloud(ident.attributes) {
                    keep("Está solo en la nube");
                } else if is_partial(&low) {
                    keep("Temporal o descarga a medias");
                } else if matches!(ext, "htm" | "html") && (page("_files") || page("_archivos") || page(".files")) {
                    keep("Página web guardada junto a su carpeta");
                } else {
                    let ext = ext.to_string();
                    out.files.push(Entry { path, rel, name, ext, ident });
                }
            }
        }
        (job.progress)("Mirando carpetas", out.files.len() as u64, 0);
    }
    out.files.sort_by(|a, b| a.rel.cmp(&b.rel));
    out.kept.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}
