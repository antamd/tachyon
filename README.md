<p align="center"><img src="docs/img/banner.webp" alt="Tachyon: a world geocoder in a single Rust binary" width="100%"></p>

# Tachyon

A world geocoder in a single Rust binary. No JVM, no OpenSearch, no database beside it. Drop-in [Photon](https://github.com/komoot/photon) API.

Tachyon turns typed text into addresses, house numbers, streets, towns and points of interest while you type, handling typos, missing accents, abbreviations and mixed scripts. Every country compiles into a single read-only memory-mapped file (`.idx`). The entire OpenStreetMap planet is **9.6x smaller on disk than Photon** (220 prebuilt shards on GHCR), sustains **3,625 req/s on 8 GB RAM**, and still holds **757 req/s inside a hard 2 GB RAM cap** with zero OOM kills.

General-purpose search engines pay for inverted-index segments, live document updates and long-text scoring that a geocoder never uses. Designing the file format and search engine strictly for geocoding cuts disk usage by **9.6x**, lifts planet throughput by **more than 70x**, and beats Photon's accuracy in every country I tested.

---

## Planet performance & low-RAM footprint

Measured open-loop on one machine (CPUs 0-7, 256 connections, answer cache off) against Photon 1.3.0 on the exact same planet export. Full methodology, hardware specs and raw tables live in [docs/benchmark.md](docs/benchmark.md).

<p align="center"><img src="docs/img/planet-load.webp" alt="Tachyon whole planet throughput on 8 GB and 2 GB RAM caps, disk footprint, and 7,250 req/s overload burst" width="100%"></p>

---

## Accuracy, reverse geocoding & five-engine comparison

All 20,292 quality questions were drawn at random from the data both engines hold and kept sealed during tuning. On regional benchmarks (8 GB cap, CPUs 0-7), Tachyon was tested on the same machine against Photon 1.3.0, Nominatim 5.3.3, Pelias and Typesense 30.2.

<p align="center"><img src="docs/img/accuracy-engines.webp" alt="Tachyon vs Photon on 20,292 sealed queries across Austria, Germany, Greece and Japan, reverse geocoding, and five-engine comparison" width="100%"></p>

---

## Quick start (10 seconds, no build required)

Ready-to-use `v4` country shards (refreshed weekly from GraphHopper's Photon export, enriched with official open national address registers for `at`, `be`, `ch`, `cz`, `fr`, and `lu`) are published as OCI artifacts at [`ghcr.io/marselnenaj/tachyon/shards`](https://github.com/marselnenaj/tachyon/pkgs/container/tachyon%2Fshards).

### Option 1: Docker Compose (zero local tools)

```sh
curl -fsSLO https://raw.githubusercontent.com/marselnenaj/tachyon/main/compose.yml
TACHYON_SHARDS="at de ch" docker compose up
```

That pulls the requested prebuilt shards (verified by SHA-256), starts Tachyon on `http://127.0.0.1:8789`, and skips unchanged shards on restarts. Pass any space-separated 2-letter ISO country codes (add `world` for multi-country global city routing), and set `TACHYON_PROGRESS=1` to opt into global and per-shard download progress bars with ETA.

### Option 2: Single binary + prebuilt shards (no Docker, no Rust)

Prebuilt static binaries (`linux-x86_64`, `linux-aarch64`, `macos-arm64`) with `SHA256SUMS` are attached to [GitHub Releases](https://github.com/marselnenaj/tachyon/releases):

```sh
# Install tachyon (Homebrew or curl installer with SHA-256 verification)
brew install marselnenaj/tap/tachyon
# or:
curl -fsSL https://raw.githubusercontent.com/marselnenaj/tachyon/main/scripts/install.sh | sh

# Pull one or more prebuilt shards (uses curl only, verifies OCI SHA-256; add --progress for global ETA or --no-progress for CI/Ansible)
curl -fsSL https://raw.githubusercontent.com/marselnenaj/tachyon/main/scripts/pull-shards.sh | sh -s -- at

# Start the HTTP server (drop-in Photon API)
tachyon serve --data shards --listen 127.0.0.1:8789
```

Prefer [ORAS](https://oras.land)? Any country code (`at`, `de`, `ch`, `us`, ...), `world`, or the `index` (`shards.json`) catalog can also be pulled directly:

```sh
oras pull ghcr.io/marselnenaj/tachyon/shards:at -o shards
```

Query over HTTP:

```sh
curl 'http://127.0.0.1:8789/api?q=stephansp&lat=48.21&lon=16.37&limit=1'
```

```json
{
  "features": [
    {
      "geometry": { "coordinates": [16.3725, 48.2085], "type": "Point" },
      "properties": {
        "city": "Wien",
        "country": "Österreich",
        "countrycode": "AT",
        "district": "Innere Stadt",
        "name": "Stephansplatz",
        "osm_key": "highway",
        "osm_value": "pedestrian",
        "postcode": "1010",
        "type": "street"
      },
      "type": "Feature"
    }
  ],
  "type": "FeatureCollection"
}
```

### Option 3: Build from source or build your own shards

Build from source with Rust 1.87+:

```sh
cargo install --git https://github.com/marselnenaj/tachyon

# Download one country from GraphHopper's weekly Photon export and build a shard
curl -LO https://download1.graphhopper.com/public/europe/austria/photon-dump-austria-1.0-latest.jsonl.zst
tachyon build --dump photon-dump-austria-1.0-latest.jsonl.zst --out shards --threads 8

# Or build a shard from your own CSV/TSV table (header row, lat/lon columns)
tachyon build --txt addresses.csv --cc at --out shards

# Query from the CLI
tachyon query --data shards --at 16.37,48.21 Mariahilfer Str 120
```

### Docker (standalone)

A prebuilt image for `linux/amd64` and `linux/arm64` is published to [`ghcr.io/marselnenaj/tachyon`](https://github.com/marselnenaj/tachyon/pkgs/container/tachyon): `latest` follows `main`, and each release tag `vX.Y.Z` is published as `X.Y.Z` and `X.Y`. The image holds only the static binary (about 2.6 MB, `FROM scratch`) and runs as user `65534`. Both [compose.yml](compose.yml) and the command below run with a read-only root filesystem, all Linux capabilities dropped, and `no-new-privileges`:

```sh
docker pull ghcr.io/marselnenaj/tachyon
docker run --read-only --cap-drop=ALL --security-opt=no-new-privileges:true \
  -p 127.0.0.1:8789:8789 -v "$PWD/shards:/data:ro" ghcr.io/marselnenaj/tachyon
```

`tachyon serve` handles `SIGTERM` and `SIGINT` directly, so `docker stop` exits immediately without `--init`. To build the image yourself: `docker build -t tachyon .`

### Build the entire planet

`--dump` takes the `.jsonl.zst` file directly (or `-` for stdin). GraphHopper's dump is a single zstd frame, which
only one core can decompress; recompress it once with `pzstd` into many frames and the reading threads decompress
it in parallel:

```sh
zstd -dc photon-dump-planet-1.0-latest.jsonl.zst | pzstd -p 16 -3 -c > planet.pz.zst   # once, ~12 minutes
tachyon build --dump planet.pz.zst --out world --world --threads 30
tachyon serve --data world --listen 127.0.0.1:8789
```

On a 32-thread machine this builds the planet in about 7 minutes, with a peak of about 31 GB of memory: several
countries are built at once. With `--threads 2` to `4`, expect around 14 to 16 GB peak RAM for a full planet dump
(use `--only` to build a subset of countries on smaller machines, or pull the prebuilt shards from GHCR above). The
output is the same whatever the thread count or the input's framing.

### Build directly from a raw `.osm.pbf` extract

No Photon dump or Nominatim database required:

```sh
tachyon build --pbf austria-latest.osm.pbf --cc at --out shards
```

---

## How it works

<p align="center"><img src="docs/img/how-it-works.webp" alt="How Tachyon turns a keystroke into a ranked GeoJSON answer and how a shard is laid out" width="100%"></p>

1. **One read-only `mmap` shard per country.** Nothing is parsed on startup. The OS kernel pages in hot sections on demand and reclaims pages cleanly under memory pressure.
2. **Rank-ordered entries.** Entries are numbered by importance at build time, so posting lists naturally yield the best candidates first.
3. **32-bit folded letter masks, hot/cold split and AVX2.** Dictionary words carry a 32-bit folded letter mask so the typo scanner rejects non-matching words with AVX2 SIMD before any edit distance runs, and bit-packed hot entry rows separate scoring fields from cold display metadata.
4. **Per-shard WordBloom filters.** Each shard packs a 1.25 byte/word bloom filter in its hot header. Cross-country routing skips irrelevant shards in RAM without faulting their dictionaries from disk, which keeps the entire planet fast even inside a 2 GB RAM cap.
5. **Simplified street polylines.** Streets store compact polylines indexed across grid cells for accurate, sub-millisecond `/reverse` lookups along long roads.
6. **Zero-downtime hot-swap.** Drop fresh `.idx` files into `--data`. Tachyon detects changes within 30 seconds, warms only the new shards within available headroom, and swaps them in atomically without a restart.

Supported query types include street-type abbreviations across 40 languages (`Mariahilfer Str 120`, `350 N State St`, `350 NW Glisan St`, `Pje`, `Gral`, `ul. Floriańska`, `ул. Садовая`, `Váci u.`, `Jl. Sudirman`, `İstiklal Cad.`, plus custom `--street-synonyms <file.tsv>`), compound and half-hyphenated words (`mariahilferstrasse`, `Maria Theresienstraße`, `Franz Josefskai`), spaced house-number letters and unit suffixes (`Mariahilfer Str 12 a`, `DEPTO 503`, `TOP 5`), international postcodes (`SW1A 1AA`, `1012 AB`, `K1A 0A2`, `D02 X285`, `31-019`, `1100-053`, `01310-100`, `110 00`, `9490 Vaduz`, `7980 -> 07980`), trailing country qualifiers (`Cambridge, UK`, `Dubai, UAE`), bilingual slash names (`San Sebastian`), global landmarks without a map position (`Eiffel Tower`, `Colosseum`, `Central Park`), live prefixes (`stephansp`), typos (`Innsbruk`, `Lisbn`), German phonetics (`Daliastraße`), house number ranges (`Hauptstraße 14`), opt-in house-number interpolation (`?interpolate=1`), multilingual POI categories across 10 languages (`Apotheke`, `pharmacy`, `boulangerie`, `farmacia`, `apotheek`, `apteka`, `аптека`, `eczane`), cross-script transliteration (`athina`, `beograd`) and Japanese block addresses (`丸の内1-9-1`, `東京タ`). House-number hits preserve OpenStreetMap `osm_type` and `osm_id` alongside places, streets and POIs.

Full binary specification: [docs/format.md](docs/format.md). Data sources and build pipeline: [docs/pipeline.md](docs/pipeline.md).

---

## HTTP API & operations

Point any existing Photon client at Tachyon without changing request or response parsing. No query is ever logged.

### Endpoints

| Endpoint | Key parameters | What it returns |
| --- | --- | --- |
| `GET /api` | `q` (or structured `street`, `housenumber`, `postcode`/`postalcode`, `city`, `district`, `county`, `state`, `country`), `countrycodes`, `lat`, `lon`, `zoom`, `limit`, `lang` (`en`, `de`, `fr`, `it`), `bbox`, `osm_tag`, `layer`, `session`, `interpolate=1`, `match=1`, `debug=1` | Photon GeoJSON (`Accept-Encoding: gzip` cuts wire size by ~75 %). `X-Shards` lists queried shards; `interpolate=1` estimates missing house numbers linearly between same-parity neighbors (`"interpolated":true`); `match=1` adds a compact `match` quality object (`level`, `interpolated`, `exact_postcode`, `score`); `debug=1` adds per-hit match and score diagnostics. |
| `GET /search` | `q` (or structured `street`, `postalcode`, `city`, `county`, `state`, `country`), `countrycodes` (up to 16 ISO-2 codes), `limit`, `viewbox`, `bounded=1`, `accept-language`, `addressdetails=0\|1`, `format=jsonv2\|json\|geojson` | Nominatim-compatible JSONv2 array (or GeoJSON with `format=geojson`) for drop-in migration from Nominatim clients. |
| `GET /reverse` | `lon`, `lat`, `limit`, `radius` (km, default `1.0`, clamped `0.01`-`5.0`), `lang`, `accept-language`, `osm_tag`, `layer` (including `layer=address` for house numbers only, default `limit=50`, max `500`), `format=geojson\|jsonv2\|json`, `addressdetails=0\|1` | Nearest house, POI, street or place in Photon GeoJSON (default) or Nominatim JSONv2 (`format=jsonv2`). |
| `GET /structured` | `street`, `housenumber`, `postcode`/`postalcode`, `city`, `district`, `county`, `state`, `countrycode`/`countrycodes`, `lat`, `lon`, `limit`, `lang`, `osm_tag`, `layer`, `interpolate=1`, `match=1`, `debug=1` | Structured address lookup in Photon GeoJSON. |
| `POST /batch` | JSON array (up to 100 items, max 64 KB body) of `{q, lon, lat, zoom, limit, lang, bbox, layer, osm_tag, interpolate}` or `{reverse: true, lon, lat, radius, limit, lang}` | JSON array of Photon GeoJSON FeatureCollections in request order. |
| `GET /status` | none | Service status, newest shard `import_date`, and running Tachyon `version`. |
| `GET /health` | none | `503` while hot sections warm, `200` once ready, with `version`, shard list, and recent latency percentiles. |
| `GET /metrics` | none | Prometheus counters, build info (`tachyon_build_info`), and histograms (`tachyon_requests_total`, per-stage CPU seconds, shed counts, shard hits). Keep internal behind your reverse proxy. |

### Server flags (`tachyon serve`)

| Flag | Default | Purpose |
| --- | --- | --- |
| `--data <path>` | required | Directory of `.idx` shards (or a single `.idx` file). |
| `--listen <addr>` | `127.0.0.1:8789` | Bind address. Put a reverse proxy (Caddy, nginx) in front for TLS and rate limiting. |
| `--workers <n>` | CPU count | Worker threads serving queries. |
| `--io-workers <n>` | same as `--workers` | Extra workers enabled automatically while warming or under page-fault pressure. |
| `--warm <cc,...>` / `--no-warm` | warm all | Pre-read hot sections of the named countries first (e.g. `--warm at,de,ch`), or disable background warming. |
| `--expand-cache-mb <n>` | `32` | Memory budget for cached typo/word expansions. |
| `--answer-cache-mb <n>` | `0` | Optional in-memory response cache (`0` disables it). |
| `--queue-ms <n>` | `250` | Overload shedding threshold: queued work past this wait returns `503` with `Retry-After`; `session=` supersedes older queued keystrokes with `429`. |
| `--cors-origin <origin>` | off | Optional `Access-Control-Allow-Origin` header (`*` or a single origin like `https://example.com`) plus `OPTIONS` preflight support. Leave unset when a reverse proxy adds CORS. |

### CLI commands

| Command | Purpose |
| --- | --- |
| `tachyon build` | Build `.idx` shards from a Photon JSON dump (`--dump`), a raw `.osm.pbf` (`--pbf`) or a delimited text table (`--txt`, CSV/TSV/stdin), plus optional `--profile full\|mobile\|address`, `--state <names>`, `--register [cc:]<path>`, `--register-dir <dir>` ([docs/registers.md](docs/registers.md)), `--register-at`, `--name-langs <codes>`, `--extra-names <file>`, `--street-synonyms <file>`, and [value filters](docs/pipeline.md#filtering-features-by-value) (`--allow-values`, `--exclude-values`). |
| `tachyon serve` | Run the HTTP server with automatic 30-second hot-swap detection on `--data`. |
| `tachyon query` | Run one forward query from the terminal (`--data`, `--at lon,lat`, `--zoom`, `--limit`, `--json`, `--interpolate`, `--debug`). |
| `tachyon reverse` | Run one reverse lookup from the terminal (`--data`, `--at lon,lat`). |
| `tachyon batch` | Geocode a CSV/TSV file or stdin in parallel across mmap'd shards (`--in`, `--out`, `--col`, `--lon-col`, `--lat-col`, `--sep`, `--threads`, `--interpolate`, `--reverse`). |
| `tachyon info` | Print shard counts, data dates, disk sizes and (`--sections`) per-section breakdown. |
| `tachyon check` | Run a tab-separated expectation file against local shards (`--expect <file>`). |
| `tachyon load` | Built-in HTTP load generator (`--at host:port`, `--paths` or `--schedule`). |

### Embedded library & offline mobile/desktop profiles (v4)

Tachyon compiles without Unix-only dependencies on Linux, macOS, Windows, iOS and Android:

- **Compact shard profiles:** `tachyon build --profile mobile` drops minor micro-POIs (benches, trash bins) and optional indexes while keeping every place, street, house number, navigation POI and reverse street polyline (~43 % smaller shards; `--profile address` drops POIs entirely). Add `--state <name>` to build single-state or regional offline packs.
- **C-ABI library (`--features ffi`):** Build `libtachyon` (`cargo rustc --lib --release --features ffi --crate-type staticlib --crate-type cdylib`) matching [include/tachyon.h](include/tachyon.h) (`tachyon_open`, `tachyon_reload`, `tachyon_search`, `tachyon_reverse`, `tachyon_info`, `tachyon_string_free`, `tachyon_close`) so mobile and desktop map apps can embed offline search in-process with zero HTTP overhead and hot-reload downloaded country packs.

---

## Where Photon is still ahead

- **One small sealed subcategory (v0.2.1 / Format v4 run):** Austria objects on the map (392 vs 396 of 400). Germany, Greece and Japan are ahead or level in every single category.
- **Austrian reverse house-level precision:** 91 vs 81 of 110 (Tachyon leads Greece houses 62 vs 59 and leads overall reverse accuracy by +14.8 to +20.3 points).
- **Continuous minute-by-minute updates:** Photon follows OpenStreetMap continuously through Nominatim. Tachyon rebuilds country shards from fresh exports and hot-swaps them live without a restart.
- **Production tenure:** Photon has been battle-tested in production for years. Tachyon is young (`0.2.x`).

See [CHANGELOG.md](CHANGELOG.md) for release-by-release benchmarks and fixes, and [SECURITY.md](SECURITY.md) for security reporting.

---

## Data attribution & licence

- Places, streets and objects: (c) [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, ODbL. A built shard is a derived database under the ODbL.
- [GraphHopper](https://download1.graphhopper.com/public/) publishes the weekly exports Tachyon can build from, produced by [Photon](https://github.com/komoot/photon) and [Nominatim](https://nominatim.org). Tachyon implements Photon's response format; no Photon code is used.
- Official open national address registers (`--register`, `--register-dir`, `--register-at`): Austria BEV (CC BY 4.0), Belgium BOSA BeST (Open Data / CC0), Switzerland swisstopo (Open Data), Czechia CUZK RUIAN (Open Data), France IGN/Etalab BAN (Licence Ouverte 2.0), Luxembourg ACT BD-Adresses (CC0), and Slovakia Ministerstvo vnutra SR Register adries (CC0). See [docs/registers.md](docs/registers.md).
- Letter masks, stamped word marks and rank-ordered entries are inspired by [flea](https://github.com/thisisgm/flea).

Code licence: **MIT**. See [LICENSE](LICENSE).
