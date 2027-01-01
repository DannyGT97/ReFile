//! Qué ocupa espacio: tamaños de todas las carpetas que cuelgan de una.

use crate::{Job, scan, transfer};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Familias de archivos, en el orden de la leyenda. La última es la de lo que no se reconoce.
pub const FAMILIES: [&str; 9] = ["datos", "imagen", "audio", "doc", "video", "codigo", "zip", "app", "otro"];
type Mix = [u64; FAMILIES.len()];

/// Familia de una extensión en minúsculas. La lista sale de mirar qué ocupa de verdad en discos llenos.
fn family(ext: &str) -> usize {
    match ext {
        // Datos de juegos y programas, bases de datos y modelos de IA
        "pak" | "archive" | "ucas" | "utoc" | "iwd" | "iwi" | "ff" | "vpk" | "wad" | "rpf" | "bundle" | "assets" | "ress" | "resource" | "unity3d" | "body" | "flexpack" | "mca" | "mcr"
        | "mcworld" | "mcpack" | "nvph" | "pck" | "gbf" | "afs" | "gcf" | "bsp" | "forge" | "psarc" | "big" | "esm" | "esp" | "ba2" | "bsa" | "sav" | "p2s" | "kh2patch" | "map" | "bin" | "dat"
        | "data" | "db" | "db3" | "sqlite" | "sqlite3" | "ldb" | "sst" | "mdb" | "accdb" | "cache" | "dxcache" | "snapshot" | "pack" | "idx" | "gguf" | "ggml" | "safetensors" | "onnx" | "ckpt"
        | "pt" | "pth" | "npy" | "npz" | "h5" | "parquet" | "jsonl" | "dmp" | "etl" | "omt" => 0,
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "avif" | "tif" | "tiff" | "svg" | "psd" | "psb" | "ico" | "dds" | "tga" | "ppm" | "pgm" | "exr" | "hdr" | "raw" | "cr2"
        | "cr3" | "nef" | "arw" | "dng" | "kra" | "xcf" | "ai" => 1,
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" | "opus" | "wma" | "mid" | "aif" | "aiff" | "bank" | "bnk" | "wem" | "fsb" | "adx" | "flp" | "als" | "nki" | "nkx" => 2,
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "epub" | "ppt" | "pptx" | "odp" | "xls" | "xlsx" | "xlsm" | "ods" | "csv" | "tsv" | "log" => 3,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "m2ts" | "vob" | "flv" | "bik" | "bk2" | "usm" => 4,
        // Código y lo que deja al compilar
        "js" | "mjs" | "jsx" | "ts" | "tsx" | "json" | "xml" | "yaml" | "yml" | "html" | "htm" | "css" | "scss" | "py" | "pyc" | "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "java" | "class"
        | "go" | "php" | "rb" | "sh" | "sql" | "ipynb" | "toml" | "ini" | "lua" | "kt" | "swift" | "o" | "obj" | "a" | "lib" | "pdb" | "ilk" | "pch" | "rlib" | "rmeta" | "tlog" | "ipch" => 5,
        "zip" | "rar" | "7z" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "tar" | "cab" | "iso" | "img" | "vhd" | "vhdx" | "vmdk" | "vdi" | "qcow2" | "rvz" | "wim" | "esd" | "backup" | "bak" | "cbz" | "cbr" => 6,
        "exe" | "dll" | "sys" | "msi" | "msp" | "msix" | "appx" | "appxbundle" | "msixbundle" | "vsix" | "jar" | "apk" | "aab" | "so" | "pyd" | "node" | "ocx" | "drv" | "bat" | "cmd" | "ps1" | "mui" | "xpi" | "crx" => 7,
        _ => FAMILIES.len() - 1,
    }
}

fn ext_of(name: &str) -> String {
    name.to_lowercase().rsplit_once('.').map_or(String::new(), |x| x.1.to_string())
}

struct Node {
    name: Box<str>,
    parent: u32,
    children: Vec<u32>,
    /// Con todo lo de dentro.
    bytes: u64,
    files: u64,
    /// Bytes de cada familia, también con todo lo de dentro.
    mix: Mix,
}

