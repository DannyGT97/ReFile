//! Lo justo para preguntar y mandar por WMI, que es por donde Windows deja gestionar los discos.

use windows::Win32::System::Com::*;
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::*;
use windows::Win32::System::Wmi::*;
use windows::core::{BSTR, HSTRING, Param, IUnknown, Result};

pub struct Wmi(IWbemServices);
pub struct Object(IWbemClassObject);

/// Ejecuta algo que usa WMI en un hilo suyo: el que llama puede tener COM abierto de otra manera.
pub fn aside<T: Send + 'static>(work: impl FnOnce(&Wmi) -> Result<T> + Send + 'static) -> std::result::Result<T, String> {
    let run = move || {
        // SAFETY: COM se abre y se cierra en este hilo, después de soltar todo lo suyo. También el error, que puede
        // llevar dentro un objeto COM: por eso sale de aquí ya convertido en texto.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(told)?;
            let done = Wmi::storage().and_then(|w| work(&w)).map_err(told);
            CoUninitialize();
            done
        }
    };
    std::thread::spawn(run).join().map_err(|_| "Windows no ha contestado sobre los discos".to_string())?
}

fn told(e: windows::core::Error) -> String {
    format!("Windows no ha contestado sobre los discos (código {:#x}). {}", e.code().0, e.message())
}

/// Sin esto, el servicio de discos contesta «acceso denegado» hasta al administrador. Hay que pasarle el objeto
/// tal cual: pidiéndole antes `IUnknown` se daría permiso a otro puntero.
fn trust<'a>(p: impl Param<IUnknown> + 'a) -> Result<()> {
    // SAFETY: un proxy recién creado por este hilo.
    unsafe { CoSetProxyBlanket(p, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE) }
}

impl Wmi {
    fn storage() -> Result<Self> {
        let none = BSTR::new();
        // SAFETY: llamadas COM corrientes.
        let s = unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            locator.ConnectServer(&BSTR::from(r"ROOT\Microsoft\Windows\Storage"), &none, &none, &none, 0, &none, None)?
        };
        trust(&s)?;
        Ok(Wmi(s))
    }

    pub fn query(&self, text: &str) -> Result<Vec<Object>> {
        let mut all = vec![];
        // SAFETY: cada objeto recibido pasa a `Object`, que lo suelta.
        unsafe {
            let list = self.0.ExecQuery(&BSTR::from("WQL"), &BSTR::from(text), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?;
            trust(&list)?;
            loop {
                let mut one = [None];
                let mut got = 0;
                list.Next(WBEM_INFINITE, &mut one, &mut got).ok()?;
                match one[0].take() {
                    Some(o) if got == 1 => all.push(Object(o)),
                    _ => return Ok(all),
                }
            }
        }
    }

    pub fn get(&self, path: &str) -> Result<Object> {
        let mut o = None;
        // SAFETY: el objeto devuelto pasa a `Object`.
        unsafe { self.0.GetObject(&BSTR::from(path), WBEM_FLAG_RETURN_WBEM_COMPLETE, None, Some(&mut o), None)? };
        o.map(Object).ok_or_else(windows::core::Error::empty)
    }

    /// Manda hacer algo a un objeto. Lo que no se diga, Windows lo decide.
    pub fn call(&self, class: &str, target: &Object, method: &str, args: &[(&str, VARIANT)]) -> Result<Object> {
        let (mut shape, mut out) = (None, None);
        // SAFETY: los textos y valores viven durante cada llamada.
        unsafe {
            self.get(class)?.0.GetMethod(&HSTRING::from(method), 0, &mut shape, std::ptr::null_mut())?;
            let given = shape.ok_or_else(windows::core::Error::empty)?.SpawnInstance(0)?;
            for (name, value) in args {
                given.Put(&HSTRING::from(*name), 0, value, 0)?;
            }
            let path = target.text("__PATH").ok_or_else(windows::core::Error::empty)?;
            self.0.ExecMethod(&BSTR::from(path), &BSTR::from(method), WBEM_FLAG_RETURN_WBEM_COMPLETE, None, &given, Some(&mut out), None)?;
        }
        out.map(Object).ok_or_else(windows::core::Error::empty)
    }
}

impl Object {
    fn value(&self, name: &str) -> Option<VARIANT> {
        let mut v = VARIANT::default();
        // SAFETY: `v` se libera sola al soltarla.
        unsafe { self.0.Get(&HSTRING::from(name), 0, &mut v, None, None) }.ok()?;
        (!v.is_empty() && v.vt() != VT_NULL).then_some(v)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        let v = self.value(name)?;
        (v.vt() == VT_BSTR).then(|| BSTR::try_from(&v).ok().map(|b| b.to_string())).flatten()
    }

    /// Números, también los de 64 bits, que WMI manda escritos.
    pub fn number(&self, name: &str) -> Option<u64> {
        match self.text(name) {
            Some(t) => t.trim().parse().ok(),
            // SAFETY: convierte un valor propio.
            None => unsafe { VariantToUInt64(&self.value(name)?) }.ok(),
        }
    }

    pub fn yes(&self, name: &str) -> bool {
        // SAFETY: convierte un valor propio.
        self.value(name).is_some_and(|v| unsafe { VariantToBoolean(&v) }.is_ok_and(|b| b.as_bool()))
    }
}
