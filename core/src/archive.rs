//! ZIP, 7z, RAR y TAR como si fueran carpetas; crear ZIP y 7z, y cambiar cosas dentro de ellos.
//!
//! Un comprimido viene de fuera: sus rutas, tamaños y nombres no son de fiar. Todo se extrae a una
//! carpeta provisional nuestra y solo al acabar bien pasa a su sitio, sin pisar nada.

use crate::files::Item;
use crate::winfs::{self, explain, free_name, move_no_replace, occupied};
use crate::mark;
use crate::{Job, transfer};
use chrono::{DateTime, Local, NaiveDate, TimeZone};
use rarchive::{Archive, Entry, Error, Sink};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

const KINDS: &[&str] = &["zip", "rar", "7z", "cbz", "cbr", "cb7", "001"];
/// Espacio que se deja libre al extraer.
const MARGIN: u64 = 256 << 20;

const TARS: &[&str] = &[".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tar.zst", ".tzst"];

fn tar_end(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    TARS.iter().copied().find(|t| name.ends_with(t))
}

pub fn is_archive(path: &Path) -> bool {
    path.extension().is_some_and(|e| KINDS.contains(&e.to_string_lossy().to_lowercase().as_str())) || tar_end(path).is_some()
}

/// Nombre para la carpeta donde extraerlo: «copia.part1.rar», «copia.7z.001» y «copia.tar.gz» dan «copia».
pub fn stem(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if let Some(t) = tar_end(file) {
        return name[..name.len() - t.len()].to_string();
    }
    let s = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let s = s.split_once(".part").map_or(s.as_str(), |x| x.0);
    s.trim_end_matches(".7z").trim_end_matches(".zip").to_string()
}

/// `D:\a.zip\dentro\x` → (`D:\a.zip`, `dentro\x`). Nada si la ruta es normal.
pub fn split(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let file = path.ancestors().find(|p| occupied(p))?;
    (is_archive(file) && file.is_file()).then(|| (file.to_path_buf(), path.strip_prefix(file).unwrap_or(Path::new("")).to_path_buf()))
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// Falta la contraseña (`false`) o no es esa (`true`).
    Password(bool),
    Other(String),
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Failure::Other(match e {
            Error::NeedPassword => return Failure::Password(false),
            Error::BadPassword => return Failure::Password(true),
            Error::Io(e) if e.kind() == io::ErrorKind::Interrupted => "Cancelado".into(),
            Error::Io(e) => explain(&e),
            Error::NotArchive | Error::OldFormat => "No es un comprimido que ReFile sepa leer".into(),
            Error::Unsupported(w) => format!("Usa algo que ReFile aún no sabe leer ({w})"),
            Error::Corrupt(w) => format!("El comprimido está dañado ({w})"),
            Error::BadChecksum(n) => format!("El comprimido está dañado: {n} no coincide con su suma de control"),
        })
    }
}

