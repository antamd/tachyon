# Data sources & build pipeline

Tachyon compiles one read-only `.idx` shard per country (plus an optional `world.idx` for globally known places). The builder reads OpenStreetMap from a Photon dump or a raw extract (optionally plus the Austrian address register), or a CSV/TSV table of your own (optionally plus that register).

## Choosing a data source

| Source | Best for | Build speed & RAM | Ranking quality | External dependency |
| --- | --- | --- | --- | --- |
| **Photon JSON dump** (`--dump`) | Planet or country builds with Wikipedia importance | Planet: ~7 min on 32 threads (multi-frame input), ~31 GB RAM | Best (includes Nominatim address hierarchy + Wikipedia importance) | Weekly GraphHopper dump |
| **Raw `.osm.pbf`** (`--pbf`) | Independent builds straight from OSM extracts | Country: seconds to minutes | Good (tag-based importance; no Wikipedia link counts) | Geofabrik or OSM planet `.pbf` |
| **Address registers** (`--register`, `--register-dir`, `--register-at`) | Maximum house-number completeness (`at`, `be`, `ch`, `cz`, `fr`, `hr`, `lu`, `sk`, plus custom CSV/NDJSON/Overture) | Adds seconds on top of OSM | Official house numbers merged with OSM streets | Open national portals (`scripts/fetch-registers.sh`) |
| **CSV/TSV table** (`--txt`) | Your own place or address table, or any register already exported as delimited text | 1M rows: ~4 s, ~0.5 GB RAM (release) | As good as the table (importance from a column) | None |

## OpenStreetMap through a Photon dump

