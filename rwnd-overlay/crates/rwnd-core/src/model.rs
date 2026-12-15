use serde::{Deserialize, Serialize};

pub type PlayerId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamSide {
    Attack,
    Defense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    Casual,
    Ranked,
    Event,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchResult {
    Win,
    Loss,
    Draw,
    Abandoned,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankTier {
    Unranked,
    Copper,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Emerald,
    Diamond,
    Champion,
    Legend,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperatorRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerProfile {
    #[serde(default)]
    pub ranked: crate::ranked::Ranked,
    pub id: PlayerId,
    pub display_name: String,
    pub level: u32,
    pub rank_tier: RankTier,
    pub rating_rp: Option<i64>,
    pub matches_played: u64,
    pub wins: u64,
    pub losses: u64,
    pub abandons: u64,
    pub kills: u64,
    pub deaths: u64,
    pub headshots: u64,
    pub avatar_url: Option<String>,
    pub leaderboard_pos: Option<u32>,
    pub updated_at: i64,
}

impl PlayerProfile {
    pub fn win_rate(&self) -> f32 {
        self.ranked.win_percent.map_or_else(
            || safe_div(self.wins as f32, self.matches_played as f32),
            |w| w / 100.,
        )
    }

    pub fn kd(&self) -> f32 {
        if let Some(kd) = self.ranked.kd {
            return kd;
        }
        if self.deaths == 0 {
            self.kills as f32
        } else {
            self.kills as f32 / self.deaths as f32
        }
    }

    pub fn hs_percent(&self) -> f32 {
        self.ranked.hs_percent.map_or_else(
            || safe_div(self.headshots as f32, self.kills as f32),
            |h| h / 100.,
        )
    }

    pub fn kills_per_match(&self) -> f32 {
        safe_div(self.kills as f32, self.matches_played as f32)
    }

    pub fn record_str(&self) -> String {
        format!("{}W-{}L-{}A", self.wins, self.losses, self.abandons)
    }
}

fn safe_div(a: f32, b: f32) -> f32 {
    if b > 0.0 {
        a / b
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbyPlayer {
    pub profile: PlayerProfile,
    pub side: TeamSide,
    pub most_used_attacker: Option<OperatorRef>,
    pub most_used_defender: Option<OperatorRef>,
    pub stack_mates: Vec<PlayerId>,
    pub is_self: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LobbySnapshot {
    pub match_id: String,
    pub fetched_at: i64,
    pub players: Vec<LobbyPlayer>,
    pub is_live: bool,
    pub operators: Vec<OperatorRef>,
}

impl LobbySnapshot {
    pub fn attackers(&self) -> impl Iterator<Item = &LobbyPlayer> {
        self.players.iter().filter(|p| p.side == TeamSide::Attack)
    }

    pub fn defenders(&self) -> impl Iterator<Item = &LobbyPlayer> {
        self.players.iter().filter(|p| p.side == TeamSide::Defense)
    }

    pub fn has_stacks(&self) -> bool {
        self.players.iter().any(|p| !p.stack_mates.is_empty())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackGroup {
    pub player_ids: Vec<PlayerId>,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaderboardEntry {
    pub position: u32,
    pub player_id: PlayerId,
    pub display_name: String,
    pub rating_rp: i64,
    pub region: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchSummary {
    pub match_id: String,
    pub mode: GameMode,
    pub result: MatchResult,
    pub rp_delta: i32,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub played_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionDelta {
    pub started_at: i64,
    pub matches: u64,
    pub wins: u64,
    pub losses: u64,
    pub rp_net: i64,
    pub kills: u64,
    pub deaths: u64,
}

impl SessionDelta {
    pub fn kd(&self) -> f32 {
        if self.deaths == 0 {
            self.kills as f32
        } else {
            self.kills as f32 / self.deaths as f32
        }
    }

    pub fn apply(&mut self, m: &MatchSummary) {
        self.matches += 1;
        match m.result {
            MatchResult::Win => self.wins += 1,
            MatchResult::Loss => self.losses += 1,
            _ => {}
        }
        self.rp_net += m.rp_delta as i64;
        self.kills += m.kills as u64;
        self.deaths += m.deaths as u64;
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerNote {
    pub player_id: PlayerId,
    pub note: String,
    pub tags: Vec<String>,
    pub updated_at: i64,
}
