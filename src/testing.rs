use std::path::PathBuf;

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    // Relative `sqlite://storage/...` URLs break on Windows (sqlx parses the path as host/port).
    // Prefer `sqlite:E:/...` absolute form so drive letters are not treated as a URL authority.
    let database_url = {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("storage/app/testing.sqlite");
        format!("sqlite:{}?mode=rwc", path.to_string_lossy().replace('\\', "/"))
    };

    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("AUTH_REQUIRED", "false"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_env("DATABASE_URL", database_url)
        .refresh_database()
        .seed_once(crate::seeders::local_owner)
}
