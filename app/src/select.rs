//! El «mostrar en carpeta» de otros programas (`SHOpenFolderAndSelectItems`) con ReFile en lugar del
//! Explorador. Windows abre la carpeta con ReFile pero no le dice qué archivo marcar: busca en su lista
//! una ventana del Explorador con esa carpeta y se lo pide a ella. Aquí se apunta en esa lista, unos
//! segundos, una ventana que no se ve y que solo sabe recibir ese encargo.
//!
//! Adaptado de `rf-win/src/shell_window.rs`, de RustyFiles (licencia MIT, © 2026 Özer Güzel; el texto
//! completo está en NOTICE).

use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::IOleWindow_Impl;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::{InitVariantFromBuffer, VARIANT};
use windows::Win32::UI::Controls::LPFNSVADDPROPSHEETPAGE;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, GUID, HRESULT, HSTRING, IUnknown, IUnknownImpl, Interface, PCWSTR, Ref, Result, implement, w};

/// Cuánto se espera el encargo. La carpeta se abre sin esperar a esto.
const WAIT: Duration = Duration::from_secs(4);
/// Si son varios archivos, llegan de uno en uno.
const MORE: Duration = Duration::from_millis(200);
const PICKED: u32 = WM_APP + 1;

#[implement(IWebBrowserApp, IServiceProvider, IShellView)]
struct Stand {
    hwnd: HWND,
    /// La carpeta, como la nombra Windows por dentro.
    folder: Vec<u8>,
    picked: Arc<Mutex<Vec<PathBuf>>>,
}

fn no<T>() -> Result<T> {
    Err(E_NOTIMPL.into())
}

impl IDispatch_Impl for Stand_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> { Ok(0) }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> { no() }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> { no() }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> { no() }
}

impl IWebBrowser_Impl for Stand_Impl {
    fn GoBack(&self) -> Result<()> { no() }
    fn GoForward(&self) -> Result<()> { no() }
    fn GoHome(&self) -> Result<()> { no() }
    fn GoSearch(&self) -> Result<()> { no() }
    fn Navigate(&self, _: &BSTR, _: *const VARIANT, _: *const VARIANT, _: *const VARIANT, _: *const VARIANT) -> Result<()> { no() }
    fn Refresh(&self) -> Result<()> { Ok(()) }
    fn Refresh2(&self, _: *const VARIANT) -> Result<()> { Ok(()) }
    fn Stop(&self) -> Result<()> { Ok(()) }
    fn Application(&self) -> Result<IDispatch> { self.to_interface::<IWebBrowserApp>().cast() }
    fn Parent(&self) -> Result<IDispatch> { self.to_interface::<IWebBrowserApp>().cast() }
    fn Container(&self) -> Result<IDispatch> { no() }
    /// El «documento» es esto mismo, que sabe dar la vista.
    fn Document(&self) -> Result<IDispatch> { self.to_interface::<IWebBrowserApp>().cast() }
    fn TopLevelContainer(&self) -> Result<VARIANT_BOOL> { Ok(VARIANT_TRUE) }
    fn Type(&self) -> Result<BSTR> { Ok("File Folder".into()) }
    fn Left(&self) -> Result<i32> { Ok(0) }
    fn SetLeft(&self, _: i32) -> Result<()> { Ok(()) }
    fn Top(&self) -> Result<i32> { Ok(0) }
    fn SetTop(&self, _: i32) -> Result<()> { Ok(()) }
    fn Width(&self) -> Result<i32> { Ok(0) }
    fn SetWidth(&self, _: i32) -> Result<()> { Ok(()) }
    fn Height(&self) -> Result<i32> { Ok(0) }
    fn SetHeight(&self, _: i32) -> Result<()> { Ok(()) }
    fn LocationName(&self) -> Result<BSTR> { Ok("ReFile".into()) }
    fn LocationURL(&self) -> Result<BSTR> { no() }
    fn Busy(&self) -> Result<VARIANT_BOOL> { Ok(VARIANT_FALSE) }
}

