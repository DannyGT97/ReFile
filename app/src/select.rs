//! El «mostrar en carpeta» de otros programas, con ReFile en lugar del Explorador.
//!
//! Windows lo hace en dos pasos: abre la carpeta y después busca, en su lista de ventanas abiertas
//! (`IShellWindows`), una que la esté enseñando para pedirle que marque el archivo. ReFile se apunta en
//! esa lista unos segundos con una ventana que no se ve (`Door`) y cuya única vista (`Tray`) solo sabe
//! una cosa: quedarse con lo que le mandan marcar.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::IOleWindow_Impl;
use windows::Win32::System::Variant::{InitVariantFromBuffer, VARIANT};
use windows::Win32::UI::Controls::LPFNSVADDPROPSHEETPAGE;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, GUID, HRESULT, HSTRING, IUnknownImpl, Interface, PCWSTR, Ref, Result, implement, w};

/// Cuánto se está en la lista. La carpeta se abre sin esperar a esto.
const OPEN_FOR: Duration = Duration::from_secs(4);
/// Tras el primer archivo, lo que se espera por si vienen más: Windows los manda de uno en uno.
const REST: Duration = Duration::from_millis(200);

/// Lo que obligan a tener las interfaces de Windows y aquí no hace falta: contesta «no lo sé hacer».
macro_rules! unused {
    ($($name:ident($($arg:ty),*) $(-> $out:ty)?;)*) => {
        $(fn $name(&self, $(_: $arg),*) -> Result<unused!(@ $($out)?)> { Err(E_NOTIMPL.into()) })*
    };
    (@ $out:ty) => { $out };
    (@) => { () };
}

/// Nombre interno que da Windows a una carpeta o a un archivo.
struct Id(*mut ITEMIDLIST);

impl Id {
    /// Como lo nombran los programas que lo buscan por su ruta escrita.
    fn parsed(path: &Path) -> Option<Self> {
        let mut id = std::ptr::null_mut();
        // SAFETY: Windows reserva el nombre y `Drop` lo libera.
        unsafe { SHParseDisplayName(&HSTRING::from(path), None, &mut id, 0, None) }.ok()?;
        Some(Self(id))
    }

    /// Como lo nombran los navegadores. Dentro no es igual que el otro, y Windows compara byte a byte.
    fn simple(path: &Path) -> Option<Self> {
        // SAFETY: igual que arriba.
        let id = unsafe { ILCreateFromPathW(&HSTRING::from(path)) };
        (!id.is_null()).then_some(Self(id))
    }

    /// En la forma en que lo pide la lista de ventanas.
    fn place(&self) -> Result<VARIANT> {
        // SAFETY: se copian justo los bytes que Windows dice que tiene.
        unsafe { InitVariantFromBuffer(self.0.cast(), ILGetSize(Some(self.0))) }
    }
}

impl Drop for Id {
    fn drop(&mut self) {
        // SAFETY: solo lo tiene este `Id`.
        unsafe { ILFree(Some(self.0)) };
    }
}

type Asked = Rc<RefCell<Vec<PathBuf>>>;

/// La vista de la carpeta. Con `Agile = false`, Windows solo la llama en el hilo que la creó: sin eso, el
/// `Rc` no valdría y `attend` no se enteraría.
#[implement(IDispatch, IServiceProvider, IShellView, Agile = false)]
struct Tray {
    folder: Id,
    asked: Asked,
}

impl Tray_Impl {
    fn path_of(&self, child: *const ITEMIDLIST) -> Result<PathBuf> {
        // SAFETY: la carpeta es nuestra, el hijo lo garantiza COM durante la llamada y el texto se libera.
        unsafe {
            let item: IShellItem = SHCreateItemWithParent(Some(self.folder.0), None, child)?;
            let text = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = text.to_string().map(PathBuf::from);
            CoTaskMemFree(Some(text.0.cast()));
            Ok(path?)
        }
    }
}

impl IShellView_Impl for Tray_Impl {
    fn SelectItem(&self, child: *const ITEMIDLIST, how: u32) -> Result<()> {
        // Sin archivo, o solo para quitar la marca a otros: no hay nada que apuntar.
        if !child.is_null() && how & SVSI_SELECT.0 as u32 != 0 {
            let path = self.path_of(child)?;
            self.asked.borrow_mut().push(path);
        }
        Ok(())
    }
    fn TranslateAccelerator(&self, _: *const MSG) -> HRESULT {
        E_NOTIMPL
    }
    unused! {
        EnableModeless(BOOL); UIActivate(u32); Refresh(); DestroyViewWindow(); SaveViewState();
        CreateViewWindow(Ref<IShellView>, *const FOLDERSETTINGS, Ref<IShellBrowser>, *const RECT) -> HWND;
        GetCurrentInfo() -> FOLDERSETTINGS; AddPropertySheetPages(u32, LPFNSVADDPROPSHEETPAGE, LPARAM);
        GetItemObject(&_SVGIO, *const GUID, *mut *mut core::ffi::c_void);
    }
}

