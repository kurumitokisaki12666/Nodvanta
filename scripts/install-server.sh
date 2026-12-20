#!/bin/sh
set -eu

REPO="${NODVANTA_REPO:-kurumitokisaki12666/Nodvanta}"
VERSION="${NODVANTA_VERSION:-latest}"
BIND="${NODVANTA_BIND:-127.0.0.1:8080}"
SECURE_COOKIE="${NODVANTA_SECURE_COOKIE:-false}"
ADMIN_PASSWORD="${NODVANTA_ADMIN_PASSWORD:-}"

if [ "$(id -u)" -ne 0 ]; then
  echo "Error: install-server.sh must be run as root (use sudo)." >&2
  exit 1
fi

for cmd in curl sha256sum install systemctl; do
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

BINARY="nodvanta-server-linux-${ARCH}"
if [ "$VERSION" = "latest" ]; then
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
else
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

echo "Downloading ${BINARY} and SHA256SUMS.txt from ${BASE_URL}..."
curl -fsSL "${BASE_URL}/${BINARY}" -o "${TMPDIR}/${BINARY}"
curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMPDIR}/SHA256SUMS.txt"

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

install -m 0755 "${TMPDIR}/${BINARY}" /usr/local/bin/nodvanta-server
install -d -m 0700 /etc/nodvanta

if [ ! -f /etc/nodvanta/server.env ]; then
  umask 0077
  {
    printf 'NODVANTA_BIND=%s\n' "$BIND"
    printf 'DATABASE_URL=sqlite:///var/lib/nodvanta/nodvanta.db?mode=rwc\n'
    printf 'NODVANTA_SECURE_COOKIE=%s\n' "$SECURE_COOKIE"
    if [ -n "$ADMIN_PASSWORD" ]; then
      printf 'NODVANTA_ADMIN_PASSWORD=%s\n' "$ADMIN_PASSWORD"
    fi
  } > /etc/nodvanta/server.env
  chmod 0600 /etc/nodvanta/server.env
  echo "Generated /etc/nodvanta/server.env (mode 0600)."
else
  echo "Preserving existing /etc/nodvanta/server.env."
fi

cat <<'EOF' > /etc/systemd/system/nodvanta-server.service
[Unit]
Description=Nodvanta monitoring server
After=network-online.target
Wants=network-online.target

[Service]
User=nodvanta
Group=nodvanta
StateDirectory=nodvanta
WorkingDirectory=/var/lib/nodvanta
EnvironmentFile=/etc/nodvanta/server.env
ExecStart=/usr/local/bin/nodvanta-server
Restart=on-failure
RestartSec=5
UMask=0077
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
RestrictSUIDSGID=true
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable nodvanta-server

if [ -n "$ADMIN_PASSWORD" ] || [ -f /var/lib/nodvanta/nodvanta.db ]; then
  systemctl restart nodvanta-server
  echo "nodvanta-server installed and started."
  echo "Check status with: systemctl status nodvanta-server"
  echo "Note: after initial admin provisioning, remove NODVANTA_ADMIN_PASSWORD from /etc/nodvanta/server.env and restart."
else
  echo "nodvanta-server installed, but NOT started yet because NODVANTA_ADMIN_PASSWORD was not set."
  echo "Set NODVANTA_ADMIN_PASSWORD (12+ chars) in /etc/nodvanta/server.env, then run:"
  echo "  systemctl start nodvanta-server"
fi