impl IWebBrowserApp_Impl for Stand_Impl {
    fn Quit(&self) -> Result<()> { Ok(()) }
    fn ClientToWindow(&self, _: *mut i32, _: *mut i32) -> Result<()> { no() }
    fn PutProperty(&self, _: &BSTR, _: &VARIANT) -> Result<()> { no() }
    fn GetProperty(&self, _: &BSTR) -> Result<VARIANT> { no() }
    fn Name(&self) -> Result<BSTR> { Ok("ReFile".into()) }
    fn HWND(&self) -> Result<SHANDLE_PTR> { Ok(SHANDLE_PTR(self.hwnd.0 as isize)) }
    fn FullName(&self) -> Result<BSTR> { no() }
    fn Path(&self) -> Result<BSTR> { no() }
    fn Visible(&self) -> Result<VARIANT_BOOL> { Ok(VARIANT_TRUE) }
    fn SetVisible(&self, _: VARIANT_BOOL) -> Result<()> { Ok(()) }
    fn StatusBar(&self) -> Result<VARIANT_BOOL> { Ok(VARIANT_FALSE) }
    fn SetStatusBar(&self, _: VARIANT_BOOL) -> Result<()> { Ok(()) }
    fn StatusText(&self) -> Result<BSTR> { Ok(BSTR::new()) }
    fn SetStatusText(&self, _: &BSTR) -> Result<()> { Ok(()) }
    fn ToolBar(&self) -> Result<i32> { Ok(0) }
    fn SetToolBar(&self, _: i32) -> Result<()> { Ok(()) }
    fn MenuBar(&self) -> Result<VARIANT_BOOL> { Ok(VARIANT_FALSE) }
    fn SetMenuBar(&self, _: VARIANT_BOOL) -> Result<()> { Ok(()) }
    fn FullScreen(&self) -> Result<VARIANT_BOOL> { Ok(VARIANT_FALSE) }
    fn SetFullScreen(&self, _: VARIANT_BOOL) -> Result<()> { Ok(()) }
}

impl IServiceProvider_Impl for Stand_Impl {
    /// Pida lo que pida, se le da la vista: es lo único que hay.
    fn QueryService(&self, _: *const GUID, riid: *const GUID, out: *mut *mut core::ffi::c_void) -> Result<()> {
        let me: IUnknown = self.to_interface::<IShellView>().cast()?;
        // SAFETY: los dos punteros vienen de COM, que los garantiza durante la llamada.
        unsafe { me.query(riid, out).ok() }
    }
}

impl IOleWindow_Impl for Stand_Impl {
    fn GetWindow(&self) -> Result<HWND> { Ok(self.hwnd) }
    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> { no() }
}

impl IShellView_Impl for Stand_Impl {
    fn TranslateAccelerator(&self, _: *const MSG) -> HRESULT { S_FALSE }
    fn EnableModeless(&self, _: BOOL) -> Result<()> { Ok(()) }
    fn UIActivate(&self, _: u32) -> Result<()> { Ok(()) }
    fn Refresh(&self) -> Result<()> { Ok(()) }
    fn CreateViewWindow(&self, _: Ref<IShellView>, _: *const FOLDERSETTINGS, _: Ref<IShellBrowser>, _: *const RECT) -> Result<HWND> { no() }
    fn DestroyViewWindow(&self) -> Result<()> { Ok(()) }
    fn GetCurrentInfo(&self) -> Result<FOLDERSETTINGS> { Ok(FOLDERSETTINGS::default()) }
    fn AddPropertySheetPages(&self, _: u32, _: LPFNSVADDPROPSHEETPAGE, _: LPARAM) -> Result<()> { no() }
    fn SaveViewState(&self) -> Result<()> { Ok(()) }
    /// El encargo: marcar esto.
    fn SelectItem(&self, item: *const ITEMIDLIST, flags: u32) -> Result<()> {
        if item.is_null() || flags & (SVSI_SELECT.0 | SVSI_FOCUSED.0 | SVSI_ENSUREVISIBLE.0 | SVSI_EDIT.0) as u32 == 0 {
            return Ok(());
        }
        // SAFETY: `folder` es una lista completa y `item` lo garantiza COM; lo que se reserva se libera.
        unsafe {
            let full = ILCombine(Some(self.folder.as_ptr().cast()), Some(item));
            if full.is_null() {
                return Ok(());
            }
            let name = SHGetNameFromIDList(full, SIGDN_FILESYSPATH);
            ILFree(Some(full));
            if let Ok(name) = name {
                let path = name.to_string().ok().map(PathBuf::from);
                CoTaskMemFree(Some(name.0.cast()));
                if let Some(path) = path {
                    let mut all = self.picked.lock();
                    if !all.contains(&path) {
                        all.push(path);
                    }
                    let _ = PostMessageW(Some(self.hwnd), PICKED, WPARAM(0), LPARAM(0));
                }
            }
        }
        Ok(())
    }
    fn GetItemObject(&self, _: &_SVGIO, _: *const GUID, out: *mut *mut core::ffi::c_void) -> Result<()> {
        if !out.is_null() {
            // SAFETY: puntero de salida de COM, ya comprobado.
            unsafe { *out = std::ptr::null_mut() };
        }
        Err(E_NOINTERFACE.into())
    }
}

