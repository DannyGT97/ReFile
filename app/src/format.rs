//! Formatear discos. Las reglas están en `refile_core::format`; aquí se pregunta a Windows y se le manda hacerlo.
//!
//! Windows solo formatea con permiso de administrador. ReFile no lo tiene ni lo quiere: lo pide para otro
//! proceso suyo, que hace esa única cosa y se va. Ese proceso no se fía del encargo: vuelve a mirar el disco
//! desde cero y solo sigue si es exactamente el que se confirmó.

use crate::wmi::{self, Wmi};
use crate::{Core, Shared, demo, log};
use refile_core::checkpoint::is_ours;
use refile_core::format::{self as rules, Drive, Keep, Order};
use refile_core::rescue::{self, Rescue};
use refile_core::winfs;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{HSTRING, PCWSTR};

/// Con este argumento arranca el proceso con permisos.
pub const HELPER: &str = "--formatear";

/// Discos donde Windows tiene la memoria virtual.
fn paging() -> Vec<char> {
    let mut b = vec![0u16; 4096];
    let mut size = (b.len() * 2) as u32;
    let key = HSTRING::from(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management");
    // SAFETY: el búfer se pasa con su tamaño en bytes.
    let done = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &key, &HSTRING::from("ExistingPageFiles"), RRF_RT_REG_MULTI_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut size)) };
    if done.is_err() {
        return vec![];
    }
    String::from_utf16_lossy(&b[..size as usize / 2]).split('\0').filter_map(|l| l.trim_start_matches(r"\??\").chars().next()).map(|c| c.to_ascii_uppercase()).filter(char::is_ascii_alphabetic).collect()
}

/// Número de serie del volumen. Cambia al formatear y al cambiar la tarjeta de un lector.
fn serial(letter: char) -> u32 {
    let mut n = 0;
    // SAFETY: raíz terminada en cero y un número propio.
    let _ = unsafe { windows::Win32::Storage::FileSystem::GetVolumeInformationW(&HSTRING::from(format!("{letter}:\\")), None, Some(&mut n), None, None, None) };
    n
}

fn read(w: &Wmi) -> windows::core::Result<Vec<Drive>> {
    let windows_on = std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).map(|c| c.to_ascii_uppercase()).unwrap_or('C');
    let paging = paging();
    let disks = w.query("SELECT * FROM MSFT_Disk")?;
    let parts = w.query("SELECT * FROM MSFT_Partition")?;
    let letter_of = |o: &wmi::Object| o.number("DriveLetter").and_then(|n| char::from_u32(n as u32)).filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_uppercase());
    let mut all = vec![];
    for v in w.query("SELECT * FROM MSFT_Volume")? {
        let Some(letter) = letter_of(&v) else { continue };
        let on = winfs::physical_disks(letter);
        let disk = disks.iter().find(|d| on.len() == 1 && d.number("Number") == Some(on[0] as u64));
        let part = parts.iter().find(|p| letter_of(p) == Some(letter));
        let yes = |name: &str| part.is_some_and(|p| p.yes(name));
        let model = disk.and_then(|d| d.text("FriendlyName")).unwrap_or_default().trim().to_string();
        let total = v.number("Size").unwrap_or(0);
        all.push(Drive {
            letter: Some(letter),
            label: v.text("FileSystemLabel").unwrap_or_default(),
            filesystem: v.text("FileSystem").unwrap_or_default(),
            // Sin formatear no tiene tamaño de volumen: vale el de su partición.
            total: if total > 0 { total } else { part.and_then(|p| p.number("Size")).unwrap_or(0) },
            used: total.saturating_sub(v.number("SizeRemaining").unwrap_or(0)),
            volume: v.text("Path").unwrap_or_default(),
            serial: serial(letter),
            device: disk.map(|d| format!("{model}|{}|{}|{}", d.text("SerialNumber").unwrap_or_default().trim(), d.text("UniqueId").unwrap_or_default().trim(), d.number("Size").unwrap_or(0))).unwrap_or_default(),
            bus: disk.and_then(|d| d.number("BusType")).unwrap_or(0) as u32,
            model,
            kind: v.number("DriveType").unwrap_or(0) as u32,
            system: letter == windows_on || paging.contains(&letter) || yes("IsBoot") || yes("IsSystem"),
            read_only: yes("IsReadOnly") || disk.is_some_and(|d| d.yes("IsReadOnly")),
            thin: disk.and_then(|d| d.number("ProvisioningType")) == Some(1),
            neighbours: parts.iter().filter(|p| !on.is_empty() && p.number("DiskNumber") == Some(on[0] as u64)).filter_map(letter_of).filter(|l| *l != letter).collect(),
            disks: on,
        });
    }
    all.sort_by_key(|d| d.letter);
    Ok(all)
}

