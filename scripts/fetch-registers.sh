#!/usr/bin/env bash
# Helper to download official open national address registers with direct public flat-file URLs
# into a directory suitable for `tachyon build --register-dir <dir>`.
#
# Usage:
#   ./scripts/fetch-registers.sh ./registers fr ch be
#   ./scripts/fetch-registers.sh ./registers all
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <out-dir> <at|be|ch|cz|fr|hr|lu|sk|all|overture:all|overture:CC[,CC...]> [...]" >&2
  echo "See docs/registers.md for additional national portals and Overture Maps export instructions." >&2
  exit 2
fi

OUT="$1"
shift
mkdir -p "$OUT"
UA="${TACHYON_UA:-tachyon-registers/1.0 (+https://github.com/marselnenaj/tachyon)}"
CURL_TLS=(--proto '=https' --proto-redir '=https' --tlsv1.2)

cleanup() {
  rm -rf "$OUT"/*.tmp "$OUT"/*.zip "$OUT"/at.tmp "$OUT"/be.tmp
}
trap cleanup INT TERM HUP

fetch_at() {
  echo "Downloading Austria BEV Adressregister (CC BY 4.0, MGI)..."
  local tmpzip="$OUT/at_bev.zip"
  local tmpdir="$OUT/at.tmp"
  rm -rf "$tmpzip" "$tmpdir"
  curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --max-time 600 \
    "https://data.bev.gv.at/download/Adressregister/Adresse_Relationale_Tabellen_Stichtagsdaten.zip" \
    -o "$tmpzip"
  mkdir -p "$tmpdir"
  python3 - "$tmpzip" "$tmpdir" <<'PY'
import os, stat, sys, zipfile

zip_path, out_dir = sys.argv[1], sys.argv[2]
MAX_TOTAL = 2 * 1024 * 1024 * 1024
ALLOWED = {"ADRESSE.csv", "STRASSE.csv", "GEMEINDE.csv", "Aktualitaetsstand.txt"}
total = 0
with zipfile.ZipFile(zip_path) as zf:
    for info in zf.infolist():
        if info.is_dir():
            continue
        mode = (info.external_attr >> 16) & 0o170000
        if mode == stat.S_IFLNK:
            sys.exit(f"Refusing symlink inside archive: {info.filename}")
        base = os.path.basename(info.filename)
        if base not in ALLOWED:
            continue
        dest = os.path.join(out_dir, base)
        with zf.open(info) as src, open(dest, "wb") as dst:
            while True:
                chunk = src.read(1 << 20)
                if not chunk:
                    break
                total += len(chunk)
                if total > MAX_TOTAL:
                    sys.exit("Austria BEV archive exceeds 2 GB uncompressed limit")
                dst.write(chunk)
PY
  rm -f "$tmpzip"
  if [ ! -f "$tmpdir/ADRESSE.csv" ] || [ ! -f "$tmpdir/STRASSE.csv" ] || [ ! -f "$tmpdir/GEMEINDE.csv" ]; then
    rm -rf "$tmpdir"
    echo "Error: Austria BEV archive missing expected CSV tables" >&2
    return 1
  fi
  rm -rf "$OUT/at"
  mv "$tmpdir" "$OUT/at"
  echo "Saved $OUT/at/"
}

fetch_be() {
  echo "Downloading Belgium BOSA BeST Address (Flanders, Wallonia, Brussels; Open Data / CC0)..."
  local tmpdir="$OUT/be.tmp"
  rm -rf "$tmpdir"
  mkdir -p "$tmpdir"
  for region in bevlg bewal bebru; do
    local tmpzip="$tmpdir/${region}.zip"
    curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --max-time 600 \
      "https://opendata.bosa.be/download/best/openaddress-${region}.zip" \
      -o "$tmpzip"
    unzip -p "$tmpzip" '*.csv' | gzip -1 > "$tmpdir/${region}.csv.gz"
    rm -f "$tmpzip"
  done
  rm -rf "$OUT/be"
  mv "$tmpdir" "$OUT/be"
  echo "Saved $OUT/be/ (bevlg, bewal, bebru)"
}

fetch_ch() {
  echo "Downloading Switzerland swisstopo Amtliches Gebaeudeadressverzeichnis (Open Data, LV95)..."
  local tmpzip="$OUT/ch_2056.zip"
  rm -f "$tmpzip" "$OUT/ch.csv.gz.tmp"
  curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --max-time 600 \
    "https://data.geo.admin.ch/ch.swisstopo.amtliches-gebaeudeadressverzeichnis/amtliches-gebaeudeadressverzeichnis_ch/amtliches-gebaeudeadressverzeichnis_ch_2056.csv.zip" \
    -o "$tmpzip"
  unzip -p "$tmpzip" '*.csv' | gzip -1 > "$OUT/ch.csv.gz.tmp"
  mv "$OUT/ch.csv.gz.tmp" "$OUT/ch.csv.gz"
  rm -f "$tmpzip"
  echo "Saved $OUT/ch.csv.gz"
}

fetch_cz() {
  echo "Downloading Czechia CUZK RUIAN Address Register (Open Data, S-JTSK)..."
  local tmpzip="$OUT/cz_ruian.zip"
  rm -f "$tmpzip" "$OUT/cz.csv.gz.tmp"
  local url=""
  # CUZK publishes monthly full snapshots named YYYYMMDD_OB_ADR_csv.zip on the last day of each month
  for stamp in $(python3 - <<'PY'
import calendar, datetime
today = datetime.date.today()
y, m = today.year, today.month
for back in range(1, 5):
    mm = m - back
    yy = y
    while mm <= 0:
        mm += 12
        yy -= 1
    d = calendar.monthrange(yy, mm)[1]
    print(f"{yy:04d}{mm:02d}{d:02d}")
PY
  ); do
    local candidate="https://vdp.cuzk.cz/vymenny_format/csv/${stamp}_OB_ADR_csv.zip"
    if curl -fsSL "${CURL_TLS[@]}" -I -A "$UA" --max-time 20 "$candidate" >/dev/null 2>&1; then
      url="$candidate"
      break
    fi
  done
  if [ -z "$url" ]; then
    echo "Error: could not locate recent CUZK RUIAN monthly snapshot" >&2
    return 1
  fi
  curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --max-time 600 "$url" -o "$tmpzip"
  python3 - "$tmpzip" "$OUT/cz.csv.gz.tmp" <<'PY'
import gzip, stat, sys, zipfile

zip_path, out_path = sys.argv[1], sys.argv[2]
MAX_TOTAL = 2 * 1024 * 1024 * 1024
MAX_ENTRY = 128 * 1024 * 1024
total = 0
wrote_header = False
with zipfile.ZipFile(zip_path) as zf, gzip.open(out_path, "wt", encoding="utf-8", compresslevel=1) as out:
    for info in sorted(zf.infolist(), key=lambda x: x.filename):
        if info.is_dir() or not info.filename.lower().endswith(".csv"):
            continue
        mode = (info.external_attr >> 16) & 0o170000
        if mode == stat.S_IFLNK:
            sys.exit(f"Refusing symlink inside archive: {info.filename}")
        if info.file_size > MAX_ENTRY:
            sys.exit(f"CZ RUIAN entry too large: {info.filename}")
        with zf.open(info) as fp:
            raw = fp.read(MAX_ENTRY + 1)
        if len(raw) > MAX_ENTRY:
            sys.exit(f"CZ RUIAN entry exceeded limit: {info.filename}")
        total += len(raw)
        if total > MAX_TOTAL:
            sys.exit("CZ RUIAN archive exceeded 2 GB uncompressed limit")
        text = raw.decode("cp1250", errors="replace")
        lines = text.splitlines()
        if not lines:
            continue
        if not wrote_header:
            out.write(lines[0] + "\n")
            wrote_header = True
        for line in lines[1:]:
            if line:
                out.write(line + "\n")
if not wrote_header:
    sys.exit("CZ RUIAN zip contained no CSV files")
PY
  mv "$OUT/cz.csv.gz.tmp" "$OUT/cz.csv.gz"
  rm -f "$tmpzip"
  echo "Saved $OUT/cz.csv.gz"
}

fetch_fr() {
  echo "Downloading France BAN (Base Adresse Nationale, Licence Ouverte / Etalab 2.0)..."
  rm -f "$OUT/fr.csv.gz.tmp"
  curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --max-time 900 \
    "https://adresse.data.gouv.fr/data/ban/adresses/latest/csv/adresses-france.csv.gz" \
    -o "$OUT/fr.csv.gz.tmp"
  gzip -t "$OUT/fr.csv.gz.tmp"
  mv "$OUT/fr.csv.gz.tmp" "$OUT/fr.csv.gz"
  echo "Saved $OUT/fr.csv.gz"
}

fetch_hr() {
  echo "Downloading Croatia DGU Adrese INSPIRE (Registar prostornih jedinica, Otvorena dozvola RH, ETRS89-LAEA)..."
  local tmpzip="$OUT/hr_dgu.zip"
  rm -f "$tmpzip" "$OUT/hr.csv.gz.tmp"
  if ! curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --max-time 900 \
    "https://geoportal.dgu.hr/services/atom/INSPIRE_Addresses_(AD).zip" \
    -o "$tmpzip"; then
    rm -f "$tmpzip"
    return 1
  fi
  if ! python3 - "$tmpzip" "$OUT/hr.csv.gz.tmp" <<'PY'
import csv, gzip, math, stat, sys, zipfile
import xml.etree.ElementTree as ET

zip_path, out_path = sys.argv[1], sys.argv[2]
MAX_ENTRY = 4 * 1024 * 1024 * 1024
NS = {
    "wfs": "http://www.opengis.net/wfs/2.0",
    "gml": "http://www.opengis.net/gml/3.2",
    "ad": "http://inspire.ec.europa.eu/schemas/ad/4.0",
    "gn": "http://inspire.ec.europa.eu/schemas/gn/4.0",
}
XLINK = "{http://www.w3.org/1999/xlink}"
def q(prefix, name):
    return "{%s}%s" % (NS[prefix], name)

class BoundedReader:
    def __init__(self, fp, limit, name):
        self.fp = fp
        self.limit = limit
        self.name = name
        self.total = 0

    def read(self, n=-1):
        chunk = self.fp.read(n)
        self.total += len(chunk)
        if self.total > self.limit:
            sys.exit("HR DGU entry exceeded decompressed limit: " + self.name)
        return chunk

# EPSG:3035 (ETRS89-extended / LAEA Europe) inverse, ellipsoidal Lambert azimuthal equal-area (Snyder 1987)
A, E2 = 6378137.0, 0.0066943800229007876
E = math.sqrt(E2)
PHI1, LAM0, FE, FN = math.radians(52.0), math.radians(10.0), 4321000.0, 3210000.0
def qf(phi):
    s = math.sin(phi)
    return (1 - E2) * (s / (1 - E2 * s * s) - math.log((1 - E * s) / (1 + E * s)) / (2 * E))
QP, Q1 = qf(math.pi / 2), qf(PHI1)
M1 = math.cos(PHI1) / math.sqrt(1 - E2 * math.sin(PHI1) ** 2)
RQ = A * math.sqrt(QP / 2)
B1 = math.asin(Q1 / QP)
D = A * M1 / (RQ * math.cos(B1))
def laea_to_wgs84(x, y):
    x, y = (x - FE) / D, (y - FN) * D
    rho = math.hypot(x, y)
    if rho == 0:
        return math.degrees(LAM0), math.degrees(PHI1)
    ratio = rho / (2 * RQ)
    if not math.isfinite(ratio) or ratio > 1.0:
        raise ValueError("LAEA coordinate outside domain")
    ce = 2 * math.asin(ratio)
    sin_beta = math.cos(ce) * math.sin(B1) + y * math.sin(ce) * math.cos(B1) / rho
    if not math.isfinite(sin_beta) or abs(sin_beta) > 1.0:
        raise ValueError("LAEA latitude outside domain")
    beta = math.asin(sin_beta)
    lam = LAM0 + math.atan2(x * math.sin(ce), rho * math.cos(B1) * math.cos(ce) - y * math.sin(B1) * math.sin(ce))
    phi = (beta + (E2 / 3 + 31 * E2 ** 2 / 180 + 517 * E2 ** 3 / 5040) * math.sin(2 * beta)
           + (23 * E2 ** 2 / 360 + 251 * E2 ** 3 / 3780) * math.sin(4 * beta)
           + (761 * E2 ** 3 / 45360) * math.sin(6 * beta))
    return math.degrees(lam), math.degrees(phi)

def first_text(el):
    for t in el.iter(q("gn", "text")):
        return (t.text or "").strip()
    return ""

def stream(zf, name, member_tag):
    info = zf.getinfo(name)
    mode = (info.external_attr >> 16) & 0o170000
    if mode == stat.S_IFLNK:
        sys.exit("Refusing symlink inside archive: " + name)
    if info.file_size > MAX_ENTRY:
        sys.exit("HR DGU entry too large: " + name)
    with zf.open(info) as fp:
        bounded = BoundedReader(fp, MAX_ENTRY, name)
        root = None
        for ev, el in ET.iterparse(bounded, events=("start", "end")):
            if root is None:
                root = el
            if ev == "end" and el.tag == member_tag:
                yield el[0] if len(el) else el
                root.clear()

with zipfile.ZipFile(zip_path) as zf:
    names = {n.rsplit("/", 1)[-1]: n for n in zf.namelist()}
    for need in ("Address.gml", "ThoroughfareName.gml", "PostalDescriptor.gml", "AdminUnitName.gml"):
        if need not in names:
            sys.exit("HR DGU zip is missing " + need)
    member = q("wfs", "member")
    gid = q("gml", "id")
    street_of = {e.get(gid): first_text(e) for e in stream(zf, names["ThoroughfareName.gml"], member)}
    post_of = {}
    for e in stream(zf, names["PostalDescriptor.gml"], member):
        pc = e.find(q("ad", "postCode"))
        post_of[e.get(gid)] = (first_text(e.find(q("ad", "postName"))) if e.find(q("ad", "postName")) is not None else "",
                               (pc.text or "").strip() if pc is not None else "")
    place_of = {e.get(gid): first_text(e.find(q("ad", "name"))) if e.find(q("ad", "name")) is not None else ""
                for e in stream(zf, names["AdminUnitName.gml"], member)}
    written = 0
    with gzip.open(out_path, "wt", encoding="utf-8", newline="", compresslevel=1) as raw:
        out = csv.writer(raw)
        out.writerow(["street", "number", "postcode", "city", "district", "lon", "lat"])
        for e in stream(zf, names["Address.gml"], member):
            pos = e.find(".//" + q("gml", "pos"))
            parts = {}
            for ld in e.iter(q("ad", "LocatorDesignator")):
                d, t = ld.find(q("ad", "designator")), ld.find(q("ad", "type"))
                if d is not None and d.text and t is not None:
                    parts.setdefault(t.get(XLINK + "title") or "", d.text.strip())
            number = parts.get("address number", "") + parts.get("addressNumberExtension", "")
            if parts.get("addressNumber2ndExtension"):
                number += "/" + parts["addressNumber2ndExtension"]
            street, city, postcode, places = "", "", "", []
            for c in e.findall(q("ad", "component")):
                ref = (c.get(XLINK + "href") or "").lstrip("#")
                if ref in street_of:
                    street = street_of[ref]
                elif ref in post_of:
                    city, postcode = post_of[ref]
                elif ref in place_of:
                    places.append(place_of[ref])
            if pos is None or not pos.text or not number or not street:
                continue
            # EPSG:3035 axis order is northing, easting
            coords = pos.text.split()
            if len(coords) < 2:
                continue
            try:
                y, x = float(coords[0]), float(coords[1])
                lon, lat = laea_to_wgs84(x, y)
            except ValueError:
                continue
            if not (math.isfinite(lon) and math.isfinite(lat) and -180.0 <= lon <= 180.0 and -90.0 <= lat <= 90.0):
                continue
            district = next((p for p in places if p and p != city), "")
            out.writerow([street, number, postcode, city, district, "%.6f" % lon, "%.6f" % lat])
            written += 1
if written == 0:
    sys.exit("HR DGU zip produced 0 addresses")
print("HR DGU: %d addresses" % written)
PY
  then
    rm -f "$tmpzip" "$OUT/hr.csv.gz.tmp"
    return 1
  fi
  gzip -t "$OUT/hr.csv.gz.tmp"
  mv "$OUT/hr.csv.gz.tmp" "$OUT/hr.csv.gz"
  rm -f "$tmpzip"
  echo "Saved $OUT/hr.csv.gz"
}

fetch_lu() {
  echo "Downloading Luxembourg ACT BD-Adresses (CACLR, CC0)..."
  rm -f "$OUT/lu.csv.gz.tmp"
  local meta url
  meta=$(curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --retry-all-errors --max-time 30 \
    "https://data.public.lu/api/1/datasets/adresses-georeferencees-bd-adresses/")
  url=$(printf '%s' "$meta" | python3 -c '
import json, sys, urllib.parse
data = json.load(sys.stdin)
ALLOWED_SUFFIXES = (".public.lu", ".etat.lu", ".geoportail.lu", ".gov.lu")
for r in data.get("resources", []):
    if (r.get("format") or "").lower() == "csv" and r.get("url"):
        u = str(r["url"]).strip()
        p = urllib.parse.urlparse(u)
        host = (p.hostname or "").lower()
        if p.scheme != "https" or not host or p.username or p.password:
            sys.exit(f"Refusing non-HTTPS or credentialed URL from Luxembourg API: {u}")
        if not (host == "data.public.lu" or any(host.endswith(s) for s in ALLOWED_SUFFIXES)):
            sys.exit(f"Refusing unexpected host from Luxembourg API: {host}")
        if any(ord(c) < 0x21 or ord(c) == 0x7f for c in u):
            sys.exit("Refusing URL with whitespace or control characters")
        print(u)
        sys.exit(0)
sys.exit("No CSV resource found in Luxembourg BD-Adresses metadata")
')
  local url_re='^https://[A-Za-z0-9.-]+/[^[:space:]"<>]+$'
  if [[ "$url" == *$'\n'* ]] || ! [[ "$url" =~ $url_re ]]; then
    echo "Error: invalid download URL from Luxembourg BD-Adresses metadata" >&2
    return 1
  fi
  curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --retry-all-errors --max-time 300 -- "$url" | gzip -1 > "$OUT/lu.csv.gz.tmp"
  mv "$OUT/lu.csv.gz.tmp" "$OUT/lu.csv.gz"
  echo "Saved $OUT/lu.csv.gz"
}

fetch_sk() {
  echo "Downloading Slovakia Register adries, Ministerstvo vnutra SR (CC0, WGS84)..."
  rm -f "$OUT/sk.csv.gz.tmp"
  # The national catalog lists the all-regions CSV of the dataset "Adresy podla krajov"; its download id
  # changes with each quarterly release, so look it up and fall back to the last known id.
  local meta url
  meta=$(curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --retry-all-errors --max-time 30 \
    -H 'Content-Type: application/json' \
    -d '{"language":"sk","page":1,"pageSize":1,"filters":{"id":["b27f57f1-7e76-45e0-8968-631f9176b2e9"]},"requiredFacets":[]}' \
    "https://data.slovensko.sk/datasets/search" || true)
  url=$(printf '%s' "$meta" | python3 -c '
import json, sys, urllib.parse
try:
    items = json.load(sys.stdin).get("items") or []
except ValueError:
    sys.exit(0)
for d in (items[0].get("distributions") or []) if items else []:
    title = (d.get("title") or "").lower()
    u = str(d.get("downloadUrl") or "").strip()
    if "kraje" not in title or not u:
        continue
    p = urllib.parse.urlparse(u)
    if p.scheme != "https" or p.hostname != "data.slovensko.sk" or p.username or p.password:
        sys.exit(f"Refusing unexpected download URL from data.slovensko.sk: {u}")
    if any(ord(c) < 0x21 or ord(c) == 0x7f for c in u):
        sys.exit("Refusing URL with whitespace or control characters")
    print(u)
    break
')
  if [ -z "$url" ]; then
    echo "Warning: could not look up the current Slovak register file, using the last known one" >&2
    url="https://data.slovensko.sk/download?id=94cdfcd9-0d1a-4525-9616-3d403235ba5c"
  fi
  local url_re='^https://data\.slovensko\.sk/download\?id=[0-9a-f-]+$'
  if [[ "$url" == *$'\n'* ]] || ! [[ "$url" =~ $url_re ]]; then
    echo "Error: invalid download URL for the Slovak register" >&2
    return 1
  fi
  if ! curl -fsSL "${CURL_TLS[@]}" -A "$UA" --retry 3 --retry-delay 10 --retry-all-errors --max-time 900 -- "$url" | gzip -1 > "$OUT/sk.csv.gz.tmp"; then
    rm -f "$OUT/sk.csv.gz.tmp"
    return 1
  fi
  local header
  header=$(gzip -dc "$OUT/sk.csv.gz.tmp" 2>/dev/null | head -n 1 || true)
  if [[ "$header" != *"SUPISNE_CISLO;ORIENTACNE_CISLO_CELE"* ]]; then
    echo "Error: the Slovak register file does not have the expected header" >&2
    rm -f "$OUT/sk.csv.gz.tmp"
    return 1
  fi
  mv "$OUT/sk.csv.gz.tmp" "$OUT/sk.csv.gz"
  echo "Saved $OUT/sk.csv.gz"
}

fetch_overture() {
  local raw_ccs="$1"
  if [ "$(printf '%s' "$raw_ccs" | tr '[:upper:]' '[:lower:]')" = "all" ]; then
    raw_ccs="AU,BR,CA,CL,CO,DE,DK,EE,ES,FI,HK,IS,IT,JP,LI,LT,LV,MX,NC,NL,NO,NZ,PF,PL,PT,RS,SG,SI,TW,US,UY"
  fi
  local ccs
  ccs=$(printf '%s' "$raw_ccs" | tr '[:lower:]' '[:upper:]' | tr -d ' ')
  local ccs_re='^[A-Z]{2}(,[A-Z]{2})*$'
  if [[ "$ccs" == *$'\n'* ]] || ! ( LC_ALL=C; [[ "$ccs" =~ $ccs_re ]] ); then
    echo "Error: overture target expects 'all' or comma-separated 2-letter ISO codes (e.g. overture:NL,DK,NO)" >&2
    return 2
  fi
  if ! command -v duckdb >/dev/null 2>&1 || ! command -v zstd >/dev/null 2>&1; then
    echo "Error: overture export requires duckdb and zstd on PATH" >&2
    return 1
  fi
  local release="${OVERTURE_RELEASE:-}"
  if [ -z "$release" ]; then
    release=$(curl -fsSL "${CURL_TLS[@]}" -A "$UA" --max-time 20 "https://stac.overturemaps.org/catalog.json" \
      | python3 -c 'import json, sys; d = json.load(sys.stdin); print(d.get("latest", ""))')
  fi
  local rel_re='^[0-9]{4}-[0-9]{2}-[0-9]{2}\.[0-9]+$'
  if [[ "$release" == *$'\n'* ]] || ! ( LC_ALL=C; [[ "$release" =~ $rel_re ]] ); then
    echo "Error: set OVERTURE_RELEASE (e.g. 2026-11-18.0) or check network access to stac.overturemaps.org" >&2
    return 1
  fi
  local sql_list
  sql_list=$(printf '%s' "$ccs" | sed "s/,/','/g")
  echo "Exporting Overture Maps Addresses ($release, excluding proprietary licenses) for $ccs to per-country $OUT/<cc>.ndjson.zst..."
  duckdb -c "
    INSTALL spatial; LOAD spatial; INSTALL httpfs; LOAD httpfs;
    CREATE SECRET (TYPE s3, REGION 'us-west-2');
    COPY (
      SELECT
        lower(country) AS cc,
        json_object(
          'type', 'Feature',
          'geometry', json_object('type', 'Point', 'coordinates', [ST_X(geometry), ST_Y(geometry)]),
          'properties', json_object(
            'country', country,
            'street', street,
            'number', number,
            'postcode', postcode,
            'address_levels', address_levels,
            'sources', sources
          )
        ) AS line
      FROM read_parquet('s3://overturemaps-us-west-2/release/${release}/theme=addresses/type=address/*', filename=true, hive_partitioning=1)
      WHERE country IN ('${sql_list}')
        AND NOT list_contains(list_transform(sources, lambda s:
          contains(lower(coalesce(s.license, '')), 'proprietary')
          OR contains(lower(coalesce(s.license, '')), 'noncommercial')
          OR contains(lower(coalesce(s.license, '')), 'non-commercial')
          OR contains(lower(coalesce(s.license, '')), 'by-nc')
          OR contains(lower(coalesce(s.license, '')), 'revocable')
          OR contains(lower(coalesce(s.license, '')), 'allegan')
          OR contains(lower(coalesce(s.license, '')), 'kent county')
          OR contains(lower(coalesce(s.license, '')), 'muskegon')
          OR contains(lower(coalesce(s.dataset, '')), 'allegan')
          OR contains(lower(coalesce(s.dataset, '')), 'kent_county')
          OR contains(lower(coalesce(s.dataset, '')), 'muskegon')
        ), true)
    ) TO '/dev/stdout' (FORMAT CSV, HEADER false, DELIMITER E'\t', QUOTE '')
  " | python3 -c '
import os, subprocess, sys

out_dir = sys.argv[1]
allowed = {c.lower() for c in sys.argv[2].split(",") if c}
procs = {}
paths = {}
counts = {}

def get_proc(cc):
    p = procs.get(cc)
    if p is None:
        tmp = os.path.join(out_dir, f"{cc}.ndjson.zst.tmp")
        if os.path.exists(tmp):
            os.remove(tmp)
        p = subprocess.Popen(["zstd", "-T1", "-1", "-q", "-o", tmp], stdin=subprocess.PIPE)
        procs[cc] = p
        paths[cc] = (tmp, os.path.join(out_dir, f"{cc}.ndjson.zst"))
        counts[cc] = 0
    return p

try:
    for raw in sys.stdin.buffer:
        tab = raw.find(b"\t")
        if tab != 2:
            continue
        cc = raw[:2].decode("ascii", errors="ignore")
        if cc not in allowed:
            continue
        p = get_proc(cc)
        p.stdin.write(raw[3:])
        counts[cc] += 1
    for cc, p in procs.items():
        p.stdin.close()
        rc = p.wait()
        if rc != 0:
            raise RuntimeError(f"zstd failed for {cc} (exit {rc})")
        tmp, final = paths[cc]
        subprocess.check_call(["zstd", "-t", "-q", tmp])
        os.replace(tmp, final)
        print(f"Saved {final} ({counts[cc]} records)")
except Exception:
    for p in procs.values():
        try:
            if p.stdin:
                p.stdin.close()
        except Exception:
            pass
        p.kill()
        p.wait()
    for tmp, _ in paths.values():
        try:
            if os.path.exists(tmp):
                os.remove(tmp)
        except Exception:
            pass
    raise
if not procs:
    sys.exit("Overture export produced 0 open-licensed records for requested countries")
' "$OUT" "$ccs"
}

for target in "$@"; do
  case "$target" in
    at) fetch_at ;;
    be) fetch_be ;;
    ch) fetch_ch ;;
    cz) fetch_cz ;;
    fr) fetch_fr ;;
    hr) fetch_hr ;;
    lu) fetch_lu ;;
    sk) fetch_sk ;;
    overture:*) fetch_overture "${target#overture:}" ;;
    all)
      fetch_at
      fetch_be
      fetch_ch
      fetch_cz
      fetch_fr
      fetch_hr
      fetch_lu
      fetch_sk
      ;;
    *)
      echo "Unknown register target: $target (presets: at, be, ch, cz, fr, hr, lu, sk, all, overture:all, overture:CC[,CC...]; see docs/registers.md)" >&2
      exit 2
      ;;
  esac
done