impl IOleWindow_Impl for Tray_Impl {
    unused! { GetWindow() -> HWND; ContextSensitiveHelp(BOOL); }
}

impl IServiceProvider_Impl for Tray_Impl {
    fn QueryService(&self, _: *const GUID, kind: *const GUID, out: *mut *mut core::ffi::c_void) -> Result<()> {
        // SAFETY: punteros de COM, válidos durante la llamada.
        unsafe { self.to_interface::<IShellView>().query(kind, out) }.ok()
    }
}

impl IDispatch_Impl for Tray_Impl {
    unused! {
        GetTypeInfoCount() -> u32; GetTypeInfo(u32, u32) -> ITypeInfo; GetIDsOfNames(*const GUID, *const PCWSTR, u32, u32, *mut i32);
        Invoke(i32, *const GUID, u32, DISPATCH_FLAGS, *const DISPPARAMS, *mut VARIANT, *mut EXCEPINFO, *mut u32);
    }
}

/// La ventana que ve Windows en su lista. Lleva a la vista y poco más.
#[implement(IWebBrowserApp, Agile = false)]
struct Door {
    window: HWND,
    tray: IDispatch,
}

impl IWebBrowser_Impl for Door_Impl {
    fn Document(&self) -> Result<IDispatch> {
        Ok(self.tray.clone())
    }
    fn LocationName(&self) -> Result<BSTR> {
        Ok("ReFile".into())
    }
    unused! {
        GoBack(); GoForward(); GoHome(); GoSearch(); Refresh(); Refresh2(*const VARIANT); Stop();
        Navigate(&BSTR, *const VARIANT, *const VARIANT, *const VARIANT, *const VARIANT);
        Application() -> IDispatch; Parent() -> IDispatch; Container() -> IDispatch; TopLevelContainer() -> VARIANT_BOOL; Type() -> BSTR;
        Left() -> i32; SetLeft(i32); Top() -> i32; SetTop(i32); Width() -> i32; SetWidth(i32); Height() -> i32; SetHeight(i32);
        LocationURL() -> BSTR; Busy() -> VARIANT_BOOL;
    }
}

impl IWebBrowserApp_Impl for Door_Impl {
    fn HWND(&self) -> Result<SHANDLE_PTR> {
        Ok(SHANDLE_PTR(self.window.0 as isize))
    }
    unused! {
        Quit(); ClientToWindow(*mut i32, *mut i32); PutProperty(&BSTR, &VARIANT); GetProperty(&BSTR) -> VARIANT;
        Name() -> BSTR; FullName() -> BSTR; Path() -> BSTR; Visible() -> VARIANT_BOOL; SetVisible(VARIANT_BOOL);
        StatusBar() -> VARIANT_BOOL; SetStatusBar(VARIANT_BOOL); StatusText() -> BSTR; SetStatusText(&BSTR); ToolBar() -> i32; SetToolBar(i32);
        MenuBar() -> VARIANT_BOOL; SetMenuBar(VARIANT_BOOL); FullScreen() -> VARIANT_BOOL; SetFullScreen(VARIANT_BOOL);
    }
}

impl IDispatch_Impl for Door_Impl {
    unused! {
        GetTypeInfoCount() -> u32; GetTypeInfo(u32, u32) -> ITypeInfo; GetIDsOfNames(*const GUID, *const PCWSTR, u32, u32, *mut i32);
        Invoke(i32, *const GUID, u32, DISPATCH_FLAGS, *const DISPPARAMS, *mut VARIANT, *mut EXCEPINFO, *mut u32);
    }
}

/// Un apunte en la lista de Windows. Al soltarlo desaparece, y con él su ventana.
struct Listed {
    list: IShellWindows,
    window: HWND,
    cookie: Option<i32>,
}

