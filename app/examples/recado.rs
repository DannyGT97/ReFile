//! Pide abrir algo al ReFile de pruebas igual que lo hace Windows, y dice cuántos ms ha tardado en aceptarlo.
//! `recado <carpeta>…` o `recado --inicio`. Solo conoce los nombres de prueba de `src/verb.rs`.
//!
//! `recado --escritorio <nombre> <programa> <argumento>…` lo abre en un escritorio de Windows aparte: ahí las
//! ventanas se abren, cogen el foco y se cierran de verdad, pero nadie las ve. `recado --mira <nombre>` dice
//! qué ventanas de ReFile hay en él y si se ven.
use windows::Win32::Foundation::{LPARAM, HWND, WAIT_OBJECT_0};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, IsWindowVisible};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::{BOOL, GUID, HSTRING, Interface, PWSTR};

const ALL: u32 = 0x1ff; // todo lo que se puede hacer en un escritorio propio

fn on_desktop(name: &str, command: Vec<String>) -> windows::core::Result<()> {
    // SAFETY: textos terminados en cero que viven durante las llamadas; los descriptores se cierran al salir.
    unsafe {
        let _desk = CreateDesktopW(&HSTRING::from(name), None, None, DESKTOP_CONTROL_FLAGS(0), ALL, None)?;
        let mut place: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut line: Vec<u16> = command.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(" ").encode_utf16().chain([0]).collect();
        let start = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(place.as_mut_ptr()), ..Default::default() };
        let mut made = PROCESS_INFORMATION::default();
        CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &start, &mut made)?;
        println!("{}", made.dwProcessId);
        // Mientras dure el programa hay que conservar el escritorio.
        while WaitForSingleObject(made.hProcess, 1000) != WAIT_OBJECT_0 {}
    }
    Ok(())
}

unsafe extern "system" fn tell(w: HWND, _: LPARAM) -> BOOL {
    let mut class = [0u16; 64];
    let mut cloaked = 0u32;
    // SAFETY: búferes propios con su tamaño.
    unsafe {
        let n = GetClassNameW(w, &mut class) as usize;
        if String::from_utf16_lossy(&class[..n]) == "Tauri Window" {
            let _ = DwmGetWindowAttribute(w, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            println!("{}", if !IsWindowVisible(w).as_bool() { "oculta" } else if cloaked != 0 { "tapada" } else { "visible" });
        }
    }
    true.into()
}

fn main() -> windows::core::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--escritorio") => return on_desktop(&args[1], args[2..].to_vec()),
        Some("--mira") => unsafe { // SAFETY: `tell` solo dura lo que la llamada.
            let desk = OpenDesktopW(&HSTRING::from(&args[1]), DESKTOP_CONTROL_FLAGS(0), false, ALL)?;
            let done = EnumDesktopWindows(Some(desk), Some(tell), LPARAM(0));
            let _ = CloseDesktop(desk);
            return done;
        },
        _ => {}
    }
    // SAFETY: llamadas COM corrientes en un solo hilo.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        for what in std::env::args().skip(1) {
            let home = what == "--inicio";
            let start = std::time::Instant::now();
            let name = GUID::try_from(if home { "B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4FA1" } else { "B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4FA0" })?;
            let errand: IExecuteCommand = CoCreateInstance(&name, None, CLSCTX_LOCAL_SERVER)?;
            if !home {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(what), None)?;
                let items: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
                errand.cast::<IObjectWithSelection>()?.SetSelection(&items)?;
            }
            errand.Execute()?;
            println!("{}", start.elapsed().as_millis());
        }
    }
    Ok(())
}
