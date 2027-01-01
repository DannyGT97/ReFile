//! Lo que se le pide a Windows: iconos, miniaturas, papelera y portapapeles.

use std::path::{Path, PathBuf};
use parking_lot::{Condvar, Mutex};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, GlobalFree, HANDLE, HWND, HGLOBAL, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, PCWSTR};

type Reply = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;

/// Lo que se puede pedir pintar.
#[derive(Clone)]
pub enum Picture {
    /// Lo que se ve dentro del archivo, a este tamaño.
    Thumb(PathBuf, i32),
    /// El icono de ese archivo o esa carpeta.
    Icon(PathBuf, i32),
    /// El de cualquier archivo con esa extensión, sin mirar ninguno. Con `None`, el de las carpetas.
    Kind(Option<String>),
}

#[derive(Default)]
struct Queue {
    /// Primero lo último que se ha pedido, que es lo que se está viendo.
    now: Vec<(Picture, Reply)>,
    /// Lo que ha fallado: se repite cuando no haya otra cosa, sin hacer esperar a nadie.
    again: VecDeque<(Instant, u32, Picture, Reply)>,
}

/// Pocos hilos: una carpeta de vídeos no debe acaparar el disco.
#[derive(Clone)]
pub struct Painter(Arc<(Mutex<Queue>, Condvar)>);

impl Painter {
    /// Más allá de esto, lo más antiguo ya quedó atrás al desplazarse.
    const MOST: usize = 400;

    pub fn new(threads: usize) -> Self {
        let me = Painter(Default::default());
        for _ in 0..threads {
            let me = me.clone();
            std::thread::spawn(move || {
                // SAFETY: cada hilo inicia COM para sí mismo y lo conserva mientras vive.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                loop {
                    let (tries, what, reply) = me.next();
                    // Con Windows ocupado el primer intento falla a veces, y al siguiente sale.
                    match picture(&what) {
                        None if tries < 3 => {
                            me.0.0.lock().again.push_back((Instant::now() + Duration::from_millis(80 * (tries as u64 + 1)), tries + 1, what, reply));
                            me.0.1.notify_one();
                        }
                        image => reply(image),
                    }
                }
            });
        }
        me
    }

    fn next(&self) -> (u32, Picture, Reply) {
        let mut q = self.0.0.lock();
        loop {
            if let Some((what, reply)) = q.now.pop() {
                return (0, what, reply);
            }
            match q.again.front().map(|a| a.0) {
                Some(when) if when <= Instant::now() => {
                    let (_, tries, what, reply) = q.again.pop_front().expect("acaba de verse");
                    return (tries, what, reply);
                }
                Some(when) => { self.0.1.wait_until(&mut q, when); }
                None => self.0.1.wait(&mut q),
            }
        }
    }

    pub fn ask(&self, what: Picture, reply: Reply) {
        let old = {
            let mut q = self.0.0.lock();
            q.now.push((what, reply));
            (q.now.len() > Self::MOST).then(|| q.now.remove(0))
        };
        self.0.1.notify_one();
        if let Some((_, reply)) = old {
            reply(None);
        }
    }
}

/// Que Windows no cargue librerías de la carpeta del programa: el portable se abre desde Descargas,
/// donde cualquier web puede dejar un archivo. `build.rs` hace lo mismo con las del arranque.
pub fn only_system_libraries() {
    use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LOAD_LIBRARY_SEARCH_USER_DIRS, SetDefaultDllDirectories};
    // SAFETY: solo cambia dónde se buscan las librerías que se carguen después.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_USER_DIRS) };
}

/// Programa de Windows por su ruta completa. Por el nombre, primero se buscaría al lado de ReFile.
fn system(name: &str) -> PathBuf {
    let mut b = [0u16; 260];
    // SAFETY: el búfer se pasa con su tamaño.
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut b)) } as usize;
    PathBuf::from(String::from_utf16_lossy(&b[..n.min(260)])).join(name)
}

