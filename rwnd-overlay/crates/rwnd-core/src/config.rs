use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::state::{HotkeyConfig, VisibilityMode};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub overlay: OverlayConfig,
    pub game: GameConfig,
    pub hotkey: HotkeyConfig,
    pub api: ApiConfig,
    pub privacy: PrivacyConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayConfig {
    pub visibility: VisibilityMode,
    pub panel_collapsed: bool,
    pub card_opacity: f32,
    pub ui_scale: f32,
    pub show_stacks: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub card_order: CardOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardOrder {
    #[default]
    AttackFirst,
    DefenseFirst,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            visibility: VisibilityMode::default(),
            panel_collapsed: true,
            card_opacity: 0.90,
            ui_scale: 1.0,
            show_stacks: true,
            high_contrast: false,
            reduced_motion: false,
            card_order: CardOrder::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameConfig {
    pub window_titles: Vec<String>,
    pub poll_interval_ms: u64,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            window_titles: vec!["RWND - Shadow Legacy".into()],
            poll_interval_ms: 100,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiConfig {
    pub base_url: Option<String>,
    pub rate_limit_per_min: u32,
    pub cache_ttl_secs: u64,
    pub user_agent: String,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            base_url: None,
            rate_limit_per_min: 30,
            cache_ttl_secs: 60,
            user_agent: format!(
                "RWNDTracker/{} (+https://rwnd.gg)",
                env!("CARGO_PKG_VERSION")
            ),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyConfig {
    pub streamer_mode: bool,
}

impl AppConfig {
    pub fn default_path() -> Result<PathBuf, CoreError> {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("rwnd-tracker").join("config.toml"))
            .ok_or_else(|| CoreError::Config("APPDATA no definido".into()))
    }

    pub fn load_or_default(path: &std::path::Path) -> Result<Self, CoreError> {
        let cfg = if path.exists() {
            let raw = std::fs::read_to_string(path)
                .map_err(|e| CoreError::Config(format!("lectura fallida: {e}")))?;
            toml::from_str(&raw).map_err(|e| CoreError::Config(format!("TOML inválido: {e}")))?
        } else {
            Self::default()
        };
        Ok(cfg.normalized())
    }

    pub fn normalized(mut self) -> Self {
        if self.game.window_titles.iter().all(|t| t.trim().is_empty()) {
            self.game.window_titles = GameConfig::default().window_titles;
            if self.game.poll_interval_ms == 500 {
                self.game.poll_interval_ms = 100;
            }
            if self.hotkey
                == (HotkeyConfig {
                    vk: 0x78,
                    ctrl: true,
                    ..Default::default()
                })
            {
                self.hotkey = HotkeyConfig::default();
            }
        }
        self.overlay.card_opacity = self.overlay.card_opacity.clamp(0.5, 1.0);
        self.overlay.ui_scale = if self.overlay.ui_scale.is_finite() {
            self.overlay.ui_scale.clamp(0.5, 3.)
        } else {
            1.
        };
        self.game.poll_interval_ms = self.game.poll_interval_ms.clamp(100, 10_000);
        self.api.rate_limit_per_min = self.api.rate_limit_per_min.clamp(1, 600);
        self.api.cache_ttl_secs = self.api.cache_ttl_secs.clamp(5, 3_600);
        self
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CoreError::Config(format!("creando directorio: {e}")))?;
        }
        let raw = toml::to_string_pretty(self)
            .map_err(|e| CoreError::Config(format!("serialización: {e}")))?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, &raw).map_err(|e| CoreError::Config(format!("escritura: {e}")))?;
        std::fs::rename(&tmp, path).map_err(|e| CoreError::Config(format!("rename: {e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_preferences_round_trip() {
        let mut config = AppConfig::default();
        config.overlay.reduced_motion = true;
        config.overlay.card_opacity = 0.75;
        let saved = toml::to_string(&config).expect("serialize");
        let loaded: AppConfig = toml::from_str(&saved).expect("parse");
        assert!(loaded.overlay.reduced_motion);
        assert_eq!(loaded.overlay.card_opacity, 0.75);
    }
    #[test]
    fn partial_toml_uses_defaults() {
        let cfg: AppConfig = toml::from_str("[game]\npoll_interval_ms = 800").unwrap();
        assert_eq!(cfg.game.poll_interval_ms, 800);
        assert_eq!(cfg.overlay.card_opacity, 0.90);
        assert_eq!(cfg.hotkey.label(), "SHIFT+TAB");
    }

    #[test]
    fn migrate_old_game_defaults() {
        let mut cfg = AppConfig::default();
        cfg.game.window_titles.clear();
        cfg.hotkey = HotkeyConfig {
            vk: 0x78,
            ctrl: true,
            ..Default::default()
        };
        let new = cfg.normalized();
        assert_eq!(new.hotkey.label(), "SHIFT+TAB");
        assert_eq!(new.game.window_titles, ["RWND - Shadow Legacy"]);
    }
    #[test]
    fn normalized_clamps_extremes() {
        let mut cfg = AppConfig::default();
        cfg.overlay.card_opacity = 5.0;
        cfg.api.rate_limit_per_min = 0;
        cfg.game.poll_interval_ms = 1;
        let n = cfg.normalized();
        assert_eq!(n.overlay.card_opacity, 1.0);
        assert_eq!(n.api.rate_limit_per_min, 1);
        assert_eq!(n.game.poll_interval_ms, 100);
    }

    #[test]
    fn user_agent_is_identifiable() {
        let ua = AppConfig::default().api.user_agent;
        assert!(ua.starts_with("RWNDTracker/"));
        assert!(ua.contains("rwnd.gg"));
    }
}
