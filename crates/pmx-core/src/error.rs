use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("provider '{0}' is not implemented yet")]
    ProviderUnavailable(String),

    #[error("missing API key for provider '{provider}'. Set one of: {accepted_envs}")]
    MissingApiKey {
        provider: &'static str,
        accepted_envs: &'static str,
    },

    #[error("provider request failed: {0}")]
    ProviderRequest(String),

    #[error("provider returned no market for identifier '{0}'")]
    MarketNotFound(String),

    #[error("invalid config field '{0}'")]
    InvalidConfigField(String),
}