/// Ruta segura dentro del destino: sin subir de nivel, sin unidades y con nombres que Windows admita.
/// Nada si intenta salirse.
fn safe(name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." {
            return None;
        }
        let clean: String = part.chars().map(|c| if c.is_control() || r#"<>:"|?*"#.contains(c) { '_' } else { c }).collect();
        let clean = clean.trim_end_matches(['.', ' ']);
        out.push(match clean {
            "" => "_".into(),
            c if !crate::rules::valid_name(c) => format!("_{c}"),
            c => c.to_string(),
        });
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Los ZIP antiguos guardan los nombres en la página de códigos del PC que los creó.
fn oem(raw: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::{CP_OEMCP, MultiByteToWideChar};
    let mut wide = vec![0u16; raw.len()];
    // SAFETY: ningún carácter OEM ocupa más de una unidad UTF-16 por byte, así que cabe.
    let n = unsafe { MultiByteToWideChar(CP_OEMCP, 0, raw.as_ptr(), raw.len() as i32, wide.as_mut_ptr(), wide.len() as i32) };
    (n > 0).then(|| String::from_utf16_lossy(&wide[..n as usize]))
}

fn modified(e: &Entry) -> Option<SystemTime> {
    e.mtime.or_else(|| {
        let d = e.dos_time?;
        NaiveDate::from_ymd_opt(1980 + (d >> 25) as i32, d >> 21 & 15, d >> 16 & 31)?
            .and_hms_opt(d >> 11 & 31, d >> 5 & 63, (d & 31) * 2)
            .and_then(|t| Local.from_local_datetime(&t).earliest())
            .map(SystemTime::from)
    })
}

struct Member {
    path: PathBuf,
    dir: bool,
    size: u64,
    time: Option<SystemTime>,
}

enum Body {
    /// ZIP, 7z y RAR.
    Packed(Archive),
    /// Un TAR no tiene índice: se recorre entero cada vez.
    Tar,
}

pub struct Opened {
    file: PathBuf,
    body: Body,
    members: Vec<Member>,
    /// Entrada del comprimido → posición en `members`; nada si se rechazó.
    order: Vec<Option<usize>>,
    /// Nombre guardado → posiciones en `members`, en orden. Puede haber nombres repetidos.
    by_name: HashMap<String, Vec<usize>>,
    /// Enlaces y rutas que intentan salirse: no se extraen.
    pub refused: usize,
}

pub struct Extracted {
    pub made: Vec<PathBuf>,
    pub files: usize,
    pub bytes: u64,
}

type TarFile = tar::Archive<Box<dyn Read>>;

fn open_tar(file: &Path) -> io::Result<TarFile> {
    let f = io::BufReader::with_capacity(1 << 20, File::open(file)?);
    let end = tar_end(file).unwrap_or_default();
    let r: Box<dyn Read> = match end {
        ".tar.gz" | ".tgz" => Box::new(flate2::read::MultiGzDecoder::new(f)),
        ".tar.xz" | ".txz" => Box::new(lzma_rust2::XzReader::new(f, true)),
        ".tar.bz2" | ".tbz2" => Box::new(bzip2::read::MultiBzDecoder::new(f)),
        ".tar.zst" | ".tzst" => Box::new(zstd::stream::read::Decoder::with_buffer(f)?),
        _ => Box::new(f),
    };
    Ok(tar::Archive::new(r))
}

/// Reparte nombres sin repetir. Lleva la cuenta de cada uno: probar desde el principio cada vez haría
/// interminable abrir un comprimido con cien mil nombres iguales.
#[derive(Default)]
struct Names {
    used: HashSet<String>,
    next: HashMap<String, u32>,
}

impl Names {
    fn give(&mut self, path: PathBuf, dir: bool) -> PathBuf {
        let low = |p: &Path| p.to_string_lossy().to_lowercase();
        if self.used.insert(low(&path)) || dir {
            return path;
        }
        let part = |p: Option<&std::ffi::OsStr>| p.map(|x| x.to_string_lossy().into_owned());
        let (stem, ext) = (part(path.file_stem()).unwrap_or_default(), part(path.extension()).map(|e| format!(".{e}")).unwrap_or_default());
        let next = self.next.entry(low(&path)).or_insert(2);
        loop {
            let other = path.with_file_name(format!("{stem} ({next}){ext}"));
            *next += 1;
            if self.used.insert(low(&other)) {
                return other;
            }
        }
    }
}

fn index_tar(file: &Path) -> Result<Opened, Failure> {
    let bad = |e: io::Error| Failure::Other(if e.raw_os_error().is_some() { explain(&e) } else { "No es un TAR válido o está dañado".into() });
    let (mut members, mut order, mut refused, mut names) = (vec![], vec![], 0, Names::default());
    for e in open_tar(file).map_err(bad)?.entries().map_err(bad)? {
        let e = e.map_err(bad)?;
        let kind = e.header().entry_type();
        let path = safe(&String::from_utf8_lossy(&e.path_bytes())).filter(|_| kind.is_file() || kind.is_dir() || kind.is_contiguous() || kind.is_gnu_sparse());
        let Some(path) = path else {
            refused += 1;
            order.push(None);
            continue;
        };
        let path = names.give(path, kind.is_dir());
        order.push(Some(members.len()));
        let time = e.header().mtime().ok().and_then(|t| SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(t))); // la fecha la escribe quien hizo el archivo
        members.push(Member { path, dir: kind.is_dir(), size: if kind.is_dir() { 0 } else { e.size() }, time });
    }
    Ok(Opened { file: file.to_path_buf(), body: Body::Tar, members, order, by_name: HashMap::new(), refused })
}

pub fn open(file: &Path, password: Option<&str>) -> Result<Opened, Failure> {
    if tar_end(file).is_some() {
        return index_tar(file);
    }
    let archive = Archive::open_with_password(file, password)?;
    let zip = File::open(file).and_then(|mut f| { let mut b = [0; 2]; f.read_exact(&mut b).map(|()| b == *b"PK") }).unwrap_or(false);
    let (mut members, mut order, mut by_name, mut refused, mut names) = (vec![], vec![], HashMap::<String, Vec<usize>>::new(), 0, Names::default());
    for e in archive.entries() {
        let name = if zip && !e.raw_name.is_ascii() {
            String::from_utf8(e.raw_name.clone()).ok().or_else(|| oem(&e.raw_name)).unwrap_or_else(|| e.name.clone())
        } else {
            e.name.clone()
        };
        let Some(path) = safe(&name).filter(|_| !e.is_link) else {
            refused += 1;
            order.push(None);
            continue;
        };
        // Dos miembros con el mismo nombre (o que solo cambian en mayúsculas) no pueden ocupar el mismo sitio.
        let path = names.give(path, e.is_dir);
        order.push(Some(members.len()));
        by_name.entry(e.name.clone()).or_default().push(members.len());
        members.push(Member { path, dir: e.is_dir, size: e.size, time: modified(e) });
    }
    Ok(Opened { file: file.to_path_buf(), body: Body::Packed(archive), members, order, by_name, refused })
}

impl Opened {
    /// ¿Hace falta una contraseña que aún no se ha dado, o la dada no vale?
    pub fn locked(&self) -> Result<(), Failure> {
        match &self.body {
            Body::Packed(a) if a.needs_password() => Ok(a.verify_password()?),
            _ => Ok(()),
        }
    }

