use crate::{record_audit, AppState, PeerIp};
use axum::{
    body::Bytes,
    extract::{Extension, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use rand::{distributions::Alphanumeric, rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use url::Url;

pub const MAX_BG_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_CUSTOM_CSS_BYTES: usize = 16 * 1024;
pub const MAX_SAVED_PRESETS: usize = 20;
const APPEARANCE_KEY: &str = "appearance_config";

fn default_preset() -> String {
    "dark".to_owned()
}
fn default_bg_mode() -> String {
    "none".to_owned()
}
fn default_bg_blur() -> u8 {
    6
}
fn default_bg_overlay() -> f32 {
    0.78
}
fn default_bg_position() -> String {
    "cover".to_owned()
}
fn default_density() -> String {
    "normal".to_owned()
}
fn default_radius_px() -> u8 {
    6
}
fn default_font_size_px() -> u8 {
    13
}
fn default_max_width_px() -> u16 {
    1360
}
fn default_true() -> bool {
    true
}
fn default_sanwang_family() -> String {
    "ipv4".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BackgroundConfig {
    #[serde(default = "default_bg_mode")]
    pub mode: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub upload_id: Option<String>,
    #[serde(default = "default_bg_blur")]
    pub blur_px: u8,
    #[serde(default = "default_bg_overlay")]
    pub overlay_opacity: f32,
    #[serde(default = "default_bg_position")]
    pub position: String,
}

impl Default for BackgroundConfig {
    fn default() -> Self {
        Self {
            mode: default_bg_mode(),
            url: String::new(),
            upload_id: None,
            blur_px: default_bg_blur(),
            overlay_opacity: default_bg_overlay(),
            position: default_bg_position(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ColorConfig {
    #[serde(default)]
    pub accent: String,
    #[serde(default)]
    pub online: String,
    #[serde(default)]
    pub warn: String,
    #[serde(default)]
    pub danger: String,
    #[serde(default)]
    pub chart_line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LayoutConfig {
    #[serde(default = "default_density")]
    pub density: String,
    #[serde(default = "default_radius_px")]
    pub radius_px: u8,
    #[serde(default = "default_font_size_px")]
    pub font_size_px: u8,
    #[serde(default = "default_max_width_px")]
    pub max_width_px: u16,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            density: default_density(),
            radius_px: default_radius_px(),
            font_size_px: default_font_size_px(),
            max_width_px: default_max_width_px(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VisibilityConfig {
    #[serde(default = "default_true")]
    pub show_region: bool,
    #[serde(default = "default_true")]
    pub show_provider: bool,
    #[serde(default = "default_true")]
    pub show_expiry: bool,
    #[serde(default = "default_true")]
    pub show_remaining_value: bool,
    #[serde(default = "default_true")]
    pub show_sanwang: bool,
    #[serde(default = "default_true")]
    pub show_uptime_90d: bool,
    #[serde(default)]
    pub default_expand_nodes: bool,
    #[serde(default = "default_sanwang_family")]
    pub default_sanwang_family: String,
}

impl Default for VisibilityConfig {
    fn default() -> Self {
        Self {
            show_region: true,
            show_provider: true,
            show_expiry: true,
            show_remaining_value: true,
            show_sanwang: true,
            show_uptime_90d: true,
            default_expand_nodes: false,
            default_sanwang_family: default_sanwang_family(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedPreset {
    pub name: String,
    #[serde(default = "default_preset")]
    pub base: String,
    #[serde(default)]
    pub colors: ColorConfig,
    #[serde(default)]
    pub layout: LayoutConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppearanceConfig {
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default)]
    pub background: BackgroundConfig,
    #[serde(default)]
    pub colors: ColorConfig,
    #[serde(default)]
    pub layout: LayoutConfig,
    #[serde(default)]
    pub visibility: VisibilityConfig,
    #[serde(default)]
    pub custom_css: String,
    #[serde(default)]
    pub saved_presets: Vec<SavedPreset>,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            preset: default_preset(),
            background: BackgroundConfig::default(),
            colors: ColorConfig::default(),
            layout: LayoutConfig::default(),
            visibility: VisibilityConfig::default(),
            custom_css: String::new(),
            saved_presets: Vec::new(),
        }
    }
}

fn is_valid_hex_or_empty(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(|b| b.is_ascii_hexdigit())
}

fn is_valid_preset_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 40
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " _-·".contains(c))
}

fn validate_colors(c: &ColorConfig) -> Result<(), &'static str> {
    for val in [&c.accent, &c.online, &c.warn, &c.danger, &c.chart_line] {
        if !is_valid_hex_or_empty(val) {
            return Err("invalid hex color");
        }
    }
    Ok(())
}

fn validate_layout(l: &LayoutConfig) -> Result<(), &'static str> {
    if !matches!(l.density.as_str(), "compact" | "normal" | "comfortable") {
        return Err("invalid density");
    }
    if l.radius_px > 16 {
        return Err("radius_px out of range (0..=16)");
    }
    if !(12..=16).contains(&l.font_size_px) {
        return Err("font_size_px out of range (12..=16)");
    }
    if !(1040..=1680).contains(&l.max_width_px) {
        return Err("max_width_px out of range (1040..=1680)");
    }
    Ok(())
}

pub fn validate_background_url(raw: &str) -> Result<(), &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.len() > 1024 {
        return Err("background url too long");
    }
    if trimmed.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '"' | '\'' | '(' | ')' | '<' | '>' | '\\')
    }) {
        return Err("background url contains disallowed characters");
    }
    let parsed = Url::parse(trimmed).map_err(|_| "invalid background url")?;
    if parsed.scheme() != "https" {
        return Err("background url must use https");
    }
    if parsed.host_str().is_none() {
        return Err("background url missing host");
    }
    Ok(())
}

/// Strips CSS comments and normalizes backslash hex escapes so obfuscated
/// `@import`, `url(`, `expression(`, or `</style` cannot bypass validation.
fn normalize_css_for_scan(css: &str) -> String {
    let mut no_comments = String::with_capacity(css.len());
    let bytes = css.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            no_comments.push(' ');
        } else {
            let ch = css[i..].chars().next().unwrap();
            no_comments.push(ch);
            i += ch.len_utf8();
        }
    }

    // Decode CSS backslash escapes (e.g. \70 or \p)
    let mut decoded = String::with_capacity(no_comments.len());
    let mut chars = no_comments.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let mut hex = String::new();
            while hex.len() < 6 {
                if let Some(&nc) = chars.peek() {
                    if nc.is_ascii_hexdigit() {
                        hex.push(nc);
                        chars.next();
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            if !hex.is_empty() {
                if let Some(&ws) = chars.peek() {
                    if ws.is_whitespace() {
                        chars.next();
                    }
                }
                if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                    if let Some(ch) = char::from_u32(cp) {
                        decoded.push(ch);
                    }
                }
            } else if let Some(next_c) = chars.next() {
                decoded.push(next_c);
            }
        } else {
            decoded.push(c);
        }
    }
    decoded.to_ascii_lowercase()
}

pub fn validate_custom_css(css: &str) -> Result<(), &'static str> {
    if css.len() > MAX_CUSTOM_CSS_BYTES {
        return Err("custom css exceeds 16 KB limit");
    }
    if css.contains('\0') {
        return Err("custom css contains null byte");
    }
    let lower = normalize_css_for_scan(css);
    let compact: String = lower.chars().filter(|c| !c.is_whitespace()).collect();
    for forbidden in [
        "@import",
        "url(",
        "image-set(",
        "@font-face",
        "expression(",
        "javascript:",
        "vbscript:",
        "behavior:",
        "-moz-binding",
        "</style",
        "<script",
    ] {
        if lower.contains(forbidden) || compact.contains(forbidden) {
            return Err("custom css contains forbidden directive or external resource");
        }
    }
    Ok(())
}

pub fn validate_upload_filename(filename: Option<&str>) -> Result<(), &'static str> {
    let Some(name) = filename else {
        return Ok(());
    };
    if name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(|c| c.is_control())
    {
        return Err("invalid filename (path traversal rejected)");
    }
    let lower = name.to_ascii_lowercase();
    for bad_ext in [
        ".svg", ".svgz", ".html", ".htm", ".js", ".mjs", ".php", ".sh", ".exe",
    ] {
        if lower.ends_with(bad_ext) {
            return Err("disallowed image extension");
        }
    }
    Ok(())
}