/// ¿Pintar esto haría que Windows llamara a otro equipo? Un acceso directo puede tener su icono en
/// `\\servidor\x.ico`, y solo con mirarlo se mandarían las credenciales del usuario.
fn reaches_out(path: &Path) -> bool {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let file = match ext.as_str() {
        "lnk" | "url" | "website" => path.to_path_buf(),
        "scf" | "library-ms" | "searchconnector-ms" | "search-ms" | "theme" | "themepack" => return true,
        _ if path.is_dir() => path.join("desktop.ini"),
        _ => return false,
    };
    use std::io::Read;
    let mut data = vec![];
    if std::fs::File::open(&file).and_then(|f| f.take(1 << 20).read_to_end(&mut data)).is_err() {
        return false;
    }
    // El texto puede ir en un byte por letra o en dos.
    let narrow = String::from_utf8_lossy(&data).to_lowercase();
    let wide: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let shifted: Vec<u16> = data.get(1..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let remote = |t: &str| {
        t.match_indices(r"\\").any(|(i, _)| t[i + 2..].starts_with(|c: char| c.is_alphanumeric()))
            || t.lines().any(|l| l.trim_start().starts_with("icon") && l.contains("//"))
    };
    remote(&narrow) || remote(&String::from_utf16_lossy(&wide).to_lowercase()) || remote(&String::from_utf16_lossy(&shifted).to_lowercase())
}

/// Imagen BMP con transparencia, o nada si Windows no sabe pintarlo.
fn picture(what: &Picture) -> Option<Vec<u8>> {
    let (path, size, icon) = match what {
        Picture::Thumb(p, size) => (p, *size, false),
        Picture::Icon(p, size) => (p, *size, true),
        Picture::Kind(None) => return generic(Path::new("carpeta"), true),
        Picture::Kind(Some(ext)) => return generic(Path::new(&format!("archivo.{ext}")), false),
    };
    if reaches_out(path) {
        return if icon && !path.is_dir() { generic(path, false) } else { None };
    }
    // SAFETY: llamadas COM/GDI con punteros a variables locales; el HBITMAP se libera siempre.
    unsafe {
        if icon && !path.exists() {
            return generic(path, false); // dentro de un comprimido no hay archivo que mirar
        }
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path.as_path()), None).ok()?;
        let flags = if icon { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT };
        let bitmap = item.GetImage(SIZE { cx: size, cy: size }, flags).ok()?;
        let out = to_bmp(bitmap);
        let _ = DeleteObject(bitmap.into());
        out
    }
}

/// Icono por la extensión, o el de las carpetas, sin que exista ninguno.
fn generic(path: &Path, dir: bool) -> Option<Vec<u8>> {
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};
    let name = HSTRING::from(Path::new(path.file_name()?));
    let mut info = SHFILEINFOW::default();
    // SAFETY: estructuras propias con su tamaño; el icono y sus mapas de bits se liberan aquí.
    unsafe {
        if SHGetFileInfoW(&name, if dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL }, Some(&mut info), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES) == 0 {
            return None;
        }
        let mut parts = ICONINFO::default();
        let out = GetIconInfo(info.hIcon, &mut parts).ok().and_then(|()| to_bmp(parts.hbmColor));
        let _ = DeleteObject(parts.hbmColor.into());
        let _ = DeleteObject(parts.hbmMask.into());
        let _ = DestroyIcon(info.hIcon);
        out
    }
}