    fn item(&self, path: &Path, dir: bool, size: u64, time: Option<SystemTime>) -> Item {
        Item {
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            path: self.file.join(path),
            dir,
            size,
            mtime_ms: time.map_or(0, |t| DateTime::<Local>::from(t).timestamp_millis()),
            own: false, hidden: false,
        }
    }

    /// Contenido de una carpeta de dentro. Las carpetas llevan la suma de lo que contienen.
    pub fn list(&self, inner: &Path) -> Vec<Item> {
        let mut dirs: BTreeMap<PathBuf, (u64, Option<SystemTime>)> = BTreeMap::new();
        let mut out = vec![];
        for m in &self.members {
            let Ok(rest) = m.path.strip_prefix(inner) else { continue };
            let mut parts = rest.components();
            let Some(first) = parts.next() else { continue };
            let direct = parts.next().is_none();
            if direct && !m.dir {
                out.push(self.item(&m.path, false, m.size, m.time));
            } else {
                let d = dirs.entry(inner.join(first)).or_default();
                d.0 += m.size;
                d.1 = d.1.max(m.time);
            }
        }
        out.extend(dirs.into_iter().map(|(p, (size, time))| self.item(&p, true, size, time)));
        out
    }

    pub fn search(&self, inner: &Path, text: &str, limit: usize) -> Vec<Item> {
        let words: Vec<String> = text.to_lowercase().split_whitespace().map(String::from).collect();
        self.members.iter()
            .filter(|m| m.path.starts_with(inner) && m.path.file_name().is_some_and(|n| { let n = n.to_string_lossy().to_lowercase(); words.iter().all(|w| n.contains(w)) }))
            .take(limit)
            .map(|m| self.item(&m.path, m.dir, m.size, m.time))
            .collect()
    }

    /// Extrae `wanted` (rutas de dentro; vacío es todo) en `dest`. Con `folder`, todo junto en una
    /// carpeta nueva con ese nombre.
    pub fn extract(&self, wanted: &[PathBuf], dest: &Path, folder: Option<&str>, job: &Job) -> Result<Extracted, Failure> {
        let other = |e: io::Error| Failure::Other(explain(&e));
        self.locked()?;
        // Lo elegido se extrae sin las carpetas que lo envuelven.
        let place = |m: &Member| -> Option<PathBuf> {
            if wanted.is_empty() {
                return Some(m.path.clone());
            }
            let w = wanted.iter().find(|w| m.path.starts_with(w))?;
            m.path.strip_prefix(w.parent().unwrap_or(Path::new(""))).ok().map(Path::to_path_buf)
        };
        let places: Vec<Option<PathBuf>> = self.members.iter().map(place).collect();
        let total: u64 = self.members.iter().zip(&places).filter(|(_, p)| p.is_some()).fold(0, |t, (m, _)| t.saturating_add(m.size));
        if places.iter().all(Option::is_none) {
            return Err(Failure::Other("No hay nada que extraer".into()));
        }
        let volume = winfs::drive_letter(dest).and_then(winfs::volume);
        if let Some(v) = &volume && v.free < total.saturating_add(MARGIN) {
            return Err(Failure::Other(format!("Descomprimido ocupa {} MB y no cabe en {}:", total >> 20, v.letter)));
        }
        let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let temp = dest.join(format!(".refile-extrae-{stamp}"));
        fs::create_dir(&temp).map_err(other)?;
        let result = self.fill(&temp, &places, total, job).and_then(|(files, bytes)| {
            let mut made = vec![];
            if let Some(name) = folder {
                let to = free_name(&crate::files::child(dest, name).map_err(Failure::Other)?, None, occupied);
                move_no_replace(&temp, &to).map_err(other)?;
                made.push(to);
            } else {
                for e in fs::read_dir(&temp).map_err(other)?.flatten() {
                    let to = free_name(&dest.join(e.file_name()), None, occupied);
                    move_no_replace(&e.path(), &to).map_err(other)?;
                    made.push(to);
                }
            }
            Ok(Extracted { made, files, bytes })
        });
        // Si algo falló aquí solo hay copias nuestras a medias; si fue bien, está vacía o ya no existe.
        let _ = fs::remove_dir_all(&temp);
        result
    }

