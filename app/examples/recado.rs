//! Pide abrir algo al ReFile de pruebas igual que lo hace Windows, y dice cuántos ms ha tardado en aceptarlo.
//! `recado <carpeta>…` o `recado --inicio`. Solo conoce los nombres de prueba de `src/verb.rs`.
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HSTRING, Interface};

fn main() -> windows::core::Result<()> {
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
