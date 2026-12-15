use crate::ffi;
use std::num::NonZeroIsize;
#[repr(C)]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[link(name = "user32")]
extern "system" {
    fn GetClientRect(hwnd: ffi::HWND, rect: *mut GameArea) -> i32;
    fn ClientToScreen(hwnd: ffi::HWND, pt: *mut ffi::POINT) -> i32;
    fn IsIconic(hwnd: ffi::HWND) -> i32;
    fn GetWindowThreadProcessId(hwnd: ffi::HWND, pid: *mut u32) -> u32;
    fn SetForegroundWindow(hwnd: ffi::HWND) -> i32;
}

#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: GameArea,
    work: GameArea,
    flags: u32,
}
#[link(name = "user32")]
extern "system" {
    fn MonitorFromWindow(hwnd: ffi::HWND, flags: u32) -> isize;
    fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
}
fn on_display(area: GameArea, monitor: GameArea) -> Option<GameArea> {
    let x = area.x.max(monitor.x);
    let y = area.y.max(monitor.y);
    let width = (area.x + area.width).min(monitor.width) - x;
    let height = (area.y + area.height).min(monitor.height) - y;
    (width > 0 && height > 0).then_some(GameArea {
        x,
        y,
        width,
        height,
    })
}
fn allowed(title: &str, titles: &[String]) -> bool {
    titles
        .iter()
        .any(|name| !name.trim().is_empty() && name.trim().eq_ignore_ascii_case(title))
}
fn title(hwnd: ffi::HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { ffi::GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct GameWindow {
    handle: NonZeroIsize,
    pub area: GameArea,
}
impl GameWindow {
    pub fn restore_focus(self) {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(ffi::GetForegroundWindow(), &mut pid);
            if pid == std::process::id() && SetForegroundWindow(self.handle.get() as ffi::HWND) == 0
            {
                tracing::debug!("Windows declined focus restoration");
            }
        }
    }
}
pub fn current(titles: &[String], previous: Option<GameWindow>) -> Option<GameWindow> {
    unsafe {
        let foreground = ffi::GetForegroundWindow();
        #[cfg(feature = "verify-ui")]
        let foreground = if titles == ["RWND Probe"] && std::env::args().any(|s| s == "--capture") {
            extern "system" {
                fn FindWindowW(class: *const u16, title: *const u16) -> ffi::HWND;
            }
            FindWindowW(std::ptr::null(), ffi::to_wide("RWND Probe").as_ptr())
        } else {
            foreground
        };
        if foreground.is_null() {
            return None;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(foreground, &mut pid) == 0 {
            return None;
        }
        let hwnd = if pid == std::process::id() {
            previous?.handle.get() as ffi::HWND
        } else {
            foreground
        };
        if ffi::IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || !allowed(&title(hwnd), titles)
        {
            return None;
        }
        let mut area = GameArea::default();
        let mut origin = ffi::POINT { x: 0, y: 0 };
        if GetClientRect(hwnd, &mut area) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
            || area.width <= 0
            || area.height <= 0
        {
            return None;
        }
        area.x = origin.x;
        area.y = origin.y;
        let handle = MonitorFromWindow(hwnd, 0);
        if handle == 0 {
            return None;
        }
        let mut info = MonitorInfo {
            size: std::mem::size_of::<MonitorInfo>() as u32,
            monitor: GameArea::default(),
            work: GameArea::default(),
            flags: 0,
        };
        if GetMonitorInfoW(handle, &mut info) == 0 {
            return None;
        }
        let area = on_display(area, info.monitor)?;
        Some(GameWindow {
            handle: NonZeroIsize::new(hwnd as isize)?,
            area,
        })
    }
}
pub fn desktop_area() -> GameArea {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut GameArea, flags: u32) -> i32;
    }
    let mut r = GameArea::default();
    if unsafe { SystemParametersInfoW(48, 0, &mut r, 0) } == 0 {
        return GameArea {
            x: 0,
            y: 0,
            width: 1024,
            height: 768,
        };
    }
    r.width -= r.x;
    r.height -= r.y;
    r.y += 32;
    r.height = (r.height - 64).max(1);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clips_to_visible_client() {
        let screen = GameArea {
            x: -1920,
            y: 0,
            width: 0,
            height: 1080,
        };
        let area = GameArea {
            x: -2040,
            y: 30,
            width: 1400,
            height: 1100,
        };
        assert_eq!(
            on_display(area, screen),
            Some(GameArea {
                x: -1920,
                y: 30,
                width: 1280,
                height: 1050
            })
        );
        assert_eq!(on_display(GameArea { x: 12, ..area }, screen), None);
    }
    #[test]
    fn only_game() {
        let names = vec!["RWND - Shadow Legacy".into(), " ".into()];
        assert!(allowed("rwnd - shadow legacy", &names));
        for name in [
            "",
            "RWND SL",
            "RWND Tracker",
            "RWND - Shadow Legacy - Browser",
        ] {
            assert!(!allowed(name, &names));
        }
    }
}