    fn fill(&self, temp: &Path, places: &[Option<PathBuf>], total: u64, job: &Job) -> Result<(usize, u64), Failure> {
        let other = |e: io::Error| Failure::Other(explain(&e));
        for (m, p) in self.members.iter().zip(places) {
            if let Some(p) = p {
                let dir = if m.dir { Some(p.as_path()) } else { p.parent() };
                if let Some(d) = dir {
                    fs::create_dir_all(temp.join(d)).map_err(other)?;
                }
            }
        }
        // La marca de «descargado de internet» pasa a lo extraído: es lo que hace que Windows avise antes de ejecutarlo.
        let mark = mark::of(&self.file);
        let shared = Shared {
            opened: self, places, temp, total, mark, job,
            turn: Mutex::new(HashMap::new()), done: AtomicU64::new(0), files: AtomicU64::new(0),
        };
        let slow = [&self.file, &temp.to_path_buf()].into_iter().filter_map(|p| winfs::drive_letter(p)).any(winfs::seeks);
        let threads = if slow { 1 } else { transfer::workers(false) };
        match &self.body {
            Body::Packed(a) => a.extract_parallel(threads, || Out { shared: &shared, now: None })?,
            Body::Tar => {
                let bad = |e: io::Error| Failure::from(Error::Io(e));
                let mut out = Out { shared: &shared, now: None };
                let mut buf = vec![0u8; 1 << 18];
                for (i, e) in open_tar(&self.file).map_err(bad)?.entries().map_err(bad)?.enumerate() {
                    let mut e = e.map_err(bad)?;
                    let Some(m) = self.order.get(i).copied().flatten() else { continue };
                    if !out.start(m).map_err(bad)? {
                        out.data(&[]).map_err(bad)?; // atiende la cancelación también al saltar
                        continue;
                    }
                    loop {
                        match e.read(&mut buf).map_err(bad)? {
                            0 => break,
                            n => out.data(&buf[..n]).map_err(bad)?,
                        }
                    }
                    out.close().map_err(bad)?;
                }
            }
        }
        let files = shared.files.into_inner() as usize;
        let expected = self.members.iter().zip(places).filter(|(m, p)| !m.dir && p.is_some()).count();
        if job.cancelled() {
            return Err(Failure::Other("Cancelado".into()));
        }
        if files != expected {
            return Err(Failure::Other(format!("Solo han salido {files} de {expected} archivos: el comprimido está dañado")));
        }
        Ok((files, shared.done.into_inner()))
    }
}

struct Shared<'a> {
    opened: &'a Opened,
    places: &'a [Option<PathBuf>],
    temp: &'a Path,
    total: u64,
    mark: Option<Vec<u8>>,
    job: &'a Job<'a>,
    /// Cuántas veces ha salido ya cada nombre repetido.
    turn: Mutex<HashMap<String, usize>>,
    done: AtomicU64,
    files: AtomicU64,
}

struct Out<'a> {
    shared: &'a Shared<'a>,
    now: Option<(File, PathBuf, u64, Option<SystemTime>)>,
}

impl Out<'_> {
    fn start(&mut self, index: usize) -> io::Result<bool> {
        let s = self.shared;
        let m = &s.opened.members[index];
        let Some(place) = s.places[index].as_ref().filter(|_| !m.dir) else { return Ok(false) };
        let path = s.temp.join(place);
        let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        self.now = Some((file, path, m.size, m.time));
        Ok(true)
    }
    fn close(&mut self) -> io::Result<()> {
        if let Some((file, path, _, time)) = self.now.take() {
            if let Some(mark) = &self.shared.mark {
                mark::put(&path, mark)?;
            }
            if let Some(t) = time {
                let _ = file.set_modified(t);
            }
            self.shared.files.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

impl Sink for Out<'_> {
    fn begin(&mut self, e: &Entry) -> io::Result<bool> {
        let s = self.shared;
        let Some(list) = s.opened.by_name.get(&e.name) else { return Ok(false) };
        let index = match list.as_slice() {
            [one] => *one,
            many => {
                let mut turn = s.turn.lock().unwrap();
                let n = turn.entry(e.name.clone()).or_insert(0);
                *n += 1;
                many[(*n - 1).min(many.len() - 1)]
            }
        };
        self.start(index)
    }

    fn data(&mut self, bytes: &[u8]) -> io::Result<()> {
        let s = self.shared;
        if s.job.cancelled() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if let Some((file, _, left, _)) = &mut self.now {
            // Una «bomba» declara poco y suelta mucho: se corta en cuanto pasa de lo declarado.
            *left = left.checked_sub(bytes.len() as u64).ok_or_else(|| io::Error::other("Contiene más datos de los que declara"))?;
            file.write_all(bytes)?;
            let done = s.done.fetch_add(bytes.len() as u64, Ordering::Relaxed) + bytes.len() as u64;
            (s.job.progress)("Extrayendo", done, s.total);
        }
        Ok(())
    }

    fn end(&mut self, _: &Entry) -> io::Result<()> {
        self.close()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Zip,
    #[serde(rename = "7z")]
    SevenZ,
}

struct Source {
    path: PathBuf,
    name: String,
    dir: bool,
    size: u64,
    time: Option<SystemTime>,
}

/// Todo lo que hay en `items`, con nombres que empiezan por `prefix`.
fn gather(items: &[PathBuf], prefix: &str) -> Result<Vec<Source>, String> {
    let mut list = vec![];
    for top in items {
        let name = top.file_name().ok_or("Un disco entero no se puede comprimir")?.to_string_lossy();
        let mut pending = vec![(top.clone(), format!("{prefix}{name}"))];
        while let Some((path, name)) = pending.pop() {
            let m = fs::symlink_metadata(&path).map_err(|e| format!("{}: {}", path.display(), explain(&e)))?;
            if m.is_symlink() {
                return Err(format!("{} es un enlace, y no se sigue", path.display()));
            }
            if m.is_dir() {
                for e in fs::read_dir(&path).map_err(|e| format!("{}: {}", path.display(), explain(&e)))? {
                    let e = e.map_err(|e| format!("{}: {}", path.display(), explain(&e)))?;
                    pending.push((e.path(), format!("{name}/{}", e.file_name().to_string_lossy())));
                }
            }
            list.push(Source { path, name, dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, time: m.modified().ok() });
        }
    }
    // Juntos los del mismo tipo: en 7z se parecen más y ocupan menos.
    list.sort_by_cached_key(|s| (!s.dir, Path::new(&s.name).extension().map(|e| e.to_string_lossy().to_lowercase()), s.name.clone()));
    Ok(list)
}

/// Comprime `items` en `dest`. Devuelve la ruta creada, que puede llevar «(2)» si ya existía.
pub fn compress(items: &[PathBuf], dest: &Path, format: Format, job: &Job) -> Result<PathBuf, String> {
    let list = gather(items, "")?;
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let temp = dest.with_file_name(format!(".refile-comprime-{stamp}"));
    let total = list.iter().map(|s| s.size).sum();
    let done = AtomicU64::new(0);
    let tick = |n: u64| -> io::Result<()> {
        let d = done.fetch_add(n, Ordering::Relaxed) + n;
        (job.progress)("Comprimiendo", d, total);
        if job.cancelled() { Err(io::Error::other("Cancelado")) } else { Ok(()) }
    };
    let made = match format {
        Format::Zip => File::create_new(&temp).map_err(|e| explain(&e)).and_then(|f| {
            let mut z = zip::ZipWriter::new(io::BufWriter::with_capacity(1 << 20, f));
            add_zip(&mut z, &list, &tick)?;
            close_zip(z)
        }),
        Format::SevenZ => File::create_new(&temp).map_err(|e| explain(&e)).and_then(|f| {
            let mut z = sevenz_rust2::ArchiveWriter::new(f).map_err(seven_error)?;
            add_7z(&mut z, &list, &tick)?;
            z.finish().and_then(|f| f.sync_all()).map_err(|e| explain(&e))
        }),
    };
    let result = made.and_then(|()| {
        // Se relee antes de darlo por bueno.
        // `temp` no tiene extensión: aquí nunca es un TAR.
        let back = open(&temp, None).map_err(|e| format!("El comprimido no ha quedado bien: {e:?}"))?;
        if back.members.len() != list.len() {
            return Err("El comprimido no ha quedado bien: faltan archivos".into());
        }
        drop(back);
        let to = free_name(dest, None, occupied);
        move_no_replace(&temp, &to).map_err(|e| explain(&e)).map(|()| to)
    });
    if result.is_err() {
        let _ = fs::remove_file(&temp); // nuestro archivo a medias
    }
    result
}

type Tick<'a> = &'a (dyn Fn(u64) -> io::Result<()> + Sync);

/// Lee contando y se para al cancelar.
struct Counted<'a, R>(R, Tick<'a>);
impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(b)?;
        self.1(n as u64)?;
        Ok(n)
    }
}

