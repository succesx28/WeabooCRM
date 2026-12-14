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

/// Nubefact, the electronic invoicing provider. Each store keeps its own RUTA and TOKEN in its
/// company settings; until `NUBEFACT_PRODUCTION_ENABLED=true` only Nubefact's demo environment is
/// accepted, so nothing reaches SUNAT for real by accident.
#[derive(Debug, Clone, Section)]
pub struct Nubefact {
    #[env("NUBEFACT_PRODUCTION_ENABLED", default = false)]
    pub production_enabled: bool,
}

/// Meta's app behind WhatsApp: its webhook verify token and app secret are shared by every
/// store. Each store's number and access token live in its `whatsapp_accounts` row.
#[derive(Debug, Clone, Section)]
pub struct WhatsApp {
    #[env("WHATSAPP_APP_SECRET")]
    pub app_secret: Option<String>,
    #[env("WHATSAPP_VERIFY_TOKEN")]
    pub verify_token: Option<String>,
    #[env("WHATSAPP_GRAPH_VERSION", default = "v27.0")]
    pub graph_version: String,
}

/// The load balancers or reverse proxies in front of the server, comma separated (`10.0.0.0/8`,
/// or `*` for whichever single proxy calls it). Without them, every request seems to come from the
/// proxy, and the login limit and audit trail see one address for everyone.
#[derive(Debug, Clone, Section)]
pub struct Proxies {
    #[env("TRUSTED_PROXIES")]
    pub trusted: Option<String>,
}
