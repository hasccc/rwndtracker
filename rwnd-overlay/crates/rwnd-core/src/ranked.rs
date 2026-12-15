use crate::model::{LobbySnapshot, TeamSide};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ranked {
    pub badge: String,
    pub best: Option<String>,
    pub peak: Option<u32>,
    pub win_percent: Option<f32>,
    pub kd: Option<f32>,
    pub hs_percent: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchFrame {
    pub revision: u64,
    pub lobby: LobbySnapshot,
    pub map: String,
    pub playlist: String,
    pub rounds: Vec<TeamSide>,
}

impl MatchFrame {
    pub fn accepts(&self, previous: Option<(&str, u64)>) -> bool {
        let l = &self.lobby;
        !l.match_id.is_empty()
            && l.attackers().count() <= 5
            && l.defenders().count() <= 5
            && l.players.iter().enumerate().all(|(i, p)| {
                !p.profile.id.is_empty()
                    && !l.players[..i].iter().any(|q| q.profile.id == p.profile.id)
            })
            && previous.is_none_or(|(id, rev)| id != l.match_id || self.revision > rev)
    }
}
