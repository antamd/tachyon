#!/bin/sh
# Pull prebuilt Tachyon v4 shards from GHCR using only curl (no ORAS or Docker needed).
# Verifies every file against its OCI SHA-256 digest and swaps atomically so running servers hot-reload cleanly.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/marselnenaj/tachyon/main/scripts/pull-shards.sh | sh -s -- at de ch
#   sh scripts/pull-shards.sh --dir /var/lib/geocoder/world --format v4 --progress at de ch world
set -eu

main() {
  REPO="marselnenaj/tachyon/shards"
  OUT_DIR="shards"
  FMT="v4"
  FORCE=0
  # PROGRESS_MODE: "auto" (curl progress bar on TTY, quiet when non-TTY), "global" (opt-in plan + global/shard ETA), "none" (quiet)
  PROGRESS_MODE="auto"
  case "$(printf '%s' "${TACHYON_PROGRESS:-}" | tr '[:upper:]' '[:lower:]')" in
    1|true|yes) PROGRESS_MODE="global" ;;
    0|false|no) PROGRESS_MODE="none" ;;
  esac
  ACTIVE_TMP=""
  PLAN_DIR=""
  DL_PID=""

  cleanup() {
    if [ -n "${DL_PID:-}" ]; then
      kill "$DL_PID" 2>/dev/null || true
    fi
    if [ -n "${ACTIVE_TMP:-}" ] && [ -e "$ACTIVE_TMP" ]; then
      rm -f "$ACTIVE_TMP"
    fi
    if [ -n "${PLAN_DIR:-}" ] && [ -d "$PLAN_DIR" ]; then
      rm -rf "$PLAN_DIR"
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
      --progress)     PROGRESS_MODE="global"; shift ;;
      --no-progress|-q|--quiet) PROGRESS_MODE="none"; shift ;;
      -h|--help)
        echo "Usage: $0 [--dir shards] [--format v4] [--force] [--progress | --no-progress] <cc|world|index>..."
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
    echo "Usage: $0 [--dir shards] [--format v4] [--force] [--progress | --no-progress] <cc|world|index>..." >&2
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

  file_size() {
    if stat -c %s "$1" >/dev/null 2>&1; then
      stat -c %s "$1"
    elif stat -f %z "$1" >/dev/null 2>&1; then
      stat -f %z "$1"
    else
      wc -c < "$1" | tr -d ' '
    fi
  }

  now_sec() {
    if [ -r /proc/uptime ]; then
      awk '{ print $1 }' /proc/uptime
    else
      date +%s
    fi
  }

  parse_layers() {
    awk '
      { buf = buf " " $0 }
      END {
        if (!match(buf, /"layers"[[:space:]]*:[[:space:]]*\[/)) exit
        s = substr(buf, RSTART + RLENGTH)
        n = length(s)
        in_str = 0; esc = 0; depth = 0; start = 0
        for (i = 1; i <= n; i++) {
          c = substr(s, i, 1)
          if (in_str) {
            if (esc) { esc = 0 }
            else if (c == "\\") { esc = 1 }
            else if (c == "\"") { in_str = 0 }
          } else {
            if (c == "\"") { in_str = 1 }
            else if (c == "]" && depth == 0) { break }
            else if (c == "{") { depth++; if (depth == 1) start = i }
            else if (c == "}") {
              depth--
              if (depth == 0 && start > 0) {
                obj = substr(s, start, i - start + 1)
                start = 0
                d = ""; sz = ""; t = ""
                if (match(obj, /"digest"[[:space:]]*:[[:space:]]*"sha256:[0-9a-f]+"/)) {
                  d = substr(obj, RSTART, RLENGTH)
                  sub(/^.*"sha256:/, "", d); sub(/"$/, "", d)
                }
                if (match(obj, /"size"[[:space:]]*:[[:space:]]*[0-9]+/)) {
                  sz = substr(obj, RSTART, RLENGTH)
                  sub(/^.*"size"[[:space:]]*:[[:space:]]*/, "", sz)
                }
                if (match(obj, /"org\.opencontainers\.image\.title"[[:space:]]*:[[:space:]]*"[^"]+"/)) {
                  t = substr(obj, RSTART, RLENGTH)
                  sub(/^.*"org\.opencontainers\.image\.title"[[:space:]]*:[[:space:]]*"/, "", t)
                  sub(/"$/, "", t)
                }
                if (d != "" && sz != "" && t != "") print d, sz, t
              }
            }
          }
        }
      }
    '
  }

  validate_layer() {
    d="$1"; sz="$2"; t="$3"
    case "$d" in
      *[!0-9a-f]*)
        echo "Refusing malformed SHA-256 digest in manifest: ${d}" >&2
        exit 1 ;;
    esac
    if [ "${#d}" -ne 64 ]; then
      echo "Refusing invalid SHA-256 digest length in manifest: ${d}" >&2
      exit 1
    fi
    case "$sz" in
      ""|*[!0-9]*)
        echo "Refusing invalid layer size in manifest: ${sz}" >&2
        exit 1 ;;
    esac
    case "$t" in
      ""|*/*|*..*|.*|-*|*[!A-Za-z0-9._-]*)
        echo "Refusing unsafe filename in manifest: ${t}" >&2
        exit 1 ;;
    esac
  }

  mkdir -p "$OUT_DIR"
  PLAN_DIR=$(mktemp -d)
  mkdir "${PLAN_DIR}/digests"

  COUNTRIES=""
  for raw in "$@"; do
    cc=$(printf '%s' "$raw" | tr '[:upper:]' '[:lower:]')
    case "$cc" in
      world|index|[a-z][a-z]) ;;
      *)
        echo "Invalid shard tag '${raw}' (expected 2-letter ISO code, 'world', or 'index')." >&2
        exit 1 ;;
    esac
    if [ -f "${PLAN_DIR}/seen-${cc}" ]; then
      continue
    fi
    : > "${PLAN_DIR}/seen-${cc}"
    COUNTRIES="${COUNTRIES} ${cc}"
  done

  TOKEN=$(curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
    "https://ghcr.io/token?service=ghcr.io&scope=repository:${REPO}:pull" \
    | sed -n 's/.*"token"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p')
  if [ -z "$TOKEN" ]; then
    echo "Failed to obtain anonymous GHCR pull token for ${REPO}." >&2
    exit 1
  fi

  if [ "$PROGRESS_MODE" != "global" ]; then
    USE_CURL_BAR=0
    if [ "$PROGRESS_MODE" = "auto" ] && [ -t 2 ]; then
      USE_CURL_BAR=1
    fi
    for cc in $COUNTRIES; do
      TAG="${FMT}-${cc}"
      MANIFEST=$(curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
        -H "Authorization: Bearer ${TOKEN}" \
        -H "Accept: application/vnd.oci.image.manifest.v1+json" \
        "https://ghcr.io/v2/${REPO}/manifests/${TAG}")
      LAYERS=$(printf '%s' "$MANIFEST" | parse_layers)
      if [ -z "$LAYERS" ]; then
        echo "No downloadable layers found in manifest for ${TAG}." >&2
        exit 1
      fi
      printf '%s\n' "$LAYERS" > "${PLAN_DIR}/layers-${cc}"
      while IFS=' ' read -r digest size title; do
        validate_layer "$digest" "$size" "$title"
        digestFile="${PLAN_DIR}/digests/${title}"
        if [ -f "$digestFile" ] && [ "$(cat "$digestFile")" = "$digest" ]; then
          continue
        fi
        dest="${OUT_DIR}/${title}"
        if [ "$FORCE" -eq 0 ] && [ -f "$dest" ] && [ "$(sha256_of "$dest")" = "$digest" ]; then
          echo "${title}: up to date"
          printf '%s\n' "$digest" > "$digestFile"
          continue
        fi
        ACTIVE_TMP=$(mktemp "${dest}.part.XXXXXX")
        echo "Downloading ${title} (${TAG})..."
        if [ "$USE_CURL_BAR" -eq 1 ]; then
          curl -fL --proto '=https' --proto-redir '=https' --tlsv1.2 --progress-bar --retry 3 --retry-delay 5 \
            -H "Authorization: Bearer ${TOKEN}" \
            "https://ghcr.io/v2/${REPO}/blobs/sha256:${digest}" \
            -o "$ACTIVE_TMP"
        else
          curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --retry 3 --retry-delay 5 \
            -H "Authorization: Bearer ${TOKEN}" \
            "https://ghcr.io/v2/${REPO}/blobs/sha256:${digest}" \
            -o "$ACTIVE_TMP"
        fi
        got=$(sha256_of "$ACTIVE_TMP")
        if [ "$got" != "$digest" ]; then
          rm -f "$ACTIVE_TMP"
          ACTIVE_TMP=""
          echo "SHA-256 mismatch for ${title} (expected ${digest}, got ${got})." >&2
          exit 1
        fi
        chmod 644 "$ACTIVE_TMP"
        mv -f "$ACTIVE_TMP" "$dest"
        ACTIVE_TMP=""
        printf '%s\n' "$digest" > "$digestFile"
      done < "${PLAN_DIR}/layers-${cc}"
    done
    echo "Ready in ${OUT_DIR}/"
    exit 0
  fi

  PLAN="${PLAN_DIR}/downloads"
  : > "$PLAN"
  for cc in $COUNTRIES; do
    TAG="${FMT}-${cc}"
    echo "Planning ${TAG}..."
    MANIFEST=$(curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
      -H "Authorization: Bearer ${TOKEN}" \
      -H "Accept: application/vnd.oci.image.manifest.v1+json" \
      "https://ghcr.io/v2/${REPO}/manifests/${TAG}")
    LAYERS=$(printf '%s' "$MANIFEST" | parse_layers)
    if [ -z "$LAYERS" ]; then
      echo "No downloadable layers found in manifest for ${TAG}." >&2
      exit 1
    fi
    printf '%s\n' "$LAYERS" > "${PLAN_DIR}/layers-${cc}"
    while IFS=' ' read -r digest size title; do
      validate_layer "$digest" "$size" "$title"
      digestFile="${PLAN_DIR}/digests/${title}"
      if [ -f "$digestFile" ] && [ "$(cat "$digestFile")" = "$digest" ]; then
        continue
      fi
      dest="${OUT_DIR}/${title}"
      if [ "$FORCE" -eq 0 ] && [ -f "$dest" ] && [ "$(sha256_of "$dest")" = "$digest" ]; then
        echo "${title}: up to date"
        printf '%s\n' "$digest" > "$digestFile"
        continue
      fi
      printf '%s %s %s %s\n' "$cc" "$digest" "$size" "$title" >> "$PLAN"
      printf '%s\n' "$digest" > "$digestFile"
    done < "${PLAN_DIR}/layers-${cc}"
  done

  if [ ! -s "$PLAN" ]; then
    echo "All selected shards are up to date (0 bytes to download)."
    echo "Ready in ${OUT_DIR}/"
    exit 0
  fi

  TOTAL_BYTES=$(awk '{ total += $3 } END { printf "%.0f", total }' "$PLAN")
  awk -v bytes="$TOTAL_BYTES" 'END {
    if (bytes >= 1000000000) {
      printf "Download plan: %.3f GB (%.0f bytes) across %d files.\n", bytes / 1000000000, bytes, NR
    } else {
      printf "Download plan: %.2f MB (%.0f bytes) across %d files.\n", bytes / 1000000, bytes, NR
    }
  }' "$PLAN"
  awk 'NR == FNR { totals[$1] += $3; next } {
    printf "%s %.0f\n", $0, totals[$1]
  }' "$PLAN" "$PLAN" > "${PLAN_DIR}/withTotals"

  show_progress() {
    now=$(now_sec)
    awk -v total="$TOTAL_BYTES" -v base="$COMPLETED_BYTES" -v cur="$1" \
      -v country="$cc" -v countryTotal="$countryBytes" -v countryBase="$COMPLETED_COUNTRY_BYTES" \
      -v file="$title" -v started="$STARTED" -v now="$now" '
      function eta(remaining, rate,   seconds) {
        if (remaining <= 0) return "00:00:00"
        if (rate <= 0) return "--:--:--"
        seconds = int(remaining / rate) + 1
        return sprintf("%02d:%02d:%02d", int(seconds / 3600), int(seconds / 60) % 60, seconds % 60)
      }
      function bar(label, done, lim, rate,   percent, filled) {
        if (done > lim) done = lim
        percent = lim > 0 ? int(100 * done / lim) : 100
        if (percent > 100) percent = 100
        filled = int(percent / 5)
        printf "%s [%s%s] %3d%% ETA %s", label, substr("####################", 1, filled),
          substr("--------------------", 1, 20 - filled), percent, eta(lim - done, rate)
      }
      BEGIN {
        done = base + cur
        countryDone = countryBase + cur
        elapsed = now - started
        rate = elapsed > 0 ? done / elapsed : 0
        bar("Total", done, total, rate)
        printf " | "
        bar(toupper(country), countryDone, countryTotal, rate)
        printf "  %s\n", file
      }'
  }

  TICK_STEP=5
  if [ -t 1 ]; then
    TICK_STEP=2
  fi

  COMPLETED_BYTES="0"
  COMPLETED_COUNTRY_BYTES="0"
  PREV_COUNTRY=""
  STARTED=$(now_sec)
  while IFS=' ' read -r cc digest size title countryBytes; do
    if [ "$cc" != "$PREV_COUNTRY" ]; then
      COMPLETED_COUNTRY_BYTES="0"
      PREV_COUNTRY="$cc"
    fi
    dest="${OUT_DIR}/${title}"
    ACTIVE_TMP=$(mktemp "${dest}.part.XXXXXX")
    show_progress 0
    curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --retry 3 --retry-delay 5 \
      -H "Authorization: Bearer ${TOKEN}" \
      "https://ghcr.io/v2/${REPO}/blobs/sha256:${digest}" \
      -o "$ACTIVE_TMP" &
    DL_PID=$!
    ticks=0
    while kill -0 "$DL_PID" 2>/dev/null; do
      sleep 1
      ticks=$((ticks + 1))
      if [ $((ticks % TICK_STEP)) -eq 0 ] && kill -0 "$DL_PID" 2>/dev/null && [ -f "$ACTIVE_TMP" ]; then
        received=$(file_size "$ACTIVE_TMP" 2>/dev/null || echo 0)
        if awk -v r="$received" -v s="$size" 'BEGIN { exit !(r < s) }'; then
          show_progress "$received"
        fi
      fi
    done
    wait "$DL_PID"
    DL_PID=""
    got=$(sha256_of "$ACTIVE_TMP")
    if [ "$got" != "$digest" ]; then
      rm -f "$ACTIVE_TMP"
      ACTIVE_TMP=""
      echo "SHA-256 mismatch for ${title} (expected ${digest}, got ${got})." >&2
      exit 1
    fi
    chmod 644 "$ACTIVE_TMP"
    mv -f "$ACTIVE_TMP" "$dest"
    ACTIVE_TMP=""
    show_progress "$size"
    COMPLETED_BYTES=$(awk -v a="$COMPLETED_BYTES" -v b="$size" 'BEGIN { printf "%.0f", a + b }')
    COMPLETED_COUNTRY_BYTES=$(awk -v a="$COMPLETED_COUNTRY_BYTES" -v b="$size" 'BEGIN { printf "%.0f", a + b }')
  done < "${PLAN_DIR}/withTotals"

  echo "Ready in ${OUT_DIR}/"
}

main "$@"
