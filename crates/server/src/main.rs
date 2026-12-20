use nodvanta_server::{
    bootstrap_admin, connect_and_migrate, reset_admin_password, serve, AppState,
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    env, fs,
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Default, Deserialize)]
struct FileConfig {
    bind: Option<String>,
    database_url: Option<String>,
    secure_cookie: Option<bool>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    let reset_password_mode = env::args().any(|arg| arg == "--reset-admin-password");
    let file = env::var("NODVANTA_CONFIG")
        .ok()
        .map(fs::read_to_string)
        .transpose()?
        .map(|text| toml::from_str::<FileConfig>(&text))
        .transpose()?
        .unwrap_or_default();
    let db_url = env::var("DATABASE_URL")
        .ok()
        .or(file.database_url)
        .unwrap_or_else(|| "sqlite://nodvanta.db?mode=rwc".into());
    let db = connect_and_migrate(&db_url).await?;
    nodvanta_server::vault::initialize(&db).await?;
    if reset_password_mode {
        let password = env::var("NODVANTA_ADMIN_PASSWORD").map_err(|_| {
            anyhow::anyhow!(
                "--reset-admin-password requires NODVANTA_ADMIN_PASSWORD (12-1024 bytes)"
            )
        })?;
        reset_admin_password(&db, &password).await?;
        tracing::info!("Admin password updated and all active sessions revoked");
        return Ok(());
    }
    if let Ok(password) = env::var("NODVANTA_ADMIN_PASSWORD") {
        if !password.is_empty() {
            bootstrap_admin(&db, &password).await?;
        }
    }
    let initialized: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admins")
        .fetch_one(&db)
        .await?;
    if initialized == 0 {
        anyhow::bail!(
            "First startup requires NODVANTA_ADMIN_PASSWORD (12+ characters); set it and restart."
        );
    }
    let addr: SocketAddr = env::var("NODVANTA_BIND")
        .ok()
        .or(file.bind)
        .unwrap_or_else(|| "127.0.0.1:8080".into())
        .parse()?;
    let secure_cookie = env::var("NODVANTA_SECURE_COOKIE")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(file.secure_cookie.unwrap_or(false));
    if !addr.ip().is_loopback() && !secure_cookie {
        anyhow::bail!("Non-loopback bind requires NODVANTA_SECURE_COOKIE=true and TLS termination at a trusted reverse proxy.");
    }
    tracing::info!(%addr, "Nodvanta API listening");
    serve(
        AppState {
            db,
            secure_cookie,
            limiter: Arc::new(Mutex::new(HashMap::new())),
        },
        addr,
    )
    .await
}