#[derive(Clone, Serialize)]
pub struct Kind {
    pub ext: String,
    pub family: &'static str,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Clone, Serialize)]
pub struct Big {
    pub path: PathBuf,
    pub bytes: u64,
}

pub struct Usage {
    pub root: PathBuf,
    nodes: Vec<Node>,
    pub kinds: Vec<Kind>,
    pub biggest: Vec<Big>,
    /// Carpetas que Windows no deja leer.
    pub denied: u64,
}

#[derive(Serialize)]
pub struct Part {
    /// Sin número es un archivo suelto.
    pub id: Option<u32>,
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub files: u64,
    /// Familia de un archivo; en una carpeta, la que más ocupa.
    pub family: &'static str,
    /// Lo que suma cada familia, de mayor a menor.
    pub mix: Vec<(&'static str, u64)>,
    /// Lo más grande de dentro, para dibujarlo en el mapa.
    pub inner: Vec<Part>,
}

#[derive(Serialize)]
pub struct View {
    pub id: u32,
    pub path: PathBuf,
    pub bytes: u64,
    pub files: u64,
    /// De la raíz hasta aquí.
    pub trail: Vec<(PathBuf, String)>,
    pub parts: Vec<Part>,
    pub mix: Vec<(&'static str, u64)>,
    /// Lo que no cabe en la lista: cuántos y cuánto suman.
    pub rest: (u64, u64),
}

const TOP: usize = 200;

#[derive(Default)]
struct Queue {
    dirs: Vec<(u32, PathBuf)>,
    busy: usize,
}

#[derive(Default)]
struct Tally {
    kinds: HashMap<String, (u64, u64)>,
    big: BinaryHeap<Reverse<(u64, PathBuf)>>,
    denied: u64,
}

impl Usage {
    pub fn measure(root: &Path, job: &Job) -> Result<Usage, String> {
        std::fs::read_dir(root).map_err(|e| crate::winfs::explain(&e))?;
        let node = |name: &str, parent| Node { name: name.into(), parent, children: vec![], bytes: 0, files: 0, mix: [0; FAMILIES.len()] };
        let nodes = Mutex::new(vec![node(&root.to_string_lossy(), 0)]);
        let queue = (Mutex::new(Queue { dirs: vec![(0, root.to_path_buf())], busy: 0 }), Condvar::new());
        let tally = Mutex::new(Tally::default());
        let slow = crate::winfs::drive_letter(root).is_some_and(crate::winfs::seeks);
        let crew: Vec<()> = vec![(); if slow { 2 } else { transfer::workers(false) }];
        transfer::parallel(&crew, crew.len(), |()| {
            let mut mine = Tally::default();
            loop {
                let (id, dir) = {
                    let mut q = queue.0.lock().unwrap();
                    loop {
                        if job.cancelled() {
                            q.dirs.clear();
                        }
                        if let Some(d) = q.dirs.pop() {
                            q.busy += 1;
                            break d;
                        }
                        if q.busy == 0 {
                            queue.1.notify_all();
                            drop(q);
                            merge(&tally, mine);
                            return;
                        }
                        q = queue.1.wait(q).unwrap();
                    }
                };
                let (mut dirs, mut bytes, mut files, mut mix) = (vec![], 0, 0, [0; FAMILIES.len()]);
                match std::fs::read_dir(&dir) {
                    Err(_) => mine.denied += 1,
                    Ok(list) => for e in list.flatten() {
                        let Ok(m) = e.metadata() else { continue };
                        if m.is_symlink() {
                            continue; // un enlace no ocupa lo que ocupa su destino
                        }
                        if m.is_dir() {
                            dirs.push((e.file_name().to_string_lossy().into_owned(), e.path()));
                            continue;
                        }
                        files += 1;
                        // Lo que solo está en la nube no ocupa disco.
                        let size = if scan::in_cloud(m.file_attributes()) { 0 } else { m.len() };
                        bytes += size;
                        let name = e.file_name().to_string_lossy().to_lowercase();
                        let ext = name.rsplit_once('.').map_or("", |x| x.1);
                        mix[family(ext)] += size;
                        let k = mine.kinds.entry(if ext.len() > 12 { String::new() } else { ext.into() }).or_default();
                        (k.0, k.1) = (k.0 + size, k.1 + 1);
                        if mine.big.len() < TOP || mine.big.peek().is_some_and(|b| size > b.0.0) {
                            mine.big.push(Reverse((size, e.path())));
                            if mine.big.len() > TOP {
                                mine.big.pop();
                            }
                        }
                    },
                }
                let first = {
                    let mut n = nodes.lock().unwrap();
                    let first = n.len() as u32;
                    n.extend(dirs.iter().map(|d| node(&d.0, id)));
                    let end = n.len() as u32;
                    let me = &mut n[id as usize];
                    (me.bytes, me.files, me.mix, me.children) = (bytes, files, mix, (first..end).collect());
                    first
                };
                let mut q = queue.0.lock().unwrap();
                q.busy -= 1;
                q.dirs.extend(dirs.into_iter().enumerate().map(|(i, d)| (first + i as u32, d.1)));
                queue.1.notify_all();
                drop(q);
                if id % 64 == 0 {
                    (job.progress)("Midiendo carpetas", nodes.lock().unwrap().len() as u64, 0);
                }
            }
        });
        if job.cancelled() {
            return Err("Cancelado".into());
        }
        let mut nodes = nodes.into_inner().unwrap();
        // Un hijo siempre va después de su padre: de atrás adelante, cada uno suma ya completo.
        for i in (1..nodes.len()).rev() {
            let (b, f, m, p) = (nodes[i].bytes, nodes[i].files, nodes[i].mix, nodes[i].parent as usize);
            nodes[p].bytes += b;
            nodes[p].files += f;
            nodes[p].mix.iter_mut().zip(m).for_each(|(a, b)| *a += b);
        }
        let t = tally.into_inner().unwrap();
        let mut kinds: Vec<Kind> = t.kinds.into_iter().map(|(ext, (bytes, files))| Kind { family: FAMILIES[family(&ext)], ext, bytes, files }).collect();
        kinds.sort_by_key(|k| Reverse(k.bytes));
        let mut biggest: Vec<Big> = t.big.into_iter().map(|Reverse((bytes, path))| Big { path, bytes }).collect();
        biggest.sort_by_key(|b| Reverse(b.bytes));
        Ok(Usage { root: root.to_path_buf(), nodes, kinds, biggest, denied: t.denied })
    }

