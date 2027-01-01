//! Llamadas a Windows que la biblioteca estándar no ofrece con las garantías que hacen falta.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::ffi::c_void;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_PROPERTY_QUERY,
    StorageDeviceSeekPenaltyProperty, VOLUME_DISK_EXTENTS,
};

/// `CTL_CODE(IOCTL_VOLUME_BASE, 0, METHOD_BUFFERED, FILE_ANY_ACCESS)`: windows-sys no lo exporta.
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;

/// Cambia los atributos de un archivo o carpeta (1 solo lectura, 2 oculto, 4 de sistema).
pub fn set_attributes(path: &Path, attributes: u32) -> io::Result<()> {
    // SAFETY: ruta terminada en cero que vive durante la llamada.
    if unsafe { SetFileAttributesW(wide(path).as_ptr(), attributes) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// La misma ruta con los nombres completos: a `C:\USUARI~1` Windows también lo llama `C:\Usuario largo`, y la
/// papelera siempre apunta el segundo. Vale aunque lo último ya no exista.
pub fn long_path(path: &Path) -> PathBuf {
    let (Some(up), Some(name)) = (path.parent(), path.file_name()) else { return path.into() };
    let text: Vec<u16> = up.as_os_str().encode_wide().chain([0]).collect();
    let mut out = vec![0u16; 32_768];
    // SAFETY: entrada terminada en cero y salida con su tamaño.
    let n = unsafe { GetLongPathNameW(text.as_ptr(), out.as_mut_ptr(), out.len() as u32) } as usize;
    if n == 0 || n >= out.len() { path.into() } else { PathBuf::from(OsString::from_wide(&out[..n])).join(name) }
}

/// Clave con la que ordenar un nombre como el Explorador: «2» antes que «10», sin mirar mayúsculas ni
/// acentos. Se calcula una vez por nombre; comparar dos claves es comparar bytes.
pub fn sort_key(name: &str) -> Vec<u8> {
    use windows_sys::Win32::Globalization::*;
    let text: Vec<u16> = name.encode_utf16().collect();
    let how = LCMAP_SORTKEY | SORT_DIGITSASNUMBERS | NORM_IGNORECASE | NORM_IGNORENONSPACE;
    let mut key = vec![0u8; text.len() * 8 + 32];
    for _ in 0..2 {
        // SAFETY: con LCMAP_SORTKEY los tamaños son letras de entrada y bytes de salida, y son los de los búferes.
        let n = unsafe { LCMapStringEx(std::ptr::null(), how, text.as_ptr(), text.len() as i32, key.as_mut_ptr().cast(), key.len() as i32, std::ptr::null(), std::ptr::null(), 0) };
        if n > 0 {
            key.truncate(n as usize);
            return key;
        }
        key = vec![0u8; key.len() * 8];
    }
    name.to_lowercase().into_bytes()
}

/// Ruta terminada en cero y con prefijo `\\?\`, para que no haya límite de 260 caracteres.
fn wide(path: &Path) -> Vec<u16> {
    let raw: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .map(|c| if c == b'/' as u16 { b'\\' as u16 } else { c })
        .collect();
    let starts = |s: &str| raw.starts_with(&s.encode_utf16().collect::<Vec<_>>());
    let mut out: Vec<u16> = if starts(r"\\?\") || starts(r"\\.\") || !path.is_absolute() {
        raw
    } else if starts(r"\\") {
        r"\\?\UNC\".encode_utf16().chain(raw[2..].iter().copied()).collect()
    } else {
        r"\\?\".encode_utf16().chain(raw).collect()
    };
    out.push(0);
    out
}

fn plain_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Mueve dentro del mismo volumen. Falla si el destino existe (`std::fs::rename` lo machacaría)
/// y falla si es otro volumen (Windows copiaría y borraría, que no es atómico).
pub fn move_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    let (a, b) = (wide(from), wide(to));
    // SAFETY: las dos cadenas terminan en cero y viven durante la llamada.
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Pone `new` en el sitio de `file` y deja el anterior en `old`. Conserva permisos y flujos de `file`.
pub fn swap(file: &Path, new: &Path, old: &Path) -> io::Result<()> {
    let (f, n, o) = (wide(file), wide(new), wide(old));
    // SAFETY: cadenas terminadas en cero; los punteros reservados deben ser nulos.
    if unsafe { ReplaceFileW(f.as_ptr(), n.as_ptr(), o.as_ptr(), 0, std::ptr::null(), std::ptr::null()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Copia con el motor de Windows (conserva fechas, atributos y la marca de «descargado de internet»).
/// Falla si el destino existe. Al cancelar, Windows borra la copia a medias.
pub fn copy_no_replace(from: &Path, to: &Path, tick: &mut dyn FnMut(u64), cancel: &AtomicBool) -> io::Result<()> {
    struct Ctx<'a>(&'a mut dyn FnMut(u64), &'a AtomicBool);
    unsafe extern "system" fn step(
        _total: i64, done: i64, _: i64, _: i64, _: u32, _: u32, _: HANDLE, _: HANDLE, data: *const c_void,
    ) -> u32 {
        // SAFETY: `data` es el `Ctx` de la llamada de abajo, que sigue vivo y solo usa este hilo.
        let ctx = unsafe { &mut *(data as *mut Ctx) };
        (ctx.0)(done as u64);
        if ctx.1.load(Ordering::Relaxed) { 1 } else { 0 } // PROGRESS_CANCEL / PROGRESS_CONTINUE
    }
    let (a, b) = (wide(from), wide(to));
    let mut ctx = Ctx(tick, cancel);
    // SAFETY: cadenas terminadas en cero; `ctx` vive hasta que la llamada vuelve.
    let ok = unsafe {
        CopyFileExW(a.as_ptr(), b.as_ptr(), Some(step), (&raw mut ctx).cast(), std::ptr::null_mut(), COPY_FILE_FAIL_IF_EXISTS)
    };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

pub fn hide(path: &Path) {
    let p = wide(path);
    // SAFETY: cadena terminada en cero. Si falla solo se queda visible.
    unsafe { SetFileAttributesW(p.as_ptr(), FILE_ATTRIBUTE_HIDDEN) };
}

/// Lo que identifica a un archivo aunque cambie de nombre o de carpeta (dentro de NTFS).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub volume: u32,
    pub index: u64,
    pub size: u64,
    pub mtime: u64,
    pub attributes: u32,
}

impl Identity {
    pub fn same_file(&self, o: &Identity) -> bool {
        self.volume == o.volume && self.index == o.index
    }
    pub fn unchanged(&self, o: &Identity) -> bool {
        self.same_file(o) && self.size == o.size && self.mtime == o.mtime
    }
    pub fn is_dir(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_DIRECTORY != 0
    }
    pub fn is_reparse(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
}

pub fn identity(path: &Path) -> io::Result<Identity> {
    let f = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    identity_of(&f)
}

pub fn identity_of(f: &File) -> io::Result<Identity> {
    // SAFETY: estructura de enteros, válida a cero; el descriptor vive durante la llamada.
    let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(f.as_raw_handle() as _, &mut i) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let join = |h: u32, l: u32| (h as u64) << 32 | l as u64;
    Ok(Identity {
        volume: i.dwVolumeSerialNumber,
        index: join(i.nFileIndexHigh, i.nFileIndexLow),
        size: join(i.nFileSizeHigh, i.nFileSizeLow),
        mtime: join(i.ftLastWriteTime.dwHighDateTime, i.ftLastWriteTime.dwLowDateTime),
        attributes: i.dwFileAttributes,
    })
}

/// FILETIME (100 ns desde 1601) a milisegundos Unix.
pub fn filetime_ms(ft: u64) -> i64 {
    ft as i64 / 10_000 - 11_644_473_600_000
}

#[derive(Clone, Debug, Serialize)]
pub struct Volume {
    pub letter: char,
    pub label: String,
    pub filesystem: String,
    pub remote: bool,
    pub free: u64,
    pub total: u64,
}

pub fn drive_letter(path: &Path) -> Option<char> {
    match path.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some((d as char).to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    }
}

pub fn volume(letter: char) -> Option<Volume> {
    let root = plain_wide(&format!("{letter}:\\"));
    let (mut label, mut fs) = ([0u16; 261], [0u16; 261]);
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: los tamaños pasados son los de los búferes; los punteros nulos son opcionales.
    unsafe {
        let kind = GetDriveTypeW(root.as_ptr());
        if GetVolumeInformationW(
            root.as_ptr(), label.as_mut_ptr(), 261, std::ptr::null_mut(), std::ptr::null_mut(),
            std::ptr::null_mut(), fs.as_mut_ptr(), 261,
        ) == 0
        {
            return None;
        }
        GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, std::ptr::null_mut());
        let text = |b: &[u16]| {
            let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
            OsString::from_wide(&b[..n]).to_string_lossy().into_owned()
        };
        // 4 = DRIVE_REMOTE
        Some(Volume { letter, label: text(&label), filesystem: text(&fs), remote: kind == 4, free, total })
    }
}

pub fn volumes() -> Vec<Volume> {
    // SAFETY: sin parámetros.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mask >> i & 1 == 1).filter_map(|i| volume((b'A' + i) as char)).collect()
}

/// Números de los discos físicos de un volumen: dos letras pueden vivir en el mismo aparato.
pub fn physical_disks(letter: char) -> Vec<u32> {
    let Ok(f) = OpenOptions::new().access_mode(0).share_mode(3).open(format!(r"\\.\{letter}:")) else {
        return vec![];
    };
    let mut buf = [0u64; 128]; // u64 para respetar la alineación de la estructura
    let mut got = 0u32;
    // SAFETY: el búfer es mayor que la cabecera y Windows no escribe más allá del tamaño dado.
    unsafe {
        if DeviceIoControl(
            f.as_raw_handle() as _, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, std::ptr::null(), 0,
            buf.as_mut_ptr().cast(), size_of_val(&buf) as u32, &mut got, std::ptr::null_mut(),
        ) == 0
        {
            return vec![];
        }
        let e = &*(buf.as_ptr() as *const VOLUME_DISK_EXTENTS);
        let n = (e.NumberOfDiskExtents as usize).min(32);
        std::slice::from_raw_parts(e.Extents.as_ptr(), n).iter().map(|x| x.DiskNumber).collect()
    }
}

/// ¿Es un disco de platos? Si Windows no lo dice se supone que no.
pub fn seeks(letter: char) -> bool {
    let Ok(f) = OpenOptions::new().access_mode(0).share_mode(3).open(format!(r"\\.\{letter}:")) else { return false };
    // SAFETY: estructuras de enteros, válidas a cero; los tamaños pasados son los suyos.
    unsafe {
        let mut ask: STORAGE_PROPERTY_QUERY = std::mem::zeroed();
        ask.PropertyId = StorageDeviceSeekPenaltyProperty;
        ask.QueryType = PropertyStandardQuery;
        let mut answer: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
        let mut got = 0u32;
        let ok = DeviceIoControl(
            f.as_raw_handle() as _, IOCTL_STORAGE_QUERY_PROPERTY, (&raw const ask).cast(), size_of_val(&ask) as u32,
            (&raw mut answer).cast(), size_of_val(&answer) as u32, &mut got, std::ptr::null_mut(),
        );
        ok != 0 && answer.IncursSeekPenalty
    }
}

/// `nombre.ext`, `nombre (2).ext`… hasta que `taken` diga que está libre.
pub fn free_name(wanted: &Path, tag: Option<&str>, taken: impl Fn(&Path) -> bool) -> PathBuf {
    if !taken(wanted) {
        return wanted.to_path_buf();
    }
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = wanted.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1u32..)
        .map(|n| match (tag, n) {
            (Some(t), 1) => format!("{stem} ({t}){ext}"),
            (Some(t), n) => format!("{stem} ({t} {n}){ext}"),
            (None, n) => format!("{stem} ({}){ext}", n + 1),
        })
        .map(|n| wanted.with_file_name(n))
        .find(|p| !taken(p))
        .expect("siempre queda un número libre")
}

/// ¿Hay algo con ese nombre? Ante la duda (sin permiso, por ejemplo) responde que sí.
pub fn occupied(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(e) => e.kind() != io::ErrorKind::NotFound,
    }
}

/// Mensaje corto para los errores que el usuario verá a menudo.
pub fn explain(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(32 | 33) => "Está abierto en otro programa".into(),
        Some(5) => "Windows no da permiso para moverlo".into(),
        Some(80 | 183) => "Ya existe un archivo con ese nombre en el destino".into(),
        Some(2 | 3) => "Ya no está donde estaba".into(),
        Some(17) => "El destino está en otro disco".into(),
        Some(39 | 112) => "No queda espacio en el disco".into(),
        _ => e.to_string(),
    }
}

/// Identificador de la cuenta que ejecuta el programa (`S-1-5-21-…`): así se llama su papelera.
pub fn own_sid() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: el búfer está alineado a 8 bytes y se pasa con su tamaño; el texto lo reserva Windows y se libera aquí.
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let (mut b, mut used) = ([0u64; 32], 0u32);
        let ok = GetTokenInformation(token, TokenUser, b.as_mut_ptr().cast(), std::mem::size_of_val(&b) as u32, &mut used);
        CloseHandle(token);
        let mut text: *mut u16 = std::ptr::null_mut();
        if ok == 0 || ConvertSidToStringSidW((*b.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text) == 0 {
            return None;
        }
        let len = (0..).take_while(|i| *text.add(*i) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        Some(sid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_nombre_corto_y_el_completo_son_la_misma_ruta() {
        let t = tempfile::tempdir().unwrap();
        let full = long_path(&t.path().join("una carpeta de nombre largo"));
        std::fs::create_dir(&full).unwrap();
        let text: Vec<u16> = full.as_os_str().encode_wide().chain([0]).collect();
        let mut out = vec![0u16; 1024];
        // SAFETY: búferes propios con su tamaño.
        let n = unsafe { GetShortPathNameW(text.as_ptr(), out.as_mut_ptr(), out.len() as u32) } as usize;
        let short = PathBuf::from(OsString::from_wide(&out[..n]));
        // En los discos sin nombres cortos los dos son iguales, y también tiene que valer.
        assert_eq!(long_path(&short.join("ya no existe.txt")), full.join("ya no existe.txt"));
        assert_eq!(long_path(Path::new("C:\\")), Path::new("C:\\"));
    }
}
