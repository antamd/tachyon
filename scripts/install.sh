#!/bin/sh
# Install the latest prebuilt Tachyon static binary with SHA-256 verification.
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/marselnenaj/tachyon/main/scripts/install.sh | sh
#   TACHYON_VERSION=v0.2.6 TACHYON_INSTALL_DIR=/usr/local/bin sh install.sh
set -eu

main() {
  REPO="marselnenaj/tachyon"
  OS=$(uname -s)
  ARCH=$(uname -m)

  case "$OS:$ARCH" in
    Linux:x86_64|Linux:amd64)   TARGET="x86_64-unknown-linux-musl" ;;
    Linux:aarch64|Linux:arm64)  TARGET="aarch64-unknown-linux-musl" ;;
    Darwin:arm64|Darwin:aarch64) TARGET="aarch64-apple-darwin" ;;
    *)
      echo "No prebuilt binary for ${OS}/${ARCH}. Install from source with:" >&2
      echo "  cargo install --git https://github.com/${REPO}" >&2
      exit 1
      ;;
  esac

  if [ -n "${TACHYON_VERSION:-}" ]; then
    TAG="$TACHYON_VERSION"
  else
    TAG=$(curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
      -H "Accept: application/vnd.github+json" "https://api.github.com/repos/${REPO}/releases/latest" \
      | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
    if [ -z "$TAG" ]; then
      echo "Failed to resolve latest release tag from GitHub." >&2
      exit 1
    fi
  fi

  case "$TAG" in
    v[0-9]*[!A-Za-z0-9._-]*|*/*|*..*)
      echo "Invalid release tag: ${TAG}" >&2
      exit 1 ;;
    v[0-9]*) ;;
    *)
      echo "Invalid release tag: ${TAG}" >&2
      exit 1 ;;
  esac

  ASSET="tachyon-${TAG}-${TARGET}.tar.gz"
  BASE="https://github.com/${REPO}/releases/download/${TAG}"
  TMP=$(mktemp -d)
  trap 'rm -rf "$TMP"' EXIT INT TERM HUP

  echo "Downloading tachyon ${TAG} (${TARGET})..."
  curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 "${BASE}/${ASSET}" -o "${TMP}/${ASSET}"
  curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 "${BASE}/SHA256SUMS" -o "${TMP}/SHA256SUMS"

  EXPECTED=$(awk -v f="$ASSET" '$2 == f && $1 ~ /^[0-9a-f]{64}$/ { print $1; exit }' "${TMP}/SHA256SUMS")
  if [ -z "$EXPECTED" ]; then
    echo "Valid SHA-256 checksum for ${ASSET} not found in SHA256SUMS." >&2
    exit 1
  fi

  if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL=$(sha256sum "${TMP}/${ASSET}" | awk '{ print $1 }')
  elif command -v shasum >/dev/null 2>&1; then
    ACTUAL=$(shasum -a 256 "${TMP}/${ASSET}" | awk '{ print $1 }')
  else
    echo "Neither sha256sum nor shasum found; cannot verify download." >&2
    exit 1
  fi

  if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "SHA-256 mismatch for ${ASSET} (expected ${EXPECTED}, got ${ACTUAL})." >&2
    exit 1
  fi

  tar -xzf "${TMP}/${ASSET}" -C "$TMP" tachyon
  if [ -L "${TMP}/tachyon" ] || [ ! -f "${TMP}/tachyon" ]; then
    echo "Extracted tachyon is not a regular file." >&2
    exit 1
  fi
  chmod 755 "${TMP}/tachyon"

  if [ -n "${TACHYON_INSTALL_DIR:-}" ]; then
    DEST="$TACHYON_INSTALL_DIR"
  elif [ -w /usr/local/bin ]; then
    DEST="/usr/local/bin"
  else
    DEST="${HOME}/.local/bin"
  fi

  mkdir -p "$DEST"
  STAGE="${DEST}/.tachyon.tmp.$$"
  cp -p "${TMP}/tachyon" "$STAGE"
  chmod 755 "$STAGE"
  mv -f "$STAGE" "${DEST}/tachyon"

  echo "Installed tachyon ${TAG} to ${DEST}/tachyon"
  case ":${PATH}:" in
    *":${DEST}:"*) ;;
    *) echo "Add to your PATH: export PATH=\"${DEST}:\$PATH\"" ;;
  esac
}

main "$@"