    fn path(&self, id: u32) -> PathBuf {
        self.trail(id).iter().skip(1).fold(self.root.clone(), |p, (_, n)| p.join(n))
    }

    fn trail(&self, mut id: u32) -> Vec<(u32, String)> {
        let mut out = vec![];
        loop {
            let n = &self.nodes[id as usize];
            out.push((id, n.name.to_string()));
            if id == 0 {
                out.reverse();
                return out;
            }
            id = n.parent;
        }
    }

    /// Carpeta medida en esa ruta. Si ya no está, la más cercana por encima.
    pub fn find(&self, path: &Path) -> u32 {
        let mut at = 0u32;
        for part in path.strip_prefix(&self.root).into_iter().flat_map(|r| r.components()) {
            let name = part.as_os_str().to_string_lossy();
            match self.nodes[at as usize].children.iter().find(|c| *self.nodes[**c as usize].name == *name) {
                Some(c) => at = *c,
                None => break,
            }
        }
        at
    }

    /// Repasa una carpeta sin medirla otra vez: quita lo que haya desaparecido y actualiza sus archivos
    /// sueltos. Dice si algo ha cambiado.
    pub fn prune(&mut self, id: u32) -> bool {
        let path = self.path(id);
        let gone: Vec<PathBuf> = self.nodes[id as usize].children.iter().map(|c| path.join(&*self.nodes[*c as usize].name)).filter(|p| !p.exists()).collect();
        for g in &gone {
            self.forget(g, 0);
        }
        let Ok(list) = std::fs::read_dir(&path) else { return !gone.is_empty() };
        let (mut bytes, mut files, mut mix) = (0u64, 0u64, [0u64; FAMILIES.len()]);
        for (name, m) in list.flatten().filter_map(|e| Some((e.file_name(), e.metadata().ok()?))).filter(|(_, m)| m.is_file()) {
            let size = if scan::in_cloud(m.file_attributes()) { 0 } else { m.len() };
            bytes += size;
            files += 1;
            mix[family(&ext_of(&name.to_string_lossy()))] += size;
        }
        // Lo que era suyo antes: su total menos el de sus subcarpetas.
        let mut old = (self.nodes[id as usize].bytes, self.nodes[id as usize].files, self.nodes[id as usize].mix);
        for c in self.nodes[id as usize].children.clone() {
            let k = &self.nodes[c as usize];
            old.0 = old.0.saturating_sub(k.bytes);
            old.1 = old.1.saturating_sub(k.files);
            old.2.iter_mut().zip(k.mix).for_each(|(a, b)| *a = a.saturating_sub(b));
        }
        if old == (bytes, files, mix) {
            return !gone.is_empty();
        }
        for (i, _) in self.trail(id) {
            let n = &mut self.nodes[i as usize];
            n.bytes = n.bytes.saturating_sub(old.0) + bytes;
            n.files = n.files.saturating_sub(old.1) + files;
            n.mix.iter_mut().zip(old.2).zip(mix).for_each(|((a, o), m)| *a = a.saturating_sub(o) + m);
        }
        true
    }