/// Todos los discos con letra, leídos ahora mismo.
pub fn drives() -> Result<Vec<Drive>, String> {
    wmi::aside(read)
}

/// Los que enseña la interfaz. Un ReFile de pruebas no ve los de este equipo, sino los de `REFILE_DISCOS`.
fn listed() -> Result<Vec<Drive>, String> {
    if demo().is_none() {
        return drives();
    }
    let file = std::env::var_os("REFILE_DISCOS").ok_or("En las pruebas no hay discos")?;
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(|| "La lista de discos de prueba no se entiende".into())
}

/// Dónde está lo de un disco. En las pruebas, en una carpeta con su letra al lado de la lista de discos.
fn root_of(letter: char) -> PathBuf {
    match std::env::var_os("REFILE_DISCOS").filter(|_| demo().is_some()) {
        Some(list) => PathBuf::from(list).with_file_name(letter.to_string()),
        None => PathBuf::from(format!("{letter}:\\")),
    }
}

/// Lo que no puede desaparecer aunque el disco no sea el de Windows.
fn keep(core: Option<&Core>) -> Vec<Keep> {
    let mut all: Vec<Keep> = vec![];
    all.extend(std::env::current_exe().ok().map(|p| (p, "ReFile está instalado en este disco")));
    all.extend(core.map(|c| (c.store.dir.clone(), "ReFile guarda en este disco sus puntos de restauración")));
    for dir in [dirs::home_dir(), dirs::document_dir(), dirs::desktop_dir(), dirs::download_dir(), dirs::picture_dir(), dirs::video_dir(), dirs::audio_dir()].into_iter().flatten().chain(std::env::var_os("OneDrive").map(PathBuf::from)) {
        all.push((dir, "Aquí están tus carpetas de usuario (Documentos, Escritorio, Descargas…)"));
    }
    for v in winfs::volumes().into_iter().filter(|v| !v.remote) {
        let root = PathBuf::from(format!("{}:\\", v.letter));
        let copies = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path())
            .find(|p| p.file_name().is_some_and(|n| is_ours(n)) && std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some()));
        all.extend(copies.map(|p| (p, "Aquí hay copias de seguridad de ReFile. Bórralas antes, desde las Reglas de su carpeta o desde Puntos de restauración")));
    }
    all
}

// ── El proceso con permisos ──────────────────────────────

/// Por qué no se ha hecho. Por debajo de estos números, lo que conteste Windows.
const CHANGED: u32 = 0x5001;
const REFUSED: u32 = 0x5002;
const BROKEN: u32 = 0x5003;
const UNSURE: u32 = 0x5004;
const IN_USE: u32 = 0x5005;
/// La interfaz lo reconoce y pregunta si seguir de todas formas.
const ASK: &str = "#enuso";

fn explain(code: u32) -> String {
    match code {
        CHANGED => "El disco ha cambiado desde que lo confirmaste, así que no se ha tocado. Empieza de nuevo".into(),
        REFUSED => "Ese disco no se puede formatear. No se ha tocado".into(),
        BROKEN => "No se ha podido hablar con Windows. El disco no se ha tocado".into(),
        UNSURE => "Windows ha terminado, pero el disco no ha quedado como se pidió. Míralo antes de usarlo".into(),
        IN_USE => ASK.into(),
        1 => "Windows no puede formatear este disco".into(),
        40001 => "Windows no ha dado permiso para formatearlo".into(),
        42010 => "Windows necesita este disco y no deja formatearlo".into(),
        43001 => "Windows no puede usar ese sistema de archivos en este disco".into(),
        43002 => "Este disco no admite el formateo rápido: prueba con el completo".into(),
        43006 => "Está protegido contra escritura".into(),
        _ => format!("Windows no ha podido formatearlo (código {code}). Cierra lo que esté usando el disco y vuelve a probar"),
    }
}