type ZipOut = zip::ZipWriter<io::BufWriter<File>>;

fn zip_error(e: zip::result::ZipError) -> String {
    format!("No se puede escribir el comprimido: {e}")
}

fn close_zip(z: ZipOut) -> Result<(), String> {
    let mut f = z.finish().map_err(zip_error)?.into_inner().map_err(|e| explain(e.error()))?;
    f.flush().and_then(|()| f.sync_all()).map_err(|e| explain(&e))
}

fn add_zip(out: &mut ZipOut, list: &[Source], tick: Tick) -> Result<(), String> {
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, DateTime as ZipTime, ZipArchive, ZipWriter};
    /// Hasta aquí se comprime en memoria, varios a la vez.
    const SMALL: u64 = 32 << 20;
    const BATCH: u64 = 256 << 20;
    const PACKED: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "heic", "mp4", "mkv", "mov", "webm", "mp3", "m4a", "ogg", "zip", "7z", "rar", "gz", "xz", "zst", "docx", "xlsx", "pptx", "epub"];
    let options = |s: &Source| {
        let ext = Path::new(&s.name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let time = s.time.and_then(|t| ZipTime::try_from(DateTime::<Local>::from(t).naive_local()).ok()).unwrap_or_default();
        SimpleFileOptions::default()
            .compression_method(if PACKED.contains(&ext.as_str()) { CompressionMethod::Stored } else { CompressionMethod::Deflated })
            .last_modified_time(time)
            .large_file(s.size >= u32::MAX as u64)
    };
    let bad = |s: &Source, e: io::Error| format!("{}: {}", s.path.display(), if e.raw_os_error().is_some() { explain(&e) } else { e.to_string() });
    let write = zip_error;
    let mut rest = list;
    while let Some(first) = rest.first() {
        if first.dir {
            out.add_directory(first.name.as_str(), options(first)).map_err(write)?;
            rest = &rest[1..];
            continue;
        }
        if first.size > SMALL {
            out.start_file(first.name.as_str(), options(first)).map_err(write)?;
            let f = File::open(&first.path).map_err(|e| bad(first, e))?;
            io::copy(&mut io::BufReader::with_capacity(1 << 20, Counted(f, tick)), out).map_err(|e| bad(first, e))?;
            rest = &rest[1..];
            continue;
        }
        let mut sum = 0;
        let n = rest.iter().take_while(|s| { sum += s.size; !s.dir && s.size <= SMALL && sum <= BATCH }).take(4096).count().max(1);
        let (batch, after) = rest.split_at(n);
        let packed: Vec<Mutex<Option<Result<Vec<u8>, String>>>> = batch.iter().map(|_| Mutex::new(None)).collect();
        let order: Vec<usize> = (0..n).collect();
        transfer::parallel(&order, transfer::workers(false), |i| {
            let s = &batch[*i];
            let one = || -> Result<Vec<u8>, String> {
                let mut z = ZipWriter::new(io::Cursor::new(vec![]));
                z.start_file(s.name.as_str(), options(s)).map_err(write)?;
                let mut data = vec![];
                Counted(File::open(&s.path).map_err(|e| bad(s, e))?, tick).read_to_end(&mut data).map_err(|e| bad(s, e))?;
                z.write_all(&data).map_err(|e| bad(s, e))?;
                Ok(z.finish().map_err(write)?.into_inner())
            };
            *packed[*i].lock().unwrap() = Some(one());
        });
        for p in packed {
            let bytes = p.into_inner().unwrap().ok_or("Cancelado")??;
            let mut z = ZipArchive::new(io::Cursor::new(bytes)).map_err(write)?;
            out.raw_copy_file(z.by_index_raw(0).map_err(write)?).map_err(write)?;
        }
        rest = after;
    }
    Ok(())
}