/// Verifies true image magic bytes and rejects script/HTML/SVG polyglots.
pub fn detect_real_image(bytes: &[u8]) -> Result<&'static str, &'static str> {
    if bytes.is_empty() {
        return Err("empty image");
    }
    if bytes.len() > MAX_BG_IMAGE_BYTES {
        return Err("image exceeds 5 MB limit");
    }
    let head_len = bytes.len().min(512);
    let head_lower = String::from_utf8_lossy(&bytes[..head_len]).to_ascii_lowercase();
    for marker in ["<svg", "<html", "<script", "<!doctype", "<?php"] {
        if head_lower.contains(marker) {
            return Err("script or markup payload detected");
        }
    }
    // PNG: 89 50 4E 47 0D 0A 1A 0A + IHDR
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        return Ok("image/png");
    }
    // JPEG: FF D8 FF
    if bytes.len() >= 16 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Ok("image/jpeg");
    }
    // GIF: GIF87a or GIF89a
    if bytes.len() >= 14 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        return Ok("image/gif");
    }
    // WebP: RIFF....WEBP
    if bytes.len() >= 16 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok("image/webp");
    }
    Err("unsupported or forged image format (only PNG/JPEG/GIF/WebP allowed)")
}

pub fn validate_appearance(cfg: &AppearanceConfig) -> Result<(), &'static str> {
    let builtins = ["dark", "kurumi", "light", "black", "frost"];
    if !builtins.contains(&cfg.preset.as_str())
        && !cfg.saved_presets.iter().any(|p| p.name == cfg.preset)
    {
        return Err("unknown preset");
    }
    if !matches!(cfg.background.mode.as_str(), "none" | "upload" | "url") {
        return Err("invalid background mode");
    }
    if cfg.background.blur_px > 40 {
        return Err("blur_px out of range (0..=40)");
    }
    if !(0.0..=0.95).contains(&cfg.background.overlay_opacity)
        || cfg.background.overlay_opacity.is_nan()
    {
        return Err("overlay_opacity out of range (0..=0.95)");
    }
    if !matches!(
        cfg.background.position.as_str(),
        "cover" | "center" | "repeat"
    ) {
        return Err("invalid background position");
    }
    if cfg.background.mode == "url" {
        if cfg.background.url.trim().is_empty() {
            return Err("background url is required when mode is url");
        }
        validate_background_url(&cfg.background.url)?;
    } else if !cfg.background.url.is_empty() {
        validate_background_url(&cfg.background.url)?;
    }
    validate_colors(&cfg.colors)?;
    validate_layout(&cfg.layout)?;
    if !matches!(
        cfg.visibility.default_sanwang_family.as_str(),
        "ipv4" | "ipv6"
    ) {
        return Err("invalid default_sanwang_family");
    }
    validate_custom_css(&cfg.custom_css)?;
    if cfg.saved_presets.len() > MAX_SAVED_PRESETS {
        return Err("too many saved presets");
    }
    let mut seen = std::collections::HashSet::new();
    for p in &cfg.saved_presets {
        if !is_valid_preset_name(&p.name) || builtins.contains(&p.name.as_str()) {
            return Err("invalid saved preset name");
        }
        if !seen.insert(p.name.as_str()) {
            return Err("duplicate saved preset name");
        }
        if !builtins.contains(&p.base.as_str()) {
            return Err("invalid saved preset base");
        }
        validate_colors(&p.colors)?;
        validate_layout(&p.layout)?;
    }
    Ok(())
}

