#!/bin/sh
# Pull prebuilt Tachyon v4 shards from GHCR using only curl (no ORAS or Docker needed).
# Verifies every file against its OCI SHA-256 digest and swaps atomically so running servers hot-reload cleanly.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/marselnenaj/tachyon/main/scripts/pull-shards.sh | sh -s -- at de ch
#   sh scripts/pull-shards.sh --dir /var/lib/geocoder/world --format v4 at de ch world
set -eu

main() {
  REPO="marselnenaj/tachyon/shards"
  OUT_DIR="shards"
  FMT="v4"
  FORCE=0
  ACTIVE_TMP=""

  cleanup() {
    if [ -n "${ACTIVE_TMP:-}" ] && [ -e "$ACTIVE_TMP" ]; then
      rm -f "$ACTIVE_TMP"
    fi
  }
  trap cleanup EXIT INT TERM HUP

  while [ $# -gt 0 ]; do
    case "$1" in
      -o|--out|--dir)
        [ $# -ge 2 ] || { echo "Option $1 requires a value" >&2; exit 2; }
        OUT_DIR="$2"; shift 2 ;;
      --format)
        [ $# -ge 2 ] || { echo "Option $1 requires a value" >&2; exit 2; }
        FMT="$2"; shift 2 ;;
      --force)        FORCE=1; shift ;;
      -h|--help)
        echo "Usage: $0 [--dir shards] [--format v4] [--force] <cc|world|index>..."
        exit 0 ;;
      --) shift; break ;;
      -*) echo "Unknown option: $1" >&2; exit 2 ;;
      *)  break ;;
    esac
  done

  case "$FMT" in
    v3|v4) ;;
    *)
      echo "Invalid --format '${FMT}' (expected v4 or v3)." >&2
      exit 2 ;;
  esac

  if [ $# -eq 0 ]; then
    echo "Usage: $0 [--dir shards] [--format v4] [--force] <cc|world|index>..." >&2
    echo "Example: $0 at de ch" >&2
    exit 2
  fi

  sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
      sha256sum "$1" | awk '{ print $1 }'
    elif command -v shasum >/dev/null 2>&1; then
      shasum -a 256 "$1" | awk '{ print $1 }'
    else
      echo "Neither sha256sum nor shasum found." >&2
      exit 1
    fi
  }

  mkdir -p "$OUT_DIR"

  TOKEN=$(curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
    "https://ghcr.io/token?service=ghcr.io&scope=repository:${REPO}:pull" \
    | sed -n 's/.*"token"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p')
  if [ -z "$TOKEN" ]; then
    echo "Failed to obtain anonymous GHCR pull token for ${REPO}." >&2
    exit 1
  fi

  for raw in "$@"; do
    cc=$(printf '%s' "$raw" | tr '[:upper:]' '[:lower:]')
    case "$cc" in
      world|index) ;;
      [a-z][a-z]) ;;
      *)
        echo "Invalid shard tag '${raw}' (expected 2-letter ISO code, 'world', or 'index')." >&2
        exit 1 ;;
    esac

    TAG="${FMT}-${cc}"
    MANIFEST=$(curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
      -H "Authorization: Bearer ${TOKEN}" \
      -H "Accept: application/vnd.oci.image.manifest.v1+json" \
      "https://ghcr.io/v2/${REPO}/manifests/${TAG}")

    # Extract (digest, title) pairs from the OCI manifest layers array
    LAYERS=$(printf '%s' "$MANIFEST" | tr '\n' ' ' | awk '
      {
        s = $0
        sub(/^.*"layers"[[:space:]]*:[[:space:]]*\[/, "", s)
        while (match(s, /\{[^{}]*"digest"[[:space:]]*:[[:space:]]*"sha256:[0-9a-f]+"[^{}]*"org\.opencontainers\.image\.title"[[:space:]]*:[[:space:]]*"[^"]+"[^{}]*\}/) ||
               match(s, /\{[^{}]*"org\.opencontainers\.image\.title"[[:space:]]*:[[:space:]]*"[^"]+"[^{}]*"digest"[[:space:]]*:[[:space:]]*"sha256:[0-9a-f]+"[^{}]*\}/)) {
          chunk = substr(s, RSTART, RLENGTH)
          s = substr(s, RSTART + RLENGTH)
          d = chunk; sub(/^.*"digest"[[:space:]]*:[[:space:]]*"sha256:/, "", d); sub(/".*$/, "", d)
          t = chunk; sub(/^.*"org\.opencontainers\.image\.title"[[:space:]]*:[[:space:]]*"/, "", t); sub(/".*$/, "", t)
          print d " " t
        }
      }
    ')

    # Fallback parser when annotations are nested in a sub-object {"annotations":{"org.opencontainers.image.title":...}}
    if [ -z "$LAYERS" ]; then
      LAYERS=$(printf '%s' "$MANIFEST" | tr -d '\n\r' | awk -F'"digest":"sha256:' '
        NR==1 {
          for (i = 2; i <= NF; i++) {
            d = $i; sub(/".*$/, "", d)
            t = $i
            if (index(t, "org.opencontainers.image.title")) {
              sub(/^.*"org\.opencontainers\.image\.title"[[:space:]]*:[[:space:]]*"/, "", t)
              sub(/".*$/, "", t)
              print d " " t
            }
          }
        }
      ')
    fi

    if [ -z "$LAYERS" ]; then
      echo "No downloadable layers found in manifest for ${TAG}." >&2
      exit 1
    fi

    printf '%s\n' "$LAYERS" | while IFS=' ' read -r digest title; do
      [ -n "$digest" ] && [ -n "$title" ] || continue
      case "$digest" in
        *[!0-9a-f]*)
          echo "Refusing malformed SHA-256 digest in manifest: ${digest}" >&2
          exit 1 ;;
      esac
      if [ "${#digest}" -ne 64 ]; then
        echo "Refusing invalid SHA-256 digest length in manifest: ${digest}" >&2
        exit 1
      fi
      case "$title" in
        */*|*..*|.*|-*|*[!A-Za-z0-9._-]*)
          echo "Refusing unsafe filename in manifest: ${title}" >&2
          exit 1 ;;
      esac
      dest="${OUT_DIR}/${title}"
      if [ "$FORCE" -eq 0 ] && [ -f "$dest" ] && [ "$(sha256_of "$dest")" = "$digest" ]; then
        echo "${title}: up to date"
        continue
      fi
      ACTIVE_TMP="${dest}.part.$$"
      echo "Downloading ${title} (${TAG})..."
      curl -fSL --proto '=https' --proto-redir '=https' --tlsv1.2 --progress-bar --retry 3 --retry-delay 5 \
        -H "Authorization: Bearer ${TOKEN}" \
        "https://ghcr.io/v2/${REPO}/blobs/sha256:${digest}" \
        -o "$ACTIVE_TMP"
      got=$(sha256_of "$ACTIVE_TMP")
      if [ "$got" != "$digest" ]; then
        rm -f "$ACTIVE_TMP"
        ACTIVE_TMP=""
        echo "SHA-256 mismatch for ${title} (expected ${digest}, got ${got})." >&2
        exit 1
      fi
      mv -f "$ACTIVE_TMP" "$dest"
      ACTIVE_TMP=""
    done
  done

  echo "Ready in ${OUT_DIR}/"
}

main "$@"