/// Una carpeta tiene dos nombres internos según quién la nombre (Chrome y Edge usan el segundo), y Windows
/// solo encuentra la ventana por el mismo que le dieron: hay que apuntarse con los dos.
fn names(folder: &Path) -> Vec<Vec<u8>> {
    let text = HSTRING::from(folder);
    let mut all: Vec<Vec<u8>> = vec![];
    // SAFETY: las listas las reserva Windows, se copian enteras y se liberan.
    unsafe {
        let mut parsed = std::ptr::null_mut();
        let _ = SHParseDisplayName(&text, None, &mut parsed, 0, None);
        for id in [parsed, ILCreateFromPathW(&text)] {
            if !id.is_null() {
                let bytes = std::slice::from_raw_parts(id.cast::<u8>(), ILGetSize(Some(id)) as usize).to_vec();
                ILFree(Some(id));
                if !all.contains(&bytes) {
                    all.push(bytes);
                }
            }
        }
    }
    all
}

/// Espera a que Windows diga qué marcar en esa carpeta. Bloquea: va en su propio hilo.
fn wait(folder: &Path, limit: Duration) -> Vec<PathBuf> {
    let picked = Arc::new(Mutex::new(vec![]));
    // SAFETY: COM se abre y se cierra en este hilo; cada ventana y cada apunte se quitan al acabar.
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return vec![];
        }
        if let Ok(list) = CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) {
            let mut held = vec![];
            for folder in names(folder) {
                let Ok(place) = InitVariantFromBuffer(folder.as_ptr().cast(), folder.len() as u32) else { continue };
                let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!("ReFile"), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, None, None) else { continue };
                let stand: IWebBrowserApp = Stand { hwnd, folder, picked: picked.clone() }.into();
                let cookie = (|| {
                    let empty = VARIANT::default();
                    list.RegisterPending(GetCurrentThreadId() as i32, &place, &empty, SWC_BROWSER)?;
                    let cookie = list.Register(&stand.cast::<IDispatch>()?, hwnd.0 as isize as i32, SWC_BROWSER)?;
                    list.OnNavigate(cookie, &place).inspect_err(|_| { let _ = list.Revoke(cookie); })?;
                    Result::Ok(cookie)
                })();
                held.push((hwnd, cookie.ok(), stand));
            }
            if let Some(&(clock, ..)) = held.iter().find(|h| h.1.is_some()) {
                SetTimer(Some(clock), 1, limit.as_millis() as u32, None);
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                    if m.hwnd == clock && m.message == WM_TIMER {
                        break;
                    }
                    if m.message == PICKED {
                        SetTimer(Some(clock), 1, MORE.as_millis() as u32, None);
                    }
                    DispatchMessageW(&m);
                }
                let _ = KillTimer(Some(clock), 1);
            }
            for (hwnd, cookie, _stand) in held {
                if let Some(c) = cookie {
                    let _ = list.Revoke(c);
                }
                let _ = DestroyWindow(hwnd);
            }
        }
        CoUninitialize();
    }
    std::mem::take(&mut *picked.lock())
}

/// Windows acaba de abrir esta carpeta con ReFile: si detrás viene un archivo que marcar, se hace `then`.
pub fn listen(folder: PathBuf, then: impl FnOnce(Vec<PathBuf>) + Send + 'static) {
    std::thread::spawn(move || {
        let all = wait(&folder, WAIT);
        if !all.is_empty() {
            then(all);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hace la parte de Windows: busca la ventana de esa carpeta y le pide marcar dos archivos.
    #[test]
    fn llega_lo_que_hay_que_marcar() {
        for chrome in [false, true] {
            let t = tempfile::tempdir().unwrap();
            let dir = PathBuf::from(t.path().canonicalize().unwrap().to_string_lossy().trim_start_matches(r"\\?\"));
            let files = ["año ü.txt", "otro.txt"].map(|n| dir.join(n));
            files.iter().for_each(|f| std::fs::write(f, "x").unwrap());
            let waiting = std::thread::spawn({ let d = dir.clone(); move || wait(&d, Duration::from_secs(10)) });
            let id = |p: &Path| unsafe {
                if chrome { return ILCreateFromPathW(&HSTRING::from(p)); }
                let mut id = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(p), None, &mut id, 0, None).unwrap();
                id
            };
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
                let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).unwrap();
                let folder = id(&dir);
                let place = InitVariantFromBuffer(folder.cast(), ILGetSize(Some(folder))).unwrap();
                let found = (0..100).find_map(|_| {
                    std::thread::sleep(Duration::from_millis(50));
                    list.FindWindowSW(&place, &VARIANT::default(), SWC_BROWSER, &mut 0, SWFO_NEEDDISPATCH).ok()
                }).expect("Windows encuentra la ventana");
                let document: IServiceProvider = found.cast::<IWebBrowserApp>().unwrap().Document().unwrap().cast().unwrap();
                let view: IShellView = document.QueryService(&IFolderView::IID).unwrap();
                for f in &files {
                    let f = id(f);
                    view.SelectItem(ILFindLastID(f), (SVSI_SELECT.0 | SVSI_ENSUREVISIBLE.0) as u32).unwrap();
                    ILFree(Some(f));
                }
                ILFree(Some(folder));
            }
            assert_eq!(waiting.join().unwrap(), files);
        }
    }
}