[GraphHopper](https://download1.graphhopper.com/public/) publishes OpenStreetMap as Photon exports it from
Nominatim: one JSON object per line, sorted by country, for the planet (27 GB compressed) and for single
countries, refreshed weekly. Every object already has its address worked out (town, district, county, state,
postcode) and Nominatim's importance from Wikipedia.

```sh
tachyon build --dump photon-dump-planet-1.0-latest.jsonl.zst --out shards --world --threads 30
```

`--dump` takes a plain or zstd-compressed dump, or `-` for stdin. The reading threads (`--threads`, by default all cores but two)
parse the dump in blocks and number each block's texts, place tuples and classes themselves; each country's
builder then takes the blocks in dump order, so a shard is the same whatever the thread count. Each country is
built on a thread of its own and written while the next ones are read, a few at a time.

A dump of many zstd frames, as `pzstd` writes it, is decompressed on the reading threads too. GraphHopper's dump
is one frame, which one core decompresses at about 1 GB of text a second; recompressing it once removes that
limit:

```sh
zstd -dc photon-dump-planet-1.0-latest.jsonl.zst | pzstd -p 16 -3 -c > planet.pz.zst
tachyon build --dump planet.pz.zst --out shards --world --threads 30
```

From the multi-frame file the planet took about 7 minutes and at most 31 GB of memory on a 32-thread machine
(from the single-frame file it takes at least the 12 minutes one core needs to decompress it). `--only at,de,ch` builds a few countries from a larger dump,
`--world` also writes `world.idx` with every country, state, city and town and the best known objects.

### Extra languages and sidecar names (`--name-langs`, `--extra-names`)

By default, `tachyon build` indexes the local `name`, `name:en`, `name:de`, `name:fr`, `name:it`, romanized `*-Latn`/`*_rm` tags, and standard alias tags (`alt_name`, `old_name`, `loc_name`, `short_name`, `official_name`, `int_name`, `reg_name`).

- **`--name-langs <codes>`** (works with both `--dump` and `--pbf`): indexes additional `name:xx` translations into the searchable name index (e.g. `--name-langs es,sv` so queries for `Gerona` find `Girona` and `Helsingfors` finds `Helsinki`).
- **`--extra-names <file.tsv>`** (works with both `--dump` and `--pbf`): loads a small TSV/CSV sidecar file mapping `(osm_type, osm_id)` to additional searchable names (3 columns `osm_type, osm_id, value` or 4 columns `osm_type, osm_id, field, value`; `#` comments and optional headers skipped; `osm_type` accepts `node`/`way`/`relation` or `N`/`W`/`R`):

```sh
tachyon build --dump photon-dump-latest.jsonl.zst --out shards --only es,fi --name-langs es,sv --extra-names extra.tsv
```

This is the same data a Photon server runs on, which makes it the fair source for comparing the two.

## OpenStreetMap from the raw extract

```sh
tachyon build --pbf austria-latest.osm.pbf --cc at --out shards
```

For a build that depends on nobody's export, Tachyon reads `.osm.pbf` itself: a
[Geofabrik](https://download.geofabrik.de) extract or the planet. The file is never loaded. Four passes read only
the parts they need:

1. Relations: administrative boundaries and postcode areas, and which ways draw them.
2. Ways: which nodes are needed at all. A street or a building needs a few, a boundary every one.
3. Nodes, then the boundary ways: the coordinates of exactly those nodes, and the boundaries as line segments.
4. Nodes and ways again: every named object and every address becomes a place. Its town, district, county and
   state come from asking which boundaries its point lies in.

Memory holds the needed node ids with their coordinates (16 bytes each) and the boundary segments, nothing else.

What this lane lacks is Nominatim's judgement: importance is estimated from the tags (kind of place, population,
a Wikidata entry) and not from Wikipedia's link counts, address interpolation lines are skipped, and a place node
is not linked to its boundary. [docs/benchmark.md](benchmark.md) has the measured difference on Austria.

## Address registers

OpenStreetMap does not have every house number. Where a country publishes its address register under an open
licence, Tachyon can read it and put its numbers first.

| Country | Register | Licence | Flag |
| --- | --- | --- | --- |
| Austria | [BEV Adressregister](https://www.bev.gv.at) | CC BY 4.0 | `--register-at <dir>` or `--register-dir <dir>` |
| Belgium | [BOSA BeST Address](https://opendata.bosa.be) | Open Data / CC0 | `--register be:<path>` or `--register-dir <dir>` |
| Switzerland | [swisstopo Gebaeudeadressverzeichnis](https://www.swisstopo.admin.ch) | Open Data | `--register ch:<path>` or `--register-dir <dir>` |
| Czechia | [CUZK RUIAN](https://vdp.cuzk.cz) | Open Data | `--register cz:<path>` or `--register-dir <dir>` |
| France | [IGN/Etalab BAN](https://adresse.data.gouv.fr) | Licence Ouverte 2.0 | `--register fr:<path>` or `--register-dir <dir>` |
| Luxembourg | [ACT BD-Adresses (CACLR)](https://data.public.lu) | CC0 | `--register lu:<path>` or `--register-dir <dir>` |
| Slovakia | [Ministerstvo vnutra SR Register adries](https://data.slovensko.sk/datasety/b27f57f1-7e76-45e0-8968-631f9176b2e9) | CC0 | `--register sk:<path>` or `--register-dir <dir>` |
| Others | Open CSV/TSV/GeoJSON/Overture exports | Per-source open licence | `--register <cc>:<path>` (see [docs/registers.md](registers.md)) |

A register street becomes an entry with all its house numbers. OpenStreetMap then adds the street's names as
written on the map, its importance, and the numbers the register writes differently ("12-16" where the register
has "16").

OpenAddresses is a collection, and every source in it has its own licence. Some are public domain, some need
attribution, some forbid redistribution or commercial use. Tachyon will only read sources whose licence allows
a derived database to be shared, and will write each source and its attribution into the shard's metadata.

## CSV, TSV and other delimited text

```sh
# comma, tab or semicolon: the extension picks tab for .tsv/.tab, otherwise the first line is sniffed
tachyon build --txt addresses.csv --cc at --out shards
tachyon build --txt places.tsv --cc de --out shards
tachyon build --txt export.psv --txt-separator pipe --cc at --out shards
tachyon build --txt german.csv --txt-mapping map.json --cc at --out shards
# stdin, also compressed
cat places.csv | tachyon build --txt - --cc at --out shards
zstd -dc places.csv.zst | tachyon build --txt - --cc at --out shards
```

`--txt -` reads stdin. The first row is the header and names the columns, so a table can carry more than
tachyon reads. The country of the shard is `--cc`; like a raw extract, a table builds one country at a time,
and `--txt` is not combined with `--dump` or `--pbf`. `--register-at` may be added for Austria. A row becomes:

- an **address** (house number on a street) when it has `street` and `housenumber`; with a `name` it is also a named object,
- a **street** when `type` is `street` (or a `kind` column says so),
- a **place** or **POI** otherwise, by `type`/`kind`.

`--txt-separator` forces the field separator (`tab`, `comma`, `semicolon`, `pipe`, `space` or one character)
instead of the extension or the first line. `--txt-mapping map.json` renames header columns before they are
read: a JSON object of old name to new name, `{"straße": "street", "plz": "postcode"}`. It renames columns
only - values in the table, such as a street actually named "Straße", are never changed.
Known columns (case does not matter, `-` and space become `_`; unknown columns are ignored):
`name`, `name_en`, `name_de`, `name_fr`, `name_it`, `street`, `housenumber`, `postcode`, `city`, `district`,
`county`, `state`, `locality`, `lat`, `lon`, `importance`, `kind` (`place`, `street`, `poi`, `house`), `type`
(Photon's address type: `house`, `street`, `city`, `district`, `locality`, `county`, `state`, `country`) and
`key`/`value` (an OSM tag that improves ranking and class). Rows without a usable `lat`/`lon`, or with nothing
to index (no name and no house number), are counted as skipped, and the summary names each reason. A table
whose header has no coordinate column at all is refused with an error that names the accepted columns. The
table's licence stays yours: name it where you show results.

The table must be UTF-8. Another encoding is reported as an error with its line; convert it first, for
example `iconv -f latin1 -t utf-8 in.csv > out.csv`. Line endings may be LF or CRLF.

## Filtering features by value

Use `--allow-values` to keep a known set of values or `--exclude-values` to drop a few exceptions. Both take `<cc>:<key>:<value>:<field>=<file>` and can be repeated. For example, to keep only the standalone Swiss postcodes in a directory and suppress one or two exceptions, run

```sh
tachyon build --dump ch-li.jsonl.zst --out shards \
  --allow-values ch:place:postcode:name=postcodes.txt \
  --exclude-values ch:place:postcode:name=exceptions.txt
```

This checks the primary name of each Swiss `place=postcode` feature. All localities sharing an allowed code survive. A house with an excluded code in its address is unaffected, as are postcodes in Liechtenstein.

- Use a country code (converted to lowercase), the exact feature key and value, and one of `name` (primary display name only), `postcode`, `city` or `street`. For `--txt`, supply the key and value columns. Paths may contain colons and equals signs.
- Write one exact, case-sensitive value per line in UTF-8. Leading zeros matter. A BOM, surrounding whitespace, blank lines and lines starting with `#` after trimming are ignored. Invalid rules, unreadable files and empty allowlists stop the build with exit code 2.
- For the same country, key, value and field, the allowlists form a union. Any exclusion wins. An empty field fails an allowlist and passes an exclusion-only rule. If several fields apply, each must pass.
- Filters run on `--dump`, `--pbf` and `--txt` after country and state selection and before indexing, including the optional world shard. They do not filter separate address register imports. The build reports kept and excluded feature counts for each distinct scope, evaluated independently.

Build into a fresh output directory if a filter could remove every feature in a country. A dump build leaves existing shards for countries it does not write untouched.

## Licences of what you build

A shard built from OpenStreetMap is a derived database under the
[ODbL](https://www.openstreetmap.org/copyright): say "(c) OpenStreetMap contributors" where you show results, and
share the shard under the ODbL if you hand it on. A shard with register data also carries that register's
attribution. `tachyon info` and `/health` list a shard's sources.

## Zero-downtime updates

Tachyon does not perform incremental in-place writes. Instead, rebuild one country shard (or the whole planet) into a staging location and swap it atomically. `tachyon serve` checks `--data` every 30 seconds, detects changed files by inode/mtime, warms only the new shards within available memory headroom, and switches traffic without dropping requests.

**Option 1: swap a single country shard atomically**

```sh
tachyon build --dump photon-dump-austria-1.0-latest.jsonl.zst --out /var/lib/geocoder/staging
mv /var/lib/geocoder/staging/at.idx /var/lib/geocoder/world/at.idx
```

**Option 2: swap a full planet directory via symlink**

```sh
# Point tachyon serve at --data /var/lib/geocoder/current
tachyon build --dump photon-dump-planet-1.0-latest.jsonl.zst --out /var/lib/geocoder/world-2026-12-16 --world
ln -sfn /var/lib/geocoder/world-2026-12-16 /var/lib/geocoder/current.next
mv -Tf /var/lib/geocoder/current.next /var/lib/geocoder/current
```

Always build into a separate directory on the same filesystem so `mv` is atomic and `tachyon serve` never opens a half-written file. [docs/benchmark.md](benchmark.md) has the measured build times and live-swap latency.

## Prebuilt OCI shards (GHCR)

A weekly GitHub Actions workflow (`.github/workflows/shards.yml`) downloads the latest GraphHopper planet dump (resumable, plus the Austrian BEV address register for `at.idx`), runs `tachyon build --dump`, and pushes each country shard as an OCI artifact to `ghcr.io/marselnenaj/tachyon/shards`:

- Per-country tags: `:<cc>` (latest) and `:v4-<cc>` (pinned to shard format `v4`), e.g. `:at`, `:de`, `:ch`, `:us`, `:world`. Existing `:v3-<cc>` shards remain readable by `v0.2.0+`.
- Catalog tag: `:index` / `:v4-index` (`shards.json` with all available country codes, byte sizes, `data_date`, and SHA-256 checksums).
- Every artifact includes `ATTRIBUTION.txt` with ODbL 1.0 and BEV CC BY 4.0 notices.

```sh
oras pull ghcr.io/marselnenaj/tachyon/shards:at -o /var/lib/geocoder/staging
mv /var/lib/geocoder/staging/at.idx /var/lib/geocoder/world/at.idx
```
