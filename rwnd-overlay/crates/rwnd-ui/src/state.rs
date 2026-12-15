use std::collections::HashMap;

use rwnd_core::config::CardOrder;
use rwnd_core::model::{
    LobbySnapshot, MatchSummary, PlayerId, PlayerNote, SessionDelta, StackGroup, TeamSide,
};
use rwnd_core::state::{HotkeyConfig, WsStatus};

pub const HISTORY_MAX: usize = 8;

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
pub enum Art {
    Avatar,
    Current,
    Best,
    Attack,
    Defense,
}
pub struct UiState {
    pub desktop: bool,
    pub show_next: bool,
    pub launcher_detected: bool,
    pub leaderboard: bool,
    pub compact: bool,
    pub local_id: Option<String>,
    pub local_name: Option<String>,
    pub pictures: HashMap<String, HashMap<Art, egui::TextureHandle>>,
    pub query: String,
    pub loading: bool,
    pub lookup: bool,
    pub search_open: bool,
    pub filtered: bool,
    pub rounds: Vec<TeamSide>,
    pub map: String,
    pub playlist: String,
    pub revision: u64,
    pub note_feedback: Option<(f64, bool)>,
    pub settings: bool,
    pub reduced_motion: bool,
    pub lobby: Option<LobbySnapshot>,
    pub ws_status: WsStatus,
    pub streamer_mode: bool,
    pub panel_collapsed: bool,
    pub interactive: bool,
    pub visible: bool,
    pub session: SessionDelta,
    pub recent_matches: Vec<MatchSummary>,
    pub stack_groups: Vec<StackGroup>,
    pub show_stacks: bool,
    pub high_contrast: bool,
    pub card_order: CardOrder,
    pub ui_scale: f32,
    pub notes: HashMap<PlayerId, PlayerNote>,
    pub selected: Option<PlayerId>,
    pub tag_filter: String,
    pub tag_input: String,
    pub hotkey_label: String,
    pub hotkey_conflict: Option<String>,
    pub hotkey_capture: bool,
    pub pending_hotkey: Option<rwnd_core::state::HotkeyConfig>,
    pub card_alpha: f32,
    pub last_error: Option<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            desktop: false,
            show_next: false,
            launcher_detected: false,
            leaderboard: false,
            compact: false,
            local_id: None,
            local_name: None,
            pictures: HashMap::new(),
            query: String::new(),
            loading: false,
            lookup: false,
            search_open: false,
            filtered: false,
            rounds: vec![],
            map: String::new(),
            playlist: String::new(),
            revision: 0,
            note_feedback: None,
            settings: false,
            reduced_motion: false,
            lobby: None,
            ws_status: WsStatus::Offline,
            streamer_mode: false,
            panel_collapsed: false,
            interactive: false,
            visible: true,
            session: SessionDelta::default(),
            recent_matches: Vec::new(),
            stack_groups: Vec::new(),
            show_stacks: true,
            high_contrast: false,
            card_order: CardOrder::default(),
            ui_scale: 1.0,
            notes: HashMap::new(),
            selected: None,
            tag_filter: String::new(),
            tag_input: String::new(),
            hotkey_label: "SHIFT+TAB".into(),
            hotkey_conflict: None,
            hotkey_capture: false,
            pending_hotkey: None,
            card_alpha: 0.90,
            last_error: None,
        }
    }
}

impl UiState {
    pub fn ordered_sides(&self) -> [TeamSide; 2] {
        match self.card_order {
            CardOrder::AttackFirst => [TeamSide::Attack, TeamSide::Defense],
            CardOrder::DefenseFirst => [TeamSide::Defense, TeamSide::Attack],
        }
    }

    pub fn swap_card_order(&mut self) {
        self.card_order = match self.card_order {
            CardOrder::AttackFirst => CardOrder::DefenseFirst,
            CardOrder::DefenseFirst => CardOrder::AttackFirst,
        };
    }

    pub fn is_self(&self, id: &str) -> bool {
        self.local_id.as_deref() == Some(id)
            || self
                .lobby
                .as_ref()
                .and_then(|l| l.players.iter().find(|p| p.profile.id == id))
                .map(|p| p.is_self)
                .unwrap_or(false)
    }

