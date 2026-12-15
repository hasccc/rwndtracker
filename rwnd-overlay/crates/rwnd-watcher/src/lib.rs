mod drives;
pub use drives::installation_roots;
mod ffi;
mod focus;
pub use focus::{desktop_area, GameArea, GameWindow};
mod instance;
mod overlay;
pub use overlay::set_passive;

pub use instance::{try_acquire_instance, InstanceGuard};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use rwnd_core::config::AppConfig;
use rwnd_core::state::HotkeyConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatcherEvent {
    Quit,
    ShowRequested { in_game: bool },
    GameFocusChanged(Option<GameWindow>),
    HotkeyPressed,
    HotkeyRegistrationFailed(u32, Option<HotkeyConfig>),
}

pub struct WatcherHandle {
    rx: Receiver<WatcherEvent>,
    shutdown: Arc<AtomicBool>,
    wake_event: Arc<ProcessHandle>,
    join: Option<JoinHandle<()>>,
}

struct ProcessHandle(ffi::HANDLE);
unsafe impl Send for ProcessHandle {}
unsafe impl Sync for ProcessHandle {}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                ffi::CloseHandle(self.0);
            }
        }
    }
}

fn wake_minimized() {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> ffi::HWND;
        fn GetWindowThreadProcessId(hwnd: ffi::HWND, pid: *mut u32) -> u32;
        fn IsIconic(hwnd: ffi::HWND) -> i32;
        fn ShowWindowAsync(hwnd: ffi::HWND, mode: i32) -> i32;
    }
    let name = ffi::to_wide("RWND Tracker");
    unsafe {
        let w = FindWindowW(std::ptr::null(), name.as_ptr());
        let mut pid = 0;
        if !w.is_null()
            && GetWindowThreadProcessId(w, &mut pid) != 0
            && pid == std::process::id()
            && IsIconic(w) != 0
            && ShowWindowAsync(w, 4) == 0
        {
            tracing::warn!("Cannot restore tracker");
        }
    }
}
const REQUEST_SHOW: u32 = 0x8001;
const REQUEST_GAME: u32 = 0x8002;

pub fn request_exit() -> std::io::Result<()> {
    notify_tracker(0x10).map(|_| ())
}

pub fn request_show(in_game: bool) -> std::io::Result<bool> {
    notify_tracker(if in_game { REQUEST_GAME } else { REQUEST_SHOW })
}

fn notify_tracker(message: u32) -> std::io::Result<bool> {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowExW(
            parent: ffi::HWND,
            after: ffi::HWND,
            class: *const u16,
            name: *const u16,
        ) -> ffi::HWND;
        fn PostMessageW(hwnd: ffi::HWND, msg: u32, wparam: usize, lparam: isize) -> i32;
    }
    let class = ffi::to_wide("RWNDWatcherHotkeyWindow");
    unsafe {
        let target = FindWindowExW(
            ffi::HWND_MESSAGE,
            std::ptr::null_mut(),
            class.as_ptr(),
            std::ptr::null(),
        );
        if target.is_null() {
            return Ok(false);
        }
        if PostMessageW(target, message, 0, 0) == 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(true)
}
impl WatcherHandle {
    pub fn spawn(config: &AppConfig) -> Self {
        Self::spawn_with_wake(config, || {})
    }

    pub fn spawn_with_wake(config: &AppConfig, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let shutdown = Arc::new(AtomicBool::new(false));
        let hotkey = config.hotkey;
        let needles = config.game.window_titles.clone();
        let poll = Duration::from_millis(config.game.poll_interval_ms);

        let wake_event = Arc::new(ProcessHandle(unsafe {
            ffi::CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null())
        }));
        if wake_event.0.is_null() {
            tracing::warn!("[watcher] CreateEventW falló; el shutdown tardará hasta un poll");
        }

        let shutdown_thread = Arc::clone(&shutdown);
        let wake_thread = Arc::clone(&wake_event);
        let wake = Box::new(wake);
        let join = std::thread::Builder::new()
            .name("rwnd-watcher".into())
            .stack_size(64 * 1024)
            .spawn(move || {
                watcher_thread(
                    tx,
                    shutdown_thread,
                    wake_thread,
                    wake,
                    hotkey,
                    needles,
                    poll,
                );
            })
            .expect("spawning rwnd-watcher thread");