unsafe fn to_bmp(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut info = BITMAP::default();
    // SAFETY: `info` tiene el tamaño declarado.
    if unsafe { GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast())) } == 0 {
        return None;
    }
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    if !(1..=2048).contains(&w) || !(1..=2048).contains(&h) {
        return None;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut head = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: el búfer mide exactamente w*h píxeles de 4 bytes, que es lo que se pide.
    let lines = unsafe {
        let dc = CreateCompatibleDC(None);
        let n = GetDIBits(dc, bitmap, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut head, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        n
    };
    if lines == 0 {
        return None;
    }
    // Windows entrega el color multiplicado por la opacidad; las fotos llegan sin opacidad.
    let opaque = px.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for p in px.as_chunks_mut::<4>().0 {
        match p[3] {
            _ if opaque => p[3] = 255,
            0 | 255 => {}
            a => p[..3].iter_mut().for_each(|c| *c = (*c as u32 * 255 / a as u32).min(255) as u8),
        }
    }
    let offset = 14 + 108u32;
    let mut out = Vec::with_capacity(offset as usize + px.len());
    out.extend(b"BM");
    out.extend((offset + px.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(offset.to_le_bytes());
    // BITMAPV4HEADER: la única variante de BMP que declara el canal de opacidad.
    out.extend(108u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend((-h).to_le_bytes());
    out.extend([1, 0, 32, 0]);
    out.extend(3u32.to_le_bytes()); // BI_BITFIELDS
    out.extend((px.len() as u32).to_le_bytes());
    out.extend([0; 16]);
    for mask in [0x00FF_0000u32, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000, 0x7352_4742] {
        out.extend(mask.to_le_bytes());
    }
    out.extend([0; 48]);
    out.extend(px);
    Some(out)
}

pub fn pick_folder(owner: isize) -> Result<Option<PathBuf>, String> {
    // En un hilo propio: el selector necesita COM de un solo apartamento.
    let work = move || -> windows::core::Result<Option<PathBuf>> {
        // SAFETY: COM se inicia en este hilo, que no lo usa para nada más; la cadena devuelta se libera.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(&HSTRING::from(refile_core::lang::pick("Elige la carpeta que tendrá sus propias reglas", "Choose the folder that will have its own rules")))?;
            if let Err(e) = dialog.Show(Some(HWND(owner as _))) {
                return if e.code() == ERROR_CANCELLED.to_hresult() { Ok(None) } else { Err(e) };
            }
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = PathBuf::from(name.to_string()?);
            CoTaskMemFree(Some(name.0.cast()));
            Ok(Some(path))
        }
    };
    std::thread::spawn(work).join().map_err(|_| "El selector de carpetas ha fallado".to_string())?.map_err(|e| e.message())
}

/// Enseña una ventana de prueba lejos de cualquier pantalla y sin activarla. No sirve la posición de
/// Tauri: si no cae en un monitor, la devuelve a uno.
pub fn show_far_away(window: isize) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    // SAFETY: es la ventana recién creada por este proceso.
    let _ = unsafe { SetWindowPos(HWND(window as _), None, -20000, -20000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
}

/// Una imagen ISO abierta con lo que trae Windows. Se expulsa sola al soltarla.
pub struct Disc {
    pub file: PathBuf,
    pub letter: char,
    handle: isize,
}

impl Disc {
    pub fn open(file: &Path) -> Result<Self, String> {
        use windows::Win32::Storage::Vhd::*;
        let kind = VIRTUAL_STORAGE_TYPE { DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_ISO, VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT };
        let mut handle = HANDLE::default();
        let bad = |e: windows::core::Error| format!("Windows no puede abrir esta imagen: {}", e.message());
        // SAFETY: punteros a variables locales; el descriptor pasa a `Disc`, que lo cierra siempre.
        let mut disc = unsafe {
            OpenVirtualDisk(&kind, &HSTRING::from(file), VIRTUAL_DISK_ACCESS_READ, OPEN_VIRTUAL_DISK_FLAG_NONE, None, &mut handle).ok().map_err(bad)?;
            Disc { file: file.into(), letter: '?', handle: handle.0 as isize }
        };
        let mut name = [0u16; 64];
        let mut size = size_of_val(&name) as u32;
        // SAFETY: `handle` está abierto y `size` es el tamaño real del búfer, en bytes.
        unsafe {
            AttachVirtualDisk(handle, None, ATTACH_VIRTUAL_DISK_FLAG_READ_ONLY, 0, None, None).ok().map_err(bad)?;
            GetVirtualDiskPhysicalPath(handle, &mut size, windows::core::PWSTR(name.as_mut_ptr())).ok().map_err(bad)?;
        }
        // «\\\\.\\CDROM3» es la unidad cuyo dispositivo se llama «\\Device\\CdRom3». La letra tarda un poco en salir.
        let text = String::from_utf16_lossy(&name);
        let number = text.trim_end_matches('\0').to_lowercase().rsplit("cdrom").next().unwrap_or_default().to_string();
        for _ in 0..50 {
            if let Some(l) = ('A'..='Z').find(|l| device(*l).is_some_and(|d| d.to_lowercase() == format!("\\device\\cdrom{number}"))) {
                disc.letter = l;
                return Ok(disc);
            }
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        Err("Windows ha abierto la imagen pero no le ha dado letra de unidad".into())
    }
    pub fn root(&self) -> PathBuf {
        format!("{}:\\", self.letter).into()
    }
}

impl Drop for Disc {
    fn drop(&mut self) {
        // SAFETY: lo abrió `open` y nadie más lo cierra.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(HANDLE(self.handle as _)) };
    }
}

/// Lo que se le contesta a Windows por la ventana: que no abra el Explorador al montar una imagen (ya la enseña
/// ReFile) y que la pinte siempre como activa, o el fondo translúcido se volvería liso al pasar a otro programa.
pub fn answer_windows(window: isize) {
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{RegisterWindowMessageW, WM_NCACTIVATE};
    unsafe extern "system" fn hook(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, ask: usize) -> LRESULT {
        if msg == ask as u32 {
            return LRESULT(1); // «no, gracias»
        }
        let w = if msg == WM_NCACTIVATE { WPARAM(1) } else { w };
        // SAFETY: se pasa lo que ha llegado; en ese mensaje, `w` solo dice cómo pintar el borde.
        unsafe { DefSubclassProc(h, msg, w, l) }
    }
    // SAFETY: ventana de este proceso y desde su propio hilo; el gancho no guarda punteros.
    unsafe {
        let ask = RegisterWindowMessageW(windows::core::w!("QueryCancelAutoPlay"));
        let _ = SetWindowSubclass(HWND(window as _), Some(hook), 1, ask as usize);
    }
}

fn device(letter: char) -> Option<String> {
    let mut b = [0u16; 260];
    // SAFETY: el búfer se pasa con su tamaño.
    let n = unsafe { windows::Win32::Storage::FileSystem::QueryDosDeviceW(&HSTRING::from(format!("{letter}:")), Some(&mut b)) };
    (n > 0).then(|| String::from_utf16_lossy(&b).split('\0').next().unwrap_or_default().to_string())
}

/// La ventana de propiedades de Windows.
pub fn properties(path: &Path) {
    // SAFETY: cadenas terminadas en cero que viven durante la llamada.
    let _ = unsafe { SHObjectProperties(None, SHOP_FILEPATH, &HSTRING::from(path), PCWSTR::null()) };
}

/// «Abrir con…» de Windows.
pub fn open_with(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // OpenAs_RunDLL toma como ruta todo el resto de la línea, sin comillas.
    let line = format!("shell32.dll,OpenAs_RunDLL {}", path.display());
    std::process::Command::new(system("rundll32.exe")).raw_arg(line).spawn().map(drop).map_err(|e| e.to_string())
}

/// Terminal de Windows en esa carpeta, o PowerShell si no está instalada.
pub fn terminal(dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const NEW_CONSOLE: u32 = 0x10;
    if !dir.is_dir() {
        return Err("La carpeta ya no existe".into());
    }
    // «-d .» y no la ruta: `wt` parte la línea en los «;» y una carpeta con ese nombre ejecutaría lo que siga.
    let wt = dirs::data_local_dir().unwrap_or_default().join(r"Microsoft\WindowsApps\wt.exe");
    std::process::Command::new(wt).args(["-d", "."]).current_dir(dir).spawn()
        .or_else(|_| std::process::Command::new(system(r"WindowsPowerShell\v1.0\powershell.exe")).current_dir(dir).creation_flags(NEW_CONSOLE).spawn())
        .map(drop)
        .map_err(|e| e.to_string())
}

/// A la papelera. Si algo no cabe en ella, pregunta Windows antes de borrarlo del todo.
pub fn recycle(paths: &[PathBuf]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let mut list: Vec<u16> = vec![];
    for p in paths {
        if !p.is_absolute() || p.parent().is_none() {
            return Err("Ruta no válida".into());
        }
        list.extend(p.as_os_str().encode_wide().map(|c| if c == b'/' as u16 { b'\\' as u16 } else { c }));
        list.push(0);
    }
    list.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE, pFrom: PCWSTR(list.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING).0 as u16, ..Default::default()
    };
    // SAFETY: la lista termina en doble cero y vive durante la llamada.
    match unsafe { SHFileOperationW(&mut op) } {
        0 if op.fAnyOperationsAborted.as_bool() => Err("Cancelado: puede que parte siga en su sitio".into()),
        0 => Ok(()),
        32 => Err("Está abierto en otro programa".into()),
        n => Err(format!("Windows no ha podido enviarlo a la papelera (código {n})")),
    }
}

/// Tapa o destapa una ventana: tapada está abierta y pinta, pero no se ve ni se puede pulsar.
pub fn cloak(window: isize, on: bool) {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    let on = windows::core::BOOL::from(on);
    // SAFETY: ventana de este proceso; el valor vive durante la llamada y se pasa con su tamaño.
    let _ = unsafe { DwmSetWindowAttribute(HWND(window as _), DWMWA_CLOAK, (&raw const on).cast(), size_of_val(&on) as u32) };
}

/// Abre una ventana donde está, sin quitarle el foco a nadie.
pub fn show_quietly(window: isize) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    // SAFETY: es la ventana recién creada por este proceso.
    let _ = unsafe { SetWindowPos(HWND(window as _), None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
}

/// Oculta la ventana, también de la barra de tareas.
pub fn hide(window: isize) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    // SAFETY: ventana de este proceso.
    let _ = unsafe { ShowWindow(HWND(window as _), SW_HIDE) };
}

/// Rehace el fondo translúcido, o lo quita si no va a verse. Al cambiar de tema, Windows deja puesto el del tema anterior y los
/// colores de la página quedan encima del que no es.
pub fn refresh_backdrop(window: isize, seen: bool) {
    use windows::Win32::Graphics::Dwm::{DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DwmSetWindowAttribute};
    // El acrílico deja ver lo que hay detrás; Mica, solo el color del escritorio.
    for kind in [Some(DWMSBT_NONE), seen.then_some(DWMSBT_TRANSIENTWINDOW)].into_iter().flatten() {
        // SAFETY: ventana de este proceso; el valor vive durante la llamada y se pasa con su tamaño.
        let _ = unsafe { DwmSetWindowAttribute(HWND(window as _), DWMWA_SYSTEMBACKDROP_TYPE, (&raw const kind).cast(), size_of_val(&kind) as u32) };
    }
}

/// ¿Está Windows en castellano, catalán, gallego o euskera?
pub fn spanish() -> bool {
    // SAFETY: sin argumentos; los 10 bits de abajo son la lengua, y el resto el país.
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    matches!(id & 0x3ff, 0x0a | 0x03 | 0x56 | 0x2d)
}

/// Que Windows vuelva a mirar esas papeleras: así se pone al día su icono.
pub fn refresh_bin(bins: &[PathBuf]) {
    use windows::Win32::UI::Shell::{SHCNE_UPDATEDIR, SHCNF_PATHW, SHChangeNotify};
    for b in bins {
        let path = HSTRING::from(b.as_path());
        // SAFETY: ruta terminada en cero que vive durante la llamada.
        unsafe { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW, Some(path.as_ptr().cast()), None) };
    }
}

/// Los archivos en la forma en que los entienden los demás programas al soltarlos.
fn data_object(paths: &[PathBuf]) -> windows::core::Result<windows::Win32::System::Com::IDataObject> {
    use windows::Win32::UI::Shell::{BHID_DataObject, Common::ITEMIDLIST, ILFree, SHCreateShellItemArrayFromIDLists, SHParseDisplayName};
    let mut ids: Vec<*const ITEMIDLIST> = vec![];
    // SAFETY: cada identificador lo reserva Windows y se libera al final, haya ido bien o no.
    unsafe {
        let made = (|| {
            for p in paths {
                let mut id = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(p.as_path()), None, &mut id, 0, None)?;
                ids.push(id);
            }
            SHCreateShellItemArrayFromIDLists(&ids)?.BindToHandler(None, &BHID_DataObject)
        })();
        for id in ids {
            ILFree(Some(id));
        }
        made
    }
}

/// Arrastre de Windows. No vuelve hasta que se suelta. Tiene que ser en el hilo de la ventana.
pub fn drag_out(paths: &[PathBuf]) -> windows::core::Result<()> {
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
    let data = data_object(paths)?;
    // SAFETY: el objeto vive durante toda la llamada. Lo que se mueve lo mueve el destino; aquí no se borra nada.
    unsafe { windows::Win32::UI::Shell::SHDoDragDrop(None, &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK) }.map(drop)
}

/// Nombre e icono con los que Windows firma nuestros avisos.
pub fn name_notices(id: &str, dir: &Path) {
    let icon = dir.join("aviso.png");
    if !icon.exists() {
        let _ = std::fs::write(&icon, include_bytes!("../icons/aviso.png"));
    }
    let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{id}"));
    for (name, value) in [("DisplayName", "ReFile".to_string()), ("IconUri", icon.to_string_lossy().into_owned())] {
        let text: Vec<u16> = value.encode_utf16().chain([0]).collect();
        // SAFETY: texto terminado en cero y tamaño en bytes.
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, &HSTRING::from(name), REG_SZ.0, Some(text.as_ptr().cast()), (text.len() * 2) as u32) };
    }
}

