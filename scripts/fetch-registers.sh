#!/usr/bin/env bash
# Helper to download official open national address registers with direct public flat-file URLs
# into a directory suitable for `tachyon build --register-dir <dir>`.
#
# Usage:
#   ./scripts/fetch-registers.sh ./registers fr ch
#   ./scripts/fetch-registers.sh ./registers all
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <out-dir> <at|fr|ch|all> [...]" >&2
  echo "See docs/registers.md for additional national portals and Overture Maps export instructions." >&2
  exit 2
fi

OUT="$1"
shift
mkdir -p "$OUT"

fetch_fr() {
  echo "Downloading France BAN (Base Adresse Nationale, Licence Ouverte / Etalab 2.0)..."
  curl -fL --retry 3 \
    "https://adresse.data.gouv.fr/data/ban/adresses/latest/csv/adresses-france.csv.gz" \
    -o "$OUT/fr.csv.gz.tmp"
  mv "$OUT/fr.csv.gz.tmp" "$OUT/fr.csv.gz"
  echo "Saved $OUT/fr.csv.gz"
}

fetch_ch() {
  echo "Downloading Switzerland swisstopo Amtliches Gebaeudeadressverzeichnis (Open Data, LV95)..."
  local tmpzip="$OUT/ch_2056.zip"
  curl -fL --retry 3 \
    "https://data.geo.admin.ch/ch.swisstopo.amtliches-gebaeudeadressverzeichnis/amtliches-gebaeudeadressverzeichnis_ch/amtliches-gebaeudeadressverzeichnis_ch_2056.csv.zip" \
    -o "$tmpzip"
  unzip -p "$tmpzip" '*.csv' | gzip -1 > "$OUT/ch.csv.gz.tmp"
  mv "$OUT/ch.csv.gz.tmp" "$OUT/ch.csv.gz"
  rm -f "$tmpzip"
  echo "Saved $OUT/ch.csv.gz"
}

fetch_at() {
  echo "Downloading Austria BEV Adressregister (CC BY 4.0, MGI)..."
  local tmpzip="$OUT/at_bev.zip"
  curl -fL --retry 3 \
    "https://data.bev.gv.at/download/Adressregister/Adressregister_Stichtagsdaten_aktuell.zip" \
    -o "$tmpzip"
  mkdir -p "$OUT/at"
  unzip -o -j "$tmpzip" -d "$OUT/at" >/dev/null
  rm -f "$tmpzip"
  echo "Saved $OUT/at/"
}

for target in "$@"; do
  case "$target" in
    fr) fetch_fr ;;
    ch) fetch_ch ;;
    at) fetch_at ;;
    all)
      fetch_at
      fetch_ch
      fetch_fr
      ;;
    *)
      echo "Unknown register target: $target (direct flat-file presets: at, fr, ch, all; see docs/registers.md for Overture Maps and other national portals)" >&2
      exit 2
      ;;
  esac
done
