# Nodvanta

Lightweight server probes and a self-hosted monitoring dashboard. Version **0.1.0** completes P0 (embedded dashboard, CI/Release musl static binaries, one-line Linux installers, account security/audit logs, and online config export/import). P1 (extended metrics, history charts, alerts, service checks, status page) is next.

## Current implementation

- Rust agent and Axum/SQLite server.
- First-start administrator provisioning with Argon2id password hash.
- HttpOnly/SameSite session cookie and CSRF header for admin writes.
- Admin node registration, metadata update/delete and one-time bearer token creation/rotation.
- Authenticated heartbeat endpoint and current fleet overview.

The server embeds the built dashboard. Historical metrics, alerts, checks, production install automation and public status pages are not implemented yet. Container/systemd templates and upgrade/backup guidance are available in [中文部署说明](docs/deployment-zh.md); Linux/container runtime verification is still pending.

## Development setup

Requirements: Rust stable and Node.js 24. Build the embedded dashboard before any server build or workspace tests:

```sh
(cd web && npm ci && npm run build)
```

Start the API from the repository root. Set a strong initial password (12+ characters):

```sh
export NODVANTA_ADMIN_PASSWORD='replace-with-a-unique-password'
cargo run -p nodvanta-server
```

In another terminal:

```sh
cd web
npm ci
npm run dev
```

The server binds to `127.0.0.1:8080` by default, uses `nodvanta.db`, and serves its embedded dashboard. Open that URL, or the Vite URL for frontend development, and sign in as `admin` using the password above. Register a node in the UI, copy its bearer token (shown once), then start the agent from the repository root:

```sh
NODVANTA_SERVER=http://127.0.0.1:8080 \
NODVANTA_NODE_ID=my-vps-01 \
NODVANTA_NODE_TOKEN='paste-the-node-token' \
cargo run -p nodvanta-agent
```

The agent supports `NODVANTA_INTERVAL_SECONDS` (minimum 5 seconds, default 30). IDs must be lowercase ASCII letters, digits, hyphens or underscores, start with a letter or digit, and be at most 63 bytes.

PowerShell example:

```powershell
$env:NODVANTA_ADMIN_PASSWORD = 'replace-with-a-unique-password'
cargo run -p nodvanta-server
```

## Configuration

Optional TOML file selected by `NODVANTA_CONFIG`:

```toml
bind = "127.0.0.1:8080"
database_url = "sqlite://nodvanta.db?mode=rwc"
secure_cookie = false
```

Environment variables override file values: `NODVANTA_BIND`, `DATABASE_URL`, `NODVANTA_SECURE_COOKIE`. On first boot only, set `NODVANTA_ADMIN_PASSWORD`; it is used to provision the `admin` account and is not stored in plaintext. Password must be 12–1024 bytes. Changing the environment value after provisioning does not change the existing password.

For a non-loopback bind, set `NODVANTA_SECURE_COOKIE=true` and terminate TLS at a trusted reverse proxy. Do not trust or forward client-supplied `X-Forwarded-For` as an identity signal.

## Security & password recovery

The heartbeat accepts a per-node bearer token; the database stores only its SHA-256 hash. Login sessions store token hashes and expire after 12 hours. Admin write operations require a CSRF token. Rate-limit state is process-local, not shared across multiple server instances. Administrators can change their password, inspect/revoke active sessions, and review audit logs in the **Security** tab.

Email password recovery is intentionally not implemented. To reset a forgotten admin password on the server host, stop the service and run:

```sh
DATABASE_URL='sqlite:///var/lib/nodvanta/nodvanta.db?mode=rwc' \
NODVANTA_ADMIN_PASSWORD='new-strong-password-12-plus' \
nodvanta-server --reset-admin-password
```

This updates the Argon2id hash, revokes all active sessions, and records a CLI audit entry. For remote access, always terminate TLS at a trusted reverse proxy with `NODVANTA_SECURE_COOKIE=true`.

## License

GPL-3.0-only. See [LICENSE](LICENSE).