    pub fn total(&self) -> u64 {
        self.nodes[0].bytes
    }

    /// Lo que hay en una carpeta, de mayor a menor, y lo de dentro de sus carpetas grandes hasta `depth` niveles.
    /// `left` limita cuántas se leen en total: con menos del 0,3 % de `whole` no se distinguirían en el mapa.
    fn parts(&self, id: u32, path: &Path, depth: u32, whole: u64, left: &mut u32) -> Vec<Part> {
        let mut parts: Vec<Part> = self.nodes[id as usize].children.iter().map(|c| {
            let k = &self.nodes[*c as usize];
            let mix = mixed(&k.mix);
            Part { id: Some(*c), name: k.name.to_string(), path: path.join(&*k.name), bytes: k.bytes, files: k.files, family: mix.first().map_or("otro", |m| m.0), mix, inner: vec![] }
        }).collect();
        // Los archivos sueltos no se guardan: se leen al mirar la carpeta.
        parts.extend(std::fs::read_dir(path).into_iter().flatten().flatten().filter_map(|e| {
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            let bytes = if scan::in_cloud(m.file_attributes()) { 0 } else { m.len() };
            let name = e.file_name().to_string_lossy().into_owned();
            Some(Part { id: None, family: FAMILIES[family(&ext_of(&name))], name, path: e.path(), bytes, files: 1, mix: vec![], inner: vec![] })
        }));
        parts.sort_by_key(|p| Reverse(p.bytes));
        if depth > 0 {
            for p in parts.iter_mut().filter(|p| p.bytes > whole / 300) {
                if let Some(id) = p.id && *left > 0 {
                    *left -= 1;
                    p.inner = self.parts(id, &p.path, depth - 1, whole, left);
                    p.inner.truncate(80);
                }
            }
        }
        parts
    }

    pub fn view(&self, id: u32) -> Option<View> {
        let n = self.nodes.get(id as usize)?;
        let path = self.path(id);
        let mut parts = self.parts(id, &path, 6, n.bytes, &mut 400);
        let rest = parts.iter().skip(TOP).fold((0, 0), |r, p| (r.0 + 1, r.1 + p.bytes));
        parts.truncate(TOP);
        Some(View { id, path, bytes: n.bytes, files: n.files, trail: self.trail(id).into_iter().map(|(i, name)| (self.path(i), name)).collect(), parts, mix: mixed(&n.mix), rest })
    }

