#!/usr/bin/env sh
set -eu

REPO="Uhudsavasindankacanokcu2/kirca"
INSTALL_DIR="${KIRCA_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${KIRCA_VERSION:-latest}"

OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) ARCH="x86_64" ;;
  arm64|aarch64) ARCH="aarch64" ;;
  *)
    echo "Unsupported architecture: $ARCH" >&2
    exit 1
    ;;
esac

case "$OS" in
  linux|darwin) ;;
  *)
    echo "Unsupported OS: $OS" >&2
    exit 1
    ;;
esac

ASSET="kirca-${OS}-${ARCH}"
if [ "$VERSION" = "latest" ]; then
  URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
  SUMS_URL="https://github.com/${REPO}/releases/latest/download/SHA256SUMS"
else
  URL="https://github.com/${REPO}/releases/download/${VERSION}/${ASSET}"
  SUMS_URL="https://github.com/${REPO}/releases/download/${VERSION}/SHA256SUMS"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading ${ASSET} from ${REPO}..."
curl -fsSL "$URL" -o "${TMP_DIR}/${ASSET}"
curl -fsSL "$SUMS_URL" -o "${TMP_DIR}/SHA256SUMS"

EXPECTED="$(grep "  ${ASSET}\$" "${TMP_DIR}/SHA256SUMS" | awk '{print $1}' || true)"
if [ -n "$EXPECTED" ]; then
  if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "${TMP_DIR}/${ASSET}" | awk '{print $1}')"
  else
    ACTUAL="$(shasum -a 256 "${TMP_DIR}/${ASSET}" | awk '{print $1}')"
  fi
  if [ "$EXPECTED" != "$ACTUAL" ]; then
    echo "SHA-256 checksum mismatch for ${ASSET}" >&2
    exit 1
  fi
fi

mkdir -p "$INSTALL_DIR"
install -m 0755 "${TMP_DIR}/${ASSET}" "${INSTALL_DIR}/kirca"
echo "Installed kirca to ${INSTALL_DIR}/kirca"
"${INSTALL_DIR}/kirca" --version