/// Un número que ven los dos procesos: por dónde va.
struct Shared32 {
    map: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}

impl Shared32 {
    fn open(name: &str, make: bool) -> windows::core::Result<Self> {
        // SAFETY: nombre terminado en cero; los dos descriptores se cierran al soltarlo.
        unsafe {
            let name = HSTRING::from(name);
            let map = if make { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 4, &name)? } else { OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, &name)? };
            let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, 4);
            if view.Value.is_null() {
                let e = windows::core::Error::from_thread();
                let _ = CloseHandle(map);
                return Err(e);
            }
            Ok(Shared32 { map, view })
        }
    }
    fn cell(&self) -> &AtomicU32 {
        // SAFETY: cuatro bytes alineados que viven tanto como `self`.
        unsafe { AtomicU32::from_ptr(self.view.Value.cast()) }
    }
}

impl Drop for Shared32 {
    fn drop(&mut self) {
        // SAFETY: se abrieron aquí y nadie más los cierra.
        unsafe {
            let _ = UnmapViewOfFile(self.view);
            let _ = CloseHandle(self.map);
        }
    }
}

/// ¿Lo está usando algo? Windows no lo mira: formatea aunque haya archivos abiertos, y quien los tuviera los pierde.
/// Solo se puede bloquear un disco que nadie usa; en cuanto se sabe, se suelta.
fn in_use(volume: &str) -> bool {
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{FSCTL_LOCK_VOLUME, FSCTL_UNLOCK_VOLUME};
    let path = HSTRING::from(volume.trim_end_matches('\\'));
    (0..12).all(|n| {
        // El antivirus o el buscador de Windows lo sueltan enseguida: se insiste unos segundos.
        std::thread::sleep(Duration::from_millis(if n == 0 { 0 } else { 300 }));
        // SAFETY: el descriptor se cierra siempre; las dos órdenes no llevan datos.
        unsafe {
            let Ok(h) = CreateFileW(&path, GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return true };
            let locked = DeviceIoControl(h, FSCTL_LOCK_VOLUME, None, 0, None, 0, None, None).is_ok();
            if locked {
                let _ = DeviceIoControl(h, FSCTL_UNLOCK_VOLUME, None, 0, None, 0, None, None);
            }
            let _ = CloseHandle(h);
            !locked
        }
    })
}

