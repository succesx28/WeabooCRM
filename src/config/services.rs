use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Culqi's API keys. Payments stay off until both are set, and live keys stay refused until
/// `CULQI_LIVE_ENABLED=true`, so real cards are never charged by accident.
#[derive(Debug, Clone, Section)]
pub struct Culqi {
    #[env("CULQI_PUBLIC_KEY")]
    pub public_key: Option<String>,
    #[env("CULQI_SECRET_KEY")]
    pub secret_key: Option<String>,
    #[env("CULQI_LIVE_ENABLED", default = false)]
    pub live_enabled: bool,
}