const DROP_FILES: u32 = 15; // CF_HDROP
const EFFECT_COPY: u32 = 1 | 4; // DROPEFFECT_COPY | DROPEFFECT_LINK, lo mismo que pone el Explorador
const EFFECT_MOVE: u32 = 2;

/// Portapapeles abierto; se cierra solo.
struct Clipboard;
impl Clipboard {
    fn open() -> Result<Self, String> {
        for _ in 0..10 {
            // SAFETY: sin ventana asociada; se cierra en `drop`.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Clipboard);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Err("Otro programa está usando el portapapeles".into())
    }
    fn effect_format() -> u32 {
        // SAFETY: cadena constante.
        unsafe { RegisterClipboardFormatW(windows::core::w!("Preferred DropEffect")) }
    }
    fn put(&self, format: u32, data: &[u8]) -> Result<(), String> {
        let err = |e: windows::core::Error| e.message();
        // SAFETY: se escriben `data.len()` bytes en un bloque de ese tamaño; si Windows lo acepta pasa a ser suyo.
        unsafe {
            let block = GlobalAlloc(GMEM_MOVEABLE, data.len()).map_err(err)?;
            let p = GlobalLock(block);
            if p.is_null() {
                let _ = GlobalFree(Some(block));
                return Err("No hay memoria para el portapapeles".into());
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
            let _ = GlobalUnlock(block);
            if let Err(e) = SetClipboardData(format, Some(HANDLE(block.0))) {
                let _ = GlobalFree(Some(block));
                return Err(err(e));
            }
        }
        Ok(())
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: lo abrió `open` en este mismo hilo.
        let _ = unsafe { CloseClipboard() };
    }
}

/// En desarrollo, con `REFILE_DEMO`, el portapapeles es de mentira: las pruebas no tocan el del usuario.
static FAKE: Mutex<Option<(Vec<PathBuf>, bool)>> = Mutex::new(None);
fn fake() -> bool {
    cfg!(debug_assertions) && std::env::var_os("REFILE_DEMO").is_some()
}

/// Deja archivos en el portapapeles de Windows: se pueden pegar también en el Explorador.
pub fn clip_files(paths: &[PathBuf], cut: bool) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    if fake() {
        *FAKE.lock() = Some((paths.to_vec(), cut));
        return Ok(());
    }
    let mut data: Vec<u8> = vec![];
    for n in [20u32, 0, 0, 0, 1] {
        data.extend(n.to_le_bytes()); // DROPFILES: la lista empieza en el byte 20 y va en UTF-16
    }
    for p in paths.iter().filter(|p| p.is_absolute()) {
        data.extend(p.as_os_str().encode_wide().chain([0]).flat_map(u16::to_le_bytes));
    }
    data.extend([0, 0]);
    let c = Clipboard::open()?;
    // SAFETY: el portapapeles está abierto por este hilo.
    unsafe { EmptyClipboard() }.map_err(|e| e.message())?;
    c.put(DROP_FILES, &data)?;
    c.put(Clipboard::effect_format(), &(if cut { EFFECT_MOVE } else { EFFECT_COPY }).to_le_bytes())
}

/// Archivos del portapapeles y si se cortaron.
pub fn clipped() -> Result<(Vec<PathBuf>, bool), String> {
    use std::os::windows::ffi::OsStringExt;
    if fake() {
        return Ok(FAKE.lock().clone().unwrap_or_default());
    }
    let _c = Clipboard::open()?;
    let mut out = vec![];
    // SAFETY: los bloques son del portapapeles y no se usan después de cerrarlo.
    unsafe {
        let Ok(h) = GetClipboardData(DROP_FILES) else { return Ok((out, false)) };
        let drop = HDROP(h.0);
        for i in 0..DragQueryFileW(drop, u32::MAX, None) {
            let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            let n = DragQueryFileW(drop, i, Some(&mut name)) as usize;
            out.push(std::ffi::OsString::from_wide(&name[..n]).into());
        }
        let mut cut = false;
        if let Ok(h) = GetClipboardData(Clipboard::effect_format()) {
            let block = HGLOBAL(h.0);
            let p = GlobalLock(block) as *const u32;
            if !p.is_null() && GlobalSize(block) >= 4 {
                cut = p.read_unaligned() & EFFECT_MOVE != 0;
            }
            let _ = GlobalUnlock(block);
        }
        Ok((out, cut))
    }
}

pub fn clip_clear() {
    if fake() {
        *FAKE.lock() = None;
        return;
    }
    if let Ok(_c) = Clipboard::open() {
        // SAFETY: abierto por este hilo.
        let _ = unsafe { EmptyClipboard() };
    }
}

const RUN: PCWSTR = windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
fn run_name() -> PCWSTR {
    // Las pruebas usan otro nombre para no tocar el arranque del usuario.
    if fake() { windows::core::w!("ReFilePrueba") } else { windows::core::w!("ReFile") }
}

/// ¿Está puesto para abrirse al iniciar sesión?
pub fn autostart() -> bool {
    // SAFETY: solo se pregunta si existe el valor.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, run_name(), RRF_RT_REG_SZ, None, None, None) }.is_ok()
}

/// ¿La ha apagado el usuario en Configuración › Aplicaciones › Inicio (o en el Administrador de tareas)?
/// Windows lo apunta aparte, en un valor cuyo primer byte es impar si está apagada.
pub fn autostart_blocked() -> bool {
    let key = windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
    let (mut data, mut size) = ([0u8; 16], 16u32);
    // SAFETY: el búfer mide lo que se declara.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, run_name(), RRF_RT_REG_BINARY, None, Some(data.as_mut_ptr().cast()), Some(&mut size)) }
        .is_ok() && data[0] & 1 == 1
}

/// ¿Tiene Windows encendidos los efectos de transparencia? Sin ellos pinta un gris liso detrás de la ventana.
pub fn see_through() -> bool {
    if crate::demo().is_some() {
        return std::env::var_os("REFILE_LISO").is_none(); // que las pruebas no dependan de cada equipo
    }
    let key = windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let (mut on, mut size) = (1u32, 4u32);
    // SAFETY: el número mide lo que se declara. Si no está, Windows los tiene encendidos.
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, windows::core::w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some((&raw mut on).cast()), Some(&mut size)) };
    on != 0
}