fn seven_error(e: sevenz_rust2::Error) -> String {
    let text = e.to_string();
    if text.contains("Cancelado") { "Cancelado".into() } else { format!("No se puede crear el comprimido: {text}") }
}

fn add_7z(out: &mut sevenz_rust2::ArchiveWriter<File>, list: &[Source], tick: Tick) -> Result<(), String> {
    use sevenz_rust2::encoder_options::Lzma2Options;
    use sevenz_rust2::{ArchiveEntry, EncoderConfiguration, EncoderMethod, NtTime, SourceReader};
    /// Tamaño de cada bloque sólido: más comprime mejor, menos deja sacar un archivo sin leer tanto.
    const SOLID: u64 = 256 << 20;
    let write = seven_error;
    let entry = |s: &Source| {
        let mut e = if s.dir { ArchiveEntry::new_directory(&s.name) } else { ArchiveEntry::new_file(&s.name) };
        if let Some(t) = s.time.and_then(|t| NtTime::try_from(t).ok()) {
            e.last_modified_date = t;
            e.has_last_modified_date = true;
        }
        e.has_stream = s.size > 0;
        e
    };
    let threads = transfer::workers(false) as u32;
    out.set_content_methods(vec![EncoderConfiguration::new(EncoderMethod::LZMA2).with_options(Lzma2Options::from_level_mt(5, threads, 16 << 20).into())]);
    let (full, empty): (Vec<&Source>, Vec<&Source>) = list.iter().partition(|s| s.size > 0);
    for s in empty {
        out.push_archive_entry::<File>(entry(s), None).map_err(write)?;
    }
    let mut rest = full.as_slice();
    while !rest.is_empty() {
        let mut sum = 0;
        let n = rest.iter().take_while(|s| { sum += s.size; sum <= SOLID }).take(2000).count().max(1);
        let (block, after) = rest.split_at(n);
        let readers = block.iter().map(|s| SourceReader::new(Counted(Lazy(&s.path, None), tick))).collect();
        out.push_archive_entries(block.iter().map(|s| entry(s)).collect(), readers).map_err(write)?;
        rest = after;
    }
    Ok(())
}

pub enum Change {
    Remove(Vec<PathBuf>),
    Rename(PathBuf, String),
    /// Archivos del disco, a una carpeta de dentro.
    Add(Vec<PathBuf>, PathBuf),
}

