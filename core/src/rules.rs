//! Reglas locales, propias de cada carpeta: gana la primera que coincide.

use crate::guard::key;
use crate::scan::Entry;
use crate::winfs::filetime_ms;
use chrono::{DateTime, Datelike, Local};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Subcarpeta relativa a la raíz. Admite {año}, {mes} y {ext}.
    Move { folder: String },
    Quarantine,
    Keep,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    pub enabled: bool,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub name_contains: Vec<String>,
    #[serde(default)]
    pub min_age_days: Option<u32>,
    #[serde(default)]
    pub min_size_mb: Option<u32>,
    pub action: Action,
}

impl Rule {
    pub fn matches(&self, e: &Entry, now: DateTime<Local>) -> bool {
        let name = e.name.to_lowercase();
        self.enabled
            && (self.extensions.is_empty() || self.extensions.contains(&e.ext))
            && (self.name_contains.is_empty() || self.name_contains.iter().any(|t| name.contains(&t.to_lowercase())))
            && self.min_age_days.is_none_or(|d| (now - when(e)).num_days() >= d as i64)
            && self.min_size_mb.is_none_or(|m| e.ident.size >= m as u64 * 1_048_576)
    }

    /// Normaliza lo que escribe el usuario y rechaza lo peligroso.
    pub fn check(&mut self) -> Result<(), String> {
        let clean = |v: &mut Vec<String>, dots: bool| {
            *v = v
                .iter()
                .map(|s| s.trim().to_lowercase())
                .map(|s| if dots { s.trim_start_matches(['*', '.']).to_string() } else { s })
                .filter(|s| !s.is_empty())
                .collect();
        };
        clean(&mut self.extensions, true);
        clean(&mut self.name_contains, false);
        self.name = self.name.trim().to_string();
        let err = |m: &str| Err(format!("Regla «{}»: {m}", self.name));
        if self.name.is_empty() {
            return Err("Hay una regla sin nombre".into());
        }
        if self.extensions.is_empty() && self.name_contains.is_empty() && self.min_age_days.is_none() && self.min_size_mb.is_none() {
            return err("sin condiciones afectaría a todos los archivos. Añade al menos una");
        }
        if let Action::Move { folder } = &mut self.action {
            let parts: Vec<String> =
                folder.split(['/', '\\']).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
            if parts.is_empty() {
                return err("falta la carpeta de destino");
            }
            if let Some(bad) = parts.iter().find(|p| !valid_name(p)) {
                return err(&format!("«{bad}» no sirve como nombre de carpeta"));
            }
            *folder = parts.join("/");
        }
        Ok(())
    }
}

pub fn valid_name(p: &str) -> bool {
    let base = p.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let port = base.strip_prefix("COM").or(base.strip_prefix("LPT")).unwrap_or_default();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (port.chars().count() == 1 && port.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)));
    !device && !p.ends_with(['.', ' ']) && !p.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

fn when(e: &Entry) -> DateTime<Local> {
    DateTime::from_timestamp_millis(filetime_ms(e.ident.mtime)).unwrap_or_default().with_timezone(&Local)
}

