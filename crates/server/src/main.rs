use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use nodvanta_common::{NodeSnapshot, Telemetry};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use std::{env, net::SocketAddr};
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    let db_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://nodvanta.db?mode=rwc".into());
    let db = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS nodes (id TEXT PRIMARY KEY, payload TEXT NOT NULL, last_seen TEXT NOT NULL)").execute(&db).await?;
    let state = AppState { db };
    let app = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/v1/nodes", get(list_nodes))
        .route("/api/v1/nodes/{id}/heartbeat", post(heartbeat))
        .with_state(state);
    let addr: SocketAddr = env::var("NODVANTA_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "Nodvanta API listening");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn heartbeat(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(data): Json<Telemetry>,
) -> Result<StatusCode, StatusCode> {
    if id.is_empty() || id.len() > 128 || id.contains('/') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let now = Utc::now();
    let payload = serde_json::to_string(&data).map_err(|_| StatusCode::BAD_REQUEST)?;
    sqlx::query("INSERT INTO nodes (id, payload, last_seen) VALUES (?, ?, ?) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload, last_seen=excluded.last_seen")
        .bind(id).bind(payload).bind(now.to_rfc3339()).execute(&state.db).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::ACCEPTED)
}

async fn list_nodes(State(state): State<AppState>) -> Result<Json<Vec<NodeSnapshot>>, StatusCode> {
    let rows = sqlx::query_as::<_, (String, String, String)>(
        "SELECT id, payload, last_seen FROM nodes ORDER BY id",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let nodes = rows
        .into_iter()
        .map(|(id, payload, seen)| {
            let telemetry =
                serde_json::from_str(&payload).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            let last_seen = chrono::DateTime::parse_from_rfc3339(&seen)
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                .with_timezone(&Utc);
            Ok(NodeSnapshot {
                id,
                telemetry,
                last_seen,
            })
        })
        .collect::<Result<Vec<_>, StatusCode>>()?;
    Ok(Json(nodes))
}