/// Formatea lo que dice el encargo, si sigue siendo lo que era. Necesita permiso de administrador.
pub fn carry_out(order: &Order, progress: impl Fn(u32) + Send + 'static) -> Result<(), u32> {
    let find = |d: &Order| drives().ok()?.into_iter().find(|x| x.letter == d.drive.letter);
    // Probando, solo en el Windows de usar y tirar de GitHub.
    if cfg!(test) && std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return Err(REFUSED);
    }
    let now = find(order);
    let (fs, label) = rules::approve(order, now.as_ref(), &keep(None)).map_err(|no| match no { rules::No::Changed => CHANGED, rules::No::Refused => REFUSED })?;
    let now = now.ok_or(CHANGED)?;
    if !order.force && in_use(&now.volume) {
        return Err(IN_USE);
    }
    let (volume, full, want) = (now.volume.clone(), order.full, label.clone());
    let code = wmi::aside(move |w| {
        // Por su nombre interno y no por la letra, que podría haber pasado a otro disco.
        let Some(target) = w.query("SELECT * FROM MSFT_Volume")?.into_iter().find(|v| v.text("Path").is_some_and(|p| p.eq_ignore_ascii_case(&volume))) else { return Ok(CHANGED) };
        let mut args = vec![("FileSystem", VARIANT::from(fs)), ("Full", VARIANT::from(full)), ("RunAsJob", VARIANT::from(true))];
        if !want.is_empty() {
            args.push(("FileSystemLabel", VARIANT::from(want.as_str())));
        }
        let out = w.call("MSFT_Volume", &target, "Format", &args)?;
        trace(&format!("ReturnValue={:?} CreatedStorageJob={:?} ExtendedStatus={:?}", out.number("ReturnValue"), out.text("CreatedStorageJob"), out.text("ExtendedStatus")));
        let code = out.number("ReturnValue").unwrap_or(BROKEN as u64) as u32;
        let Some(job) = out.text("CreatedStorageJob").filter(|_| code == 4096) else { return Ok(code) };
        loop {
            // Al acabar, Windows puede quitar la tarea de la lista.
            let j = match w.get(&job) {
                Ok(j) => j,
                Err(e) => { trace(&format!("sin tarea: {:#x}", e.code().0)); return Ok(0) }
            };
            trace(&format!("JobState={:?} PercentComplete={:?} ErrorCode={:?} ErrorDescription={:?} JobStatus={:?}", j.number("JobState"), j.number("PercentComplete"), j.number("ErrorCode"), j.text("ErrorDescription"), j.text("JobStatus")));
            progress(j.number("PercentComplete").unwrap_or(0) as u32);
            match j.number("JobState") {
                Some(7) => return Ok(0),
                Some(8..) => return Ok(j.number("ErrorCode").filter(|c| *c != 0).unwrap_or(2) as u32),
                _ => std::thread::sleep(Duration::from_millis(300)),
            }
        }
    }).map_err(|e| { trace(&e); BROKEN })?;
    if code != 0 {
        return Err(code);
    }
    // No basta con que diga que sí: se mira cómo ha quedado.
    let good = (0..20).any(|_| {
        let ok = find(order).is_some_and(|d| d.filesystem.eq_ignore_ascii_case(fs) && d.label.eq_ignore_ascii_case(&label));
        if !ok { std::thread::sleep(Duration::from_millis(250)) }
        ok
    });
    if good { Ok(()) } else { Err(UNSURE) }
}

/// `--formatear <memoria> <encargo>`: lo lanza `launch`, con permisos.
pub fn by_command(args: &[String]) -> Option<i32> {
    let i = args.iter().position(|a| a == HELPER)?;
    let order = args.get(i + 2).and_then(|t| unhex(t)).and_then(|b| serde_json::from_slice::<Order>(&b).ok());
    let (Some(order), Some(name)) = (order, args.get(i + 1)) else { return Some(BROKEN as i32) };
    // Un ReFile de pruebas no formatea nunca.
    if demo().is_some() {
        return Some(REFUSED as i32);
    }
    let shared = Shared32::open(name, false).ok();
    let share = shared.as_ref().map(|s| s.view.Value as usize);
    // SAFETY: la memoria sigue abierta hasta después de acabar, porque `shared` se suelta al final.
    let tell = move |n: u32| if let Some(p) = share { unsafe { AtomicU32::from_ptr(p as *mut u32) }.store(n.min(100), SeqCst) };
    let code = carry_out(&order, tell).err().unwrap_or(0);
    drop(shared);
    Some(code as i32)
}

