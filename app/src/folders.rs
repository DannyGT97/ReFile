//! Abrir con ReFile las carpetas que abre Windows, Win+E, la papelera y «Este equipo».
//!
//! Solo se escribe en el registro del usuario (`HKCU\Software\Classes`), encima de lo de Windows, que
//! no se toca: al quitarlo todo vuelve a como estaba. Si ReFile desapareciera con esto puesto, Windows
//! no podría abrir ninguna carpeta; por eso solo se ofrece instalado, y el desinstalador lo quita.

use crate::verb;
use serde::Serialize;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR};

const WIN_E: &str = r"CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow";
const BIN: &str = "{645FF040-5081-101B-9F08-00AA002F954E}";
const COMPUTER: &str = "{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
/// Orden propia en el menú del Explorador. No cambia lo que hace el doble clic.
const MENU: [&str; 3] = [r"Directory\shell\ReFile", r"Drive\shell\ReFile", r"Directory\Background\shell\ReFile"];

/// Las pruebas escriben en una rama aparte: las carpetas del usuario ni se enteran.
fn root() -> &'static str {
    if crate::demo().is_some() { r"Software\ReFilePrueba\Classes" } else { r"Software\Classes" }
}

/// Lo que se cambia, con qué se llamaría a ReFile y cuál de los nombres de `verb` lo atiende.
fn verbs() -> [(String, &'static str, usize); 5] {
    [
        (r"Folder\shell\open".into(), "%1", 0), (r"Folder\shell\explore".into(), "%1", 0), (WIN_E.into(), "shell:MyComputerFolder", 1),
        (format!(r"CLSID\{BIN}\shell\open"), "shell:RecycleBinFolder", 0), (format!(r"CLSID\{COMPUTER}\shell\open"), "shell:MyComputerFolder", 1),
    ]
}

fn read(hive: HKEY, path: &str, name: &str) -> Option<String> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    let mut size = 0u32;
    // SAFETY: primero se pregunta el tamaño y después se lee en un búfer que lo tiene.
    unsafe {
        RegGetValueW(hive, &path, &name, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, None, Some(&mut size)).ok().ok()?;
        let mut b = vec![0u16; size as usize / 2 + 1];
        size = (b.len() * 2) as u32;
        RegGetValueW(hive, &path, &name, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut size)).ok().ok()?;
        Some(String::from_utf16_lossy(&b).split('\0').next().unwrap_or_default().to_string())
    }
}

fn write(path: &str, name: &str, value: &str) -> Result<(), String> {
    let text: Vec<u16> = value.encode_utf16().chain([0]).collect();
    // SAFETY: texto terminado en cero y tamaño en bytes.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(text.as_ptr().cast()), (text.len() * 2) as u32) }
        .ok().map_err(|e| e.message())
}

/// Borra una clave nuestra con lo de dentro y, hacia arriba, las que se queden vacías.
fn remove(root: &str, path: &str) {
    // SAFETY: solo se llama con rutas de este archivo, siempre dentro de `root`.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{root}\{path}"))) };
    let mut at = path;
    while let Some((up, _)) = at.rsplit_once('\\') {
        let key = HSTRING::from(format!(r"{root}\{up}"));
        let (mut k, mut keys, mut values) = (HKEY::default(), 1u32, 1u32);
        // SAFETY: la clave abierta se cierra siempre; los punteros son a variables locales.
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, &key, None, KEY_READ, &mut k).is_ok() {
                let _ = RegQueryInfoKeyW(k, None, None, None, Some(&mut keys), None, None, Some(&mut values), None, None, None, None);
                let _ = RegCloseKey(k);
            }
            if keys + values > 0 {
                return;
            }
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()));
        }
        at = up;
    }
}

/// Programa de una orden del registro: lo que va entre las primeras comillas o hasta el primer espacio.
fn program(command: &str) -> PathBuf {
    let c = command.trim();
    c.strip_prefix('"').map_or_else(|| c.split(' ').next(), |r| r.split('"').next()).unwrap_or_default().into()
}

fn ours(command: &str) -> bool {
    program(command).file_name().is_some_and(|n| n.eq_ignore_ascii_case("refile.exe") || (crate::demo().is_some() && std::env::current_exe().is_ok_and(|e| e.file_name() == Some(n))))
}

fn command(root: &str, verb: &str) -> Option<String> {
    read(HKEY_CURRENT_USER, &format!(r"{root}\{verb}\command"), "")
}

