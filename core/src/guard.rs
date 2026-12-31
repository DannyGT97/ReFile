//! Carpetas en las que ReFile se niega a trabajar.

use crate::checkpoint::is_ours;
use crate::winfs;
use std::path::{Path, PathBuf};

/// Carpetas que son un proyecto o un programa: se mueven enteras o no se tocan.
const MARKERS: &[&str] = &[
    ".git", ".hg", ".svn", ".obsidian", ".venv", "node_modules", "package.json", "cargo.toml", "pyproject.toml",
    "requirements.txt", "go.mod", "pom.xml", "build.gradle", "build.gradle.kts", "cmakelists.txt", "makefile",
    "composer.json", "gemfile", "index.html", "dockerfile",
];
const MARKER_EXTS: &[&str] = &["sln", "slnx", "csproj", "vcxproj", "uproject", "xcodeproj", "dll", "aep", "prproj", "drp"];

/// Señales que valen para todo lo que cuelga de la carpeta. Un `.dll` suelto, en cambio, no convierte
/// en programa las carpetas vecinas.
const STRONG: &[&str] = &[".git", ".hg", ".svn", ".obsidian", "package.json", "cargo.toml", "pyproject.toml", "go.mod", "pom.xml"];

/// Nombre del archivo que delata que `dir` es un bloque que no hay que desmontar.
pub fn block_marker(dir: &Path) -> Option<String> {
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| marks_block(n))
}

pub fn marks_block(name: &str) -> bool {
    let low = name.to_lowercase();
    let ext = low.rsplit_once('.').map(|x| x.1).unwrap_or("");
    MARKERS.contains(&low.as_str()) || MARKER_EXTS.contains(&ext)
}

pub fn key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
    s.trim_end_matches('\\').to_string()
}

/// `a` es `b` o está dentro de `b`.
pub fn within(a: &Path, b: &Path) -> bool {
    let (a, b) = (key(a), key(b));
    a == b || a.strip_prefix(&b).is_some_and(|r| r.starts_with('\\'))
}

pub struct Guard {
    /// Ni estas carpetas ni nada de dentro.
    pub trees: Vec<PathBuf>,
    /// Solo la carpeta en sí: dentro sí se puede.
    pub exact: Vec<PathBuf>,
    /// Escritorio, Descargas…: un `package.json` suelto ahí no las convierte en proyecto.
    pub inboxes: Vec<PathBuf>,
}

impl Guard {
    pub fn system(data_dir: &Path) -> Self {
        let env = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
        let trees = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "APPDATA", "LOCALAPPDATA"]
            .iter()
            .filter_map(|k| env(k))
            .chain([data_dir.to_path_buf()])
            .collect();
        let mut exact: Vec<PathBuf> = env("USERPROFILE").into_iter().collect();
        exact.extend(exact.first().and_then(|h| h.parent()).map(Path::to_path_buf));
        exact.extend(env("SystemDrive").or_else(|| std::env::var("SystemDrive").ok().map(|d| PathBuf::from(d + "\\"))));
        let inboxes = [
            dirs::desktop_dir(), dirs::download_dir(), dirs::document_dir(), dirs::picture_dir(), dirs::video_dir(), dirs::audio_dir(),
        ];
        Guard { trees, exact, inboxes: inboxes.into_iter().flatten().collect() }
    }

    /// Motivo por el que no se puede ordenar `root`, si lo hay.
    pub fn refuse(&self, root: &Path) -> Option<String> {
        if !root.is_absolute() {
            return Some("La ruta no es absoluta".into());
        }
        if root.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            return Some("La ruta contiene «..»".into());
        }
        match winfs::identity(root) {
            Err(e) => return Some(winfs::explain(&e)),
            Ok(i) if !i.is_dir() => return Some("No es una carpeta".into()),
            // Las carpetas de OneDrive también son puntos de análisis; solo se descartan los enlaces.
            Ok(i) if i.is_reparse() && std::fs::symlink_metadata(root).is_ok_and(|m| m.is_symlink()) => {
                return Some("Es un enlace a otra carpeta: abre la original".into());
            }
            Ok(_) => {}
        }
        if root.iter().any(is_ours) {
            return Some("Aquí guarda ReFile tus copias y su cuarentena".into());
        }
        if let Some(t) = self.trees.iter().find(|t| within(root, t)) {
            return Some(format!("{} es de Windows o de tus programas", t.display()));
        }
        if self.exact.iter().any(|t| key(t) == key(root)) {
            return Some("Aquí hay archivos de los que dependen Windows y tus programas. Elige una carpeta de dentro".into());
        }
        match winfs::drive_letter(root).and_then(winfs::volume) {
            None => return Some("Solo se pueden ordenar discos con letra".into()),
            Some(v) if v.remote || v.filesystem != "NTFS" => {
                return Some(format!("El disco {}: no es NTFS local, y sin eso no se puede garantizar la vuelta atrás", v.letter));
            }
            Some(_) => {}
        }
        for dir in root.ancestors() {
            if self.inboxes.iter().any(|i| key(i) == key(dir)) || dir.parent().is_none() {
                break;
            }
            let marker = if dir == root {
                block_marker(dir)
            } else {
                STRONG.iter().find(|m| dir.join(m).exists()).map(|m| m.to_string())
            };
            if let Some(m) = marker {
                return Some(format!("{} parece un proyecto o un programa (contiene {m}); ordenarlo lo rompería", dir.display()));
            }
        }
        None
    }
}