    pub fn note_of(&self, id: &str) -> Option<&PlayerNote> {
        self.notes.get(id).filter(|n| !n.note.is_empty())
    }

    pub fn has_local_info(&self, id: &str) -> bool {
        self.notes
            .get(id)
            .map(|n| !n.note.is_empty() || !n.tags.is_empty())
            .unwrap_or(false)
    }

    pub fn tags_of(&self, id: &str) -> Vec<String> {
        self.notes
            .get(id)
            .map(|n| n.tags.clone())
            .unwrap_or_default()
    }

    pub fn matches_tag_filter(&self, id: &str) -> bool {
        let needle = self.tag_filter.trim();
        if needle.is_empty() {
            return true;
        }
        let needle = needle.to_lowercase();
        self.notes
            .get(id)
            .map(|n| n.tags.iter().any(|t| t.to_lowercase().contains(&needle)))
            .unwrap_or(false)
    }

    pub fn normalize_tag(raw: &str) -> Option<String> {
        let collapsed: String = raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if collapsed.is_empty() {
            return None;
        }
        Some(collapsed.chars().take(24).collect())
    }

    pub fn display_name(&self, id: &str, real_name: &str) -> String {
        if self.streamer_mode && self.is_self(id) {
            "YOU (HIDDEN)".into()
        } else {
            real_name.to_string()
        }
    }

    pub fn apply_matches(&mut self, matches: &[MatchSummary]) {
        for m in matches {
            self.session.apply(m);
        }
    }

    pub fn set_recent_matches(&mut self, matches: &[MatchSummary]) {
        self.recent_matches.clear();
        for m in matches {
            if self.recent_matches.len() >= HISTORY_MAX {
                break;
            }
            if !self.recent_matches.iter().any(|e| e.match_id == m.match_id) {
                self.recent_matches.push(m.clone());
            }
        }
    }

    pub fn stack_group_of(&self, id: &str) -> Option<&StackGroup> {
        self.stack_groups
            .iter()
            .find(|g| g.player_ids.iter().any(|p| p == id))
    }

    pub fn set_note(&mut self, note: PlayerNote) {
        if note.note.is_empty() && note.tags.is_empty() {
            self.notes.remove(&note.player_id);
        } else {
            self.notes.insert(note.player_id.clone(), note);
        }
    }

    pub fn set_tags(&mut self, id: &str, mut tags: Vec<String>) {
        let mut seen = std::collections::HashSet::new();
        tags.retain(|t| seen.insert(t.to_lowercase()));
        tags.sort();

        let note_text = self
            .notes
            .get(id)
            .map(|n| n.note.clone())
            .unwrap_or_default();
        if tags.is_empty() && note_text.is_empty() {
            self.notes.remove(id);
        } else {
            self.notes.insert(
                id.to_string(),
                PlayerNote {
                    player_id: id.to_string(),
                    note: note_text,
                    tags,
                    updated_at: rwnd_core::now_unix(),
                },
            );
        }
    }
}

pub fn hotkey_vk_of(key: egui::Key) -> Option<u32> {
    if key == egui::Key::Tab {
        return Some(0x09);
    }
    let name = format!("{key:?}");
    let bytes = name.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_uppercase() {
        return Some(bytes[0] as u32);
    }
    if let Some(d) = name.strip_prefix("Num").and_then(|r| r.bytes().next()) {
        if name.len() == 4 && d.is_ascii_digit() {
            return Some(0x30 + (d - b'0') as u32);
        }
    }
    if let Some(n) = name.strip_prefix('F').and_then(|r| r.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0x6F + n);
        }
    }
    None
}