impl Listed {
    fn new(list: &IShellWindows, folder: Id, asked: &Asked) -> Result<Self> {
        let place = folder.place()?;
        // SAFETY: ventana propia, sin mostrar; los apuntes llevan datos que viven durante cada llamada.
        unsafe {
            let window = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("ReFile"), WS_POPUP, 0, 0, 0, 0, None, None, None, None)?;
            let mut me = Self { list: list.clone(), window, cookie: None };
            let door: IWebBrowserApp = Door { window, tray: Tray { folder, asked: asked.clone() }.into() }.into();
            let cookie = list.Register(&door, window.0 as isize as i32, SWC_BROWSER)?;
            me.cookie = Some(cookie);
            list.OnNavigate(cookie, &place)?;
            Ok(me)
        }
    }
}

impl Drop for Listed {
    fn drop(&mut self) {
        // SAFETY: lo creó este mismo hilo y nadie más lo quita.
        unsafe {
            if let Some(c) = self.cookie {
                let _ = self.list.Revoke(c);
            }
            let _ = DestroyWindow(self.window);
        }
    }
}

/// Atiende a Windows en este hilo hasta que llegue lo que hay que marcar o pase el tiempo.
fn attend(asked: &Asked, time: Duration) {
    let mut end = Instant::now() + time;
    let mut some = false;
    loop {
        // Antes de esperar: puede haber llegado mientras se apuntaba la ventana.
        if !some && !asked.borrow().is_empty() {
            some = true;
            end = Instant::now() + REST;
        }
        let Some(left) = end.checked_duration_since(Instant::now()) else { return };
        // SAFETY: bucle de mensajes corriente; COM entrega por aquí las llamadas de Windows.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, left.as_millis() as u32 + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    }
}

fn wait(folder: &Path, time: Duration) -> Result<Vec<PathBuf>> {
    let asked = Asked::default();
    // SAFETY: COM se cierra en este hilo después de soltar todo lo suyo.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let done = (|| {
            let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let names = [Id::parsed(folder), Id::simple(folder)];
            let listed: Vec<_> = names.into_iter().flatten().filter_map(|id| Listed::new(&list, id, &asked).ok()).collect();
            if !listed.is_empty() {
                attend(&asked, time);
            }
            Ok(())
        })();
        CoUninitialize();
        done.map(|()| asked.take())
    }
}

/// Windows acaba de abrir esta carpeta con ReFile: si detrás viene algo que marcar, se hace `then`.
pub fn listen(folder: PathBuf, then: impl FnOnce(Vec<PathBuf>) + Send + 'static) {
    std::thread::spawn(move || match wait(&folder, OPEN_FOR) {
        Ok(all) if !all.is_empty() => then(all),
        Ok(_) => {}
        Err(e) => crate::log::note(&format!("Mostrar en carpeta: {}", e.message())),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que hace Windows después de abrir la carpeta. `None` si no encuentra la ventana.
    fn show_in_folder(name: fn(&Path) -> Option<Id>, files: &[PathBuf]) -> Option<()> {
        let folder = name(files[0].parent()?)?;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
            let start = Instant::now();
            let window: IWebBrowserApp = loop {
                match list.FindWindowSW(&folder.place().ok()?, &VARIANT::default(), SWC_BROWSER, &mut 0, SWFO_NEEDDISPATCH) {
                    Ok(w) => break w.cast().ok()?,
                    Err(_) if start.elapsed() > Duration::from_secs(5) => return None,
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            };
            let view: IShellView = window.Document().ok()?.cast::<IServiceProvider>().ok()?.QueryService(&IFolderView::IID).ok()?;
            for f in files {
                let id = name(f)?;
                view.SelectItem(ILFindLastID(id.0), SVSI_SELECT.0 as u32).ok()?;
            }
        }
        Some(())
    }

    #[test]
    fn recibe_los_archivos_se_llame_como_se_llame_la_carpeta() {
        for name in [Id::parsed, Id::simple] {
            let t = tempfile::tempdir_in(dirs::data_local_dir().unwrap().join("Temp")).unwrap();
            let files = ["año ü.txt", "otro.txt"].map(|n| t.path().join(n));
            for f in &files {
                std::fs::write(f, "x").unwrap();
            }
            let folder = t.path().to_path_buf();
            let listening = std::thread::spawn(move || (wait(&folder, Duration::from_secs(8)), Instant::now()));
            show_in_folder(name, &files).expect("Windows encuentra la ventana");
            let sent = Instant::now();
            let (got, end) = listening.join().unwrap();
            assert_eq!(got.unwrap(), files);
            assert!(end.duration_since(sent) < Duration::from_secs(2), "no espera de más");
        }
    }

    #[test]
    fn si_nadie_pide_nada_se_va_sola() {
        let t = tempfile::tempdir().unwrap();
        let start = Instant::now();
        assert!(wait(t.path(), Duration::from_millis(300)).unwrap().is_empty());
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
