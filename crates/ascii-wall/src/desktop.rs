//! Puts a top-level window behind the desktop icons, and gives it back on exit.
//!
//! Explorer splits the desktop into a `WorkerW` (wallpaper) and a `SHELLDLL_DefView`
//! (icons) when Progman gets the undocumented message 0x052C. Before Windows 11 24H2 the
//! `WorkerW` is a top-level window; from 24H2 it is a child of `Progman`, below the icons.

use std::ptr::null;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, TRUE};
use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Copy)]
pub enum Layout {
    /// Pre-24H2: the window is a child of the top-level WorkerW.
    Legacy,
    /// 24H2+: the window is a child of Progman, between the icons and the WorkerW.
    Progman,
}

#[derive(Debug, thiserror::Error)]
pub enum DesktopError {
    #[error("Explorer's Progman window was not found")]
    NoProgman,
    #[error("Explorer did not create a WorkerW wallpaper layer")]
    NoWorkerW,
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Rect in screen pixels: x, y, width, height.
pub type ScreenRect = (i32, i32, i32, i32);

pub fn attach(hwnd: HWND, rect: ScreenRect) -> Result<Layout, DesktopError> {
    unsafe {
        let progman = FindWindowW(w("Progman").as_ptr(), null());
        if progman.is_null() {
            return Err(DesktopError::NoProgman);
        }
        let mut res = 0usize;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut res);
        SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_NORMAL, 1000, &mut res);

        let defview = FindWindowExW(progman, std::ptr::null_mut(), w("SHELLDLL_DefView").as_ptr(), null());
        let (parent, layout) = if !defview.is_null() {
            (progman, Layout::Progman)
        } else {
            let worker = legacy_worker();
            if worker.is_null() {
                return Err(DesktopError::NoWorkerW);
            }
            (worker, Layout::Legacy)
        };

        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let style = (style & !(WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU)) | WS_CHILD | WS_VISIBLE;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
        SetParent(hwnd, parent);

        let mut origin = POINT { x: rect.0, y: rect.1 };
        MapWindowPoints(std::ptr::null_mut(), parent, &mut origin, 1);
        match layout {
            Layout::Progman => {
                // Directly below the icons; the WorkerW goes below us.
                SetWindowPos(hwnd, defview, origin.x, origin.y, rect.2, rect.3, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                let worker = FindWindowExW(progman, std::ptr::null_mut(), w("WorkerW").as_ptr(), null());
                if !worker.is_null() {
                    SetWindowPos(worker, hwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            Layout::Legacy => {
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    origin.x,
                    origin.y,
                    rect.2,
                    rect.3,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        Ok(layout)
    }
}

unsafe extern "system" fn find_defview_host(top: HWND, out: LPARAM) -> BOOL {
    unsafe {
        let defview = FindWindowExW(top, std::ptr::null_mut(), w("SHELLDLL_DefView").as_ptr(), null());
        if !defview.is_null() {
            let worker = FindWindowExW(std::ptr::null_mut(), top, w("WorkerW").as_ptr(), null());
            *(out as *mut HWND) = worker;
        }
    }
    TRUE
}

fn legacy_worker() -> HWND {
    let mut worker: HWND = std::ptr::null_mut();
    unsafe { EnumWindows(Some(find_defview_host), &mut worker as *mut HWND as LPARAM) };
    worker
}

/// Unparents the window and makes Explorer repaint the user's normal wallpaper.
pub fn detach(hwnd: HWND) {
    unsafe {
        SetParent(hwnd, std::ptr::null_mut());
        let mut path = [0u16; 520];
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, path.as_mut_ptr().cast(), 0) != 0 {
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, path.as_mut_ptr().cast(), SPIF_SENDCHANGE);
        }
    }
}
