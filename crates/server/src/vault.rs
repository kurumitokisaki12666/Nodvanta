use anyhow::{anyhow, ensure};
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use serde_json::Value;
use std::{fs::OpenOptions, io::Write, sync::OnceLock};

static KEY: OnceLock<[u8; 32]> = OnceLock::new();

pub async fn initialize(db: &sqlx::SqlitePool) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    let rows =
        sqlx::query_as::<_, (i64, String)>("SELECT id,config_json FROM notification_channels")
            .fetch_all(&mut *tx)
            .await?;
    let path = std::env::var("NODVANTA_KEY_FILE").unwrap_or_else(|_| "nodvanta.key".into());
    let key = match std::fs::read(&path) {
        Ok(bytes) => bytes
            .try_into()
            .map_err(|_| anyhow!("Expected a 32-byte Nodvanta key"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let subscriptions: i64 = sqlx::query_scalar(
                "SELECT (SELECT COUNT(*) FROM push_subscriptions)+(SELECT COUNT(*) FROM admin_otp)",
            )
            .fetch_one(&mut *tx)
            .await?;
            ensure!(
                subscriptions == 0 && !rows.iter().any(|(_, s)| s.starts_with("enc1:")),
                "Restore the existing Nodvanta key"
            );
            let bytes = rand::random::<[u8; 32]>();
            let mut options = OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(path)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            bytes
        }
        Err(e) => return Err(e.into()),
    };
    KEY.set(key)
        .map_err(|_| anyhow!("key already initialized"))?;
    for (id, raw) in rows {
        let value = decode(&raw)?;
        if !raw.starts_with("enc1:") {
            sqlx::query("UPDATE notification_channels SET config_json=? WHERE id=?")
                .bind(encode(&value)?)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
fn key() -> anyhow::Result<LessSafeKey> {
    #[cfg(test)]
    KEY.get_or_init(rand::random);
    let bytes = KEY.get().ok_or_else(|| anyhow!("key unavailable"))?;
    Ok(LessSafeKey::new(
        UnboundKey::new(&AES_256_GCM, bytes).map_err(|_| anyhow!("key rejected"))?,
    ))
}
pub fn encode(value: &Value) -> anyhow::Result<String> {
    let nonce = rand::random::<[u8; 12]>();
    let mut data = serde_json::to_vec(value)?;
    key()?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(b"nodvanta-v1"),
            &mut data,
        )
        .map_err(|_| anyhow!("encryption failed"))?;
    Ok(format!(
        "enc1:{}",
        STANDARD.encode([nonce.as_slice(), &data].concat())
    ))
}
pub fn decode(raw: &str) -> anyhow::Result<Value> {
    let Some(payload) = raw.strip_prefix("enc1:") else {
        return Ok(serde_json::from_str(raw)?);
    };
    let mut bytes = STANDARD.decode(payload)?;
    ensure!(bytes.len() >= 28, "invalid envelope");
    let (nonce, data) = bytes.split_at_mut(12);
    let plaintext = key()?
        .open_in_place(
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| anyhow!("nonce"))?,
            Aad::from(b"nodvanta-v1"),
            data,
        )
        .map_err(|_| anyhow!("configuration authentication failed"))?;
    Ok(serde_json::from_slice(plaintext)?)
}
#[test]
fn secrets_round_trip() {
    let input = serde_json::json!({"token":"never-store-in-clear"});
    let value = encode(&input).unwrap();
    assert!(!value.contains("never-store-in-clear"));
    assert_eq!(decode(&value).unwrap(), input);
    assert!(decode(&(value + "AA")).is_err());
}
