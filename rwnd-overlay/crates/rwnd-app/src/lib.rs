mod account;
#[cfg(feature = "verify-ui")]
mod capture;
mod feed;
mod layout;
use std::collections::HashMap;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use eframe::egui;

use rwnd_core::config::AppConfig;
use rwnd_core::model::PlayerNote;
use rwnd_core::ports::NoteStore;
use rwnd_core::state::WsStatus;
use rwnd_store::SqliteStore;
use rwnd_ui::state::UiState;
use rwnd_watcher::{WatcherEvent, WatcherHandle};

const WINDOW_SIZE: [f32; 2] = [rwnd_ui::lobby_table::WIDTH, rwnd_ui::lobby_table::HEIGHT];

const INSTANCE_MUTEX: &str = "Local\\RWND-Tracker-Overlay";

#[derive(PartialEq)]
struct PrefsSnapshot {
    reduced_motion: bool,
    alpha: f32,
    streamer: bool,
    panel_collapsed: bool,
    show_stacks: bool,
    ui_scale: f32,
    high_contrast: bool,
    attack_first: bool,
}

impl PrefsSnapshot {
    fn of(state: &UiState) -> Self {
        Self {
            reduced_motion: state.reduced_motion,
            alpha: state.card_alpha,
            streamer: state.streamer_mode,
            panel_collapsed: state.panel_collapsed,
            show_stacks: state.show_stacks,
            ui_scale: state.ui_scale,
            high_contrast: state.high_contrast,
            attack_first: state.card_order == rwnd_core::config::CardOrder::AttackFirst,
        }
    }
}

struct OverlayApp {
    #[cfg(feature = "verify-ui")]
    capture: Option<capture::Capture>,
    state: UiState,
    feed: feed::Feed,
    _match_input: Box<dyn Fn(rwnd_core::ranked::MatchFrame) + Send + Sync>,
    last_passthrough: Option<bool>,
    last_visible: bool,
    game: Option<rwnd_watcher::GameWindow>,
    show_on_entry: bool,
    desktop: Option<bool>,
    refresh: std::time::Instant,
    placement: Option<layout::Placement>,
    watcher: WatcherHandle,

    config: AppConfig,
    config_path: Option<std::path::PathBuf>,
    store: SqliteStore,
    notes_snapshot: HashMap<String, PlayerNote>,
    last_prefs: PrefsSnapshot,
    size_resend: u8,
}

impl OverlayApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let _ = tracing_subscriber::fmt()
            .with_max_level(if std::env::args().any(|s| s == "--diagnostics") {
                tracing::Level::INFO
            } else {
                tracing::Level::WARN
            })
            .with_ansi(false)
            .with_writer(std::io::stderr)
            .try_init();

        let config_path = AppConfig::default_path().ok();
        let config = match &config_path {
            Some(p) => match AppConfig::load_or_default(p) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("[config] {e}; usando defaults");
                    AppConfig::default()
                }
            },
            None => AppConfig::default(),
        };
        if let Some(p) = &config_path {
            if !p.exists() {
                let _ = config.save(p);
            }
        }

        let mut state = UiState {
            show_next: std::env::args().any(|arg| arg == "--in-game"),
            launcher_detected: account::launcher_detected(),
            reduced_motion: config.overlay.reduced_motion,
            ws_status: WsStatus::Offline,
            card_alpha: config.overlay.card_opacity,
            panel_collapsed: config.overlay.panel_collapsed,
            streamer_mode: config.privacy.streamer_mode,
            hotkey_label: config.hotkey.label(),
            show_stacks: config.overlay.show_stacks,
            ui_scale: config.overlay.ui_scale,
            high_contrast: config.overlay.high_contrast,
            card_order: config.overlay.card_order,
            visible: false,
            ..Default::default()
        };
        let store = SqliteStore::open_default();
        for note in store.all().unwrap_or_default() {
            state.notes.insert(note.player_id.clone(), note);
        }

        let ctx = cc.egui_ctx.clone();
        ctx.set_zoom_factor(config.overlay.ui_scale);
        let watcher = WatcherHandle::spawn_with_wake(&config, move || ctx.request_repaint());
        let last_visible = true;
        let (match_input, frames) = std::sync::mpsc::channel();
        let last_prefs = PrefsSnapshot::of(&state);
        let notes_snapshot = state.notes.clone();

        Self {
            state,
            feed: feed::Feed::new(cc.egui_ctx.clone(), config.api.clone(), frames),
            _match_input: {
                let ctx = cc.egui_ctx.clone();
                Box::new(move |frame| {
                    if match_input.send(frame).is_ok() {
                        ctx.request_repaint();
                    }
                })
            },
            last_passthrough: None,
            last_visible,
            game: None,
            #[cfg(feature = "verify-ui")]
            capture: std::env::args()
                .any(|a| a == "--capture")
                .then(capture::Capture::default),
            desktop: None,
            refresh: std::time::Instant::now(),
            show_on_entry: std::env::args().any(|s| s == "--show"),
            placement: None,
            watcher,

            config,
            config_path,
            store,
            notes_snapshot,
            last_prefs,
            size_resend: 2,
        }
    }
}