/// Otro programa que ya abre las carpetas. No se le quita: el usuario lo eligió.
fn other(root: &str) -> Option<String> {
    let mine = [r"Folder\shell\open", r"Directory\shell\open", r"Drive\shell\open"].iter().filter_map(|v| command(root, v));
    let all = [r"Directory\shell\open", r"Drive\shell\open"].iter().filter_map(|v| read(HKEY_LOCAL_MACHINE, &format!(r"Software\Classes\{v}\command"), ""));
    let found = mine.chain(all).find(|c| !c.is_empty() && !ours(c) && !program(c).file_name().is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe")))?;
    Some(program(&found).file_stem().unwrap_or_default().to_string_lossy().into_owned())
}

#[derive(Serialize)]
pub struct State {
    /// Windows abre las carpetas con ReFile.
    pub open: bool,
    /// «Abrir con ReFile» está en el menú del Explorador.
    menu: bool,
    able: bool,
    other: Option<String>,
    /// Desde dónde está abierto, si es el portable.
    portable: Option<PathBuf>,
    /// El instalado en este PC, si este es el portable.
    installed: Option<PathBuf>,
}

/// Lo que se apunta en Windows con la ruta del programa solo vale instalado: un portable se puede mover o borrar.
pub fn able() -> bool {
    if crate::demo().is_some() { std::env::var_os("REFILE_INSTALADO").is_some() } else { !crate::updates::portable() }
}

/// El ReFile instalado, cuando este es el portable.
fn other_installed() -> Option<PathBuf> {
    let at = if crate::demo().is_some() { std::env::var_os("REFILE_OTRO").map(PathBuf::from) } else { dirs::data_local_dir().map(|d| d.join(r"ReFile\refile.exe")) };
    at.filter(|e| !able() && crate::updates::installed(e))
}

pub fn state() -> State {
    let r = root();
    State { open: command(r, r"Folder\shell\open").is_some_and(|c| ours(&c)), menu: command(r, MENU[0]).is_some_and(|c| ours(&c)), able: able(), other: other(r), portable: std::env::current_exe().ok().filter(|_| !able()), installed: other_installed() }
}

fn put(root: &str, exe: &Path) -> Result<(), String> {
    let names = verb::names();
    for name in names {
        write(&format!(r"{root}\CLSID\{name}"), "", "ReFile")?;
        write(&format!(r"{root}\CLSID\{name}\LocalServer32"), "", &format!("\"{}\" {}", exe.display(), verb::SERVER))?;
    }
    for (verb, arg, name) in verbs() {
        let key = format!(r"{root}\{verb}\command");
        write(&key, "", &format!("\"{}\" \"{arg}\"", exe.display()))?;
        // Tapa el de Windows, que mandaría sobre la orden, y le dice a quién dar el recado.
        write(&key, "DelegateExecute", names[name])?;
    }
    Ok(())
}

fn take_away(root: &str) {
    for (verb, ..) in verbs() {
        if command(root, &verb).is_some_and(|c| ours(&c)) {
            remove(root, &verb);
        }
    }
    for name in verb::names() {
        remove(root, &format!(r"CLSID\{name}"));
    }
}

fn tell_windows() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    if crate::demo().is_none() {
        // SAFETY: sin punteros; solo avisa de que han cambiado las asociaciones.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
}

pub fn set_open(on: bool) -> Result<(), String> {
    let r = root();
    if on {
        if !able() {
            return Err("Solo se puede con la versión instalada: si el portable se moviera o se borrara, Windows no podría abrir carpetas".into());
        }
        if let Some(o) = other(r) {
            return Err(format!("Ya abre las carpetas {o}. Quítaselo antes en sus ajustes"));
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // O todo o nada: con la mitad puesta, unas carpetas se abrirían aquí y otras no.
        put(r, &exe).inspect_err(|_| take_away(r))?;
    } else {
        take_away(r);
    }
    tell_windows();
    Ok(())
}

pub fn set_menu(on: bool) -> Result<(), String> {
    let r = root();
    for verb in MENU {
        if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            write(&format!(r"{r}\{verb}"), "", refile_core::lang::pick("Abrir con ReFile", "Open with ReFile"))?;
            write(&format!(r"{r}\{verb}"), "Icon", &format!("\"{}\",0", exe.display()))?;
            write(&format!(r"{r}\{verb}\command"), "", &format!("\"{}\" \"%V\"", exe.display()))?;
        } else if command(r, verb).is_some_and(|c| ours(&c)) {
            remove(r, verb);
        }
    }
    tell_windows();
    Ok(())
}

/// Al arrancar: si las claves apuntan a un ReFile que ya no está, se corrigen o se quitan.
pub fn heal() {
    let r = root();
    let lost = |verb: &str| command(r, verb).is_some_and(|c| ours(&c) && !program(&c).exists());
    if lost(r"Folder\shell\open") {
        take_away(r);
        let _ = if able() { set_open(true) } else { Ok(()) };
        tell_windows();
    }
    // Puesto por una versión que todavía arrancaba un programa con cada carpeta.
    let kept = read(HKEY_CURRENT_USER, &format!(r"{r}\Folder\shell\open\command"), "DelegateExecute");
    if state().open && able() && kept.as_deref() != Some(verb::names()[0]) {
        let _ = set_open(true);
    }
    // El instalado manda: recupera lo que apunte a un portable, que se puede mover o borrar.
    let me = std::env::current_exe().unwrap_or_default();
    let astray = able() && command(r, MENU[0]).is_some_and(|c| ours(&c) && program(&c) != me && !crate::updates::installed(&program(&c)));
    if lost(MENU[0]) || astray {
        let _ = set_menu(true);
    }
}

/// ¿Le toca a este apuntarse para arrancar con Windows? Un portable no se lo quita al instalado.
pub fn may_take(command: &str) -> bool {
    able() || !crate::updates::installed(&program(command))
}

/// Lo que se puede enseñar al abrir ReFile.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Place {
    Dir { path: PathBuf, pick: Vec<PathBuf> },
    Bin,
    Home,
}

