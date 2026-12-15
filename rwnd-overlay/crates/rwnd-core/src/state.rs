#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppMode {
    #[default]
    Hidden,
    ReadOnly,
    Interactive,
}

impl AppMode {
    pub fn is_click_through(&self) -> bool {
        matches!(self, AppMode::ReadOnly | AppMode::Hidden)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisibilityMode {
    #[default]
    OnlyInGame,
    Always,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WsStatus {
    #[default]
    Offline,
    Connecting,
    Connected,
    Degraded,
}

impl WsStatus {
    pub fn dot_color(&self) -> ([f32; 3], f32) {
        match self {
            WsStatus::Connected => ([0.298, 0.686, 0.314], 1.0),
            WsStatus::Connecting | WsStatus::Degraded => ([0.941, 0.706, 0.161], 1.0),
            WsStatus::Offline => ([0.353, 0.376, 0.408], 0.9),
        }
    }
}

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HotkeyConfig {
    pub vk: u32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            vk: 0x09,
            ctrl: false,
            shift: true,
            alt: false,
            win: false,
        }
    }
}

impl HotkeyConfig {
    pub fn modifiers(&self) -> u32 {
        let mut mods = MOD_NOREPEAT;
        if self.alt {
            mods |= MOD_ALT;
        }
        if self.ctrl {
            mods |= MOD_CONTROL;
        }
        if self.shift {
            mods |= MOD_SHIFT;
        }
        if self.win {
            mods |= MOD_WIN;
        }
        mods
    }

    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("CTRL".into());
        }
        if self.shift {
            parts.push("SHIFT".into());
        }
        if self.alt {
            parts.push("ALT".into());
        }
        if self.win {
            parts.push("WIN".into());
        }
        parts.push(vk_to_label(self.vk));
        parts.join("+")
    }
}

fn vk_to_label(vk: u32) -> String {
    match vk {
        0x09 => "TAB".into(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x20 => "SPACE".into(),
        0x21 => "PAGEUP".into(),
        0x22 => "PAGEDOWN".into(),
        0x23 => "END".into(),
        0x24 => "HOME".into(),
        _ => format!("VK_0x{:02X}", vk),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_hotkey_is_shift_tab() {
        let hk = HotkeyConfig::default();
        assert_eq!(hk.label(), "SHIFT+TAB");
        assert_eq!(hk.modifiers(), 0x4000 | 0x0004);
    }

    #[test]
    fn f_key_labels() {
        assert_eq!(vk_to_label(0x70), "F1");
        assert_eq!(vk_to_label(0x78), "F9");
        assert_eq!(vk_to_label(0x7B), "F12");
        assert_eq!(vk_to_label(0x09), "TAB");
    }

    #[test]
    fn win_and_shift_modifiers_are_distinct() {
        let hk = HotkeyConfig {
            win: true,
            shift: false,
            ..Default::default()
        };
        assert_eq!(hk.modifiers(), 0x4000 | 0x0008);
    }

    #[test]
    fn kd_safe_div() {
        use crate::model::*;
        let mut p = PlayerProfile {
            ranked: Default::default(),
            id: "x".into(),
            display_name: "x".into(),
            level: 1,
            rank_tier: RankTier::Unknown,
            rating_rp: None,
            matches_played: 0,
            wins: 0,
            losses: 0,
            abandons: 0,
            kills: 0,
            deaths: 0,
            headshots: 0,
            avatar_url: None,
            leaderboard_pos: None,
            updated_at: 0,
        };
        assert_eq!(p.kd(), 0.0);
        p.kills = 10;
        p.deaths = 0;
        assert_eq!(p.kd(), 10.0);
        p.deaths = 5;
        assert_eq!(p.kd(), 2.0);
    }
}
