//! ¿Difumina `glass.rs` en este equipo? Sin nada, solo pregunta a Windows. Con `--ver` abre en una esquina, unos
//! segundos y sin quitar el foco, una ventanita de rayas y el cristal encima, y dice los colores que salen.
#[path = "../src/glass.rs"]
mod glass;
mod log {
    pub fn note(text: &str) { println!("{text}"); }
}
fn demo() -> Option<()> { None }

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const W: i32 = 180;
const H: i32 = 90;

/// Mitad negra, mitad amarilla.
unsafe extern "system" fn stripes(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: lo normal de una ventana propia.
    unsafe {
        if m == WM_PAINT {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            for (x, color) in [(0, 0u32), (W / 2, 0x0000_FFFF)] {
                let b = CreateSolidBrush(COLORREF(color));
                FillRect(dc, &RECT { left: x, top: 0, right: x + W / 2, bottom: H }, b);
                let _ = DeleteObject(b.into());
            }
            let _ = EndPaint(h, &p);
            return LRESULT(0);
        }
        DefWindowProcW(h, m, wp, lp)
    }
}
unsafe extern "system" fn plain(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: lo normal de una ventana propia.
    unsafe { if m == WM_ERASEBKGND { LRESULT(1) } else { DefWindowProcW(h, m, wp, lp) } }
}

fn wait(ms: u64) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    let mut m = MSG::default();
    while std::time::Instant::now() < end {
        // SAFETY: bucle de mensajes de este hilo.
        unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn main() {
    glass::probe();
    println!("Windows dice que puede: {}", glass::works());
    if !std::env::args().any(|a| a == "--ver") {
        return;
    }
    // SAFETY: ventanas propias, creadas y cerradas aquí; los punteros viven durante cada llamada.
    unsafe {
        let _ = SetProcessDPIAware(); // en píxeles de verdad: si no, se lee otro sitio de la pantalla
        let mut area = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut area).cast()), Default::default()).unwrap();
        let (x, y) = (area.right - W - 8, area.bottom - H - 8);
        for (name, proc) in [(w!("RayasPrueba"), stripes as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (w!("CristalPrueba"), plain)] {
            RegisterClassW(&WNDCLASSW { lpszClassName: name, lpfnWndProc: Some(proc), ..Default::default() });
        }
        let quiet = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT;
        let back = CreateWindowExW(quiet, w!("RayasPrueba"), None, WS_POPUP, x, y, W, H, None, None, None, None).unwrap();
        let _ = ShowWindow(back, SW_SHOWNOACTIVATE);
        let read = || {
            let screen = GetDC(None);
            let seen: Vec<String> = (0..9).map(|i| { let c = GetPixel(screen, x + 10 + i * 20, y + H / 2).0; format!("{},{},{}", c & 255, c >> 8 & 255, c >> 16 & 255) }).collect();
            ReleaseDC(None, screen);
            seen.join(" | ")
        };
        wait(400);
        println!("solo las rayas: {}", read());
        // Como las hace Tauri (superficie normal con alfa) y sin superficie propia.
        for (how, extra) in [("como ReFile", WINDOW_EX_STYLE(0)), ("sin superficie", WS_EX_NOREDIRECTIONBITMAP)] {
            let front = CreateWindowExW(quiet | extra, w!("CristalPrueba"), None, WS_POPUP, x, y, W, H, None, None, None, None).unwrap();
            if extra.0 == 0 {
                let none = CreateRectRgn(0, 0, -1, -1);
                let _ = DwmEnableBlurBehindWindow(front, &DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: true.into(), hRgnBlur: none, fTransitionOnMaximized: false.into() });
                let _ = DeleteObject(none.into());
            }
            glass::put(front.0 as isize, true);
            let _ = ShowWindow(front, SW_SHOWNOACTIVATE);
            wait(900);
            println!("{how}: {}", read());
            glass::put(front.0 as isize, false);
            let _ = DestroyWindow(front);
        }
        let _ = DestroyWindow(back);
    }
}