#[derive(Debug, PartialEq)]
pub enum Asked {
    Place(Place),
    /// Panel de control y demás sitios que no son carpetas: los sabe abrir el Explorador.
    Foreign(String),
}

/// Qué pide la línea de órdenes. El primero es el propio programa, como en `std::env::args`.
pub fn asked(args: &[String], cwd: &Path) -> Option<Asked> {
    // Lo ha arrancado Windows para darle un recado: añade por su cuenta «-Embedding», que no es una carpeta.
    if args.iter().any(|a| a == verb::SERVER) {
        return None;
    }
    // «"C:\"» llega como «C:"»: para Windows, `\"` es una comilla escrita.
    let text = args.iter().skip(1).find(|a| !a.starts_with("--"))?.trim_end_matches('"').trim();
    if text.is_empty() {
        return None;
    }
    let low = text.to_lowercase();
    if low.contains("recyclebinfolder") || low == format!("::{BIN}").to_lowercase() {
        return Some(Asked::Place(Place::Bin));
    }
    if low == "shell:mycomputerfolder" || low == format!("::{COMPUTER}").to_lowercase() {
        return Some(Asked::Place(Place::Home));
    }
    if low.starts_with("::") || low.starts_with("shell:") {
        return Some(Asked::Foreign(text.into()));
    }
    let (select, text) = if low.starts_with("/select,") { (true, text["/select,".len()..].trim_matches(['"', ' '])) } else { (false, text) };
    let path = if text.len() == 2 && text.ends_with(':') { PathBuf::from(format!("{text}\\")) } else { cwd.join(text) };
    let up = path.parent().map(Path::to_path_buf);
    Some(Asked::Place(match up {
        Some(up) if select || path.is_file() => Place::Dir { path: up, pick: vec![path] },
        _ => Place::Dir { path, pick: vec![] },
    }))
}

/// Si Windows abre las carpetas con ReFile, puede que detrás diga qué archivo hay que marcar.
pub fn listen(app: &tauri::AppHandle, place: &Place) {
    if let Place::Dir { path, pick } = place && pick.is_empty() && state().open {
        let app = app.clone();
        crate::select::listen(path.clone(), move |pick| {
            if let Some(up) = pick[0].parent().map(Path::to_path_buf) {
                crate::background::show_at(&app, Place::Dir { path: up, pick });
            }
        });
    }
}

/// El Explorador de Windows, por su ruta: con ReFile en su lugar, abrirlo de otro modo volvería aquí.
pub fn explorer() -> std::process::Command {
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| r"C:\Windows".into());
    std::process::Command::new(windows.join("explorer.exe"))
}

/// Enseña algo en el Explorador de Windows, marcado dentro de su carpeta.
pub fn reveal(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // Un nombre de archivo no puede llevar comillas, así que no hay nada que escapar.
    let line = if path.parent().is_some() { format!("/select,\"{}\"", path.display()) } else { format!("\"{}\"", path.display()) };
    explorer().raw_arg(line).spawn().map(drop).map_err(|e| e.to_string())
}

