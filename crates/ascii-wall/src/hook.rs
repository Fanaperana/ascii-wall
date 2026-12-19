//! Global mouse input. Desktop icons sit above the wallpaper and take every event, so the
//! wallpaper reads the mouse with a low-level hook and checks that it is over the desktop.

use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseEvent {
    /// Screen position in physical pixels.
    Move {
        x: i32,
        y: i32,
    },
    Down {
        x: i32,
        y: i32,
    },
}

static SINK: OnceLock<Sender<MouseEvent>> = OnceLock::new();

unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for WH_MOUSE_LL, lparam points to an MSLLHOOKSTRUCT for this call.
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let (x, y) = (info.pt.x, info.pt.y);
        let event = match wparam as u32 {
            WM_MOUSEMOVE => Some(MouseEvent::Move { x, y }),
            WM_LBUTTONDOWN => Some(MouseEvent::Down { x, y }),
            _ => None,
        };
        if let (Some(e), Some(tx)) = (event, SINK.get()) {
            let _ = tx.send(e);
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// Starts the hook on its own thread (a low-level hook needs a message loop).
/// Returns `None` when a hook already runs in this process.
pub fn start() -> Option<Receiver<MouseEvent>> {
    let (tx, rx) = channel();
    SINK.set(tx).ok()?;
    std::thread::Builder::new()
        .name("mouse-hook".into())
        .spawn(|| unsafe {
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(proc), GetModuleHandleW(std::ptr::null()), 0);
            if hook.is_null() {
                eprintln!("mouse hook failed; the wallpaper will not react to the mouse");
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            UnhookWindowsHookEx(hook);
        })
        .ok()?;
    Some(rx)
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn is_desktop_root(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    matches!(class_of(root).as_str(), "Progman" | "WorkerW")
}

/// True when the screen point shows the desktop, not another window.
pub fn over_desktop(x: i32, y: i32) -> bool {
    is_desktop_root(unsafe { WindowFromPoint(POINT { x, y }) })
}

/// False while the foreground window hides the desktop of the monitor at `rect`
/// (maximized or full screen), so the wallpaper can stop drawing.
pub fn desktop_visible(rect: (i32, i32, i32, i32)) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || is_desktop_root(fg) {
            return true;
        }
        let mut r = std::mem::zeroed();
        if GetWindowRect(fg, &mut r) == 0 {
            return true;
        }
        let covers = r.left <= rect.0 && r.top <= rect.1 && r.right >= rect.0 + rect.2 && r.bottom >= rect.1 + rect.3;
        let zoomed = IsZoomed(fg) != 0;
        // A maximized window covers the work area (not the taskbar) of its monitor.
        let on_this = r.left < rect.0 + rect.2 && r.right > rect.0 && r.top < rect.1 + rect.3 && r.bottom > rect.1;
        !(covers || (zoomed && on_this))
    }
}
