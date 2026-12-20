//! One wallpaper at a time. Windows lets several processes serve the same pipe name, so the
//! control socket cannot guard this: a named mutex does. A second copy exits at start.

#[cfg(windows)]
pub fn claim() -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Local\\ascii-wall-desktop\0".encode_utf16().collect();
    // SAFETY: a NUL-terminated name and no security attributes. The handle is left open on
    // purpose: the process owns the name until it exits.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return true;
    }
    // SAFETY: read right after the call that set it.
    unsafe { GetLastError() != ERROR_ALREADY_EXISTS }
}

#[cfg(not(windows))]
pub fn claim() -> bool {
    true
}