impl Opened {
    /// Cambia el contenido de un ZIP o un 7z. Escribe uno nuevo al lado, lo comprueba y solo entonces
    /// los intercambia. Devuelve dónde queda el anterior, intacto.
    pub fn edit(&self, change: &Change, job: &Job) -> Result<PathBuf, String> {
        let Body::Packed(archive) = &self.body else { return Err("Dentro de un TAR no se puede cambiar nada".into()) };
        let mut magic = [0u8; 6];
        File::open(&self.file).and_then(|mut f| f.read_exact(&mut magic)).map_err(|e| explain(&e))?;
        let zip = magic.starts_with(b"PK");
        if !zip && magic != *b"7z\xBC\xAF\x27\x1C" {
            return Err("Solo se puede cambiar el contenido de ZIP y 7z".into());
        }
        if archive.is_volume() {
            return Err("Está partido en varios archivos: no se puede cambiar su contenido".into());
        }
        if archive.needs_password() {
            return Err("Tiene contraseña: no se puede cambiar su contenido".into());
        }
        // Qué pasa con cada entrada: fuera, igual o con otro nombre.
        #[derive(Clone, PartialEq)]
        enum Fate { Same, Named(String), Gone }
        let slashes = |p: &Path| p.to_string_lossy().replace('\\', "/");
        let mut fates = vec![Fate::Same; self.order.len()];
        let mut added = vec![];
        match change {
            Change::Remove(list) => for (f, m) in fates.iter_mut().zip(&self.order) {
                if m.is_some_and(|m| list.iter().any(|l| self.members[m].path.starts_with(l))) {
                    *f = Fate::Gone;
                }
            },
            Change::Rename(from, name) => {
                let to = from.with_file_name(crate::files::child(Path::new("C:\\"), name)?.file_name().ok_or("Nombre no válido")?);
                let clash = |p: &Path| p.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase();
                if self.members.iter().any(|m| !m.path.starts_with(from) && m.path.ancestors().any(clash)) {
                    return Err(format!("Ya hay algo llamado «{name}»"));
                }
                for (f, m) in fates.iter_mut().zip(&self.order) {
                    if let Some(rest) = m.and_then(|m| self.members[m].path.strip_prefix(from).ok()) {
                        *f = Fate::Named(slashes(&if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) }));
                    }
                }
            }
            Change::Add(items, into) => {
                let prefix = if into.as_os_str().is_empty() { String::new() } else { format!("{}/", slashes(into)) };
                for item in items {
                    if crate::guard::key(item) == crate::guard::key(&self.file) {
                        return Err("Un comprimido no puede meterse en sí mismo".into());
                    }
                    let mut list = gather(std::slice::from_ref(item), &prefix)?;
                    // Con el nombre ocupado entra como «(2)», nunca encima.
                    let first = into.join(item.file_name().ok_or("Un disco entero no se puede añadir")?);
                    let taken = |p: &Path| { let p = p.to_string_lossy().to_lowercase(); self.members.iter().any(|m| m.path.ancestors().any(|a| a.to_string_lossy().to_lowercase() == p)) };
                    let free = free_name(&first, None, taken);
                    if free != first {
                        let (old, new) = (slashes(&first), slashes(&free));
                        list.iter_mut().for_each(|s| s.name = format!("{new}{}", &s.name[old.len()..]));
                    }
                    added.extend(list);
                }
            }
        }
        if added.is_empty() && fates.iter().all(|f| *f == Fate::Same) {
            return Err("No hay nada que cambiar".into());
        }
        let kept = fates.iter().filter(|f| **f != Fate::Gone).count();
        if kept + added.len() == 0 {
            return Err("Se quedaría vacío. Si no lo quieres, envía el comprimido a la papelera".into());
        }
        let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let temp = self.file.with_file_name(format!(".refile-comprime-{stamp}"));
        let done = AtomicU64::new(0);
        let total = fs::metadata(&self.file).map_or(0, |m| m.len()) + added.iter().map(|s| s.size).sum::<u64>();
        let tick = |n: u64| -> io::Result<()> {
            let d = done.fetch_add(n, Ordering::Relaxed) + n;
            (job.progress)("Actualizando el comprimido", d.min(total), total);
            if job.cancelled() { Err(io::Error::other("Cancelado")) } else { Ok(()) }
        };
        let step = || tick(0).map_err(|_| "Cancelado".to_string());
        let names: Vec<&str> = archive.entries().iter().map(|e| e.name.as_str()).collect();
        let odd = || "Este comprimido tiene algo poco común y no es seguro cambiarlo. Extráelo y vuelve a comprimirlo".to_string();

        let write = || -> Result<(), String> {
            let input = File::open(&self.file).map_err(|e| explain(&e))?;
            let output = File::create_new(&temp).map_err(|e| explain(&e))?;
            if zip {
                let mut from = zip::ZipArchive::new(io::BufReader::new(input)).map_err(zip_error)?;
                // Las dos librerías tienen que ver lo mismo, y en el mismo orden.
                if from.len() != names.len() {
                    return Err(odd());
                }
                let mut out: ZipOut = zip::ZipWriter::new(io::BufWriter::with_capacity(1 << 20, output));
                for (i, fate) in fates.iter().enumerate() {
                    step()?;
                    let f = from.by_index_raw(i).map_err(zip_error)?;
                    if f.name_raw() != archive.entries()[i].raw_name.as_slice() {
                        return Err(odd());
                    }
                    let size = f.compressed_size();
                    match fate {
                        Fate::Gone => {}
                        Fate::Same => out.raw_copy_file(f).map_err(zip_error)?,
                        Fate::Named(n) => out.raw_copy_file_rename(f, if archive.entries()[i].is_dir { format!("{n}/") } else { n.clone() }).map_err(zip_error)?,
                    }
                    tick(size).map_err(|_| "Cancelado".to_string())?;
                }
                add_zip(&mut out, &added, &tick)?;
                return close_zip(out);
            }
            use sevenz_rust2::{ArchiveEntry, ArchiveWriter, Password};
            let mut input = io::BufReader::with_capacity(1 << 20, input);
            let from = sevenz_rust2::Archive::read(&mut input, &Password::empty()).map_err(seven_error)?;
            if from.files.len() != names.len() || from.files.iter().zip(&names).any(|(f, n)| f.name.replace('\\', "/").trim_end_matches('/') != n.replace('\\', "/").trim_end_matches('/')) {
                return Err(odd());
            }
            let mut out = ArchiveWriter::new(output).map_err(seven_error)?;
            let named = |i: usize| match &fates[i] { Fate::Named(n) => n.clone(), _ => from.files[i].name.clone() };
            // Lo que no tiene datos (carpetas y vacíos) no está en ningún bloque.
            for (i, f) in from.files.iter().enumerate() {
                if from.stream_map.file_block_index[i].is_none() && fates[i] != Fate::Gone {
                    out.push_archive_entry::<File>(ArchiveEntry { name: named(i), ..f.clone() }, None).map_err(seven_error)?;
                }
            }
            let mut loose: Vec<usize> = vec![];
            for b in 0..from.blocks.len() {
                step()?;
                let inside: Vec<usize> = (0..from.files.len()).filter(|i| from.stream_map.file_block_index[*i] == Some(b)).collect();
                let keep = inside.iter().filter(|i| fates[**i] != Fate::Gone).count();
                if keep == inside.len() {
                    // Entero: se copia tal cual, sin descomprimir.
                    let mut next = inside.iter();
                    out.push_raw_block(&from, b, &mut input, |e| next.next().map_or_else(|| e.name.clone(), |i| named(*i))).map_err(seven_error)?;
                } else {
                    loose.extend(inside.into_iter().filter(|i| fates[*i] != Fate::Gone));
                }
            }
            // De un bloque sólido no se puede quitar un trozo: lo que queda se vuelve a comprimir.
            let rescue = self.file.with_file_name(format!(".refile-extrae-{stamp}"));
            let result = (|| {
                let mut again = vec![];
                if !loose.is_empty() {
                    let mut places = vec![None; self.members.len()];
                    for i in &loose {
                        let m = self.order[*i].ok_or_else(odd)?;
                        places[m] = Some(PathBuf::from(format!("{i}")));
                        again.push(Source { path: rescue.join(format!("{i}")), name: named(*i), dir: false, size: self.members[m].size, time: self.members[m].time });
                    }
                    fs::create_dir(&rescue).map_err(|e| explain(&e))?;
                    let total = again.iter().map(|s| s.size).sum();
                    self.fill(&rescue, &places, total, job).map_err(|f| match f { Failure::Other(w) => w, Failure::Password(_) => "Tiene contraseña".into() })?;
                }
                add_7z(&mut out, &again, &tick)?;
                add_7z(&mut out, &added, &tick)
            })();
            let _ = fs::remove_dir_all(&rescue); // copias nuestras
            result?;
            out.finish().and_then(|f| f.sync_all()).map_err(|e| explain(&e))
        };
        let result = write().and_then(|()| {
            let back = open(&temp, None).map_err(|e| format!("El comprimido nuevo no ha quedado bien: {e:?}"))?;
            if back.order.len() != kept + added.len() {
                return Err("El comprimido nuevo no ha quedado bien: faltan archivos. No se ha cambiado nada".into());
            }
            drop(back);
            let old = free_name(&self.file, Some("antes"), |p| p == self.file || occupied(p));
            winfs::swap(&self.file, &temp, &old).map_err(|e| explain(&e)).map(|()| old)
        });
        if result.is_err() {
            let _ = fs::remove_file(&temp); // el nuestro, a medias
        }
        result
    }
}