pub async fn load_appearance(db: &SqlitePool) -> AppearanceConfig {
    let raw: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
        .bind(APPEARANCE_KEY)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
    let mut cfg = raw
        .and_then(|s| serde_json::from_str::<AppearanceConfig>(&s).ok())
        .unwrap_or_default();
    let upload_token: Option<String> =
        sqlx::query_scalar("SELECT asset_token FROM appearance_assets WHERE id = 'background'")
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
    cfg.background.upload_id = upload_token;
    if cfg.background.mode == "upload" && cfg.background.upload_id.is_none() {
        cfg.background.mode = "none".to_owned();
    }
    cfg
}

async fn save_appearance_db(db: &SqlitePool, cfg: &AppearanceConfig) -> Result<(), StatusCode> {
    let json = serde_json::to_string(cfg).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query(
        "INSERT INTO settings(key, value, updated_at) VALUES(?, ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(APPEARANCE_KEY)
    .bind(json)
    .bind(Utc::now().to_rfc3339())
    .execute(db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(())
}

pub async fn get_public_appearance(State(state): State<AppState>) -> Json<AppearanceConfig> {
    Json(load_appearance(&state.db).await)
}

pub async fn get_appearance(State(state): State<AppState>) -> Json<AppearanceConfig> {
    Json(load_appearance(&state.db).await)
}

pub async fn update_appearance(
    State(state): State<AppState>,
    Extension(PeerIp(ip)): Extension<PeerIp>,
    Json(mut input): Json<AppearanceConfig>,
) -> Result<Json<AppearanceConfig>, (StatusCode, String)> {
    // Preserve server-owned upload_id
    let current_token: Option<String> =
        sqlx::query_scalar("SELECT asset_token FROM appearance_assets WHERE id = 'background'")
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten();
    input.background.upload_id = current_token;
    if input.background.mode == "upload" && input.background.upload_id.is_none() {
        return Err((
            StatusCode::BAD_REQUEST,
            "no uploaded background image on server".to_owned(),
        ));
    }
    validate_appearance(&input).map_err(|e| (StatusCode::BAD_REQUEST, e.to_owned()))?;
    save_appearance_db(&state.db, &input)
        .await
        .map_err(|s| (s, "failed to save appearance".to_owned()))?;
    let _ = record_audit(
        &state.db,
        "admin",
        "appearance.update",
        &input.preset,
        &ip,
        &format!(
            "preset={} bg_mode={} density={}",
            input.preset, input.background.mode, input.layout.density
        ),
    )
    .await;
    Ok(Json(input))
}

pub async fn upload_background(
    State(state): State<AppState>,
    Extension(PeerIp(ip)): Extension<PeerIp>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<AppearanceConfig>, (StatusCode, String)> {
    let fname = headers.get("x-filename").and_then(|v| v.to_str().ok());
    validate_upload_filename(fname).map_err(|e| (StatusCode::BAD_REQUEST, e.to_owned()))?;
    let content_type =
        detect_real_image(&body).map_err(|e| (StatusCode::BAD_REQUEST, e.to_owned()))?;
    let token: String = OsRng
        .sample_iter(&Alphanumeric)
        .take(16)
        .map(char::from)
        .collect();
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO appearance_assets(id, asset_token, content_type, data, updated_at)
         VALUES('background', ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET
           asset_token = excluded.asset_token,
           content_type = excluded.content_type,
           data = excluded.data,
           updated_at = excluded.updated_at",
    )
    .bind(&token)
    .bind(content_type)
    .bind(body.as_ref())
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "failed to store background image".to_owned(),
        )
    })?;

    let mut cfg = load_appearance(&state.db).await;
    cfg.background.mode = "upload".to_owned();
    cfg.background.upload_id = Some(token);
    save_appearance_db(&state.db, &cfg)
        .await
        .map_err(|s| (s, "failed to update appearance config".to_owned()))?;
    let _ = record_audit(
        &state.db,
        "admin",
        "appearance.background_upload",
        content_type,
        &ip,
        &format!("bytes={}", body.len()),
    )
    .await;
    Ok(Json(cfg))
}