        Self {
            rx,
            shutdown,
            wake_event,
            join: Some(join),
        }
    }

    pub fn try_recv(&self) -> Option<WatcherEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for WatcherHandle {
    fn drop(&mut self) {
        self.stop();
    }
}
impl WatcherHandle {
    pub fn stop(&mut self) {
        if self.join.is_none() {
            return;
        }
        self.shutdown.store(true, Ordering::Relaxed);
        unsafe {
            if !self.wake_event.0.is_null() {
                ffi::SetEvent(self.wake_event.0);
            }
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn register_shortcut(
    primary: HotkeyConfig,
    mut register: impl FnMut(HotkeyConfig) -> Result<(), u32>,
) -> Result<(), (u32, Option<HotkeyConfig>)> {
    let Err(code) = register(primary) else {
        return Ok(());
    };
    let fallback = HotkeyConfig {
        vk: 0x78,
        ctrl: true,
        shift: true,
        alt: false,
        win: false,
    };
    if primary != fallback {
        match register(fallback) {
            Ok(()) => return Err((code, Some(fallback))),
            Err(error) => tracing::warn!(error, "Fallback shortcut unavailable"),
        }
    }
    Err((code, None))
}

fn watcher_thread(
    tx: Sender<WatcherEvent>,
    shutdown: Arc<AtomicBool>,
    wake_event: Arc<ProcessHandle>,
    wake: Box<dyn Fn()>,
    hotkey: HotkeyConfig,
    needles: Vec<String>,
    poll: Duration,
) {
    fn emit(tx: &Sender<WatcherEvent>, wake: &dyn Fn(), ev: WatcherEvent) {
        if tx.send(ev).is_ok() {
            wake();
        }
    }

    unsafe {
        let hinstance = ffi::GetModuleHandleW(std::ptr::null());

        let class = ffi::to_wide("RWNDWatcherHotkeyWindow");
        let wcx = ffi::WNDCLASSEXW {
            cbSize: std::mem::size_of::<ffi::WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(watcher_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hIconSm: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        let atom = ffi::RegisterClassExW(&wcx);
        let class_err = ffi::GetLastError();
        let class_ok = atom != 0 || class_err == 1410;
        if !class_ok {
            tracing::error!(
                "[watcher] RegisterClassExW falló: GetLastError={}",
                class_err
            );
        }
        let hwnd = if class_ok {
            ffi::CreateWindowExW(
                ffi::WS_EX_TOOLWINDOW,
                class.as_ptr(),
                std::ptr::null(),
                ffi::WS_POPUP,
                0,
                0,
                0,
                0,
                ffi::HWND_MESSAGE,
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null_mut(),
            )
        } else {
            std::ptr::null_mut()
        };
        if hwnd.is_null() {
            tracing::error!(
                "[watcher] CreateWindowExW falló: GetLastError={}",
                ffi::GetLastError()
            );
        }

        let mut registered = false;
        let mut previous = None;
        let mut initial = true;
        let mut msg = std::mem::zeroed::<ffi::MSG>();
        'main: loop {
            let game = focus::current(&needles, previous);
            if initial || game != previous {
                let entered = game.is_some() && previous.is_none();
                initial = false;
                previous = game;
                emit(&tx, wake.as_ref(), WatcherEvent::GameFocusChanged(game));
                if entered && !hwnd.is_null() {
                    let result = register_shortcut(hotkey, |key| {
                        if ffi::RegisterHotKey(hwnd, 1, key.modifiers(), key.vk) == 0 {
                            Err(ffi::GetLastError())
                        } else {
                            Ok(())
                        }
                    });
                    registered = !matches!(result, Err((_, None)));
                    if let Err((code, fallback)) = result {
                        emit(
                            &tx,
                            wake.as_ref(),
                            WatcherEvent::HotkeyRegistrationFailed(code, fallback),
                        );
                    }
                    tracing::info!(registered,?result,shortcut=%hotkey.label(),"Game shortcut");
                }
                if game.is_none() && registered {
                    if ffi::UnregisterHotKey(hwnd, 1) == 0 {
                        tracing::warn!("UnregisterHotKey failed: {}", ffi::GetLastError());
                    }
                    registered = false;
                }
            }
            while ffi::PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 1) != 0 {
                if matches!(msg.message, REQUEST_SHOW | REQUEST_GAME) && msg.hwnd == hwnd {
                    wake_minimized();
                    emit(
                        &tx,
                        wake.as_ref(),
                        WatcherEvent::ShowRequested {
                            in_game: msg.message == REQUEST_GAME,
                        },
                    );
                    continue;
                }
                if msg.message == 0x10 && msg.hwnd == hwnd {
                    wake_minimized();
                    emit(&tx, wake.as_ref(), WatcherEvent::Quit);
                    break 'main;
                }
                if msg.message == ffi::WM_QUIT {
                    break 'main;
                }
                if msg.message == ffi::WM_HOTKEY {
                    if registered && game.is_some() {
                        wake_minimized();
                        emit(&tx, wake.as_ref(), WatcherEvent::HotkeyPressed);
                    }
                } else {
                    ffi::TranslateMessage(&msg);
                    ffi::DispatchMessageW(&msg);
                }
            }

            if shutdown.load(Ordering::Relaxed) {
                break;
            }

            let wait = if wake_event.0.is_null() {
                ffi::MsgWaitForMultipleObjectsEx(
                    0,
                    std::ptr::null(),
                    poll.as_millis() as u32,
                    ffi::QS_ALLINPUT,
                    0,
                )
            } else {
                ffi::MsgWaitForMultipleObjectsEx(
                    1,
                    std::slice::from_ref(&wake_event.0).as_ptr(),
                    poll.as_millis() as u32,
                    ffi::QS_ALLINPUT,
                    0,
                )
            };
            let shutdown_signaled = !wake_event.0.is_null() && wait == 0;
            if shutdown_signaled || shutdown.load(Ordering::Relaxed) {
                break;
            }
        }
        if !hwnd.is_null() {
            if registered {
                ffi::UnregisterHotKey(hwnd, 1);
            }
            ffi::DestroyWindow(hwnd);
        }
        if atom != 0 {
            ffi::UnregisterClassW(class.as_ptr(), hinstance);
        }
    }
}

unsafe extern "system" fn watcher_proc(
    hwnd: ffi::HWND,
    msg: ffi::UINT,
    wparam: ffi::WPARAM,
    lparam: ffi::LPARAM,
) -> ffi::LRESULT {
    unsafe { ffi::DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_class_smoke() {
        unsafe {
            let hinstance = ffi::GetModuleHandleW(std::ptr::null());
            eprintln!(
                "hinstance={:?} size_of(WNDCLASSEXW)={} offsets: lpfn={} hInst={} hIconSm={} hCursor={} className={}",
                hinstance,
                std::mem::size_of::<ffi::WNDCLASSEXW>(),
                std::mem::offset_of!(ffi::WNDCLASSEXW, lpfnWndProc),
                std::mem::offset_of!(ffi::WNDCLASSEXW, hInstance),
                std::mem::offset_of!(ffi::WNDCLASSEXW, hIconSm),
                std::mem::offset_of!(ffi::WNDCLASSEXW, hCursor),
                std::mem::offset_of!(ffi::WNDCLASSEXW, lpszClassName),
            );
            let class = ffi::to_wide("RWNDWatcherSmokeTest");
            let wcx = ffi::WNDCLASSEXW {
                cbSize: std::mem::size_of::<ffi::WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(watcher_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hIconSm: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            let atom = ffi::RegisterClassExW(&wcx);
            let err = ffi::GetLastError();
            eprintln!("atom={atom} last_error={err}");
            if atom != 0 {
                ffi::UnregisterClassW(class.as_ptr(), hinstance);
            }
            assert_ne!(atom, 0, "RegisterClassExW failed with error {err}");
        }
    }

    #[test]
    fn conflicting_shortcuts_report_only_registered_keys() {
        let primary = HotkeyConfig::default();
        let mut calls = 0;
        assert_eq!(
            register_shortcut(primary, |_| {
                calls += 1;
                Ok(())
            }),
            Ok(())
        );
        assert_eq!(calls, 1);
        let result = register_shortcut(
            primary,
            |key| if key == primary { Err(1409) } else { Ok(()) },
        );
        let Err((1409, Some(backup))) = result else {
            panic!("expected a fallback")
        };
        assert_eq!(backup.label(), "CTRL+SHIFT+F9");
        assert_eq!(register_shortcut(primary, |_| Err(1409)), Err((1409, None)));
        assert_eq!(
            register_shortcut(backup, |_| {
                calls += 1;
                Err(1409)
            }),
            Err((1409, None))
        );
        assert_eq!(calls, 2);
    }

    #[test]
    fn watcher_lifecycle() {
        let mut cfg = AppConfig::default();
        cfg.hotkey.vk = 0x7A;
        cfg.game.poll_interval_ms = 100;
        let handle = WatcherHandle::spawn(&cfg);
        drop(handle);
    }

    #[test]
    fn initial_focus_event_when_detection_enabled() {
        let mut cfg = AppConfig::default();
        cfg.hotkey.vk = 0x7B;
        cfg.game.window_titles = vec!["zzz-ventana-que-no-existe".into()];
        cfg.game.poll_interval_ms = 100;
        let handle = WatcherHandle::spawn(&cfg);
        let mut got = None;
        for _ in 0..50 {
            if let Some(ev) = handle.try_recv() {
                got = Some(ev);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(got, Some(WatcherEvent::GameFocusChanged(None)));
        drop(handle);
    }
}
