use crate::{alerts, AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::BTreeSet;

fn err(e: sqlx::Error) -> StatusCode {
    tracing::error!(%e,"location storage");
    StatusCode::INTERNAL_SERVER_ERROR
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Location {
    node_id: String,
    checked: Option<i64>,
    ok: Option<bool>,
    latency: Option<i64>,
    stale: bool,
}

pub async fn list(
    State(s): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<Location>>, StatusCode> {
    sqlx::query_as("SELECT node_id,checked,ok,latency,COALESCE(checked+2*interval_sec+timeout_sec<unixepoch(),0) AS stale FROM probe_locations JOIN service_checks ON check_id=id WHERE id=? ORDER BY node_id").bind(id).fetch_all(&s.db).await.map(Json).map_err(err)
}
pub async fn assign(
    State(s): State<AppState>,
    Path(id): Path<i64>,
    Json(nodes): Json<BTreeSet<String>>,
) -> Result<StatusCode, StatusCode> {
    let mut tx = s.db.begin().await.map_err(err)?;
    let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM service_checks WHERE id=? AND kind IN ('http','tcp','ping','dns'))").bind(id).fetch_one(&mut *tx).await.map_err(err)?;
    if !valid || nodes.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("DELETE FROM probe_locations WHERE check_id=?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
    for n in nodes {
        sqlx::query("INSERT INTO probe_locations(check_id,node_id) VALUES(?,?)")
            .bind(id)
            .bind(n)
            .execute(&mut *tx)
            .await
            .map_err(|_| StatusCode::BAD_REQUEST)?;
    }
    tx.commit().await.map_err(err)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Job {
    id: i64,
    issued: i64,
    kind: String,
    target: String,
    timeout_sec: i64,
    expected_status: Option<i64>,
    keyword: String,
}
pub async fn jobs(
    State(s): State<AppState>,
    Path(node): Path<String>,
) -> Result<Json<Vec<Job>>, StatusCode> {
    let mut tx = s.db.begin().await.map_err(err)?;
    let ids:Vec<i64>=sqlx::query_scalar("UPDATE probe_locations SET issued=unixepoch() WHERE rowid=(SELECT p.rowid FROM probe_locations p JOIN service_checks c ON c.id=p.check_id WHERE p.node_id=? AND enabled=1 AND (p.issued IS NULL OR p.issued+max(interval_sec,timeout_sec+5)<=unixepoch()) ORDER BY coalesce(p.issued,0),c.id LIMIT 1) RETURNING check_id").bind(&node).fetch_all(&mut *tx).await.map_err(err)?;
    let mut jobs = vec![];
    for id in ids {
        jobs.push(sqlx::query_as("SELECT id,issued,kind,target,timeout_sec,expected_status,keyword FROM probe_locations JOIN service_checks ON check_id=id WHERE node_id=? AND id=?").bind(&node).bind(id).fetch_one(&mut *tx).await.map_err(err)?);
    }
    tx.commit().await.map_err(err)?;
    Ok(Json(jobs))
}

#[derive(Deserialize)]
pub struct Report {
    id: i64,
    issued: i64,
    ok: bool,
    latency: u32,
}
pub async fn report(
    State(s): State<AppState>,
    Path(node): Path<String>,
    Json(r): Json<Report>,
) -> Result<StatusCode, StatusCode> {
    let result=sqlx::query("UPDATE probe_locations SET checked=unixepoch(),ok=?,latency=? WHERE node_id=? AND check_id=? AND issued=? AND (checked IS NULL OR checked<issued) AND EXISTS(SELECT 1 FROM service_checks WHERE id=check_id AND enabled=1 AND issued+timeout_sec+15>=unixepoch())").bind(r.ok).bind(r.latency).bind(node).bind(r.id).bind(r.issued).execute(&s.db).await.map_err(err)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::CONFLICT);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn evaluate(db: &SqlitePool) -> anyhow::Result<()> {
    let rows:Vec<(i64,String,i64,i64)>=sqlx::query_as("SELECT id,name,count(node_id),count(CASE WHEN enabled AND ok=0 AND checked+2*interval_sec+timeout_sec>=unixepoch() THEN 1 END) FROM service_checks LEFT JOIN probe_locations ON id=check_id GROUP BY id").fetch_all(db).await?;
    for (id, name, total, failed) in rows {
        let key = format!("locations:{id}");
        for (metric, fire) in [
            ("locations.any", failed > 0 && failed < total),
            ("locations.all", failed > 0 && failed == total),
        ] {
            if fire {
                alerts::trigger_external_alert(
                    db,
                    &name,
                    metric,
                    &key,
                    &format!("{name}: {failed}/{total} agent checks failed"),
                )
                .await?
            } else {
                alerts::resolve_external_alert(db, &name, metric, &key).await?
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn isolated_reports_and_escalation() -> anyhow::Result<()> {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    sqlx::query("INSERT INTO nodes(id,metadata) VALUES ('a','{}'),('b','{}')")
        .execute(&db)
        .await?;
    sqlx::query("INSERT INTO service_checks(name,kind,target,created_at,updated_at) VALUES('dns','dns','example.com','','')").execute(&db).await?;
    let s = AppState {
        db: db.clone(),
        secure_cookie: true,
        limiter: Default::default(),
    };
    let state = || State(s.clone());
    let _ = assign(
        state(),
        Path(1),
        Json(BTreeSet::from(["a".into(), "b".into()])),
    )
    .await
    .unwrap();
    for (node, expected) in [("a", "warning"), ("b", "critical")] {
        let path = || Path(node.to_string());
        let issued = jobs(state(), path()).await.unwrap().0[0].issued;
        assert!(jobs(state(), path()).await.unwrap().0.is_empty());
        let payload = || {
            Json(Report {
                id: 1,
                issued,
                ok: false,
                latency: 4,
            })
        };
        assert_eq!(
            report(state(), path(), payload()).await,
            Ok(StatusCode::NO_CONTENT)
        );
        assert_eq!(
            report(state(), path(), payload()).await,
            Err(StatusCode::CONFLICT)
        );
        evaluate(&db).await?;
        let active: Vec<String> =
            sqlx::query_scalar("SELECT severity FROM alert_events WHERE status='firing'")
                .fetch_all(&db)
                .await?;
        assert_eq!(active, vec![expected]);
    }
    sqlx::query("UPDATE probe_locations SET ok=1")
        .execute(&db)
        .await?;
    evaluate(&db).await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM alert_events WHERE status='firing'")
            .fetch_one(&db)
            .await?,
        0
    );
    Ok(())
}