pub async fn clear_background(
    State(state): State<AppState>,
    Extension(PeerIp(ip)): Extension<PeerIp>,
) -> Result<Json<AppearanceConfig>, StatusCode> {
    sqlx::query("DELETE FROM appearance_assets WHERE id = 'background'")
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut cfg = load_appearance(&state.db).await;
    cfg.background.mode = "none".to_owned();
    cfg.background.url.clear();
    cfg.background.upload_id = None;
    save_appearance_db(&state.db, &cfg).await?;
    let _ = record_audit(
        &state.db,
        "admin",
        "appearance.background_clear",
        "background",
        &ip,
        "cleared custom background",
    )
    .await;
    Ok(Json(cfg))
}

pub async fn reset_appearance(
    State(state): State<AppState>,
    Extension(PeerIp(ip)): Extension<PeerIp>,
) -> Result<Json<AppearanceConfig>, StatusCode> {
    sqlx::query("DELETE FROM appearance_assets WHERE id = 'background'")
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let cfg = AppearanceConfig::default();
    save_appearance_db(&state.db, &cfg).await?;
    let _ = record_audit(
        &state.db,
        "admin",
        "appearance.reset",
        "default",
        &ip,
        "reset appearance to defaults",
    )
    .await;
    Ok(Json(cfg))
}

