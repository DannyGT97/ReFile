//! Windows pide abrir una carpeta hablando con el ReFile que ya está en marcha, sin arrancar otro.
//!
//! Arrancar un programa solo para dar un recado cuesta de 0,2 a 0,8 s con el antivirus mirando. Una orden
//! del registro puede llevar, en vez de un programa, el nombre de un objeto (`DelegateExecute`): Windows lo
//! busca entre los que haya en marcha y, si no hay ninguno, arranca ReFile con `--recados`.

use crate::{background, folders};
use parking_lot::Mutex;
use std::path::Path;
use tauri::AppHandle;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::{BOOL, GUID, IUnknown, Interface, PCWSTR, Ref, Result, implement};

/// Con este argumento lo arranca Windows para darle un recado.
pub const SERVER: &str = "--recados";
/// Las pruebas usan otros nombres: con los de verdad, abrir una carpeta en este PC acabaría en ellas.
const REAL: [&str; 2] = ["{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4F10}", "{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4F11}"];
const TEST: [&str; 2] = ["{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4FA0}", "{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4FA1}"];

/// Los dos nombres: el que abre lo que le señalen y el que siempre abre Inicio (Win+E).
pub fn names() -> [&'static str; 2] {
    if crate::demo().is_some() { TEST } else { REAL }
}

fn guid(name: &str) -> Result<GUID> {
    GUID::try_from(name.trim_matches(['{', '}']))
}

type Order = Box<dyn Fn(String) + Send + Sync>;

/// Un recado: Windows lo crea, le dice sobre qué es y le manda hacerlo.
#[implement(IExecuteCommand, IObjectWithSelection)]
struct Errand {
    order: std::sync::Arc<Order>,
    about: Mutex<Option<AgileItems>>,
    /// Siempre lo mismo, señalen lo que señalen.
    fixed: Option<&'static str>,
}

type AgileItems = windows::core::AgileReference<IShellItemArray>;

fn no<T>() -> Result<T> {
    Err(E_NOTIMPL.into())
}

impl IObjectWithSelection_Impl for Errand_Impl {
    fn SetSelection(&self, items: Ref<IShellItemArray>) -> Result<()> {
        *self.about.lock() = items.as_ref().and_then(|i| windows::core::AgileReference::new(i).ok());
        Ok(())
    }
    fn GetSelection(&self, _: *const GUID, _: *mut *mut core::ffi::c_void) -> Result<()> { no() }
}

impl IExecuteCommand_Impl for Errand_Impl {
    fn SetKeyState(&self, _: u32) -> Result<()> { Ok(()) }
    fn SetParameters(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn SetPosition(&self, _: &POINT) -> Result<()> { Ok(()) }
    fn SetShowWindow(&self, _: i32) -> Result<()> { Ok(()) }
    fn SetNoShowUI(&self, _: BOOL) -> Result<()> { Ok(()) }
    fn SetDirectory(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn Execute(&self) -> Result<()> {
        if let Some(what) = self.fixed {
            (self.order)(what.into());
            return Ok(());
        }
        let Some(items) = self.about.lock().take() else { return Err(E_INVALIDARG.into()) };
        // SAFETY: llamadas COM corrientes; el texto lo reserva Windows y se libera.
        unsafe {
            let items = items.resolve()?;
            // Con muchas señaladas a la vez no se abren cien pestañas.
            for i in 0..items.GetCount()?.min(15) {
                let text = items.GetItemAt(i)?.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?;
                let what = text.to_string();
                CoTaskMemFree(Some(text.0.cast()));
                (self.order)(what?);
            }
        }
        Ok(())
    }
}

/// Donde Windows pide recados nuevos.
#[implement(IClassFactory)]
struct Office {
    order: std::sync::Arc<Order>,
    fixed: Option<&'static str>,
}

impl IClassFactory_Impl for Office_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, kind: *const GUID, out: *mut *mut core::ffi::c_void) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let errand: IUnknown = Errand { order: self.order.clone(), about: Mutex::new(None), fixed: self.fixed }.into();
        // SAFETY: punteros de COM, válidos durante la llamada.
        unsafe { errand.query(kind, out).ok() }
    }
    fn LockServer(&self, _: BOOL) -> Result<()> { Ok(()) }
}

/// Abre la ventanilla. Dura lo que dure el programa.
fn attend(names: [&str; 2], order: Order) -> Result<()> {
    let order = std::sync::Arc::new(order);
    let (tx, rx) = std::sync::mpsc::channel();
    let names = names.map(guid);
    std::thread::spawn(move || {
        // SAFETY: este hilo no acaba nunca, así que lo que registra sigue valiendo.
        let done = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().and_then(|()| {
                for (name, fixed) in names.into_iter().zip([None, Some("shell:MyComputerFolder")]) {
                    let office: IClassFactory = Office { order: order.clone(), fixed }.into();
                    CoRegisterClassObject(&name?, &office, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE)?;
                }
                Ok(())
            })
        };
        let good = done.is_ok();
        let _ = tx.send(done);
        if good {
            loop {
                std::thread::park();
            }
        }
    });
    rx.recv().unwrap_or_else(|_| Err(E_FAIL.into()))
}

pub fn listen(app: &AppHandle) {
    let app = app.clone();
    let order = move |what: String| { crate::log::trace(&format!("recado: {what}")); match folders::asked(&["refile.exe".into(), what], Path::new(r"C:\")) {
        Some(folders::Asked::Place(p)) => {
            folders::listen(&app, &p);
            background::show_at(&app, p);
        }
        // Panel de control y demás: los sabe abrir el Explorador.
        Some(folders::Asked::Foreign(what)) => { let _ = folders::explorer().arg(what).spawn(); }
        None => crate::window::show(&app),
    } };
    if let Err(e) = attend(names(), Box::new(order)) {
        crate::log::note(&format!("Windows tendrá que arrancar ReFile con cada carpeta: {}", e.message()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use windows::core::HSTRING;

    /// Pide abrir algo como lo hace Windows.
    fn ask(name: &str, path: Option<&Path>) {
        unsafe {
            let errand: IExecuteCommand = CoCreateInstance(&guid(name).unwrap(), None, CLSCTX_LOCAL_SERVER).unwrap();
            if let Some(p) = path {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p), None).unwrap();
                let items: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item).unwrap();
                errand.cast::<IObjectWithSelection>().unwrap().SetSelection(&items).unwrap();
            }
            errand.Execute().unwrap();
        }
    }

    #[test]
    fn llegan_los_recados_sin_arrancar_nada() {
        const NAMES: [&str; 2] = ["{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4FB0}", "{B7D0A3C2-5E0F-4B0B-9C52-7E1C6A9E4FB1}"];
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        attend(NAMES, Box::new(move |w| tx.lock().send(w).unwrap())).unwrap();
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap() };
        let t = tempfile::tempdir().unwrap();
        let folder = t.path().join("año, con espacios");
        std::fs::create_dir(&folder).unwrap();
        ask(NAMES[0], Some(&folder));
        assert!(rx.recv_timeout(Duration::from_secs(3)).unwrap().ends_with("año, con espacios"));
        let start = Instant::now();
        for _ in 0..20 {
            ask(NAMES[0], Some(&folder));
        }
        assert!(start.elapsed() < Duration::from_secs(1), "20 recados en {:?}", start.elapsed());
        ask(NAMES[0], Some(Path::new("C:\\")));
        assert_eq!(rx.iter().nth(20).unwrap(), "C:\\");
        ask(NAMES[1], None);
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "shell:MyComputerFolder");
    }
}