/// Lo que contesta Windows, para las pruebas de GitHub.
fn trace(text: &str) {
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        println!("      Windows: {text}");
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(t: &str) -> Option<Vec<u8>> {
    (t.len() % 2 == 0 && t.is_ascii()).then(|| t.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()).flatten()
}

/// Pide permiso a Windows, lanza el proceso y espera. `exe` es siempre este programa, salvo en las pruebas.
pub fn launch(exe: &std::path::Path, order: &Order, progress: impl Fn(u32)) -> Result<(), String> {
    use windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    // SAFETY: sin argumentos.
    let name = format!(r"Local\ReFile-{:?}", unsafe { windows::Win32::System::Com::CoCreateGuid() }.map_err(|e| e.message())?);
    let shared = Shared32::open(&name, true).map_err(|e| e.message())?;
    let (verb, file) = (HSTRING::from("runas"), HSTRING::from(exe));
    let args = HSTRING::from(format!("{HELPER} {name} {}", hex(&serde_json::to_vec(order).map_err(|e| e.to_string())?)));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb.as_ptr()), lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), ..Default::default()
    };
    // SAFETY: los textos viven hasta el final; el descriptor del proceso se cierra siempre.
    unsafe {
        ShellExecuteExW(&mut info).map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { "No has dado permiso, así que no se ha tocado nada".into() } else { e.message() })?;
        while WaitForSingleObject(info.hProcess, 250) == WAIT_TIMEOUT {
            progress(shared.cell().load(SeqCst));
        }
        let mut code = BROKEN;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        match code {
            0 => Ok(()),
            1 if order.full => Err("Windows no admite el formateo completo en este disco: prueba con el rápido".into()),
            _ => Err(explain(code)),
        }
    }
}

// ── Lo que usa la interfaz ───────────────────────────────

#[derive(Serialize)]
pub struct View {
    drive: Drive,
    external: bool,
    refuse: Option<String>,
    choices: Vec<&'static str>,
    password: String,
    /// Discos donde cabe una copia de lo que hay, los de otro aparato primero.
    rooms: Vec<Room>,
    /// Algo de lo que hay dentro, para reconocerlo.
    holds: Vec<String>,
    more: usize,
}

#[derive(Serialize)]
struct Room { letter: char, label: String, free: u64, same_device: bool }

fn rooms(drive: &Drive, all: &[Drive]) -> Vec<Room> {
    let mut v: Vec<Room> = all.iter().filter(|d| d.letter != drive.letter && [2, 3].contains(&d.kind) && !d.read_only && !d.filesystem.is_empty() && d.total.saturating_sub(d.used) >= drive.used + rescue::MARGIN)
        .filter_map(|d| Some(Room { letter: d.letter?, label: d.label.clone(), free: d.total - d.used, same_device: d.disks.iter().any(|n| drive.disks.contains(n)) })).collect();
    v.sort_by_key(|r| (r.same_device, std::cmp::Reverse(r.free)));
    v
}

fn view(drive: Drive, all: &[Drive], keep: &[Keep]) -> View {
    let refuse = rules::refuse(&drive, keep);
    let mut names = vec![];
    if let (None, Some(l)) = (&refuse, drive.letter) {
        names = std::fs::read_dir(root_of(l)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !["$recycle.bin", "system volume information"].contains(&n.to_lowercase().as_str())).collect();
        names.sort_by_key(|n| winfs::sort_key(n));
    }
    let more = names.len().saturating_sub(6);
    names.truncate(6);
    View { rooms: rooms(&drive, all), external: drive.external(), choices: drive.choices(), password: drive.password(), refuse, holds: names, more, drive }
}

#[tauri::command]
pub async fn format_drives(core: Shared<'_>) -> Result<Vec<View>, String> {
    let core = core.inner().clone();
    crate::quick(move || {
        let keep = keep(Some(&core));
        let all = listed()?;
        Ok(all.iter().map(|d| view(d.clone(), &all, &keep)).collect())
    }).await
}

#[derive(Clone, Serialize)]
struct Step { letter: char, percent: u32 }

/// Lo que se enseñó puede tener ya un rato: se vuelve a mirar todo antes de copiar y antes de formatear.
fn vetted(core: &Core, drive: &Drive, typed: &str) -> Result<Drive, String> {
    let now = listed()?.into_iter().find(|d| d.letter == drive.letter && d.letter.is_some()).ok_or("Ese disco ya no está")?;
    if !rules::same(drive, &now) {
        return Err(explain(CHANGED));
    }
    if let Some(why) = rules::refuse(&now, &keep(Some(core))) {
        return Err(why);
    }
    if typed.trim() != now.password() {
        return Err("Lo que has escrito no es el nombre del disco".into());
    }
    Ok(now)
}

