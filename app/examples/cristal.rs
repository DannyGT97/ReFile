//! Qué dice Windows de sus efectos en este equipo. Solo pregunta: no abre nada.
use windows::UI::Composition::CompositionCapabilities;
use windows::UI::ViewManagement::UISettings;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};

fn main() {
    let how = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
    // SAFETY: las opciones declaran su tamaño.
    let _queue = unsafe { CreateDispatcherQueueController(how) };
    println!("encendidos: {:?}", UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()));
    match CompositionCapabilities::GetForCurrentView() {
        Ok(c) => println!("los admite: {:?}, va suelto: {:?}", c.AreEffectsSupported(), c.AreEffectsFast()),
        Err(e) => println!("no contesta: {e:?}"),
    }
}
