#!/bin/sh
set -eu

REPO="${NODVANTA_REPO:-kurumitokisaki12666/Nodvanta}"
VERSION="${NODVANTA_VERSION:-latest}"
SERVER_URL="${NODVANTA_SERVER:-}"
NODE_ID="${NODVANTA_NODE_ID:-}"
NODE_TOKEN="${NODVANTA_NODE_TOKEN:-}"
INTERVAL="${NODVANTA_INTERVAL_SECONDS:-30}"
GITHUB_PROXY="${NODVANTA_GITHUB_PROXY:-}"

if [ "$(id -u)" -ne 0 ]; then
  echo "Error: install-agent.sh must be run as root (use sudo)." >&2
  exit 1
fi

if [ -z "$SERVER_URL" ] || [ -z "$NODE_ID" ] || [ -z "$NODE_TOKEN" ]; then
  echo "Error: NODVANTA_SERVER, NODVANTA_NODE_ID and NODVANTA_NODE_TOKEN must be set." >&2
  exit 1
fi

if ! printf '%s' "$SERVER_URL" | grep -Eq '^https?://(\[[0-9A-Fa-f:]+\]|[^/:]+)(:[0-9]+)?(/.*)?$'; then
  echo "Error: invalid NODVANTA_SERVER URL (for IPv6 literals, use brackets like https://[2001:db8::1]:8443)." >&2
  exit 1
fi

if ! printf '%s' "$NODE_ID" | grep -Eq '^[a-z0-9][a-z0-9_-]{0,62}$'; then
  echo "Error: invalid NODVANTA_NODE_ID format." >&2
  exit 1
fi

for cmd in curl sha256sum install; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Error: required command '$cmd' not found." >&2
    exit 1
  fi
done

OS="$(uname -s)"
if [ "$OS" != "Linux" ]; then
  echo "Error: only Linux is supported by this installer (detected: $OS)." >&2
  exit 1
fi

MACHINE="$(uname -m)"
case "$MACHINE" in
  x86_64|amd64) ARCH="amd64" ;;
  aarch64|arm64) ARCH="arm64" ;;
  *)
    echo "Error: unsupported architecture '$MACHINE' (supported: x86_64, aarch64)." >&2
    exit 1
    ;;
esac

BINARY="nodvanta-agent-linux-${ARCH}"
if [ "$VERSION" = "latest" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi
if [ -n "$GITHUB_PROXY" ]; then
  PROXY_CLEAN="$(printf '%s' "$GITHUB_PROXY" | sed 's:/*$::')"
  BASE_URL="${PROXY_CLEAN}/${BASE_URL}"
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

echo "Downloading ${BINARY} and SHA256SUMS.txt from ${BASE_URL}..."
curl -fsSLg "${BASE_URL}/${BINARY}" -o "${TMPDIR}/${BINARY}"
curl -fsSLg "${BASE_URL}/SHA256SUMS.txt" -o "${TMPDIR}/SHA256SUMS.txt"

EXPECTED="$(awk -v bin="$BINARY" '$2 == bin { print $1 }' "${TMPDIR}/SHA256SUMS.txt")"
if [ -z "$EXPECTED" ]; then
  echo "Error: checksum entry for ${BINARY} not found in SHA256SUMS.txt." >&2
  exit 1
fi

ACTUAL="$(sha256sum "${TMPDIR}/${BINARY}" | awk '{ print $1 }')"
if [ "$ACTUAL" != "$EXPECTED" ]; then
  echo "Error: SHA256 checksum mismatch for ${BINARY}." >&2
  echo "  expected: ${EXPECTED}" >&2
  echo "  actual:   ${ACTUAL}" >&2
  exit 1
fi
echo "Checksum verified."

if ! id -u nodvanta >/dev/null 2>&1; then
  if command -v useradd >/dev/null 2>&1; then
    useradd --system --no-create-home --shell /usr/sbin/nologin nodvanta
  elif command -v adduser >/dev/null 2>&1; then
    adduser --system --group --no-create-home --shell /usr/sbin/nologin nodvanta
  else
    echo "Error: neither useradd nor adduser is available." >&2
    exit 1
  fi
fi

install -m 0755 "${TMPDIR}/${BINARY}" /usr/local/bin/nodvanta-agent
install -d -m 0700 /etc/nodvanta

umask 0077
{
  printf 'NODVANTA_SERVER=%s\n' "$SERVER_URL"
  printf 'NODVANTA_NODE_ID=%s\n' "$NODE_ID"
  printf 'NODVANTA_NODE_TOKEN=%s\n' "$NODE_TOKEN"
  printf 'NODVANTA_INTERVAL_SECONDS=%s\n' "$INTERVAL"
} > /etc/nodvanta/agent.env
chmod 0600 /etc/nodvanta/agent.env

mkdir -p /etc/systemd/system
cat <<'EOF' > /etc/systemd/system/nodvanta-agent.service
[Unit]
Description=Nodvanta host telemetry agent
After=network-online.target
Wants=network-online.target

[Service]
User=nodvanta
Group=nodvanta
AmbientCapabilities=CAP_NET_RAW
CapabilityBoundingSet=CAP_NET_RAW
EnvironmentFile=/etc/nodvanta/agent.env
ExecStart=/usr/local/bin/nodvanta-agent
Restart=on-failure
RestartSec=5
UMask=0077
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
RestrictSUIDSGID=true
ProtectKernelModules=true
ProtectControlGroups=true

[Install]
WantedBy=multi-user.target
EOF

if [ -d /run/systemd/system ] && command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload
  systemctl enable --now nodvanta-agent
  systemctl restart nodvanta-agent
  echo "nodvanta-agent installed and started for node '${NODE_ID}'."
  echo "Check status with: systemctl status nodvanta-agent"
else
  echo "nodvanta-agent binary and systemd unit installed (systemd not active in this environment)."
fi