    /// Descuenta algo que se acaba de mandar a la papelera.
    pub fn forget(&mut self, path: &Path, bytes: u64) {
        self.biggest.retain(|b| !crate::guard::within(&b.path, path));
        let Ok(rel) = path.strip_prefix(&self.root) else { return };
        let mut at = 0u32;
        let mut trail = vec![0u32];
        for part in rel.components() {
            let name = part.as_os_str().to_string_lossy();
            match self.nodes[at as usize].children.iter().find(|c| *self.nodes[**c as usize].name == *name) {
                Some(c) => { at = *c; trail.push(at); }
                None => break,
            }
        }
        let whole = trail.len() == rel.components().count() + 1;
        let (bytes, files, mix) = if whole {
            let n = &self.nodes[at as usize];
            (n.bytes, n.files, n.mix)
        } else {
            let mut m = [0; FAMILIES.len()];
            m[family(&ext_of(&path.to_string_lossy()))] = bytes;
            (bytes, 1, m)
        };
        if whole && let [.., parent, me] = trail[..] {
            self.nodes[parent as usize].children.retain(|c| *c != me);
            trail.pop();
        }
        for t in trail {
            let n = &mut self.nodes[t as usize];
            (n.bytes, n.files) = (n.bytes.saturating_sub(bytes), n.files.saturating_sub(files));
            n.mix.iter_mut().zip(mix).for_each(|(a, b)| *a = a.saturating_sub(b));
        }
    }
}

fn mixed(m: &Mix) -> Vec<(&'static str, u64)> {
    let mut v: Vec<_> = FAMILIES.into_iter().zip(*m).filter(|x| x.1 > 0).collect();
    v.sort_by_key(|x| Reverse(x.1));
    v
}

fn merge(all: &Mutex<Tally>, mine: Tally) {
    let mut t = all.lock().unwrap();
    t.denied += mine.denied;
    for (k, v) in mine.kinds {
        let e = t.kinds.entry(k).or_default();
        (e.0, e.1) = (e.0 + v.0, e.1 + v.1);
    }
    t.big.extend(mine.big);
    while t.big.len() > TOP {
        t.big.pop();
    }
}

/// Archivos idénticos byte a byte.
#[derive(Clone, Debug, Serialize)]
pub struct Same {
    pub bytes: u64,
    /// El más antiguo primero: es el que se propone conservar.
    pub paths: Vec<PathBuf>,
}

#[derive(Serialize)]
pub struct Repeated {
    pub groups: Vec<Same>,
    /// Proyectos, programas y carpetas protegidas en los que no se ha mirado.
    pub skipped: u64,
}

/// Por debajo de esto no compensa: serían miles de grupos para ahorrar casi nada.
const WORTH: u64 = 64 << 10;

/// Busca repetidos sin entrar en `off` ni en proyectos o programas: ahí cada copia hace falta en su sitio.
pub fn repeated(root: &Path, off: &[PathBuf], job: &Job) -> Result<Repeated, String> {
    let mut by_size: HashMap<u64, Vec<(PathBuf, crate::winfs::Identity)>> = HashMap::new();
    let (mut pending, mut skipped, mut seen) = (vec![root.to_path_buf()], 0u64, 0u64);
    while let Some(dir) = pending.pop() {
        if job.cancelled() {
            return Err("Cancelado".into());
        }
        let list: Vec<_> = match std::fs::read_dir(&dir) {
            Ok(l) => l.flatten().collect(),
            Err(e) if dir == root => return Err(crate::winfs::explain(&e)),
            Err(_) => continue,
        };
        if off.iter().any(|o| crate::guard::within(&dir, o)) || (dir != root && list.iter().any(|e| crate::guard::marks_block(&e.file_name().to_string_lossy()))) {
            skipped += 1;
            continue;
        }
        for e in list {
            let Ok(m) = e.metadata() else { continue };
            let hidden = m.file_attributes() & 0x6 != 0 || e.file_name().to_string_lossy().starts_with('.');
            if m.is_symlink() || hidden {
                continue;
            }
            if m.is_dir() {
                pending.push(e.path());
            } else if m.len() >= WORTH && !scan::in_cloud(m.file_attributes()) && let Ok(id) = crate::winfs::identity(&e.path()) {
                let same = by_size.entry(m.len()).or_default();
                // Dos nombres del mismo archivo (enlace duro) no son una copia.
                if !same.iter().any(|s| s.1.same_file(&id)) {
                    same.push((e.path(), id));
                }
            }
        }
        seen += 1;
        (job.progress)("Mirando carpetas", seen, 0);
    }
    by_size.retain(|_, v| v.len() > 1);
    let slow = crate::winfs::drive_letter(root).is_some_and(crate::winfs::seeks);
    let threads = transfer::workers(slow).min(8);
    // Primero el principio de cada uno, que descarta casi todos sin leerlos enteros.
    let split = |groups: Vec<(u64, Vec<(PathBuf, crate::winfs::Identity)>)>, whole: bool| {
        let work: Vec<_> = groups.into_iter().enumerate().flat_map(|(g, (size, v))| v.into_iter().map(move |f| (g, size, f))).collect();
        let total: u64 = work.iter().map(|w| if whole { w.1 } else { 1 }).sum();
        let done = std::sync::atomic::AtomicU64::new(0);
        let out: Mutex<HashMap<(usize, u64, [u8; 32]), Vec<(PathBuf, crate::winfs::Identity)>>> = Mutex::default();
        transfer::parallel(&work, threads, |(g, size, f)| {
            if job.cancelled() {
                return;
            }
            let hash = if whole { crate::plan::hash_file(&f.0) } else { hash_start(&f.0) };
            if let Ok(h) = hash {
                out.lock().unwrap().entry((*g, *size, *h.as_bytes())).or_default().push(f.clone());
            }
            let d = done.fetch_add(if whole { *size } else { 1 }, std::sync::atomic::Ordering::Relaxed) + if whole { *size } else { 1 };
            (job.progress)(if whole { "Comparando contenidos" } else { "Descartando distintos" }, d, total);
        });
        out.into_inner().unwrap().into_iter().filter(|(_, v)| v.len() > 1).map(|((_, s, _), v)| (s, v)).collect::<Vec<_>>()
    };
    let close = split(by_size.into_iter().collect(), false);
    let mut groups: Vec<Same> = split(close, true).into_iter().map(|(bytes, mut v)| {
        v.sort_by_key(|(p, i)| (i.mtime, p.as_os_str().len(), p.clone()));
        Same { bytes, paths: v.into_iter().map(|x| x.0).collect() }
    }).collect();
    if job.cancelled() {
        return Err("Cancelado".into());
    }
    groups.sort_by_key(|g| Reverse(g.bytes * (g.paths.len() as u64 - 1)));
    Ok(Repeated { groups, skipped })
}

fn hash_start(path: &Path) -> std::io::Result<blake3::Hash> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(path)?.take(WORTH).read_to_end(&mut b)?;
    Ok(blake3::hash(&b))
}

/// Última comprobación antes de retirar copias: la que se queda existe y es idéntica a cada una.
pub fn spare(keep: &Path, extra: &[PathBuf]) -> Result<(), String> {
    let id = |p: &Path| crate::winfs::identity(p).map_err(|e| format!("{}: {}", p.display(), crate::winfs::explain(&e)));
    let hash = |p: &Path| crate::plan::hash_file(p).map_err(|e| format!("{}: {}", p.display(), crate::winfs::explain(&e)));
    let (mine, h) = (id(keep)?, hash(keep)?);
    for e in extra {
        if id(e)?.same_file(&mine) {
            return Err(format!("{} es el mismo archivo que se quiere conservar", e.display()));
        }
        if hash(e)? != h {
            return Err(format!("{} ya no es idéntico a {}", e.display(), keep.display()));
        }
    }
    Ok(())
}

/// Decide cuándo hay que medir otra vez, mirando el espacio libre del disco.
pub struct Pulse {
    /// Libre al medir y en la última mirada.
    at_measure: u64,
    last: u64,
    /// Desde cuándo se nota un cambio sin que el disco se calme.
    restless: Option<Instant>,
    pub took: Duration,
    pub when: Instant,
}

impl Pulse {
    pub fn new(free: u64, took: Duration, now: Instant) -> Self {
        Pulse { at_measure: free, last: free, restless: None, took, when: now }
    }

    /// `true` cuando el espacio ha cambiado lo bastante para notarse en `total` y ya se ha calmado:
    /// medir a mitad de una desinstalación daría un resultado viejo nada más acabar. Pero si algo escribe
    /// sin parar (compilar, descargar) no se espera para siempre: lo borrado seguiría a la vista.
    pub fn due(&mut self, free: u64, total: u64, now: Instant) -> bool {
        let step = (total / 2000).clamp(64 << 10, 128 << 20);
        let calm = free.abs_diff(self.last) < step / 2;
        self.last = free;
        // Como mucho una sexta parte del tiempo midiendo.
        if free.abs_diff(self.at_measure) < step {
            self.restless = None;
            return false;
        }
        let since = *self.restless.get_or_insert(now);
        (calm || now.duration_since(since) >= Duration::from_secs(12)) && now.duration_since(self.when) >= (self.took * 5).max(Duration::from_secs(3))
    }
}
