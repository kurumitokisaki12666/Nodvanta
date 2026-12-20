# Changelog

## 0.0.3 - 2026-12-20
- P0.2: Compile the built Vue dashboard into the server; serve HTML/assets without runtime frontend files, with MIME/cache headers and API-safe SPA fallback.
- P0.2: Add multistage Dockerfile, loopback-published Compose, hardened systemd template and Chinese deployment/upgrade/offline backup guidance. Linux/container execution remains unverified.
- P0.2: Require web build before server compilation and track asset changes for recompilation.

## 0.0.2 - 2026-12-20
- P0.1: Argon2id admin provisioning and login, HttpOnly/SameSite sessions, CSRF-guarded writes and login/request throttling.
- P0.1: Per-node bearer credentials stored as hashes; node registration, metadata update/delete and token rotation; authenticated heartbeat.
- P0.1: SQLite schema migration, TOML/environment config, bounded input validation and authenticated node management UI.
- P0.1: Correct root-based README quick start and URL-safe agent path with bearer authentication.

## 0.0.1 - 2026-12-20
- Initial Rust Agent/API, SQLite latest-state storage and Vue dashboard scaffold.
