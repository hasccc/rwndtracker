use crate::ffi::{GetLastError, HWND};
use std::io;

#[link(name = "user32")]
extern "system" {
    fn GetWindowLongW(hwnd: HWND, index: i32) -> i32;
    fn SetWindowLongW(hwnd: HWND, index: i32, value: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn SetLastError(code: u32);
}

pub fn set_passive(window: std::num::NonZeroIsize, passive: bool) -> io::Result<()> {
    const STYLE: i32 = -20;
    const NO_ACTIVATE: i32 = 0x08000000;
    let hwnd = window.get() as HWND;
    unsafe {
        if GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) != GetCurrentThreadId() {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        SetLastError(0);
        let old = GetWindowLongW(hwnd, STYLE);
        if old == 0 && GetLastError() != 0 {
            return Err(io::Error::last_os_error());
        }
        let new = if passive {
            old | NO_ACTIVATE
        } else {
            old & !NO_ACTIVATE
        };
        if new != old {
            SetLastError(0);
            if SetWindowLongW(hwnd, STYLE, new) == 0 && GetLastError() != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}