/// Copia el disco entero en otro. Devuelve dónde está la copia, que `format_drive` vuelve a comprobar.
#[tauri::command]
pub async fn rescue_drive(app: AppHandle, core: Shared<'_>, drive: Drive, to: char, typed: String) -> Result<PathBuf, String> {
    crate::heavy(app, core.inner().clone(), move |core, job| {
        let now = vetted(core, &drive, &typed)?;
        let room = rooms(&now, &listed()?).into_iter().find(|r| r.letter == to).ok_or("No cabe en ese disco")?;
        let from = root_of(now.letter.unwrap_or_default());
        Ok(rescue::make(&now, &from, &root_of(to), room.free, job)?.dir)
    }).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn format_drive(app: AppHandle, core: Shared<'_>, drive: Drive, filesystem: String, label: String, full: bool, typed: String, copy: Option<PathBuf>, force: bool) -> Result<(), String> {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    let core = core.inner().clone();
    crate::quick(move || {
        let label = rules::label(&label, &filesystem)?;
        let now = vetted(&core, &drive, &typed)?;
        let letter = now.letter.unwrap_or_default();
        drop(core.busy.try_lock().ok_or("Ya hay una operación en marcha")?);
        if let Some(dir) = copy {
            let never = AtomicBool::new(false);
            // No se fía de que la copia se hiciera: comprueba que está entera y que el disco sigue igual.
            if !rescue::load(&dir)?.current(&root_of(letter), &refile_core::Job { progress: &|_, _, _| {}, cancel: &never }) {
                return Err("El disco ha cambiado desde que se copió, así que no se ha formateado. Empieza de nuevo".into());
            }
        }
        if RUNNING.swap(true, SeqCst) {
            return Err("Ya se está formateando un disco".into());
        }
        let order = Order { drive: now, filesystem, label, full, force };
        // Nada nuestro puede estar usándolo: Windows se negaría.
        core.usage.lock().retain(|m| winfs::drive_letter(&m.usage.root) != Some(letter));
        core.shelf.close(letter);
        log::note(&format!("Formatear {letter}: ({}, {})", order.filesystem, if full { "completo" } else { "rápido" }));
        let tell = |percent: u32| { let _ = app.emit("formato", Step { letter, percent }); };
        let done = if demo().is_some() { pretend(tell, root_of(letter).with_extension("enuso").exists() && !force) } else { std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| launch(&exe, &order, tell)) };
        RUNNING.store(false, SeqCst);
        match &done {
            // Deshacer algo que estaba ahí ya no tiene sentido.
            Ok(()) => core.history.lock().clear(),
            Err(e) => log::note(&format!("No se ha formateado {letter}: {e}")),
        }
        done
    }).await
}

/// Copias de discos formateados que hay ahora mismo a mano.
#[tauri::command]
pub async fn rescues() -> Result<Vec<Rescue>, String> {
    crate::quick(|| {
        let places: Vec<PathBuf> = if demo().is_some() { listed().unwrap_or_default().into_iter().filter_map(|d| d.letter).map(root_of).collect() } else { winfs::volumes().into_iter().filter(|v| !v.remote).map(|v| root_of(v.letter)).collect() };
        Ok(rescue::list(&places))
    }).await
}

#[tauri::command]
pub async fn rescue_back(app: AppHandle, core: Shared<'_>, dir: PathBuf, to: char) -> Result<refile_core::transfer::TransferReport, String> {
    crate::heavy(app, core.inner().clone(), move |_, job| rescue::load(&dir)?.give_back(&root_of(to), &crate::shell::recycle, job)).await
}

/// La copia, a la papelera.
#[tauri::command]
pub async fn rescue_drop(app: AppHandle, core: Shared<'_>, dir: PathBuf) -> Result<(), String> {
    crate::heavy(app, core.inner().clone(), move |_, _| crate::shell::recycle(&[rescue::load(&dir)?.dir])).await
}

