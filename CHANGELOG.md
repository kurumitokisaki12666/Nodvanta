# Changelog

## 0.1.0 - 2026-12-20
- P0 complete: Add GitHub Actions CI (`web` typecheck/build, `cargo fmt`, `clippy -D warnings`, `cargo test`, `shellcheck`, Docker image build + container health check) and Release workflow for static linux `amd64`/`arm64` musl binaries (`nodvanta-server` + `nodvanta-agent`) with `SHA256SUMS.txt`.
- P0 complete: Add production Linux one-line install scripts (`scripts/install-server.sh`, `scripts/install-agent.sh`) with SHA256 verification and hardened systemd units (`deploy/nodvanta-agent.service`); replace `cargo run` in the UI enrollment modal with production install script and binary commands.
- P0 complete: Add administrator password change, active session listing/revocation, persistent audit log (`0003_security_audit.sql`), and CLI password reset (`nodvanta-server --reset-admin-password`).
- P0 complete: Add online JSON backup export/import for nodes, metadata, and settings (node tokens are never exported in plaintext; newly imported nodes require token rotation), plus migration upgrade tests from 0.0.3 databases.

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
