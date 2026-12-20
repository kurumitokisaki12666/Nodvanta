use crate::{record_audit, AppState, PeerIp};
use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use nodvanta_common::{valid_node_id, NodeMetadata};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const BACKUP_FORMAT_VERSION: u32 = 1;
const MAX_IMPORT_NODES: usize = 1000;
const MAX_IMPORT_SETTINGS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub format_version: u32,
    pub exported_at: DateTime<Utc>,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    #[serde(default)]
    pub nodes: Vec<BackupNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupNode {
    pub id: String,
    pub metadata: NodeMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub created_nodes: usize,
    pub updated_nodes: usize,
    pub settings_imported: usize,
    pub nodes_needing_token_rotation: Vec<String>,
}

pub async fn export_backup(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
) -> Result<Json<BackupBundle>, StatusCode> {
    let node_rows =
        sqlx::query_as::<_, (String, String)>("SELECT id, metadata FROM nodes ORDER BY id")
            .fetch_all(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut nodes = Vec::with_capacity(node_rows.len());
    for (id, metadata_json) in node_rows {
        let metadata: NodeMetadata =
            serde_json::from_str(&metadata_json).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        nodes.push(BackupNode { id, metadata });
    }

    let setting_rows =
        sqlx::query_as::<_, (String, String)>("SELECT key, value FROM settings ORDER BY key")
            .fetch_all(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut settings = BTreeMap::new();
    for (k, v) in setting_rows {
        settings.insert(k, v);
    }

    let _ = record_audit(
        &state.db,
        "admin",
        "backup.export",
        "bundle",
        &peer.0,
        &format!("nodes={}, settings={}", nodes.len(), settings.len()),
    )
    .await;

    Ok(Json(BackupBundle {
        format_version: BACKUP_FORMAT_VERSION,
        exported_at: Utc::now(),
        settings,
        nodes,
    }))
}

pub async fn import_backup(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(bundle): Json<BackupBundle>,
) -> Result<Json<ImportResult>, StatusCode> {
    if bundle.format_version != BACKUP_FORMAT_VERSION
        || bundle.nodes.len() > MAX_IMPORT_NODES
        || bundle.settings.len() > MAX_IMPORT_SETTINGS
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    let mut seen_ids = HashSet::with_capacity(bundle.nodes.len());
    for node in &bundle.nodes {
        if !valid_node_id(&node.id)
            || node.metadata.validate().is_err()
            || !seen_ids.insert(node.id.as_str())
        {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    for (key, value) in &bundle.settings {
        if key.is_empty()
            || key.len() > 128
            || key.chars().any(char::is_control)
            || value.len() > 16_384
        {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut created_nodes = 0usize;
    let mut updated_nodes = 0usize;
    let mut nodes_needing_token_rotation = Vec::new();

    for node in &bundle.nodes {
        let metadata_json =
            serde_json::to_string(&node.metadata).map_err(|_| StatusCode::BAD_REQUEST)?;
        let existing: Option<(Option<String>,)> =
            sqlx::query_as("SELECT token_hash FROM nodes WHERE id = ?")
                .bind(&node.id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        match existing {
            Some((token_hash,)) => {
                sqlx::query("UPDATE nodes SET metadata = ? WHERE id = ?")
                    .bind(&metadata_json)
                    .bind(&node.id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                updated_nodes += 1;
                if token_hash.is_none() {
                    nodes_needing_token_rotation.push(node.id.clone());
                }
            }
            None => {
                sqlx::query("INSERT INTO nodes(id, metadata, token_hash) VALUES(?, ?, NULL)")
                    .bind(&node.id)
                    .bind(&metadata_json)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                created_nodes += 1;
                nodes_needing_token_rotation.push(node.id.clone());
            }
        }
    }

    let now = Utc::now().to_rfc3339();
    for (key, value) in &bundle.settings {
        sqlx::query(
            "INSERT INTO settings(key, value, updated_at) VALUES(?, ?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(value)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let _ = record_audit(
        &state.db,
        "admin",
        "backup.import",
        "bundle",
        &peer.0,
        &format!(
            "created={}, updated={}, settings={}",
            created_nodes,
            updated_nodes,
            bundle.settings.len()
        ),
    )
    .await;

    Ok(Json(ImportResult {
        created_nodes,
        updated_nodes,
        settings_imported: bundle.settings.len(),
        nodes_needing_token_rotation,
    }))
}