/// Abre el archivo al leerlo: un bloque puede juntar miles y no caben todos abiertos.
struct Lazy<'a>(&'a Path, Option<File>);
impl Read for Lazy<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.1.is_none() {
            self.1 = Some(File::open(self.0).map_err(|e| io::Error::other(format!("{}: {}", self.0.display(), explain(&e))))?);
        }
        let n = self.1.as_mut().unwrap().read(b)?;
        if n == 0 {
            // Se cierra ya, pero sigue contestando «fin» si vuelven a preguntar.
            self.1 = Some(File::open("NUL")?);
        }
        Ok(n)
    }
}

/// Últimos comprimidos abiertos, para no releer su índice al entrar en cada carpeta.
#[derive(Default)]
pub struct Shelf {
    open: Mutex<Vec<(winfs::Identity, Arc<Opened>)>>,
    /// Solo en memoria: se olvidan al cerrar el programa.
    passwords: Mutex<HashMap<String, String>>,
}

impl Shelf {
    pub fn get(&self, file: &Path) -> Result<Arc<Opened>, Failure> {
        let id = winfs::identity(file).map_err(|e| Failure::Other(explain(&e)))?;
        if let Some(o) = self.open.lock().unwrap().iter().find(|(i, _)| i.unchanged(&id)) {
            return Ok(o.1.clone());
        }
        let password = self.passwords.lock().unwrap().get(&crate::guard::key(file)).cloned();
        let o = Arc::new(open(file, password.as_deref())?);
        let mut list = self.open.lock().unwrap();
        list.insert(0, (id, o.clone()));
        list.truncate(4);
        Ok(o)
    }
    pub fn forget(&self, file: &Path) {
        self.open.lock().unwrap().retain(|(_, o)| crate::guard::key(&o.file) != crate::guard::key(file));
    }
    /// Suelta los comprimidos abiertos de ese disco.
    pub fn close(&self, letter: char) {
        self.open.lock().unwrap().retain(|(_, o)| winfs::drive_letter(&o.file) != Some(letter));
    }
    pub fn unlock(&self, file: &Path, password: &str) -> Result<(), Failure> {
        open(file, Some(password))?.locked()?;
        self.passwords.lock().unwrap().insert(crate::guard::key(file), password.into());
        self.forget(file);
        Ok(())
    }
}