impl eframe::App for OverlayApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut initialized = self.desktop.is_some();
        while let Some(ev) = self.watcher.try_recv() {
            tracing::info!(?ev, "tracker event");
            match ev {
                WatcherEvent::Quit => {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                WatcherEvent::ShowRequested { in_game } => {
                    if in_game {
                        self.state.show_next = self.game.is_none();
                    }
                    self.state.visible = true;
                    self.state.interactive = true;
                    self.state.hotkey_capture = false;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                WatcherEvent::HotkeyPressed => {
                    if self.game.is_some() {
                        self.state.visible = !self.state.visible;
                        self.state.interactive = self.state.visible;
                        if !self.state.visible {
                            self.state.hotkey_capture = false;
                        }
                    }
                }
                WatcherEvent::GameFocusChanged(next) => {
                    initialized = true;
                    if self.desktop.is_none() || self.game.is_none() && next.is_some() {
                        self.state.hotkey_conflict = None;
                        self.state.hotkey_label = self.config.hotkey.label();
                        self.state.visible = entry_visibility(
                            next.is_some(),
                            std::mem::take(&mut self.show_on_entry),
                            &mut self.state.show_next,
                        );
                        self.state.interactive = self.state.visible;
                        let id = account::installed();
                        tracing::info!(identified = id.is_some(), "Local installation");
                        if (self.state.lobby.is_none() && !self.state.loading)
                            || self.state.local_id != id
                        {
                            self.state.lobby = None;
                            self.state.selected = None;
                            self.state.local_id = id;
                            self.state.local_name = None;
                            self.state.query.clear();
                            self.state.lookup = true;
                        }
                    }
                    if self.game.is_some() && next.is_none() {
                        self.state.visible = true;
                        self.state.interactive = true;
                        self.state.hotkey_capture = false;
                    }
                    self.game = next;
                }
                WatcherEvent::HotkeyRegistrationFailed(code, fallback) => {
                    let (label, advice) = match fallback {
                        Some(key) => (key.label(), format!("Using {} in game.", key.label())),
                        None => (
                            "UNAVAILABLE".into(),
                            "Use Show in game from the desktop.".into(),
                        ),
                    };
                    self.state.hotkey_conflict = Some(format!(
                        "{} unavailable (Win32 {code}). {advice}",
                        self.config.hotkey.label()
                    ));
                    self.state.hotkey_label = label;
                }
            }
        }
        if !initialized {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
            return;
        }
        let desktop = self.game.is_none();
        let leaving_game = self.desktop == Some(false) && desktop;
        let changing = self.desktop != Some(desktop);
        let ctx = ui.ctx().clone();
        if changing {
            use egui::ViewportCommand as Cmd;
            self.desktop = Some(desktop);
            self.placement = None;
            ctx.send_viewport_cmd(Cmd::WindowLevel(if desktop {
                egui::WindowLevel::Normal
            } else {
                egui::WindowLevel::AlwaysOnTop
            }));
            ctx.send_viewport_cmd(Cmd::Decorations(desktop));
            if !leaving_game && self.state.visible {
                ctx.send_viewport_cmd(Cmd::Minimized(false));
            }
            ctx.request_repaint();
        }
        if let Some(hk) = self.state.pending_hotkey.take() {
            self.config.hotkey = hk;
            self.state.hotkey_label = hk.label();
            self.state.hotkey_conflict = None;
            let ctx = ui.ctx().clone();
            self.watcher.stop();
            self.watcher =
                WatcherHandle::spawn_with_wake(&self.config, move || ctx.request_repaint());
            if let Some(p) = &self.config_path {
                if let Err(e) = self.config.save(p) {
                    tracing::warn!("[config] guardando hotkey: {e}");
                }
            }
        }

        if !desktop
            && self.state.visible
            && !self.state.hotkey_capture
            && ui.ctx().input(|i| i.key_pressed(egui::Key::F12))
        {
            self.state.interactive = !self.state.interactive;
        }

        self.state.desktop = desktop;
        if !desktop
            && self.state.local_id.is_some()
            && !self.state.filtered
            && !self.state.search_open
            && !self.state.leaderboard
            && self.state.ws_status != WsStatus::Connected
        {
            let delay = std::time::Duration::from_secs(90);
            if !self.state.loading && self.refresh.elapsed() >= delay {
                self.state.lookup = true;
            }
            ui.ctx().request_repaint_after(
                delay
                    .saturating_sub(self.refresh.elapsed())
                    .max(std::time::Duration::from_secs(2)),
            );
        }
        if self.state.lookup {
            self.refresh = std::time::Instant::now();
        }
        self.feed.poll(&mut self.state);

        let alpha = if desktop || changing || self.state.reduced_motion {
            u8::from(self.state.visible) as f32
        } else {
            ui.ctx().animate_bool_with_time(
                egui::Id::unique("overlay-visible"),
                self.state.visible,
                0.14,
            )
        };
        if alpha > 0. {
            ui.multiply_opacity(alpha);
            rwnd_ui::draw(ui, &mut self.state);
        }

        let mut notes_dirty = false;
        let mut failed = false;
        for (id, note) in &self.state.notes {
            if self.notes_snapshot.get(id) != Some(note) {
                if let Err(e) = self.store.set(note.clone()) {
                    failed = true;
                    tracing::warn!("[store] guardando nota de {id}: {e}");
                }
                notes_dirty = true;
            }
        }
        for id in self.notes_snapshot.keys() {
            if !self.state.notes.contains_key(id) {
                if let Err(e) = self.store.delete(id) {
                    failed = true;
                    tracing::warn!("[store] borrando nota de {id}: {e}");
                }
                notes_dirty = true;
            }
        }
        if notes_dirty {
            if !failed {
                self.notes_snapshot.clone_from(&self.state.notes);
            }
            self.state.note_feedback = Some((ui.input(|i| i.time) + 1.5, !failed));
            if !failed {
                ui.ctx().request_repaint();
            }
        }
        if PrefsSnapshot::of(&self.state) != self.last_prefs {
            self.config.overlay.reduced_motion = self.state.reduced_motion;
            self.config.overlay.card_opacity = self.state.card_alpha;
            self.config.privacy.streamer_mode = self.state.streamer_mode;
            self.config.overlay.panel_collapsed = self.state.panel_collapsed;
            self.config.overlay.show_stacks = self.state.show_stacks;
            self.config.overlay.ui_scale = self.state.ui_scale;
            self.config.overlay.high_contrast = self.state.high_contrast;
            self.config.overlay.card_order = self.state.card_order;
            if let Some(p) = &self.config_path {
                if let Err(e) = self.config.save(p) {
                    tracing::warn!("[config] guardando: {e}");
                }
            }
            self.last_prefs = PrefsSnapshot::of(&self.state);
        }

        let ctx = ui.ctx().clone();
        if desktop && !self.state.visible {
            self.state.visible = true;
            self.state.interactive = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        let passthrough = !self.state.interactive || !self.state.visible;
        if let Ok(handle) = _frame.window_handle() {
            if let RawWindowHandle::Win32(win) = handle.as_raw() {
                if let Err(error) = rwnd_watcher::set_passive(win.hwnd, passthrough) {
                    tracing::warn!("NOACTIVATE: {error}");
                }
            }
        }
        if self.last_passthrough != Some(passthrough) {
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(passthrough));
            ctx.request_repaint();
            self.last_passthrough = Some(passthrough);
        }
        let show = desktop || self.state.visible || (!changing && self.last_visible && alpha > 0.);
        if self.last_visible != show || changing || (!show && self.size_resend > 0) {
            if !show {
                if let Some(game) = self.game {
                    game.restore_focus();
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(show));
            self.last_visible = show;
            tracing::info!(show, "visibility");
        }
        if leaving_game {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        {
            let dpi = ctx.native_pixels_per_point().unwrap_or(1.);
            let next = layout::layout(
                self.game
                    .map(|g| g.area)
                    .unwrap_or_else(rwnd_watcher::desktop_area),
                dpi,
                self.state.ui_scale,
                !self.state.panel_collapsed,
            );
            if self.placement != Some(next) || (ctx.zoom_factor() - next.zoom).abs() > 0.001 {
                self.state.compact = next.compact;
                self.placement = Some(next);
                ctx.set_zoom_factor(next.zoom);
                self.size_resend = 2;
            }
            if self.size_resend > 0 {
                self.size_resend -= 1;
                let ppp = ctx.pixels_per_point();
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(next.origin / ppp));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(next.pixels / ppp));
                ctx.request_repaint();
            }
        }
        #[cfg(feature = "verify-ui")]
        if let Some(capture) = &mut self.capture {
            capture.update(&ctx, self.state.visible && !self.state.loading);
        }
    }
}

