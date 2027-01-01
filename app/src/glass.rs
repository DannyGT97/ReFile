//! Lo que se intuye detrás de la ventana: el difuminado de Windows tal cual, sin tinte. El acrílico y Mica ya
//! hechos le suman un gris que no se puede quitar, y el negro deja de serlo. El color lo pone la interfaz encima.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionCapabilities, Compositor};
use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::core::{BOOL, Interface, Result};

/// Lo que hay que conservar mientras se vea: al soltarlo, desaparece.
struct Pane {
    window: isize,
    target: DesktopWindowTarget,
    _maker: Compositor,
}

thread_local! {
    static PANE: RefCell<Option<Pane>> = const { RefCell::new(None) };
    static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
}

/// ¿Puede difuminar este equipo? Sin gráfica, Windows pinta negro en su lugar.
static ABLE: AtomicBool = AtomicBool::new(true);

/// Se lo pregunta a Windows, que solo contesta en el hilo de la ventana.
pub fn probe() {
    let able = queue().and_then(|()| {
        let c = CompositionCapabilities::GetForCurrentView()?;
        // Sin gráfica dice que los admite, pero no que vayan sueltos.
        Ok(c.AreEffectsSupported()? && c.AreEffectsFast()?)
    });
    ABLE.store(able.unwrap_or(true), Ordering::Relaxed);
}

/// ¿Se verá algo detrás? No, si el equipo no puede, si los efectos están apagados o si Windows ahorra batería.
pub fn works() -> bool {
    if crate::demo().is_some() {
        return std::env::var_os("REFILE_LISO").is_none(); // que las pruebas no dependan de cada equipo
    }
    ABLE.load(Ordering::Relaxed) && UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()).unwrap_or(true)
}

/// Lo que necesita este hilo para que Windows componga.
fn queue() -> Result<()> {
    if DispatcherQueue::GetForCurrentThread().is_err() {
        let how = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
        // SAFETY: las opciones declaran su tamaño. Vive lo que el hilo de la ventana, que es lo que dura el programa.
        let queue = unsafe { CreateDispatcherQueueController(how) }?;
        QUEUE.set(Some(queue));
    }
    Ok(())
}

/// Pone o quita el difuminado. Solo desde el hilo de la ventana.
pub fn put(window: isize, on: bool) {
    PANE.with_borrow_mut(|pane| {
        if on && pane.as_ref().is_some_and(|p| p.window == window) {
            return;
        }
        if let Some(old) = pane.take() {
            let _ = old.target.SetRoot(None);
        }
        if on {
            match make(window) {
                Ok(p) => *pane = Some(p),
                Err(e) => crate::log::note(&format!("Sin transparencia: {}", e.message())),
            }
        }
    });
}

fn make(window: isize) -> Result<Pane> {
    let h = HWND(window as _);
    queue()?;
    let on = BOOL::from(true);
    // SAFETY: ventana de este proceso; el valor vive durante la llamada y se pasa con su tamaño.
    unsafe { DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const on).cast(), size_of_val(&on) as u32) }?;
    let maker = Compositor::new()?;
    // SAFETY: ventana de este proceso, desde su hilo. `false`: por debajo de la página.
    let target = unsafe { maker.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false) }?;
    let sheet = maker.CreateSpriteVisual()?;
    sheet.SetRelativeSizeAdjustment(windows_numerics::Vector2 { X: 1.0, Y: 1.0 })?;
    sheet.SetBrush(&maker.CreateHostBackdropBrush()?)?;
    target.SetRoot(&sheet)?;
    Ok(Pane { window, target, _maker: maker })
}
