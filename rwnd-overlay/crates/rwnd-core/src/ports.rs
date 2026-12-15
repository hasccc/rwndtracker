use crate::error::CoreError;
use crate::model::*;

pub trait ProfileProvider: Send + Sync {
    fn get_profile(&self, id: &PlayerId) -> Result<PlayerProfile, CoreError>;
    fn get_profiles(&self, ids: &[PlayerId]) -> Result<Vec<PlayerProfile>, CoreError>;
}

pub trait LobbyProvider: Send + Sync {
    fn current_lobby(&self) -> Result<Option<LobbySnapshot>, CoreError>;
}

pub trait StackProvider: Send + Sync {
    fn stacks_in_lobby(&self, lobby: &LobbySnapshot) -> Result<Vec<StackGroup>, CoreError>;
}

pub trait LeaderboardProvider: Send + Sync {
    fn top(&self, limit: u32, region: Option<&str>) -> Result<Vec<LeaderboardEntry>, CoreError>;
}

pub trait MatchHistoryProvider: Send + Sync {
    fn recent_matches(&self, id: &PlayerId, limit: u32) -> Result<Vec<MatchSummary>, CoreError>;
}

pub trait AuthProvider: Send + Sync {
    fn is_authenticated(&self) -> bool;
    fn login_interactive(&self) -> Result<(), CoreError>;
    fn logout(&self) -> Result<(), CoreError>;
    fn access_token(&self) -> Option<String>;
}

pub trait NoteStore: Send + Sync {
    fn get(&self, id: &PlayerId) -> Result<Option<PlayerNote>, CoreError>;
    fn set(&self, note: PlayerNote) -> Result<(), CoreError>;
    fn delete(&self, id: &PlayerId) -> Result<(), CoreError>;
    fn all(&self) -> Result<Vec<PlayerNote>, CoreError>;
}

#[derive(Debug, Clone)]
pub struct CacheEntry {
    pub json: String,
    pub fresh: bool,
}

pub trait CacheStore: Send + Sync {
    fn get_json(&self, key: &str) -> Result<Option<String>, CoreError>;
    fn peek_json(&self, key: &str) -> Result<Option<CacheEntry>, CoreError>;
    fn put_json(&self, key: &str, json: &str, ttl_secs: u64) -> Result<(), CoreError>;
    fn purge_expired(&self) -> Result<u64, CoreError>;
}