/// Órdenes sin ventana: `--carpetas si|no`. «no» devuelve las carpetas al Explorador aunque ReFile no abra.
pub fn by_command(args: &[String]) -> Option<i32> {
    let i = args.iter().position(|a| a == "--carpetas")?;
    Some(match args.get(i + 1).map(String::as_str) {
        Some("si") => set_open(true).is_err() as i32,
        Some("no") => set_open(false).is_err() as i32,
        _ => 2,
    })
}

#[tauri::command]
pub async fn folders_state() -> State {
    state()
}

/// Abre el instalado. Este, al verlo llegar, le deja el sitio (`background::called_again`).
#[tauri::command]
pub async fn open_installed() -> Result<(), String> {
    let exe = other_installed().ok_or("No hay ningún ReFile instalado")?;
    std::process::Command::new(exe).spawn().map(drop).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_folders(on: bool) -> Result<(), String> {
    set_open(on)
}

#[tauri::command]
pub async fn set_folder_menu(on: bool) -> Result<(), String> {
    set_menu(on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_pone_y_se_quita_sin_dejar_rastro() {
        let base = format!(r"Software\ReFilePrueba-{}", std::process::id());
        let r = format!(r"{base}\Classes");
        let there = |p: &str| command(&r, p);
        // Lo que ya tuviera el usuario se queda como estaba.
        write(&format!(r"{r}\Directory\shell\otro\command"), "", "otro.exe").unwrap();
        write(&format!(r"{r}\Folder"), "suyo", "x").unwrap();
        let exe = Path::new(r"C:\Un sitio\refile.exe");
        put(&r, exe).unwrap();
        assert_eq!(there(r"Folder\shell\open").unwrap(), r#""C:\Un sitio\refile.exe" "%1""#);
        assert_eq!(read(HKEY_CURRENT_USER, &format!(r"{r}\{WIN_E}\command"), "DelegateExecute").unwrap(), verb::names()[1]);
        assert!(read(HKEY_CURRENT_USER, &format!(r"{r}\CLSID\{}\LocalServer32", verb::names()[0]), "").unwrap().ends_with("--recados"));
        take_away(&r);
        for (v, ..) in verbs() {
            assert!(there(&v).is_none(), "{v}");
        }
        assert_eq!(read(HKEY_CURRENT_USER, &format!(r"{r}\Folder"), "suyo").unwrap(), "x");
        assert_eq!(there(r"Directory\shell\otro").unwrap(), "otro.exe");
        let mut k = HKEY::default();
        assert!(unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{r}\CLSID")), None, KEY_READ, &mut k) }.is_err(), "sin claves vacías");
        // Lo de otro programa ni se tapa ni se quita.
        write(&format!(r"{r}\Folder\shell\open\command"), "", r#""C:\Otro\Files.exe" "%1""#).unwrap();
        assert_eq!(other(&r).unwrap(), "Files");
        take_away(&r);
        assert!(there(r"Folder\shell\open").is_some());
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(base.as_str())) };
    }

    #[test]
    fn lo_que_pide_la_linea_de_ordenes() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("un archivo.txt");
        std::fs::write(&file, "x").unwrap();
        let ask = |a: &str| asked(&["refile.exe".into(), a.into()], t.path());
        let dir = |p: &Path, pick: Option<&Path>| Some(Asked::Place(Place::Dir { path: p.into(), pick: pick.map(Into::into).into_iter().collect() }));
        assert_eq!(ask("C:\""), dir(Path::new(r"C:\"), None), "la raíz de un disco");
        assert_eq!(ask(r"C:\"), dir(Path::new(r"C:\"), None));
        assert_eq!(ask(&t.path().display().to_string()), dir(t.path(), None));
        assert_eq!(ask(&file.display().to_string()), dir(t.path(), Some(&file)));
        assert_eq!(ask(&format!("/select,\"{}\"", file.display())), dir(t.path(), Some(&file)));
        assert_eq!(ask("shell:RecycleBinFolder"), Some(Asked::Place(Place::Bin)));
        assert_eq!(ask("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), Some(Asked::Place(Place::Home)));
        assert_eq!(ask("::{26EE0668-A00A-44D7-9371-BEB064C98683}"), Some(Asked::Foreign("::{26EE0668-A00A-44D7-9371-BEB064C98683}".into())));
        assert_eq!(ask("--segundo-plano"), None);
        assert_eq!(asked(&["refile.exe".into(), verb::SERVER.into(), "-Embedding".into()], t.path()), None, "así lo arranca Windows");
        assert_eq!(asked(&["refile.exe".into()], t.path()), None);
    }
}
