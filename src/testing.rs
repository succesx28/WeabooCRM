use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("CULQI_LIVE_ENABLED", "false"),
            ("CULQI_PUBLIC_KEY", ""),
            ("CULQI_SECRET_KEY", ""),
            ("FEATURE_STORE", "memory"),
            ("NUBEFACT_PRODUCTION_ENABLED", "false"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WHATSAPP_APP_SECRET", ""),
            ("WHATSAPP_VERIFY_TOKEN", ""),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