/// Quita el arranque que se apuntó cuando el programa se llamaba Ordena. Dice si lo había.
pub fn forget_old_autostart() -> bool {
    // SAFETY: borra únicamente un valor nuestro.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, windows::core::w!("Ordena")) }.is_ok()
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let result = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut line: Vec<u16> = vec![b'"' as u16];
        line.extend(exe.as_os_str().encode_wide());
        line.extend(format!("\" {}\0", crate::background::HIDDEN).encode_utf16());
        // SAFETY: texto terminado en cero y tamaño en bytes.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, run_name(), REG_SZ.0, Some(line.as_ptr().cast()), (line.len() * 2) as u32) }
    } else {
        // SAFETY: borra únicamente nuestro valor.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, run_name()) }
    };
    if !on && result == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    result.ok().map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::StationsAndDesktops::{CreateWindowStationW, SetProcessWindowStation};

    /// Cada estación de ventanas tiene su portapapeles: en una propia no se toca el del usuario.
    #[test]
    fn portapapeles_de_ida_y_vuelta() {
        // SAFETY: la estación solo la usa este proceso de prueba y muere con él.
        unsafe {
            let station = CreateWindowStationW(None, 0, 0x037F, None).unwrap();
            SetProcessWindowStation(station).unwrap();
        }
        let files = [PathBuf::from(r"C:\ñandú 日本\a b.txt"), PathBuf::from(r"D:\x")];
        assert_eq!(clipped().unwrap(), (vec![], false));
        for cut in [true, false] {
            clip_files(&files, cut).unwrap();
            assert_eq!(clipped().unwrap(), (files.to_vec(), cut));
        }
        clip_clear();
        assert_eq!(clipped().unwrap(), (vec![], false));
    }

    #[test]
    fn lo_arrastrado_lleva_los_archivos() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        // De dos carpetas distintas, como en los resultados de una búsqueda.
        let paths = [a.path().join("uno ñ.txt"), b.path().join("dos.txt")];
        for p in &paths {
            std::fs::write(p, "x").unwrap();
        }
        // SAFETY: el medio lo devuelve Windows y se lee antes de que se libere.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let data = data_object(&paths).unwrap();
            let format = FORMATETC { cfFormat: DROP_FILES as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
            let medium = data.GetData(&format).unwrap();
            let drop = HDROP(medium.u.hGlobal.0);
            let n = DragQueryFileW(drop, u32::MAX, None);
            let names: Vec<String> = (0..n).map(|i| {
                let mut buffer = [0u16; 1024];
                let len = DragQueryFileW(drop, i, Some(&mut buffer));
                PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize])).file_name().unwrap().to_string_lossy().into_owned()
            }).collect();
            assert_eq!(names, ["uno ñ.txt", "dos.txt"]);
        }
    }

    #[test]
    fn no_se_pintan_iconos_que_llaman_a_otro_equipo() {
        let t = tempfile::tempdir().unwrap();
        let put = |name: &str, data: &[u8]| { let p = t.path().join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, data).unwrap(); p };
        let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        for bad in [
            put("a.url", b"[InternetShortcut]\r\nURL=https://x.es\r\nIconFile=\\\\malo\\x.ico\r\n"), put("b.url", b"[InternetShortcut]\nIconFile=file://malo/x.ico"),
            put("c.lnk", &wide(r"\\malo\x.ico")), put("d.lnk", &[&[0u8][..], &wide(r"\\malo\x.ico")].concat()), put("e.library-ms", b"<x/>"),
        ] {
            assert!(reaches_out(&bad), "{}", bad.display());
            assert!(picture(&Picture::Thumb(bad.clone(), 64)).is_none());
        }
        let folder = put("carpeta/desktop.ini", b"[.ShellClassInfo]\r\nIconResource=\\\\malo\\x.dll,3");
        assert!(reaches_out(folder.parent().unwrap()));
        for good in [put("f.url", b"[InternetShortcut]\r\nURL=https://x.es/a//b\r\nIconFile=C:\\Juegos\\x.ico"), put("g.lnk", &wide(r"C:\Programa\x.exe")), put("h.txt", br"\\malo\x"), t.path().to_path_buf()] {
            assert!(!reaches_out(&good), "{}", good.display());
        }
    }

    #[test]
    fn los_programas_de_windows_por_su_ruta() {
        for name in ["rundll32.exe", r"WindowsPowerShell\v1.0\powershell.exe"] {
            assert!(system(name).is_absolute() && system(name).exists(), "{name}");
        }
    }
}
