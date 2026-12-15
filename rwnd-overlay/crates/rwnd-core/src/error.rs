use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("network: {0}")]
    Network(String),

    #[error("rate limited; retry en {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },

    #[error("auth required")]
    AuthRequired,

    #[error("not found: {0}")]
    NotFound(String),

    #[error("denied by policy: {0}")]
    PolicyDenied(String),

    #[error("storage: {0}")]
    Storage(String),

    #[error("config: {0}")]
    Config(String),
}

impl CoreError {
    pub fn is_retryable(&self) -> bool {
        matches!(self, CoreError::Network(_) | CoreError::RateLimited { .. })
    }
}