pub fn apply_hotkey_capture(state: &mut UiState, events: &[egui::Event]) {
    if !state.hotkey_capture {
        return;
    }
    for ev in events {
        let egui::Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = ev
        else {
            continue;
        };
        if *key == egui::Key::Escape {
            state.hotkey_capture = false;
            return;
        }
        let Some(vk) = hotkey_vk_of(*key) else {
            continue;
        };
        if !(modifiers.ctrl || modifiers.shift || modifiers.alt || modifiers.command) {
            continue;
        }
        state.pending_hotkey = Some(HotkeyConfig {
            vk,
            ctrl: modifiers.ctrl,
            shift: modifiers.shift,
            alt: modifiers.alt,
            win: false,
        });
        state.hotkey_capture = false;
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamer_mode_masks_self() {
        let mut st = UiState {
            local_id: Some("p3".into()),
            ..Default::default()
        };
        st.streamer_mode = true;
        assert_eq!(st.display_name("p3", "IronSight_77"), "YOU (HIDDEN)");
        assert_eq!(st.display_name("p1", "ViperStrike"), "ViperStrike");
    }

    #[test]
    fn note_keeps_spaces_during_edit() {
        let mut state = UiState::default();
        state.set_note(PlayerNote {
            player_id: "p".into(),
            note: "dos ".into(),
            tags: vec![],
            updated_at: 1,
        });
        assert_eq!(state.note_of("p").map(|n| n.note.as_str()), Some("dos "));
    }
    #[test]
    fn notes_roundtrip() {
        let mut st = UiState::default();
        st.set_note(PlayerNote {
            player_id: "p1".into(),
            note: "stack habitual".into(),
            tags: vec![],
            updated_at: 1,
        });
        assert!(st.note_of("p1").is_some());
        st.set_note(PlayerNote {
            player_id: "p1".into(),
            note: String::new(),
            tags: vec![],
            updated_at: 2,
        });
        assert!(st.note_of("p1").is_none());
    }

    #[test]
    fn card_order_swap() {
        let mut st = UiState::default();
        assert_eq!(st.ordered_sides(), [TeamSide::Attack, TeamSide::Defense]);
        st.swap_card_order();
        assert_eq!(st.ordered_sides(), [TeamSide::Defense, TeamSide::Attack]);
        st.swap_card_order();
        assert_eq!(st.ordered_sides(), [TeamSide::Attack, TeamSide::Defense]);
    }

    #[test]
    fn hotkey_vk_mapping() {
        use egui::Key;
        assert_eq!(hotkey_vk_of(Key::A), Some(0x41));
        assert_eq!(hotkey_vk_of(Key::Z), Some(0x5A));
        assert_eq!(hotkey_vk_of(Key::Num0), Some(0x30));
        assert_eq!(hotkey_vk_of(Key::Num9), Some(0x39));
        assert_eq!(hotkey_vk_of(Key::F1), Some(0x70));
        assert_eq!(hotkey_vk_of(Key::F9), Some(0x78));
        assert_eq!(hotkey_vk_of(Key::F24), Some(0x87));
        assert_eq!(hotkey_vk_of(Key::F25), None);
        assert_eq!(hotkey_vk_of(Key::Escape), None);
        assert_eq!(hotkey_vk_of(Key::ArrowUp), None);
        assert_eq!(hotkey_vk_of(Key::Tab), Some(0x09));
    }

    #[test]
    fn hotkey_capture_flow() {
        let mods = egui::Modifiers::CTRL.plus(egui::Modifiers::SHIFT);
        let key = |k: egui::Key| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: mods,
        };

        let mut st = UiState::default();
        apply_hotkey_capture(&mut st, &[key(egui::Key::F9)]);
        assert!(st.pending_hotkey.is_none() && !st.hotkey_capture);

        st.hotkey_capture = true;
        apply_hotkey_capture(&mut st, &[key(egui::Key::Escape)]);
        assert!(!st.hotkey_capture && st.pending_hotkey.is_none());

        st.hotkey_capture = true;
        let no_mod = egui::Event::Key {
            key: egui::Key::F9,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        apply_hotkey_capture(&mut st, &[no_mod]);
        assert!(st.hotkey_capture && st.pending_hotkey.is_none());

        st.hotkey_capture = true;
        apply_hotkey_capture(&mut st, &[key(egui::Key::F9)]);
        let hk = st.pending_hotkey.expect("pending");
        assert_eq!(hk.vk, 0x78);
        assert!(hk.ctrl && hk.shift && !hk.alt && !hk.win);
        assert!(!st.hotkey_capture);
    }

    #[test]
    fn tags_survive_empty_note_and_drive_filter() {
        let mut st = UiState::default();
        st.set_note(PlayerNote {
            player_id: "p1".into(),
            note: String::new(),
            tags: vec!["stack".into()],
            updated_at: 1,
        });
        assert!(st.has_local_info("p1"));
        assert_eq!(st.tags_of("p1"), vec!["stack".to_string()]);

        st.tag_filter = "STA".into();
        assert!(st.matches_tag_filter("p1"));
        assert!(!st.matches_tag_filter("p2"));
        st.tag_filter = "  ".into();
        assert!(st.matches_tag_filter("p2"), "filtro vacío = sin filtrar");

        st.tag_filter.clear();
        st.set_note(PlayerNote {
            player_id: "p2".into(),
            note: "duo fijo".into(),
            tags: vec![],
            updated_at: 2,
        });
        st.set_tags("p2", vec!["duo".into(), "DUO".into(), "stack".into()]);
        assert_eq!(
            st.tags_of("p2"),
            vec!["duo".to_string(), "stack".to_string()]
        );
        assert_eq!(st.note_of("p2").unwrap().note, "duo fijo");
    }

    #[test]
    fn normalize_tag_rules() {
        assert_eq!(
            UiState::normalize_tag("  Stack  Habitual "),
            Some("stack habitual".into())
        );
        assert_eq!(UiState::normalize_tag("   "), None);
        assert_eq!(UiState::normalize_tag(""), None);
        let long = UiState::normalize_tag(&"a".repeat(40)).unwrap();
        assert_eq!(long.chars().count(), 24);
    }

    #[test]
    fn session_accumulates() {
        let matches: Vec<_> = [28, -22, 25, 30, -19]
            .into_iter()
            .enumerate()
            .map(|(i, rp_delta)| MatchSummary {
                match_id: i.to_string(),
                mode: rwnd_core::model::GameMode::Ranked,
                result: if rp_delta > 0 {
                    rwnd_core::model::MatchResult::Win
                } else {
                    rwnd_core::model::MatchResult::Loss
                },
                rp_delta,
                kills: 0,
                deaths: 0,
                assists: 0,
                played_at: 0,
            })
            .collect();
        let mut st = UiState::default();
        st.apply_matches(&matches);
        assert_eq!(st.session.matches, 5);
        assert_eq!(st.session.wins, 3);
        assert_eq!(st.session.rp_net, 28 - 22 + 25 + 30 - 19);
    }

    #[test]
    fn recent_matches_dedup_and_cap() {
        let matches: Vec<_> = [28, -22, 25, 30, -19]
            .into_iter()
            .enumerate()
            .map(|(i, rp_delta)| MatchSummary {
                match_id: i.to_string(),
                mode: rwnd_core::model::GameMode::Ranked,
                result: if rp_delta > 0 {
                    rwnd_core::model::MatchResult::Win
                } else {
                    rwnd_core::model::MatchResult::Loss
                },
                rp_delta,
                kills: 0,
                deaths: 0,
                assists: 0,
                played_at: 0,
            })
            .collect();
        let mut st = UiState::default();
        st.set_recent_matches(&matches);
        assert_eq!(st.recent_matches.len(), 5);

        st.set_recent_matches(&matches);
        assert_eq!(st.recent_matches.len(), 5);

        let many: Vec<MatchSummary> = (0..12)
            .map(|i| MatchSummary {
                match_id: format!("m{i}"),
                mode: rwnd_core::model::GameMode::Ranked,
                result: rwnd_core::model::MatchResult::Win,
                rp_delta: 1,
                kills: 1,
                deaths: 1,
                assists: 0,
                played_at: 0,
            })
            .collect();
        st.set_recent_matches(&many);
        assert_eq!(st.recent_matches.len(), HISTORY_MAX);
        assert_eq!(st.recent_matches[0].match_id, "m0");
    }

    #[test]
    fn stack_group_lookup() {
        let st = UiState {
            stack_groups: vec![rwnd_core::model::StackGroup {
                player_ids: vec!["p2".into(), "p7".into()],
                confidence: 1.,
            }],
            ..Default::default()
        };
        let g = st.stack_group_of("p2").expect("p2 debe estar en stack");
        assert_eq!(g.player_ids.len(), 2);
        assert!(g.player_ids.iter().any(|p| p == "p7"));
        assert!(st.stack_group_of("p7").is_some());
        assert!(st.stack_group_of("p1").is_none());
        let st2 = UiState::default();
        assert!(st2.stack_group_of("p2").is_none());
    }
}