fn entry_visibility(game: bool, explicit: bool, queued: &mut bool) -> bool {
    if !game {
        return true;
    }
    let once = std::mem::take(queued);
    explicit || once
}
pub fn run() -> eframe::Result {
    if std::env::args().any(|arg| arg == "--quit") {
        if let Err(e) = rwnd_watcher::request_exit() {
            eprintln!("Cannot stop RWND Tracker: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let _instance = match rwnd_watcher::try_acquire_instance(INSTANCE_MUTEX) {
        Some(guard) => guard,
        None => {
            let in_game = std::env::args().any(|arg| arg == "--in-game");
            if in_game || std::env::args().any(|arg| arg == "--show") {
                match rwnd_watcher::request_show(in_game) {
                    Ok(true) => return Ok(()),
                    Ok(false) => eprintln!("Tracker is still starting"),
                    Err(e) => eprintln!("Cannot show RWND Tracker: {e}"),
                }
            } else {
                eprintln!("RWND Tracker is already running");
            }
            std::process::exit(2);
        }
    };

    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RWND Tracker")
            .with_icon(egui::IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/window.rgba")).to_vec(),
                width: 64,
                height: 64,
            })
            .with_decorations(false)
            .with_visible(false)
            .with_transparent(true)
            .with_position(egui::pos2(40., 48.))
            .with_taskbar(true)
            .with_resizable(false)
            .with_inner_size(egui::vec2(WINDOW_SIZE[0], WINDOW_SIZE[1]))
            .with_mouse_passthrough(true)
            .with_active(false),
        ..Default::default()
    };

    match &mut options.wgpu_options.wgpu_setup {
        eframe::egui_wgpu::WgpuSetup::CreateNew(create_new) => {
            create_new.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
            create_new
                .instance_descriptor
                .backend_options
                .dx12
                .presentation_system = eframe::wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        other => eprintln!(
            "[rwnd] AVISO: wgpu_setup no es CreateNew, la transparencia puede fallar: {other:?}"
        ),
    }

    eframe::run_native(
        "RWND Tracker",
        options,
        Box::new(|cc| {
            rwnd_ui::install(&cc.egui_ctx);
            Ok(Box::new(OverlayApp::new(cc)))
        }),
    )
}

#[cfg(test)]
mod entry_tests {
    use super::entry_visibility;
    #[test]
    fn desktop_request_survives_until_first_game_only() {
        let mut q = true;
        assert!(entry_visibility(false, false, &mut q));
        assert!(entry_visibility(true, false, &mut q));
        assert!(!entry_visibility(true, false, &mut q));
    }
    #[test]
    fn explicit_and_pending_do_not_double_open() {
        let mut q = true;
        assert!(entry_visibility(true, true, &mut q));
        assert!(!entry_visibility(true, false, &mut q));
    }
    #[test]
    fn normal_desktop_launch_does_not_arm_overlay() {
        let mut q = false;
        assert!(entry_visibility(false, true, &mut q));
        assert!(!entry_visibility(true, false, &mut q));
    }
}