/// Subcarpeta concreta para un archivo.
pub fn expand(folder: &str, e: &Entry) -> PathBuf {
    let d = when(e);
    let ext = if e.ext.is_empty() || !valid_name(&e.ext) { crate::lang::pick("sin extensión", "no extension").into() } else { e.ext.to_uppercase() };
    folder
        .split('/')
        .map(|p| {
            let (year, month) = (d.year().to_string(), format!("{:02}", d.month()));
            p.replace("{año}", &year).replace("{year}", &year).replace("{mes}", &month).replace("{month}", &month).replace("{ext}", &ext)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FolderRules {
    pub path: PathBuf,
    /// Ordenar sin preguntar lo nuevo que llegue.
    #[serde(default)]
    pub auto: bool,
    pub rules: Vec<Rule>,
}

/// Todas las reglas: las de cada carpeta y las de «Cualquier otra carpeta».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuleBook {
    pub version: u32,
    pub folders: Vec<FolderRules>,
    pub others: Vec<Rule>,
}

impl RuleBook {
    /// De inicio, cada una de `folders` tiene las suyas.
    pub fn new(folders: impl IntoIterator<Item = PathBuf>, others: Vec<Rule>) -> Self {
        let folders = folders.into_iter().map(|path| FolderRules { path, auto: false, rules: defaults() }).collect();
        RuleBook { version: 2, folders, others }
    }

    /// La versión 1 era una lista única: pasa a ser la de «Cualquier otra carpeta».
    pub fn parse(json: &[u8], folders: impl IntoIterator<Item = PathBuf>) -> Result<Self, String> {
        serde_json::from_slice::<RuleBook>(json)
            .or_else(|e| serde_json::from_slice::<Vec<Rule>>(json).map(|old| RuleBook::new(folders, old)).map_err(|_| e))
            .map_err(|e| e.to_string())
    }

    /// Reglas para ordenar `root` y si son propias. Las de una carpeta no pasan a sus subcarpetas.
    pub fn for_root(&self, root: &Path) -> (&[Rule], bool) {
        match self.folders.iter().find(|f| key(&f.path) == key(root)) {
            Some(f) => (&f.rules, true),
            None => (&self.others, false),
        }
    }

    pub fn check(&mut self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for f in &mut self.folders {
            let name = f.path.file_name().unwrap_or(f.path.as_os_str()).to_string_lossy().into_owned();
            if !f.path.is_absolute() || !seen.insert(key(&f.path)) {
                return Err(format!("{name} está repetida o su ruta no vale"));
            }
            f.rules.iter_mut().try_for_each(Rule::check).map_err(|e| format!("{name}. {e}"))?;
        }
        self.others.iter_mut().try_for_each(Rule::check).map_err(|e| format!("Cualquier otra carpeta. {e}"))
    }
}

/// Las de fábrica, en el idioma del programa: sus carpetas se crean en el disco con ese nombre.
pub fn defaults() -> Vec<Rule> {
    use crate::lang::pick;
    let list = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    let to = |f: &str| Action::Move { folder: f.into() };
    let rule = |name: &str, exts: &str, action: Action| Rule {
        name: name.into(), enabled: true, extensions: list(exts), name_contains: vec![], min_age_days: None, min_size_mb: None, action,
    };
    let images = "jpg jpeg png gif webp bmp heic heif avif tif tiff";
    let installers = "exe msi msix msixbundle appx appinstaller";
    let mut old = rule(pick("Instaladores de hace más de 6 meses", "Installers older than 6 months"), installers, Action::Quarantine);
    old.enabled = false;
    old.min_age_days = Some(180);
    let mut shots = rule(pick("Capturas de pantalla", "Screenshots"), images, to(pick("Imágenes/Capturas/{año}", "Pictures/Screenshots/{year}")));
    shots.name_contains = ["captura", "screenshot", "recorte"].map(String::from).to_vec();
    vec![
        rule(pick("Accesos directos", "Shortcuts"), "lnk url website", Action::Keep),
        old,
        rule(pick("Instaladores", "Installers"), installers, to(pick("Instaladores", "Installers"))),
        shots,
        rule(pick("Imágenes", "Pictures"), images, to(pick("Imágenes/{año}", "Pictures/{year}"))),
        rule(pick("Vídeos", "Videos"), "mp4 mkv mov avi webm wmv m4v mpg mpeg", to(pick("Vídeos/{año}", "Videos/{year}"))),
        rule("Audio", "mp3 wav flac m4a aac ogg opus wma mid", to("Audio")),
        rule("PDF", "pdf", to(pick("Documentos/PDF/{año}", "Documents/PDF/{year}"))),
        rule(pick("Textos", "Text documents"), "doc docx odt rtf txt md pages", to(pick("Documentos/Textos", "Documents/Text"))),
        rule(pick("Hojas de cálculo", "Spreadsheets"), "xls xlsx xlsm ods csv tsv numbers", to(pick("Documentos/Hojas de cálculo", "Documents/Spreadsheets"))),
        rule(pick("Presentaciones", "Presentations"), "ppt pptx odp key", to(pick("Documentos/Presentaciones", "Documents/Presentations"))),
        rule(pick("Libros", "Books"), "epub mobi azw azw3 cbr cbz djvu", to(pick("Libros", "Books"))),
        rule(pick("Comprimidos", "Archives"), "zip rar 7z tar gz xz bz2 tgz zst", to(pick("Comprimidos", "Archives"))),
        rule(pick("Imágenes de disco", "Disk images"), "iso img vhd vhdx", to(pick("Imágenes de disco", "Disk images"))),
        rule(pick("Diseño y 3D", "Design and 3D"), "psd ai svg fig xd sketch blend stl obj fbx step stp 3mf dwg dxf eps indd", to(pick("Diseño", "Design"))),
        rule(pick("Fuentes", "Fonts"), "ttf otf woff woff2", to(pick("Fuentes", "Fonts"))),
        rule("Torrents", "torrent", to("Torrents")),
        rule(pick("Código y datos", "Code and data"), "json xml yaml yml sql py js ts html htm css sh ps1 bat ipynb log ini toml", to(pick("Código y datos", "Code and data"))),
    ]
}