pub async fn serve_background(State(state): State<AppState>) -> Response {
    let row: Option<(String, String, Vec<u8>)> = sqlx::query_as(
        "SELECT asset_token, content_type, data FROM appearance_assets WHERE id = 'background'",
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();
    let Some((token, content_type, data)) = row else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut resp = data.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    resp.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    resp.headers_mut().insert(
        "content-security-policy",
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=86400"),
    );
    if let Ok(etag) = HeaderValue::from_str(&format!("\"{token}\"")) {
        resp.headers_mut().insert(header::ETAG, etag);
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_css_blocks_import_url_and_injection() {
        assert!(validate_custom_css(".node-row { border-width: 1px; }").is_ok());
        assert!(validate_custom_css("").is_ok());

        for bad in [
            "@import url('https://evil.example/x.css');",
            "@IMPORT 'https://evil.example/x.css';",
            "/* comment */ @im\\70 ort 'x.css';",
            "body { background-image: url(https://evil.example/bg.png); }",
            "body { background: u\\72 l(https://evil.example/bg.png); }",
            ".a { width: expression(alert(1)); }",
            ".a { color: red; } </style><script>alert(1)</script>",
            "body { background: image-set('a.png' 1x); }",
        ] {
            assert!(
                validate_custom_css(bad).is_err(),
                "expected malicious CSS to be rejected: {bad}"
            );
        }
    }

    #[test]
    fn real_image_detector_accepts_valid_and_rejects_forged() {
        // Minimal valid PNG header (24 bytes with IHDR)
        let mut png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        png.resize(32, 0);
        assert_eq!(detect_real_image(&png).unwrap(), "image/png");

        // Minimal JPEG header
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpg.resize(32, 0);
        assert_eq!(detect_real_image(&jpg).unwrap(), "image/jpeg");

        // Minimal WebP header
        let mut webp = b"RIFF\x10\x00\x00\x00WEBP".to_vec();
        webp.resize(24, 0);
        assert_eq!(detect_real_image(&webp).unwrap(), "image/webp");

        // Forged SVG / HTML / script disguised as image
        assert!(detect_real_image(
            b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>"
        )
        .is_err());
        assert!(detect_real_image(b"<html><body>not an image</body></html>").is_err());
        assert!(detect_real_image(b"#!/bin/sh\nrm -rf /\n").is_err());

        // PNG header polyglot with embedded <script>
        let mut polyglot = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR<script>alert(1)</script>".to_vec();
        polyglot.resize(64, 0);
        assert!(detect_real_image(&polyglot).is_err());

        // Path traversal filenames rejected
        assert!(validate_upload_filename(Some("../../etc/passwd")).is_err());
        assert!(validate_upload_filename(Some("bg.svg")).is_err());
        assert!(validate_upload_filename(Some("wall.png")).is_ok());
    }

    #[test]
    fn background_url_requires_https_only() {
        assert!(validate_background_url("https://cdn.example.com/bg.webp").is_ok());
        assert!(validate_background_url("http://cdn.example.com/bg.png").is_err());
        assert!(validate_background_url("javascript:alert(1)").is_err());
        assert!(validate_background_url("data:image/png;base64,AAAA").is_err());
        assert!(validate_background_url("https://cdn.example.com/bg.png\")").is_err());
    }
}
