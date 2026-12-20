# Nodvanta

A lightweight server probe and monitoring dashboard for small VPS fleets.

**Version:** 0.0.1 · **Status:** early development / not production-ready

## What is included

- Rust workspace with a shared telemetry model, a system probe agent, and an Axum API.
- SQLite storage for the latest state of each node.
- Vue 3 + TypeScript dashboard that lists nodes and their current resource usage.

## Quick start

Requirements: Rust stable and Node.js 20.19+ or 22.12+.

Start the API (binds to loopback by default):

```sh
cd src
cargo run -p nodvanta-server
```

In another terminal, start the dashboard:

```sh
cd src/web
npm install
npm run dev
```

Start an agent in another terminal; replace the ID with a unique URL-safe value:

```sh
cd src
NODVANTA_SERVER=http://127.0.0.1:8080 NODVANTA_NODE_ID=dev-node cargo run -p nodvanta-agent
```

On PowerShell, use `$env:NODVANTA_SERVER` and `$env:NODVANTA_NODE_ID` to set environment variables before running Cargo.

The dashboard dev server proxies `/api` requests to `127.0.0.1:8080`. The server stores data in `src/nodvanta.db` by default. Configuration: `NODVANTA_BIND`, `DATABASE_URL`, `NODVANTA_SERVER`, `NODVANTA_NODE_ID`, and `NODVANTA_INTERVAL_SECONDS`.

## Security notice

This is a development scaffold, not a production monitoring service. Heartbeat requests are currently unauthenticated, the agent has no enrollment or credential rotation, and TLS/reverse-proxy hardening is not included. The API binds to `127.0.0.1:8080` by default. **Do not expose it to the public internet** until authentication, TLS, input limits, secure enrollment and operational hardening have been implemented and reviewed.

## License

GPL-3.0-only. See [LICENSE](LICENSE).