/// En las pruebas se ve todo menos lo de verdad.
fn pretend(tell: impl Fn(u32), busy: bool) -> Result<(), String> {
    if busy {
        return Err(explain(IN_USE));
    }
    for n in (0..=100).step_by(20) {
        tell(n);
        std::thread::sleep(Duration::from_millis(450));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lee los discos del equipo, sin pasar por nada que formatee. Solo en GitHub.
    #[test]
    fn el_disco_de_windows_sale_prohibido() {
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
            return;
        }
        let all = drives().unwrap();
        let home = std::env::var("SystemDrive").unwrap().chars().next().unwrap();
        let c = all.iter().find(|d| d.letter == Some(home)).expect("sale el disco de Windows");
        assert!(c.system && c.total > 0 && c.disks.len() == 1 && !c.device.is_empty() && c.volume.starts_with(r"\\?\Volume{"), "{c:?}");
        assert!(rules::refuse(c, &[]).is_some());
    }

    #[test]
    fn el_encargo_llega_entero() {
        let order = Order { drive: Drive { letter: Some('F'), label: "año \"raro\" \\".into(), ..Default::default() }, filesystem: "exFAT".into(), label: "Ñu".into(), full: true, force: false };
        let back: Order = serde_json::from_slice(&unhex(&hex(&serde_json::to_vec(&order).unwrap())).unwrap()).unwrap();
        assert_eq!((back.drive.label, back.label, back.full), (order.drive.label, order.label, true));
        assert!(unhex("abc").is_none() && unhex("zz").is_none() && unhex("añ").is_none());
        let name = format!(r"Local\ReFilePrueba-{}", std::process::id());
        let (a, b) = (Shared32::open(&name, true).unwrap(), Shared32::open(&name, false).unwrap());
        b.cell().store(42, SeqCst);
        assert_eq!(a.cell().load(SeqCst), 42);
    }

    /// Formatea de verdad, y solo en el Windows de usar y tirar de GitHub, un disco virtual que crea la prueba
    /// (`pruebas/formatear.ps1`). En cualquier otro sitio no hace nada.
    #[test]
    #[ignore = "formatea de verdad: solo en GitHub, con un disco virtual"]
    fn formatear_de_verdad() {
        let Some(letter) = std::env::var("REFILE_DISCO_VIRTUAL").ok().and_then(|l| l.chars().next()) else { return };
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"), "aquí no");
        let find = || drives().unwrap().into_iter().find(|d| d.letter == Some(letter)).expect("está el disco virtual");
        let (fs, label, full) = (std::env::var("FS").unwrap(), std::env::var("NOMBRE").unwrap(), std::env::var("COMPLETO").is_ok());
        let d = find();
        println!("{d:?}");
        assert!(d.total < 2 << 30 && (d.model.contains("Virtual") || d.label == "TROZO"), "no es un disco de la prueba");
        assert_eq!(rules::refuse(&d, &keep(None)), None);
        let order = Order { drive: d.clone(), filesystem: fs.clone(), label: label.clone(), full, force: false };
        if std::env::var_os("EN_USO").is_some() {
            let done = carry_out(&order, |_| {});
            println!("en uso: {done:?}");
            assert_eq!(done, Err(IN_USE));
            assert_eq!(find().serial, d.serial, "con un archivo abierto no se toca");
            return;
        }
        if std::env::var_os("NO_SE_PUEDE").is_some() {
            let done = carry_out(&order, |_| {});
            println!("se niega: {done:?}");
            assert_eq!(done, Err(REFUSED));
            assert_eq!(find().serial, d.serial, "y no se toca");
            return;
        }
        // Con cualquier dato cambiado no lo toca.
        for wrong in [Drive { serial: d.serial ^ 1, ..d.clone() }, Drive { total: d.total + 1, ..d.clone() }, Drive { device: "otro".into(), ..d.clone() }] {
            assert_eq!(carry_out(&Order { drive: wrong, ..order.clone() }, |_| {}), Err(CHANGED));
        }
        assert_eq!(find().serial, d.serial, "sigue intacto");
        let seen = std::sync::Arc::new(parking_lot::Mutex::new(vec![]));
        let start = std::time::Instant::now();
        match std::env::var_os("REFILE_EXE") {
            Some(exe) => launch(&PathBuf::from(exe), &order, |n| seen.lock().push(n)).unwrap(),
            None => { let s = seen.clone(); carry_out(&order, move |n| s.lock().push(n)).unwrap() }
        }
        seen.lock().dedup();
        println!("hecho en {:?}; avance: {:?}", start.elapsed(), seen.lock());
        let now = find();
        assert!(now.filesystem.eq_ignore_ascii_case(&fs) && now.label.eq_ignore_ascii_case(&label) && now.serial != d.serial, "{now:?}");
        assert!(!PathBuf::from(format!("{letter}:\\antes.txt")).exists());
    }

    /// Como `formatear_de_verdad`, pero con un USB de un PC normal, por donde pasa el programa: copia, permiso de
    /// Windows, formateo y devolver la copia. Solo con el identificador exacto del USB puesto a mano, y solo si es
    /// extraíble, pequeño y no es de Windows (`pruebas/usb.ps1`).
    #[test]
    #[ignore = "borra un USB de verdad: hay que decirle cuál"]
    fn formatear_este_usb() {
        let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
        let (Some(volume), Some(exe)) = (var("REFILE_USB"), var("REFILE_EXE")) else { return };
        let all = drives().unwrap();
        let d = all.iter().find(|d| d.volume.eq_ignore_ascii_case(&volume)).expect("ese USB no está").clone();
        println!("{d:?}");
        assert!(d.kind == 2 && d.bus == 7 && !d.system && d.neighbours.is_empty() && d.total < 32 << 30, "no es un USB pequeño");
        assert_eq!(rules::refuse(&d, &keep(None)), None);
        let (fs, label, letter) = (var("FS").unwrap(), var("NOMBRE").unwrap_or_default(), d.letter.unwrap());
        let root = root_of(letter);
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let job = refile_core::Job { progress: &|_, _, _| {}, cancel: &cancel };
        // Con el sitio de la copia puesto, se guarda y se comprueba antes, y al final se devuelve.
        let copy = var("COPIA").map(|to| {
            let r = rescue::make(&d, &root, &PathBuf::from(to), u64::MAX, &job).unwrap();
            assert!(r.done && r.current(&root, &job));
            println!("copia: {} archivos, {} bytes", r.files, r.bytes);
            r
        });
        let order = Order { drive: d.clone(), filesystem: fs.clone(), label: label.clone(), full: var("COMPLETO").is_some(), force: false };
        let seen = parking_lot::Mutex::new(vec![]);
        let start = std::time::Instant::now();
        // Con otro número de serie, el que tiene permisos tampoco lo toca.
        if var("CAMBIADO").is_some() {
            let other = Order { drive: Drive { serial: d.serial ^ 1, ..d.clone() }, ..order.clone() };
            println!("cambiado: {:?}", launch(&PathBuf::from(&exe), &other, |_| {}));
            assert_eq!(drives().unwrap().iter().find(|x| x.letter == Some(letter)).unwrap().serial, d.serial, "sigue intacto");
        }
        let done = launch(&PathBuf::from(&exe), &order, |n| seen.lock().push(n));
        seen.lock().dedup();
        println!("hecho en {:?}: {done:?}; avance: {:?}", start.elapsed(), seen.lock());
        done.unwrap();
        let now = drives().unwrap().into_iter().find(|x| x.letter == Some(letter)).expect("sigue con su letra");
        println!("{now:?}");
        assert!(now.filesystem.eq_ignore_ascii_case(&fs) && now.label.eq_ignore_ascii_case(&label) && now.serial != d.serial);
        let left: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name()).filter(|n| !n.eq_ignore_ascii_case("System Volume Information")).collect();
        assert!(left.is_empty(), "queda {left:?}");
        if let Some(c) = copy {
            let back = rescue::load(&c.dir).unwrap().give_back(&root, &|_| Ok(()), &job).unwrap();
            println!("devueltos: {}, fallos: {:?}", back.files, back.failed.len());
            assert!(back.failed.is_empty() && back.files as u64 == c.files);
        }
    }
}
