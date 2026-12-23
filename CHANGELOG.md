# Changelog

## 0.2.19 (2026-12-23)

Fixes the live autocomplete drop on two-token `<housenumber> <street_type>` queries (`100 avenue`, `100 boulevard`, `100 place`, `#80`, thanks @heldchen), and switches Slovakia (`sk`) from Overture Maps to direct ingestion of the official Slovak Ministry of Interior address register (`Register adries`, CC0, `#81`, thanks @nodrock). 100% compatible with existing `v3` and `v4` shards; the `#80` autocomplete fix and date-street query spacing take effect immediately at query time without rebuilding.

### Fixed
- **Two-token leading `<housenumber> <street_type>` autocomplete (`#80`, `src/text.rs`, `src/search.rs`, `src/world.rs`):** Marked bare two-token `<1..3 digits> <street_kind>` inputs (`100 avenue`, `100 av`, `100 boulevard`, `100 place`, `100 pl`, `52 st`) as `ambiguous_leading_num` in `parse_for`. Non-English shards (`ch`, `fr`, `de`, `at`, ...) now evaluate them directly as `<housenumber> <street_type>` with zero extra passes, while English shards (`us`, `gb`, `ca`, `au`) try the numbered street first (`52 st` -> `52nd Street`) and fall back to `<housenumber> <street_type>` when no matching numbered street exists. Kept `debug=1` (`explain_hit`) and `match=1` in sync.
- **Unspaced ordinal date streets (`#81`, `src/text.rs`):** Added `space_after_ordinal` with a fast byte-check guard so typed date streets without a space (`1.mája 12`, `9.mája 1788/26`) parse identically to `1. mája 12` and `9. mája 1788/26` instead of consuming the day number as a house number.

### Added
- **Direct Slovak address register (`#81`, `src/register.rs`, `scripts/fetch-registers.sh`, `.github/workflows/shards.yml`, `docs/`):** Reads the Slovak Ministry of Interior's `Register adries` (`SUPISNE_CISLO` + `ADRBOD_X`, WGS84 with decimal comma, CC0) directly, preserving ~977k rural/village houses without a street via `CAST_OBCE`/`OBEC`, storing dual conscription/orientation numbers (`1788/26` and `26`), splitting `Bratislava-*`/`Košice-*` into city + district, spacing date-named streets (`9.mája` -> `9. mája`), and moving `sk` from Overture to direct national registers in the weekly `Prebuilt Shards` workflow (8 direct national registers + 31 Overture countries).

## 0.2.18 (2026-12-21)

Exposes the running Tachyon version on `/status`, `/health`, `/metrics`, and the CLI (`#78`, thanks @Danferno), and adds opt-in upfront download planning with global and per-shard progress bars + ETA for shard pulls (`#79`, thanks @Danferno and @heldchen). 100% compatible with existing `v3` and `v4` shards; no rebuild required.

### Added
- **Running version on HTTP diagnostic endpoints and CLI (`#78`, `src/serve.rs`, `src/main.rs`):** Added `"version"` (`CARGO_PKG_VERSION`) to `GET /status` (additive, 100% Photon-compatible) and `GET /health`, added `tachyon_build_info{version="..."} 1` to `GET /metrics`, and added `tachyon --version` / `-V` / `version`.
- **Opt-in global and per-shard download progress bars with ETA (`#79`, `compose.yml`, `scripts/pull-shards.sh`):** Added `TACHYON_PROGRESS=1` in `compose.yml` (off by default so Ansible and automated runs keep clean logs) and `--progress` / `--no-progress` (plus automatic non-TTY quiet mode) in `scripts/pull-shards.sh`. When enabled, both fetch OCI manifests up front, skip unchanged local files and duplicate shared layers (`ATTRIBUTION.txt`), print the total download plan, and emit combined global and per-country progress bars with ETA while preserving strict SHA-256 verification, filename validation, atomic `0644` swaps, and temp-file cleanup.

## 0.2.17 (2026-12-19)

Fixes deletion typos in street names and canonicalized street types reported on the French shard (`1 place du capitol toulouse`, `12 rue de la republic marseille`, `12 rue de la republic marseile`, `20 place belcour lyon`, `16 boulvard jean jaurès nice`, `rue sainte catrine bordeaux`, `#76`, thanks @cslimani), and splits the weekly `Prebuilt Shards` workflow into 4 parallel matrix slices with `--jobs 1` so all 39 open-licensed national and Overture Maps registers fit comfortably within standard GitHub Actions runner memory. 100% compatible with existing `v3` and `v4` shards; all search fixes take effect immediately without rebuilding.

### Fixed
- **Street connectors in `only_street_kind` (`#76`, `src/text.rs`, `src/search.rs`):** Treated short street-name articles and prepositions (`du`, `de`, `la`, `le`, `les`, `des`, `der`, `of`, `di`, ...) as non-distinctive alongside generic street kinds unless they are the street's entire exact display name, preventing streets that match only `place` + `du` in their name plus a namesake district (`Place du Parlement` in Toulouse's `Capitole` quarter) from outranking `Place du Capitole`.
- **Typos in canonicalized street types and French `-ic` -> `-ique` (`#76`, `src/text.rs`, `src/search.rs`):** Added O(1) Pass-2 bridges for 1-edit typos of canonicalized street-kind words (`boulvard -> bd`, `avenu -> av`, `stret -> st`, `piaza -> pza`, ...) and French `-ic` -> `-ique` (`republic -> republique`, `atlantic -> atlantique`, `olympic -> olympique`, ...) across `expand_inner` and `explain_hit` (`debug=1`).
- **Two-letter deletions on 7-character street names (`#76`, `src/search.rs`):** Added a targeted bitmask-filtered 2-letter subsequence deletion pass for 7-character query words onto 9-character dictionary words (`belcour -> bellecour`, `catrine -> catherine`) without opening noisy general 2-edit substitutions or regressing sealed AT/DE accuracy and latency.

### Added
- **Parallel matrix builds and `--jobs` / `--skip` build flags (`src/main.rs`, `.github/workflows/shards.yml`):** Added `--jobs <1..=8>` (cap concurrent country shard builders in RAM) and `--skip <cc,...>` (skip specific country shards while still feeding worldwide places into `world.idx`) to `tachyon build`, and split the full-planet `Prebuilt Shards` run into 4 parallel slices (`us`, `br/mx/ca/au`, `de/it/es/fr/jp/tw/nl/pl`, and `rest + world.idx`) with a single atomic `publish-index` job.

## 0.2.16 (2026-12-19)

Adds a zero-fast-path-cost comma-segment fallback for messy multi-clause corporate addresses and expands the weekly prebuilt shard pipeline to all 39 permissively open-licensed national and Overture Maps address registers (~475M official addresses). 100% compatible with existing `v3` and `v4` shards; search improvements take effect immediately without rebuilding.

### Added
- **Messy/corporate comma-segment fallback (`src/search.rs`):** When normal search passes and `without_words` all return zero hits on a comma-separated address (`3..=10` segments carrying numbers), Tachyon now runs up to 8 exact (`typos = false`, `spare = 0`) segment-pruned probes dropping leading company/building/suite clauses or middle attention/legal-entity/floor clauses (`z.Hd.`, `c/o`, `e.V.`, `GmbH`, `AG`, `Ltd`, `LLC`, `SA`, `Holding`, `Building`, `Level`, `Suite`, `Centre Commercial`, Cyrillic `подв.`/`помещ.`/`офис`, etc.). Strictly preserves any original postcode, never drops a middle street-kind segment, and accepts only street or house-number hits so nonexistent streets never degrade into bogus locality hits.
- **Global permissive open address registers in `Prebuilt Shards` (`.github/workflows/shards.yml`, `scripts/fetch-registers.sh`, `docs/registers.md`):** Added `overture:all` preset and expanded the weekly shard workflow from 11 to 39 open-licensed countries (7 direct national registers: `at`, `be`, `ch`, `cz`, `fr`, `hr`, `lu` plus 32 permissive Overture Maps countries: `au`, `br`, `ca`, `cl`, `co`, `de`, `dk`, `ee`, `es`, `fi`, `hk`, `is`, `it`, `jp`, `li`, `lt`, `lv`, `mx`, `nc`, `nl`, `no`, `nz`, `pf`, `pl`, `pt`, `rs`, `sg`, `si`, `sk`, `tw`, `us`, `uy`), excluding proprietary, non-commercial, and revocable sources per record, switching the multi-country zstd demuxer to single-threaded `-T1 -1` pipes for bounded RAM, and updating `ATTRIBUTION.txt` with all upstream credits.

## 0.2.15 (2026-12-19)

Improves international address parsing, state/province code matching, and unmapped house-number fallback accuracy across US, SE, AU, CA, BR, and RU. 100% compatible with existing `v3` and `v4` shards; all changes take effect immediately at query time without rebuilding.

### Fixed
- **US, AU, CA, and BR postal state/province abbreviations (`src/text.rs`, `src/search.rs`):** Matched 2-3 letter postal state and province codes (`CA`, `NY`, `ND`, `WA`, `NSW`, `QLD`, `VIC`, `ON`, `QC`, `SP`, ...) in state position against full OSM admin state names (`California`, `New South Wales`, `North Dakota`, `Québec`, `São Paulo`, ...) inside `adm_cache` and `explain_hit` (`debug=1`), and prevented state abbreviations from being chosen as the `Gather` pivot or pre-intersection filter. Eliminates Pass-1 failures and slow Pass-2/3 fallbacks on OSM streets that carry full state names instead of `addr:state` abbreviations.
- **Unmapped house-number POI fallback honesty (`src/search.rs`):** Penalized POIs carrying a contradicting `housenumber` (especially POIs whose name matched only city/state/street-kind words) when an address query asks for a specific house number that does not match the POI, so unmapped or made-up house numbers fall back honestly to the street (`type: "street"`) rather than a higher-importance POI with a different house number.
- **Swedish street abbreviations, spaced country-prefixed postcodes, and PostNord postort rescue (`src/text.rs`, `src/search.rs`, `src/world.rs`):** Added query-time Swedish compound street-suffix expansions (`...g.` -> `...gatan`, `...v.` -> `...vagen`, `...gr.` -> `...grand`/`...granden`, `...pl.` -> `...platsen`/`...plan`), parsing and multi-shard routing for spaced country-prefixed postcodes (`S-431 36`, `SE-221 85`, `CZ-110 00`, `SK-811 01`), and `exact_pc_name` rescue when a postal town differs from the OSM municipality.
- **US ZIP+4, trailing country codes, and unit/suite stripping (`src/text.rs`, `src/world.rs`):** Normalized USPS ZIP+4 (`59301-3110` -> `59301`) with direct `us` shard routing, stripped trailing country qualifiers `, Us`, `, Gb`, `, Au`, and `, Nz` (preventing false matches on `US Bank` / `USPS`), and stripped suite/unit qualifiers (`Ste 400`, `Ste G`, `Ste.400`, trailing `#29`, `Lgh`, `Loja`, `Sala`).
- **Australian/NZ unit-slash house numbers (`src/text.rs`):** Added `PostcodeMode::UnitSlash` for `au` and `nz` shards to strip `<unit>/` prefixes (`3/246 Swanston St` -> house `246` instead of matching range `1-7`).
- **Russian address prefixes and units (`src/text.rs`):** Stripped city prefix `г.`, house-number prefix `д.`/`д.59`, and unit qualifiers (`оф.`, `пом.`, `кв.`, `стр.`).

## 0.2.14 (2026-12-18)

Fixes neighbouring-postcode house ranking and mega-word street candidate gathering reported in the `#75` follow-up (`872 Broadway, New York, NY 10003`, `606 W 116th St, New York, NY 10027`, `140 Church St, New York, NY 10007`, `10 River Rd, Manhattan, 10044`, thanks @mariogiampieri). 100% compatible with existing `v3` and `v4` shards; takes effect immediately without rebuilding.

### Fixed
- **Neighbouring same-region postcode house ranking (`#75`, `src/search.rs`):** Added an exact non-typo full-street house bonus (`+0.80`) and increased the same-region postcode mismatch rescue (`+1.05` -> `+1.45`) so an exact house match on an adjacent ZIP/postcode segment beats a houseless segment carrying higher OSM way importance or closer map bias, while an exact postcode + exact house match still wins clearly (`+0.85`).
- **Mega-word street candidate gathering (`#75`, `src/search.rs`):** Allowed the megacity `Gather` pivot to select distinctive street words exceeding `COMMON_WALK` (such as `church`, `river`, `park`), added an inverted `around_mega` grid-to-postings intersection when `IdSet` overflows (`>= 60,000` entries) with zero random entity reads, and added direct `marks` filtering on `\x1f<pc>` postcode postings (up to 2,048 entries) for skipped street words exceeding 256 KB.

## 0.2.13 (2026-12-18)

Fixes US and English numbered/ordinal street matching (`746 52nd St`, `746 52 St`, `123 W 42nd St`, `1350 14th St NW`, `14-33 30th Rd`, `500 N 3rd St`, `350 S 400 E`, and `/structured`, `#75`, thanks @mariogiampieri), improves `match.level` accuracy on POI fallbacks, and adds the Croatian DGU address register preset (`#74`, thanks @bator). 100% compatible with existing `v3` and `v4` shards; all search fixes take effect immediately without rebuilding.

### Fixed
- **US and English ordinal / numbered street parsing (`#75`, `src/text.rs`, `src/search.rs`):**
  - `parse_for` now keeps English ordinal street tokens (`1st`, `2nd`, `3rd`, `4th`, `14th`, `42nd`, `52nd`, `30th`, ...) and bare numbered street tokens (`746 52 St`, `123 West 42 Street`, `52 St 746`, `14 St NW`, `350 S 400 E`) in `out.text` instead of stripping them into `out.nums`, while preserving prefix street forms (`746 St Marks Ave`, `5 Avenue Victor Hugo`, `5 Boulevard Haussmann`, `12 St. Pöltner Straße`, `12 ter Rue de la Paix`) and UK postcodes (`G2 2ND`).
  - Kept cardinal directional prefixes (`N`, `S`, `E`, `W`) separate from leading house numbers when followed by ordinal or bare numbered streets (`123 W 42nd St`, `500 N 3rd St`, `123 W 42 St`) instead of gluing them onto the house number (`123w`, `500n`).
  - Added a query-time English `cardinal -> ordinal` alias (`52 -> 52nd`, `42 -> 42nd`) in `expand_inner` and `explain_hit` (`debug=1`) so suffix-less numbered street queries match indexed ordinal streets on existing shards without rebuilding.
- **Common-word megacity candidate gathering (`#75`, `src/search.rs`):** When every query word exceeds `CAP_BYTES` (e.g. `1911 3rd Ave, New York, 10029`), `Gather` now pivots on the rarest non-kind street word rather than a post-comma megacity word (`york`) and pairs `around()` (cap 1000 for numbered addresses) with top-ranked street name postings so outer-borough and non-local numbered addresses are never crowded out by nearby POIs.
- **Accurate `match.level` for POI fallbacks (`#75`, `src/world.rs`):** `&match=1` now reports `level: "house"` only for matched street houses or POIs whose own `housenumber` matched a queried number, reporting `"poi"` when a fallback POI's house number did not match.
- **Overture Maps pipe stdin and HR DGU converter hardening (`scripts/fetch-registers.sh`, `.github/workflows/shards.yml`):** Fixed `fetch_overture` piping DuckDB stdout into `python3 -c` instead of overwriting stdin with a heredoc, and hardened `fetch_hr` with a bounded decompressed byte reader, LAEA inverse domain checks, and `gzip -t` verification.

### Added
- **Croatian DGU address register preset (`#74`, `scripts/fetch-registers.sh`, `.github/workflows/shards.yml`, `docs/registers.md`):** Added `fetch-registers.sh hr` (1.68M official DGU INSPIRE addresses under Otvorena dozvola RH) and wired `hr` into the weekly prebuilt shard workflow.

## 0.2.12 (2026-12-18)

Fixes `?interpolate=1` for standard address queries ending with the house number (`#72`, PR `#73`, thanks @KozinV and @lumpenop). 100% compatible with existing `v3` and `v4` shards; takes effect immediately without rebuilding.

### Fixed
- **House-number interpolation on trailing house numbers (`#72`, `#73`, `src/search.rs`):** When `interpolate=1` is explicitly requested, a trailing house number (e.g. `Новосибирск, ул. Ленина, 14` or `Wien, Musterstraße 47`) is no longer treated as still being typed (`typing = false` in both scoring and `explain_hit` debug output), allowing linear interpolation between bracketing house numbers to fire while leaving default (`interpolate=0`) autocomplete prefix matching unchanged.

## 0.2.11 (2026-12-18)

Closes the two matching gaps identified in the 50,000-address Europe benchmark (`#70`, thanks @bator), adds Overture Maps open-licensed address registers for `PT`, `IT`, `ES`, and `FI` to the weekly prebuilt shard workflow (`#71`, thanks @bator), and makes register ingestion resilient to stray non-UTF-8 bytes in upstream government CSV files. 100% compatible with existing `v3` and `v4` shards; all search fixes take effect immediately without rebuilding.

### Fixed
- **Latvian house numbers with block suffixes (`#70`, `src/text.rs`):** `parse_for` now attaches block/building suffixes immediately following a house number (`11 k-56`, `20 k-8`, `8 k-34`, `11A k-2`, Cyrillic `к-2`, and spaced `11 k 56` / `11 k. 56`) onto the normalized house number (`11k56`), capped at 1-3 digits so 4- and 5-digit country-prefixed postcodes (`A-1010`, `D-10117`) are never consumed. Prevents POIs such as `Circle K` or shorter `k-` blocks from beating the exact address.
- **Danish street-name prefix abbreviations (`#70`, `src/text.rs`, `src/search.rs`, `src/world.rs`):** Expanded `directional_alts` at query time for Danish (`DA`) street prefixes (`Gl.`/`Gml.` <-> `Gammel`/`Gamle`, `Hf.` <-> `Haveforeningen`/`Haveforening`, `Sct.`/`Skt.` <-> `Sankt`, `Chr.` <-> `Christian`/`Christians`, `Dr.` <-> `Doktor`/`Dronning`/`Dronningens`, `Nr.` <-> `Nørre`, `Sdr.` <-> `Sønder`/`Søndre`, `Kgs.` <-> `Kongens`, `Ll.` <-> `Lille`, `St.` <-> `Store`/`Sankt`, `Bgm.`/`Borgm.` <-> `Borgmester`, `Prof.` <-> `Professor`, `Kgl.` <-> `Kongelig`/`Kongelige`, `Kapt.` <-> `Kaptajn`, `Fr.` -> `Frederik`/`Frederiks`) alongside the literal token so existing shards work without rebuilding.
- **Resilient register line decoding (`src/register.rs`, `src/register_at.rs`, `scripts/fetch-registers.sh`):** Register CSV/NDJSON/BEV readers now decode lines via a zero-allocation UTF-8 fast path with Windows-1252/Latin-1 fallback for stray non-UTF-8 bytes (such as occasional upstream bytes in France BAN `adresses-france.csv.gz`), and `fetch-registers.sh` verifies FR gzip integrity with `gzip -t`.

### Changed
- **Overture Maps open registers in weekly prebuilt shards (`#71`, `scripts/fetch-registers.sh`, `.github/workflows/shards.yml`, `docs/registers.md`):** `fetch_overture` now filters out proprietary-licensed sources (`LicenseRef-Proprietary`) in DuckDB SQL, uses DuckDB 2.x compatible `CREATE SECRET` and `lambda` syntax, and demultiplexes into per-country `<cc>.ndjson.zst` files in a single S3 scan so `--register-dir` reads each file once. The weekly `Prebuilt Shards` workflow now enriches `PT`, `IT`, `ES`, and `FI` with Overture Maps open-licensed (`CC BY 4.0`) addresses using a SHA256-pinned DuckDB CLI.

## 0.2.10 (2026-12-17)

Fixes candidate crowding and multi-shard routing for cityless street queries (such as `Bahnhofstraße 1` or `Kirchstraße 1`), preventing high-importance POIs, tiny hamlets, or numeric tokens from crowding out real numbered streets. 100% compatible with existing `v3` and `v4` shards; takes effect immediately without rebuilding.

### Fixed
- **Deep street & house-number candidate scanning (`src/search.rs`):** When scanning postings for ultra-common street names (with or without house numbers), continues past the top-40 unfiltered postings (and past the 1,500-entry `walk_names` cutoff) until enough actual numbered streets are collected, preventing stations, churches, and other POIs on that street from crowding out real addresses.
- **Multi-shard routing for cityless street queries (`src/world.rs`):** Tracks whether `world.idx` hits contain a real settlement (`kind == 0`, `imp >= 0.25`) vs. only a tiny hamlet/POI and distinguishes postcode-routed queries, preventing noisy single-word hamlets or numeric tokens from hijacking shard routing.

## 0.2.9 (2026-12-17)

Fixes postcode inheritance and multi-postcode splitting in `tachyon build` for official address registers that omit a postcode column (such as German state ALKIS registers for BW and NW). Register sources that supply their own postcodes (AT BEV, CH GWR, FR BAN, BE BeST, LU, CZ, etc.) remain unchanged. Shards previously built with postcode-less registers should be rebuilt to populate postcodes.

### Fixed
- **Postcode inheritance & multi-postcode splitting for postcode-less registers (`src/build.rs`):**
  - Tracked register streets created without a postcode (`Draft.reg_no_pc`) so they inherit postcodes from merged OSM street ways in `Merge::apply`, adopt the majority postcode from OSM houses in `attach_houses` (`pc_tally`), and split cleanly across multiple postcodes along long streets (`diff_pc` with deduplication via `taken`).
  - Added a deterministic spatial fallback (500 m grid, same city within 2 km or immediate neighbour within 500 m) for pure register streets that match neither an OSM street way nor any OSM house, working identically for both Photon-dump and raw `.osm.pbf` builds.

### Verification
- **Tests & Clippy:** `161/161` tests passing (`76` lib + `1` main + `11` multicountry + `69` roundtrip + `4` value_filters, including `register_without_postcode_inherits_and_splits_osm_postcodes` with byte-reproducibility verification), `cargo clippy --all-targets --all-features --offline --locked -- -D warnings` and `cargo fmt --all -- --check` clean.

## 0.2.8 (2026-12-17)

Fixes the `v0.2.6` full-address and postcode-town ranking regression (`#69`, thanks @PHPGangsta) where a bare city could outrank an exact or neighbouring-postcode street on `v0.2.4+` shards when the country name followed the town, and fixes houseless/unmapped-number street ranking when an address adds a metropolitan prefix to a suburb (`<street>, <postcode> <metro>-<suburb>`). 100% compatible with existing `v3` and `v4` shards; takes effect immediately without rebuilding.

### Fixed
- **Full-address and postcode-town ranking regression (`#69`, `src/search.rs`):** Restricted `town_matches_pc` (and matching `explain_hit` logic) to queries where every word matched cleanly (`unmatched == 0`, `partial.is_none()`, `nums.len() == 1`, clean name match) and skipped `pc_towns` collection whenever `nums.len() >= 2` or inside `without_words`. Restores exact streets (`Theaterplatz, 01067 Dresden, Deutschland`, `Masurenallee 16-20, 14057 Berlin, Deutschland`), neighbouring-postcode streets (`Hermesallee, 30521 Hannover, Deutschland`, `Barfüsserplatz, 4000 Basel, Schweiz`), and `<postcode> <town>, <country>` (`55411 Bingen am Rhein, Deutschland`) while keeping `#61` (`place=postcode`) and `#62` (`6330 Ch` / `7000 Chu`) intact.
- **Exact street + postcode + town ranking with extra metro prefix (`src/search.rs`):** Kept exact full street matches (`cov >= 0.99`, exact postcode, matching town, `unmatched == 1`) ahead of higher-importance stations/POIs that missed the street name itself when no exact house number matched, and gated the multi-word exact-name bonus (`+0.7`) on `partial.is_none()` so `without_words` cannot inflate a POI after dropping the queried street name.

### Verification
- **Tests & Clippy:** `160/160` tests passing (`76` lib + `1` main + `11` multicountry + `68` roundtrip + `4` value_filters), `cargo clippy --all-targets --all-features --offline --locked -- -D warnings` and `cargo fmt --all -- --check` clean.
- **Sealed accuracy (20,292 queries):** Zero regressions (`AT 4,886/5,216` MRR `0.9493`, `DE 4,846/5,210` MRR `0.9410`, `GR 4,303/4,575` MRR `0.9565`, `JP 4,901/5,291` MRR `0.9406`).

## 0.2.7 (2026-12-17)

Adds Czech evidence number (`ev.148` / `148`) matching (`#65`, thanks @bator), Slovak and Czech orientation number (`1081/10` -> `10`) matching (`#66` / `#67`, thanks @nodrock), relaxed multi-shard routing and Lithuanian ordinal street fixes (`#64`, thanks @bator), streaming register ingestion with zero-DOM GeoJSON/NDJSON parsing (`src/register.rs`, `src/build.rs`), and a comprehensive security, correctness, and hardening sweep across search, format decoding, FFI, HTTP server, batch/CLI, builder, scripts, and CI. 100% compatible with existing `v3` and `v4` shards; all search, routing, and server improvements take effect immediately without rebuilding.

### Added
- **Czech evidence numbers (`#65`, `src/search.rs`, `src/text.rs`):** Bare digits and `ev.`-prefixed numbers (`ev.148`, `ev. 7`, `148`) now match Czech `cislo evidencni` house numbers while ranking below exact regular houses on the queried street.
- **Slovak and Czech orientation numbers (`#66`, `#67`, `src/search.rs`):** Searches for the street-facing orientation number after the slash (`Hálova 10, Bratislava` -> `1081/10`) now resolve for both street houses and POIs in `sk` and `cz`, skipping 5-digit postcodes and keeping bare exact house numbers (`7`) ranked ahead of `3/7`.
- **Streaming register builder & zero-DOM NDJSON (`src/register.rs`, `src/build.rs`, `src/main.rs`):** `register::read_into` now streams address register rows directly into `Builder::add_register_address` with interned house numbers, a 1-entry hot-street cache, multi-file street merging per country, and typed borrowed GeoJSON/NDJSON deserialization instead of `serde_json::Value` trees.

### Fixed
- **Relaxed routing, sub-postcode house ranking, and ordinal streets (`#64`, `src/world.rs`, `src/search.rs`, `src/text.rs`):**
  - Added bounded Bloom + postcode relaxed shard routing (`guess_relaxed`) when strict all-word routing misses (e.g. Lithuanian inflected town names like `Pabiržio` for `Pabiržis` in >16-shard deployments) without waking cold shard dictionaries.
  - Preserved hyphenated ordinal street words (`3-ioji`, `1-asis`, `5-th`, `3-я`) in `out.text`, softened same-region numeric sub-postcode mismatches via a dedicated flag (preventing UK/NL/CA/PT outward-only or leading-zero postcodes from outscoring exact postcodes), and added standalone hyphenated country-prefixed postcodes (`PL-00-001`, `PT-1000-001`).
- **Search, text, routing, and memo hardening (`src/search.rs`, `src/text.rs`, `src/world.rs`, `src/memo.rs`):**
  - Eliminated punctuation-only 220-shard fanout (`---` -> `59 us`), fixed `without_words` pre-intersection and `admin_qual_mask` ordering, added multilingual `BE`/`CH`/`LU`/`CA` query-time abbreviation bridges (`Pl. Flagey, Bruxelles`), fixed Uzbek/Thai/Persian tables and `U+FE0F` folding, made `normalize_numbers` O(N), guarded `lon.clamp` and `shards_near` against non-finite/inverted bounds, aligned `search_view` with `postcode_country`/`bbox`, added randomized `SeededFx` in `Memo`/`Answers`, and removed the `"\u{0}"` sentinel in `Answers`.
- **Binary format, SIMD, and C-ABI FFI safety (`src/format.rs`, `src/scan.rs`, `src/ffi.rs`, `include/tachyon.h`):**
  - Closed all crafted-shard panic and unbounded-loop paths across `DictBlocks`, `StrBlocks`, `PostOff`, `PostData`, `NumData`, `AdmOff`, `ClsOff`, `AdmWords`, `PfxIds`, `EntHotOff`, `Phon`, `get_slow`, and `covers(NaN)`. Sealed `cast<T>` with `unsafe trait Pod`.
  - Added saturating `maxd32`/`maxp32` and `#[target_feature(enable = "neon")]` in `scan.rs`.
  - Serialized `tachyon_reload` with a mutex, dropped old `World` outside the write lock, failed closed on invalid UTF-8 and malformed `bbox`, and wrapped `tachyon_string_free`/`tachyon_close` in `catch_unwind`.
- **HTTP server, reload, batch CSV, CLI, and load generator (`src/serve.rs`, `src/batch.rs`, `src/main.rs`, `src/load.rs`):**
  - Enforced cumulative Slowloris read/write deadlines with a zero-syscall buffered fast path (`ConnReader` + lazy `DeadlineWriter`), strict RFC 9112 request/header framing, `bad_geo_params` on `/search`, `/batch` concurrency/budget/radius caps, strict `--cors-origin` validation, atomic `io_mode_active()`, TOCTOU-free `world_fingerprint()`, and exponential backoff on failed hot reloads.
  - Propagated worker panics and bounded RFC-4180 multi-line CSV parsing in `batch.rs`; rejected invalid CLI flag values in `main.rs`; added strict framing and timeouts in `load.rs`.
- **Builder, PBF, dumps, registers, scripts, and CI (`src/build.rs`, `src/osm.rs`, `src/dump.rs`, `src/txt.rs`, `src/register_at.rs`, `src/value_filter.rs`, `scripts/`, `.github/`, `compose.yml`, `README.md`, `docs/pipeline.md`):**
  - Fixed integer overflow, char-boundary truncation, `pzstd` skippable-frame detection, `zstd` window caps, `MAX_FRAME` / 1 MB line limits, BOM handling before quoted CSV headers, whole-word street-type suffixes (`First St`, `Oxford Rd`), and Null Island `(0,0)` rejection.
  - Hardened `scripts/fetch-registers.sh`, `scripts/pull-shards.sh`, `scripts/install.sh`, `compose.yml`, and GitHub Actions workflows (safe zip extraction, digest validation, `persist-credentials: false`, FFI + shell syntax checks in CI, Docker Dependabot).

### Verification
- **Tests, Clippy & FFI:** `159/159` tests passing (`76` lib + `1` main + `10` multicountry + `68` roundtrip + `4` value_filters), `cargo clippy --all-targets --all-features --offline --locked -- -D warnings`, `cargo fmt --all -- --check`, FFI `cdylib`+`staticlib` build, and `sh -n`/`bash -n` on all scripts clean.
- **Sealed accuracy (20,292 queries):** Zero regressions (`AT 4,886/5,216`, `DE 4,846/5,210`, `GR 4,303/4,575`, `JP 4,901/5,291`).
- **A/B throughput & latency (`4` workers, `8` clients, `--answer-cache-mb 0`):** `/health` `673.6k -> 702.6k req/s` (`+4.3%`), single-shard `de.idx` `12.86k -> 12.74k req/s` (p50 `0.51 ms`), 220-shard `world` `7.34k -> 7.15k req/s` (p50 `0.89 ms`).

## 0.2.6 (2026-12-17)

Fixes `<postcode> <town-prefix>` autocomplete ranking on rebuilt shards (`#62`, thanks @heldchen) and fixes four forward-search edge cases with extra tokens and cross-border postcode routing (`#63`, thanks @bator): European postal country prefixes (`LT-19201`, `LV-3120`, `L-8224`, `D-10115`, `A-1010`, `CH-8001`), trailing administrative settlement qualifiers (`Rakvere linn`, `Narva linn`, `Schöppenstedt, Stadt`, `Gelvonų mstl.`), leading district numbers before Hungarian streets (`XIII, 13 Klapka utca 4, 1134 Budapest`, `III, 03 Monostori út 29, 1031 Budapest`), and cross-border postcode + exact-town shard routing (`Rue de Rome 16, 8224 Mamer`, `Rue du Château 54, 6922 Berg`). 100% compatible with existing `v3` and `v4` shards; all search and routing improvements take effect immediately without rebuilding.

### Fixed
- **`<postcode> <town-prefix>` town autocomplete ranking (`#62`, `src/search.rs`):** Collects `(city/district, state)` string IDs owned by each queried postcode (from `place=postcode` entries on all shards and `\x1f<pc>` postings on `v0.2.4+` shards), ensures matching towns stay in `near` even on common 2-letter prefixes, and scores matching `place=city`/`town`/`village`/`suburb` entries without an explicit `postcode` field as `exact_pc` (`+1.5`). Restores `Cham` (`6330 Ch` / `6330 Cha`) and `Chur` (`7000 Ch` / `7000 Chu`) to rank `#1` ahead of same-named stations while keeping completed `<postcode> <town>` (`6330 Cham`, `7000 Chur`, `13599 Berlin`) at `#1 place=postcode` / `#2 town` (`#61`) and keeping explicit station/street queries (`7000 Chur Bahnhof`, `6330 Bahnhofstrasse`) untouched.
- **European postal country prefixes (`#63`, `src/text.rs`, `src/search.rs`, `src/build.rs`, `src/world.rs`):** Strips known European ISO-2 and 1-letter UPU postal country prefixes (`LT-19201`, `LV-3120`, `L-8224`, `D-10115`, `A-1010`, `CH-8001`, `PL-00-001`, `PT-1000-001`, etc., gated to real country digit lengths so route numbers like `A-1`, `B-12`, `D-100`, `I-95` stay untouched) during query parsing, stored `postcode` normalisation (so OSM `LV-3120` matches both `LV-3120` and `3120`), and direct country-shard routing in `postcode_country`.
- **Trailing administrative settlement qualifiers (`#63`, `src/text.rs`, `src/search.rs`, `src/world.rs`):** Added language-gated `is_admin_qualifier` (covering `ET` `linn`/`vald`/`alevik`, `DE` `stadt`/`gemeinde`/`markt`, `LT` `mstl`/`miestelis`/`kaimas`, `LV` `novads`/`pagasts`, plus `PL`, `CS`, `SK`, `HU`, `FR`, `NL`, `IT`, `ES`, `PT`, `SV`, `NO`, `DA`, `FI`, `YU`, `RO`). When a multi-word address (`nt >= 3`, position `>= 2`, trailing or post-comma) already matches a distinctive town in `adm`, an unmatched qualifier softens cleanly instead of incurring `-2.0` and never grants a spurious `place_hits` bonus to unrelated towns (`Lembitu tänav 2, Rakvere linn`, `Rüütli tänav 2, Narva linn`, `Steinweg 16, Schöppenstedt, Stadt`).
- **Leading district numbers before streets (`#63`, `src/text.rs`):** Strips a leading `<roman I..XXIII>[,/.] <matching arabic 1..23>` district pair or leading zero-padded district (`01..09`) at the start of a query when the rest already contains street text and its own house number (`XIII, 13 Klapka utca 4, 1134 Budapest` -> house `4`; `III, 03 Monostori út 29, 1031 Budapest` -> house `29`), leaving queries like `Louis XIII, 13` untouched.
- **Cross-border postcode + exact-town routing (`#63`, `src/world.rs`):** `World::guess` now uses parsed text (skipping country-prefixed postcodes and trailing admin qualifiers) and sorts matching shards by `(pc_match, exact_last, rank)` so smaller countries owning the exact postcode and town are never crowded out by larger neighbours with prefix-only matches. `World::search_traced` now supplements `named()`/`world.idx` via `guess()` whenever initial shards return no full match or a postcode mismatch (`Rue de Rome 16, 8224 Mamer` and `Rue du Château 54, 6922 Berg` now resolve directly to Luxembourg `#1` with zero overhead on normal hits).

### Verification
- **Tests & Clippy:** `151/151` tests passing (`74` lib + `5` multicountry + `68` roundtrip + `4` value_filters, including dedicated regression tests for `#62` and `#63`), `cargo clippy --all-targets --offline --locked -- -D warnings` and `cargo fmt --check` clean.
- **Issue `#62` (live `v0.2.4` `CH/LI` shards, with and without Swiss bbox):** `6330 Ch` / `6330 Cha` -> `#1 Cham` (`place=town`, was `#37`/`#32`), `7000 Ch` / `7000 Chu` -> `#1 Chur` (`place=town`, was `#9`/`#5`), `6330 Cham` / `7000 Chur` -> `#1 postcode` / `#2 town`, `1660 Ch` -> `#1 Château-d'Oex`, guards (`7000 Chur Bahnhof`, `6330 Bahnhofstrasse`) `#1`.
- **Issue `#63` (live 220-shard planet):** All `15/15` reported queries rank `#1` with exact house numbers (`Vilniaus g. 7`, `Magūnų g. 16`, `Pils iela 5B`, `Lembitu 2, Rakvere`, `Rüütli 2, Narva`, `Steinweg 16, Schöppenstedt`, `Klapka utca 4`, `Monostori út 29`, `Rue de Rome 16, 8224 Mamer, LU`, `Rue du Château 54, 6922 Berg, LU`).
- **Sealed accuracy (20,292 queries):** Zero regressions vs `v0.2.4` (`AT 4,886/5,216` MRR `0.9493`, `DE 4,846/5,210` MRR `0.9410`, `GR 4,303/4,575` MRR `0.9565`, `JP 4,901/5,291` MRR `0.9406`).

## 0.2.5 — 2026-12-17

- Add slice bounds assertions to `scan::typo` and `scan::prefix` before entering SIMD `unsafe` paths.
- Enforce cumulative request body-read deadline in `POST /batch` and remove `shell=True` in benchmark runner.
- Harden CI workflows (`timeout-minutes`, `rustfmt --check`, least-privilege permissions) and add Dockerfile `HEALTHCHECK`.

## 0.2.4 (2026-12-16)

Fixes `<postcode> <town>` and abbreviated town postcode ranking (`#61`, thanks @PHPGangsta), adds a backwards-compatible postcode posting index with shared-postcode rural commune rescue (`#60`, thanks @Danferno), adds Nominatim-compatible `/search` and `/reverse?format=jsonv2`, structured `/api` parameters, multi-country `countrycodes` filtering, opt-in `?match=1` metadata, and a self-hoster Overture Maps helper in `scripts/fetch-registers.sh`. 100% compatible with existing `v3` and `v4` shards; search improvements and `#61` ranking take effect immediately without rebuilding, and the postcode index activates automatically on freshly built shards.

### Added
- **Nominatim-compatible `/search` and `/reverse?format=jsonv2` (`src/serve.rs`, `src/world.rs`, `README.md`):** Added `GET /search` (`/search.php`) supporting `format=jsonv2|json|geojson`, free-text `q` or structured parameters (`street`, `postalcode`, `city`, `county`, `state`, `country`), `countrycodes`, `viewbox` + `bounded=1`, `accept-language`, and `addressdetails=0|1`, plus `format=jsonv2|json` on `GET /reverse` (`/reverse.php`). Default Photon GeoJSON responses on `/api` and `/reverse` remain byte-identical.
- **Structured `/api`, multi-country `countrycodes`, and opt-in `?match=1` (`src/serve.rs`, `src/world.rs`, `src/search.rs`):** `GET /api` now accepts structured address parameters when `q` is omitted, supports comma-separated ISO-2 `countrycodes` (up to 16 codes, routing directly to matching country shards and rejecting invalid codes with `400`), and exposes opt-in match metadata via `?match=1` (`level`, `interpolated`, `exact_postcode`, `score`).
- **Backwards-compatible postcode posting index (`#60`, `src/build.rs`, `src/search.rs`):** `build` now indexes each entry's normalized postcode (`3..=16` chars) as a synthetic dictionary token (`\x1f<postcode>`, skipped in prefix and Bloom prefix tables) with zero binary format change (`+1.33 %` shard size on AT, `0 %` latency regression). At query time, postcode postings intersect cleanly with street words without touching existing shards that lack the token.
- **Self-hoster Overture Maps helper (`scripts/fetch-registers.sh`, `docs/registers.md`):** Added an opt-in `overture:CC[,CC...]` preset (strict `^[A-Z]{2}(,[A-Z]{2})*$` country-code validation, using local `duckdb` + `zstd`) for self-hosters who want to pull open Overture address extracts into `--register-dir`.

### Fixed
- **`<postcode> <town>` and abbreviated town postcode ranking (`#61`, `src/search.rs`):** Exact `place=postcode` features whose `adm` context matches the query town now rank above bare city centres, namesake towns in other postcodes/countries, and incidental POIs, including abbreviated feed inputs such as `67434 NEUSTADT A. D. W, Deutschland` (zero-alloc bitmask matching for 1-letter town initials), while street/POI queries like `13599 Berlin BMW` and `1010 Wien Stephansplatz 1` remain unaffected. Takes effect immediately on existing shards without rebuilding.
- **Shared-postcode rural commune rescue (`#60`, `src/search.rs`):** When a query carries an exact postcode, an exact street match, and an exact house number alongside a neighbouring commune name that shares the same postcode (common in French rural postcodes), Tachyon now rescues the exact house match instead of dropping it behind the wrong commune's centre or a street-only fallback.

### Verification
- **Tests & Clippy:** `139/139` tests passing (`64` lib + `3` multicountry + `68` roundtrip + `4` value_filters), `cargo clippy --all-targets --offline --locked -- -D warnings` clean, `bash -n scripts/fetch-registers.sh` clean.
- **Issue `#61` live planet check (`idx-v4/world`, 220 shards):** All reported queries (`13599`, `13599 Berlin`, `13599 Berlin, Deutschland`, `13469 Berlin`, `60489 Frankfurt am Main`, `21683 Stade`, `67434`, `67434 NEUSTADT A. D. W, Deutschland`, `1010 Wien`) rank `#1`; street/POI guards (`13599 Berlin BMW`, `1010 Wien Stephansplatz`, `1010 Wien Stephansplatz 1`) rank `#1`.
- **Issue `#60` France benchmark (`536` queries with house numbers):** `v0.2.1` OSM-only `40/536` (`7.5 %`) -> `v0.2.3` + FR BAN `311/536` (`58.0 %`) -> `v0.2.4` + FR BAN `383/536` (`71.5 %`, `381` exact, `9.6x` improvement, `1.47 ms/q` vs `1.84 ms/q`).
- **Sealed accuracy & latency (`idx-v4/world`, 20,292 queries):** `AT 4,886/5,216` (`93.67 %`), `DE 4,846/5,210` (`93.01 %`), `GR 4,303/4,575` (`94.05 %`), `JP 4,901/5,291` (`92.63 %`); cold p50 `0.1 ms` / p95 `0.7 ms` (0 % A/B latency regression across `OLD+OLD`, `NEW+OLD`, `NEW+NEW`).

## 0.2.3 (2026-12-16)

Improves French address matching (`#60`, thanks @Danferno) by completing French AFNOR NF Z 10-011 postal street abbreviations and fixing duplicate-number street names, adds native support for Belgium (BOSA BeST), Luxembourg (ACT BD-Adresses), and Czechia (CUZK RUIAN) address registers, and expands the weekly prebuilt shards pipeline to automatically enrich `at`, `be`, `ch`, `cz`, `fr`, and `lu` with official open national address registers (~40M authoritative addresses alongside OpenStreetMap). 100% compatible with existing `v3` and `v4` shards.

### Added
- **Six official open national address registers in prebuilt shards (`.github/workflows/shards.yml`, `scripts/fetch-registers.sh`, `docs/registers.md`):** Weekly `Prebuilt Shards` builds now fetch and merge official open registers via `--register-dir` for Austria (BEV, CC BY 4.0), Belgium (BOSA BeST Flanders/Wallonia/Brussels, Open Data / CC0), Switzerland (swisstopo, Open Data), Czechia (CUZK RUIAN, Open Data), France (IGN/Etalab BAN, 26.1M addresses, Licence Ouverte 2.0), and Luxembourg (ACT BD-Adresses, CC0), with full per-country attribution in `ATTRIBUTION.txt` and fixed BEV archive URL in `scripts/fetch-registers.sh`.
- **Native BE, LU, and CZ register schema support (`src/register.rs`):** Added trilingual (`streetname_nl`/`fr`/`de`) Belgian BOSA BeST parsing with status filtering (`proposed`/`archived`) and apartment box deduplication, Luxembourg ACT BD-Adresses (`rue`, `localite`, `lon_wgs84`/`lat_wgs84`) parsing, Unicode `.to_lowercase()` header detection for Czech/Danish/German CSV headers, and Czech RUIAN `Cislo domovni` + `Cislo orientacni` + rural village fallback support.

### Fixed
- **French AFNOR NF Z 10-011 postal street abbreviations (`#60`, `src/text.rs`):** Expanded query-time French postal street abbreviations in `directional_alt` (`r -> rue`, `che -> chemin`, `pas -> passage`, `lot -> lotissement`, `ham -> hameau`, `mte -> montee`, `tra -> traverse`, `qua`/`quar -> quartier`, `dom -> domaine`, `ven -> venelle`, `fbg -> faubourg`, `sen -> sentier`, `vla -> villa`, `vge -> village`, `car -> carrefour`) alongside literal tokens so queries like `r saint dominique 145 75007 paris`, `che de la bruyere 77`, and `ham du pont blanc 19` match without rebuilding shards and without breaking literal words.
- **Streets whose name contains the same number as the house number (`#60`, `src/search.rs`):** Fixed `num_named` bitmask matching so a single number token inside a street name (for example `3` in `Avenue du 3 Septembre 3`) consumes only one matching occurrence in `nums` instead of consuming all duplicates, allowing the remaining occurrence to match the house number.

### Verification
- **Tests & Clippy:** `136/136` tests passing (`64` lib + `68` roundtrip + `4` value_filters, including `parses_be_lu_and_cz_national_schemas` and `french_afnor_abbreviations_and_street_number_matching_house_number`), `cargo clippy --all-targets --offline --locked -- -D warnings` clean, `bash -n scripts/fetch-registers.sh` clean.
- **Issue `#60` France benchmark (`536` queries with house numbers):** `v0.2.1` OSM-only `40/536` (`7.5 %`) -> `v0.2.3` OSM-only `78/536` (`14.6 %`) -> `v0.2.3` + FR BAN `311/536` (`58.0 %`, `7.8x` improvement on the failing set).
- **Sealed accuracy (`idx-v4/world`, 20,292 queries):** Zero regressions (`AT 4,887/5,216`, `DE 4,846/5,210`, `GR 4,303/4,575` [+1], `JP 4,901/5,291`).

## 0.2.2 (2026-12-16)

Adds build-time value filtering (`#56`, thanks @heldchen), fixes Windows `mmap` builds (`#54`, thanks @weiserhase), fixes Japanese prefecture address ranking (`without_words` merge), fixes French postal street abbreviations and adjacent sub-postcode house ranking (`#59`, thanks @Danferno), and updates README, `docs/benchmark.md`, and reproducible Typst graphics (`#52`, `#53`, thanks @weiserhase) with full `v4 rev 2` planet benchmarks. 100% compatible with existing `v3` and `v4` shards; search improvements take effect immediately without rebuilding.

### Added
- **Build-time value allowlists and exclusion lists (`#55`, `#56`, `src/value_filter.rs`, `src/main.rs`, `docs/pipeline.md`, thanks @heldchen):** Repeatable `--allow-values <cc>:<key>:<value>:<field>=<file>` and `--exclude-values <cc>:<key>:<value>:<field>=<file>` options across `--dump`, `--pbf`, and `--txt` (including `--world`), supporting `name`, `postcode`, `city`, and `street` with exact string matching, allowlist union, exclude precedence, and per-scope atomic counters (zero overhead when unused).

### Fixed
- **French postal street abbreviations (`#59`, `src/text.rs`):** Expand French postal/AFNOR street abbreviations (`all -> allee`, `sq -> square`, `res -> residence`, `pass -> passage`, `crs -> cours`, `prom -> promenade`, `esp -> esplanade`, `rle -> ruelle`, `sent -> sentier`) at query time alongside literal tokens so queries like `all du merisier 88 93600 aulnay sous bois france` resolve directly to the house without rebuilding shards and without breaking literal words (such as English `All Saints` on bilingual `ca` shards).
- **Adjacent sub-postcode house ranking inside the same town (`#59`, `src/search.rs`):** When a street crosses a sub-postcode line inside the same municipality (such as Belgian `4802 Heusy` vs `4800 Verviers, Heusy`), an exact house number on a non-typo street whose town matched `adm_near` and whose postcode shares the same `len - 1` prefix (`480x`) now softens the adjacent-sector penalty (`-0.8 -> -0.1`) so the exact house beats a houseless street segment in the neighbouring sub-postcode, while exact postcode + house still wins clearly and non-adjacent postcodes stay untouched.
- **CJK prefecture addresses no longer overwritten by `without_words` (`4a349d8`, `src/search.rs`):** Merge `without_words` fallback hits with primary `run()` hits instead of discarding stronger matches, and skip redundant fallback runs on CJK n-gram queries when primary search already produced hits (lifting sealed Japan `address/with prefecture` back from `25/99` to `96/99` and overall Japan sealed accuracy to `92.6 %`).
- **Windows build fix (`#54`, `src/format.rs`, thanks @weiserhase):** Gate `memmap2::Advice::WillNeed` behind `#[cfg(unix)]` so Windows builds succeed cleanly.

### Docs & Dependencies
- **Format `v4` benchmarks & Typst graphics (`#52`, `#53`, `README.md`, `docs/benchmark.md`, `docs/img/src/`):** Added reproducible Typst/CeTZ diagram sources (`figures.toml`, `scripts/render-graphics.py`) and updated all figures with full `v4 rev 2` planet benchmarks (`9.51 GiB` / `9.6x` smaller than Photon, `3,625 req/s` on 8 GB RAM, `757 req/s` on 2 GB RAM, `0.69 ms` p50 at 1,000 req/s, `3.0 s` 8 GB cold start ready, 20,292 sealed queries: AT `93.7 %`, DE `93.0 %`, GR `94.0 %`, JP `92.6 %`).
- **Dependencies & CI (`#57`, `#58`):** Updated `zstd` to `0.14.5` (`zstd-safe 8.4.0`) and bumped SHA-pinned GitHub Actions (`codeql-action` `v4.39.6`, `upload-artifact` `v7.0.2`, `download-artifact` `v8.0.2`).

### Verification
- **Tests & Clippy:** `134/134` tests passing (`63` lib + `67` roundtrip + `4` value_filters, including `cjk_prefecture_address_not_overwritten_by_without_words` and `french_postal_abbr_and_adjacent_subpostcode_house_ranking`), `cargo clippy --all-targets --all-features --locked -- -D warnings` clean.
- **Sealed accuracy (`idx-v4/world`, 20,292 queries):** Zero regressions (`AT 4,887/5,216` MRR `0.9494`, `DE 4,846/5,210` MRR `0.9410`, `GR 4,302/4,575` MRR `0.9563`, `JP 4,901/5,291` MRR `0.9406`).

## 0.2.1 (2026-12-13)

Improves POI and landmark ranking for long prefixes, multilingual/Wikidata landmarks, and same-name accessories (`#51`, thanks @weiserhase). 100% compatible with existing `v3` and `v4` shards; search-side improvements take effect immediately and build-side `landmark_importance` applies on the next shard build.

### Improved
- **Long-prefix POI scoring (`#51`, `src/search.rs`):** Prefixes of 10+ typed characters now score close to an exact word (staying below `0.999`), blended smoothly from 5 characters so well-known POIs are not outranked by shorter namesakes during autocomplete.
- **Landmark importance floor (`#51`, `src/build.rs`, `src/dump.rs`, `src/osm.rs`):** POIs with 3+ distinct translated `name:xx` tags receive an importance floor of `0.21..=0.30` (and `>= 0.11` with `wikidata`), staying below the `0.38` world-shard cut-off.
- **Accessory deprioritization & 400 m representative upgrade (`#51`, `src/category.rs`, `src/format.rs`, `src/search.rs`):** Added `category::tier` (cached lazily per shard via `OnceLock<Vec<i8>>`). Stops, platforms, information boards, parking, benches, ATMs, and `emergency=*` accessories lose `0.2` unless the query names that category or uses an `osm_tag`/`layer` filter; ties sort by tier then importance; and same-name groups within 400 m led by an accessory are upgraded to a higher-tier landmark within `0.5` score, with fast early-exit when no kept hit is an accessory.

### Verification
- **Tests & Clippy:** `129/129` tests passing (`64` unit + `65` integration, including `poi_landmark_importance_long_prefix_and_accessory_replacement`), `cargo clippy --all-targets --all-features --locked -- -D warnings` clean.
- **Sealed accuracy (`idx-v3b/world`, existing `v3` shards):** `AT view-8` MRR `0.9543 -> 0.9545`, `GR view-8` `1,146 -> 1,147 / 1,232` (`half typed` `185 -> 186 / 220`, MRR `0.9495 -> 0.9503`), `DE view-8` `1,376/1,463`.
- **Interleaved A/B throughput (`DE view-8`, 6 rounds):** Neutral (`3,145.7 -> 3,137.9` RPS, p50 `0.141 -> 0.140 ms`, p99 `1.700 -> 1.678 ms`).

## 0.2.0 (2026-12-13)

Stable release of Tachyon's next-generation `v4` shard format (`rev 2`), bit-packed hot/cold entry layout, 32-bit folded typo masks, faster multi-core builds, embedded C-ABI library, compact offline profiles, 40-language street abbreviation & live-prefix support, international postcodes, opt-in house-number interpolation (`?interpolate=1`), multilingual POI categories, parallel CLI/HTTP batch geocoding, first-class `--name-langs` ranking, and universal open official address register ingestion (`--register` / `--register-dir`).

100% backwards-compatible with existing `v3` and `v4` rev-1 shards. Prebuilt GHCR OCI shards now publish as `v4` (`:v4-<cc>` and `:<cc>`) with 15-language `--name-langs` support while keeping legacy `:v3-<cc>` tags intact.

### Highlights (consolidating `v0.2.0-rc.1` through `v0.2.0-rc.4`)
- **Format `v4` (`rev 2`, `#32`, `#44`, `#47`, thanks @weiserhase):** Splits entries into bit-packed fixed-width hot rows and compact cold records, folds `DictMask` onto 32 bits (`m | m >> 32`), and removes redundant per-entry offset tables. Full planet shrinks from `10.97` to `10.20 GB` (`-7.0 %`), `de.idx` from `672.8` (`v3`) to `620.6 MB` (`v4 rev 2`), `at.idx` from `110.4` to `102.2 MB`, `gr.idx` from `47.7` to `43.9 MB`, with significantly faster forward scoring (`+22 %` from hot/cold split + further `+4-11 %` from bit-packing, `0` answer diffs).
- **Faster multi-core builds (`#48`, thanks @weiserhase):** `--threads` defaults to `available_parallelism() - 2` (fallback `4`), and a flat open-addressing builder string table with hash forwarding and zero-copy `std::mem::take` cuts full planet build time nearly in half (`1,136 -> 609 s` at 32 cores) with 100 % bit-for-bit identical output shards.
- **Compact offline profiles & embedded C-ABI (`--profile full|mobile|address`, `--state`, `--features ffi`, `include/tachyon.h`):** Shrinks regional/country shards (`de.idx` `382 MB` in `mobile` profile) and exposes a portable thread-safe C-ABI (`tachyon_open`, `tachyon_reload`, `tachyon_search`, `tachyon_reverse`, `tachyon_info`, `tachyon_string_free`, `tachyon_close`).
- **Global language, postcode, interpolation & POI upgrades:** 40-language `u64` bitmask, international postcodes (`CA`, `IE`, `BR`, `PT`, `PL`, `CZ`/`SK`/`SE`), zero-disk opt-in `?interpolate=1`, 10-language POI categories, first-class `--name-langs` / promoted `--extra-names` ranking (`#46`), and live autocomplete prefix preservation before short->long street abbreviations (`#49`).
- **Batch geocoding & official open address registers:** Multi-threaded `tachyon batch` CLI, DoS-hardened `POST /batch` endpoint, and `--register` / `--register-dir` reader supporting Overture Maps Addresses, OpenAddresses, and direct national open registers with 7 pure-Rust CRS->WGS84 transforms (`docs/registers.md`).
- **Prebuilt OCI shards (`v4`) & Docker Compose:** `.github/workflows/shards.yml` builds `v4` shards with `--name-langs es,pt,nl,pl,ru,cs,tr,sv,ar,zh,ja` (`:v4-<cc>` / `:<cc>`), and `compose.yml` prefers `:v4-<cc>` with automatic fallback to `:v3-<cc>`.

### Verification
- **Tests & Clippy:** `128/128` tests passing (`64` unit + `64` integration), `cargo clippy --all-targets --all-features --locked -- -D warnings` clean.
- **Sealed accuracy (`idx-v3b/world`):** `DE view-8` `1,376/1,463` (`half typed` `200/220`, MRR `0.9496`), `AT view-8` `1,354/1,437`, `GR view-8` `1,146/1,232`.

## 0.2.0-rc.4 (2026-12-13) - Format v4 Pre-release

Fixes live autocomplete prefix hijacking by short->long street abbreviations across all 40 languages (`#49`, zero shard rebuild required). Thanks to @heldchen for the clear Switzerland reproduction (`7000 Ch` / `6330 Ch` / `1660 Ch`).

### Fixed
- **Preserve live autocomplete prefixes before short->long street abbreviations (`#49`, `src/text.rs`, `src/search.rs`, `src/world.rs`):** When the trailing query token is still being typed (`last_text` without an explicit trailing period `.`), `text::words_query` no longer destructively rewrites short->long abbreviations (`ch -> chemin`, `str -> strasse`, `dr -> doktor`, `st -> sankt`, `ul -> ulica`, `os -> osiedle`, etc.). Instead, `expand_inner` and `World::guess` preserve `dict.prefix_range(w)` for literal prefix matches (`7000 Ch -> Chur`, `6330 Ch -> Cham`, `1660 Ch -> Château-d'Oex`, `01067 Dr -> Dresden`, `70173 St -> Stuttgart`, `18439 Str -> Stralsund`) while adding `text::short_abbr_expansion` (and custom `--street-synonyms`) alongside for non-prefix abbreviations (`Berlin Hbf -> Hauptbahnhof`, `3100 St -> Sankt Pölten`) and multi-word street kinds (`Mariahilfer Str -> Straße`). Non-last abbreviations (`Ch du Bisse`, `Novosibirsk, ul. Lenina, 12`) and explicit dots (`7000 Ch.`) expand unchanged.

### Verification
- **Tests & Clippy:** `128/128` tests passing (`64` unit + `64` integration, including `trailing_prefix_not_hijacked_by_short_street_abbreviations`), `cargo clippy --all-targets --all-features --locked -- -D warnings` clean.
- **Sealed accuracy (`idx-v3b/world`):** `DE view-8` improved `1,374 -> 1,376 / 1,463` (`half typed` `198 -> 200 / 220`, MRR `0.9482 -> 0.9496`); `AT view-8` `1,354/1,437` (`+0`); `GR view-8` `1,146/1,232` (`+0`).
- **Interleaved A/B throughput (`DE view-8`, 6 rounds):** Neutral within noise (`3,121.7 -> 3,105.0` RPS, `p99 1.670 -> 1.658 ms`, `expand -1.41 %`).

## 0.2.0-rc.3 (2026-12-13) - Format v4 Pre-release

Ships format `v4` layout revision 2 (bit-packed `EntHot` rows + 32-bit folded `DictMask`, `#47`, resolving `#32`) and faster multi-core builds with a flat open-addressing builder string table (`#48`). Full backwards compatibility with `v3` and `v4` rev-1 shards.

### Changed
- **Bit-packed `EntHot` rows and word numbers, format `v4` rev-2 (`#47`, `src/format.rs`, `src/build.rs`, `docs/format.md`):** Every hot-row field (the four word counts, class, place tuple, x, y and the two in-block offsets) and every word number now takes as many bits as the shard's largest value needs instead of whole bytes. Each field is still one load, a shift and a mask, found by position. `EntHot` on Austria: `32.70` -> `25.90` bytes per entry (`-20.8 %`), whole shard `110.4` -> `104.3 MB` (`-5.5 %`); every other section byte-identical. Planet from one dump (220 shards and `world.idx`, with the folded word masks below): `10.97` -> `10.20 GB` (`-7.0 %`), `de.idx` `662.7` -> `620.6 MB` (`-6.4 %`), `gr.idx` `47.7` -> `43.9 MB` (`-7.8 %`). Rev-1 shards (`v0.2.0-rc.1`/`rc.2`) are still read by the same code path, and `tachyon build --format 4.1` still writes them. A v4 shard now writes `Meta` last. Forward search speeds up with `0` answer diffs (`DE view-8`: `+4.27 %` RPS, `score -3.01 %`, `0/1,463` diffs; Austria 43k keystrokes: `score -11.2 %`, `0/44,756` diffs).
- **Word masks folded onto 32 bits, format `v4` rev-2 (`#47`, `src/text.rs`, `src/scan.rs`, `src/search.rs`):** `DictMask` stores `m | m >> 32` (4 bytes a word instead of 8); the query's mask is folded the same way. Strictly superset prefilter (`0` answer diffs, no expansion slowdown). Rev-1 shards keep 64-bit masks.
- **`tachyon build` reads with all cores but two by default (`#48`, `src/main.rs`, `docs/pipeline.md`):** `--threads` defaulted to `4`, leaving large machines mostly idle. Now defaults to `available_parallelism() - 2` (fallback `4`, `--threads` overrides and rejects `0`).
- **Builder string table (`#48`, `src/build.rs`):** Reading threads hand each text's hash over with the batch, the builder moves new `Box<str>` values in with `std::mem::take`, and lookup uses a flat open-addressing array with 32-bit hash tags and x86_64 prefetch. Output shards are bit-for-bit byte-identical across thread counts (`de.idx` build `70.7 -> 55.9 s` at 8 threads; planet `1,136 -> 609 s` at 32 threads).

### Verification
- **Tests & Clippy:** `127/127` tests passing (`64` unit + `63` integration), `cargo clippy --all-targets --all-features --locked -- -D warnings` clean.
- **Byte-identity & 0-diff checks:** `de.idx` (`662,745,440 B`) and `gr.idx` (`47,670,738 B`) 100 % SHA256-identical across `#48` thread counts; `0` answer diffs across `DE view-8`, `GR view-8`, `GR reverse-8`, `v4` rev-1 compatibility, and `v3` world shards (`AT`, `DE`, `GR`).

## 0.2.0-rc.2 (2026-12-12) - Format v4 Pre-release

Adds first-class ranking weight for `--name-langs` and promoted `--extra-names` (`#46`) plus universal open official address register ingestion (`--register` / `--register-dir`, 7 pure-Rust CRS projections, Overture Maps & OpenAddresses).

### Added & Fixed
- **First-class ranking weight for `--name-langs` and promoted `--extra-names` (`#46`):** Custom `--name-langs` codes (`Meta.name_langs`, 4-bit slots `4..=14`, overflow `15`) and 4-column `--extra-names` rows with `field` = `name`/`primary`/`name:<xx>` now receive primary-class ranking weight via a single `Shard::for_each_lang_name` scan, localized `?lang=<xx>` display names, and `"name:<xx>"` diagnostics in `&debug=1`.
- **Universal official open address registers (`--register`, `--register-dir`, `src/register.rs`, `docs/registers.md`, `scripts/fetch-registers.sh`):** Auto-detects Overture Maps Addresses (475M+ official addresses, 50+ countries), OpenAddresses, and direct national registers (AT BEV, FR BAN, CH swisstopo, NL BAG, DE state Hauskoordinaten, DK DAR, NO Kartverket, US NAD, CA StatCan, AU G-NAF, NZ LINZ, CZ RUIAN, PL PRG) with 7 pure-Rust CRS -> WGS84 transforms (MGI, LV95, RD New, Lambert-93, ETRS89 UTM 31N-35N, PUWG 1992, S-JTSK) and transparent `.gz`/`.zst` streaming.

### Verification
- **Tests & Clippy:** `125/125` tests passing (62 unit + 63 integration), Clippy `-D warnings` clean.
- **Sealed accuracy (`idx-v3b/world`, 0 regressions):** `AT view-8` `1,358/1,437`, `DE view-8` `1,372/1,463`, `GR view-8` `1,150/1,232`.
- **Live register verification:** Ingested all `3,187,025` official Swiss swisstopo LV95 addresses into a `31.2 MB` `ch.idx` shard.

## 0.2.0-rc.1 (2026-12-12) - Format v4 Pre-release

Pre-release of Tachyon's next-generation `v4` shard format (`rev = 1`), embedded C-ABI library, compact mobile/desktop profiles, international postcodes, opt-in house-number interpolation, multilingual POI categories, and parallel CLI/HTTP batch geocoding. Fully backwards-compatible with existing `v3` shards (including prebuilt GHCR shards).

### Added
- **Format `v4` rev-1 (`src/format.rs`, `src/build.rs`, `src/search.rs`, `docs/format.md`):** Splits entries into fixed-width hot rows and compact cold records, removes redundant per-entry offset tables, and shrinks full Germany shards (`de.idx`) from `672.8 MB` (`v3`) to `662.7 MB` (`v4`) while keeping `EntHot` fixed-width layout ready for bit-packing improvements (`#32`).
- **Compact offline profiles & regional extracts (`--profile full|mobile|address`, `--state <names>`):** `--profile mobile` drops minor micro-POIs and optional tables while keeping every place, street, house number, navigation POI and reverse polyline (`de.idx` shrinks to `382.4 MB` / `365 MiB`). `--state` filters `--dump`, `--pbf` and `--txt` builds to single states or regions.
- **Cross-platform embedded C-ABI (`--features ffi`, `src/ffi.rs`, `include/tachyon.h`):** Replaced Unix-only file/metadata calls with portable implementations (Linux, macOS, Windows, iOS, Android) and added a thread-safe C-ABI (`tachyon_open`, `tachyon_reload`, `tachyon_search`, `tachyon_reverse`, `tachyon_info`, `tachyon_string_free`, `tachyon_close`) for in-process offline search in mobile and desktop apps.
- **40-language `u64` bitmask & global street abbreviations (`src/text.rs`):** Expanded `langs` from `u32` to `u64` (JSON-compatible with existing shards) and added Icelandic (`IS`), Albanian (`SQ`), Georgian (`KA`), Armenian (`HY`), Persian (`FA`), Thai (`TH`), Korean (`KO`), Filipino/Tagalog (`TL`, `Brgy.`), and Latin American abbreviations (`Diag.`, `Transv.`, `Mz.`).
- **International postcode parsing, routing & scoring (`src/text.rs`, `src/search.rs`, `src/world.rs`):** Added `PostcodeMode` support for Canada (`K1A 0B1`), Ireland Eircode (`D02 X285` / `D6W H522`), Brazil (`01310-100`), Portugal (`1100-053`), Poland (`31-019`), and Czechia/Slovakia/Sweden (`110 00`, `111 22`), including positionless shard routing for embedded unambiguous postcodes.
- **Opt-in zero-disk house-number interpolation (`?interpolate=1`, `--interpolate`):** Linearly interpolates missing numeric house numbers between nearest same-parity (fallback any-parity) neighbors in `NumData`, emitting `"interpolated":true` in GeoJSON `properties` (off by default, 0 bytes disk overhead, 0 % hot-path cost).
- **Multilingual POI categories (`src/category.rs`):** Added build-time language-gated navigation POI synonyms across FR, ES, IT, NL, PL, RU, TR and PT alongside EN and DE.
- **Parallel CLI & HTTP batch geocoding (`tachyon batch`, `POST /batch`, `src/batch.rs`, `src/serve.rs`):** Added multi-threaded CSV/TSV/stdin batch geocoder (`tachyon batch`) and DoS-hardened `POST /batch` endpoint (capped at 100 items / 64 KB body, strict `Content-Length` and method/smuggling guards).

### Improved & Fixed
- **Zero-alloc `Fc` lookups, AVX2 typo bit-packing & ARM64 NEON fix (`src/format.rs`, `src/scan.rs`, `src/search.rs`):** Zero-alloc front-coded lookups, explicit AVX2 `avx2_block_bits32`, critical ARM64 NEON empty-pairs guard for `--profile mobile` shards, single-sort `gather`, and `cls_cm` bitmask scoring (`expand -14.0%`, cold-expand RPS `+7.95%`, p99 `-10.66%`, reverse `8w/16c` peak `93,253 req/s`).

### Verification
- **Tests & Clippy:** `121/121` tests passing (60 unit + 61 integration), `cargo clippy --all-targets --all-features --locked -- -D warnings` clean.
- **Sealed accuracy benchmarks (`idx-v3b/world`, 0 regressions):** `AT view-8` `1,358/1,437` (MRR `0.9568`), `DE view-8` `1,372/1,463` (MRR `0.9463`), `GR view-8` `1,150/1,232` (MRR `0.9538`).

## 0.1.31 (2026-12-13)

Backported `#49` live autocomplete prefix preservation before short->long street abbreviations to `main` (`v3` format).

## 0.1.30 (2026-12-12)

Backported `#46` first-class ranking weight for `--name-langs` and promoted `--extra-names` to `main` (`v3` format).

## 0.1.29 (2026-12-12)

Expanded built-in street-type abbreviation equivalence and soft street-kind matching to 32 languages across 80+ countries (Slavic, Turkic, Nordic, Baltic, Romance, Uralic, Greek, Arabic, Hebrew, and Southeast Asian), plus optional build-time custom synonyms via `--street-synonyms <file.tsv>` (`#45`). Works immediately on existing `v3` shards without rebuilding, with zero accuracy regressions and faster language-table dispatch (`O(popcount(langs))`). Thanks to @KozinV for the clear report.

### Added
- **Global street-type abbreviations and street-kind matching (`#45`, `src/text.rs`, `src/format.rs`, `src/search.rs`, `src/world.rs`):** Added built-in abbreviation expansion and soft street-kind support across 32 language flags covering Polish (`ul.`/`al.`/`pl.`/`os.`), Czech (`ul.`/`nam.`/`tr.`/`nabr.`), Slovak, Russian/Belarusian/Kyrgyz (`ул.`/`пер.`/`пр.`/`пр-т`/`наб.`/`бул.`/`б-р`/`пл.`/`ш.`/`пр-д`/`туп.`), Ukrainian (`вул.`/`пров.`/`просп.`/`наб.`), Kazakh (`көш.`/`даңғ.`/`орам`), Turkish (`cad.`/`sok.`/`blv.`/`mah.`), Bulgarian, South Slavic (`rs`/`hr`/`ba`/`me`/`si`/`mk`), Romanian (`str.`/`bd.`/`sos.`/`cal.`/`al.`), Hungarian (`u.`/`krt.`/`rkp.`/`sgt.`), Greek (`λεωφ.`/`πλ.`/`οδ.`/`παρ.`), Nordic (`se`/`no`/`dk`/`fi`), Baltic (`lt`/`lv`/`ee`), Indonesian/Malay (`jl.`/`gg.`/`lrg.`, bidirectional so abbreviated OSM names keep matching), Vietnamese, Arabic (`ش.`/`ط.`), Hebrew (`רח'`/`שד'`), Uzbek, Azerbaijani, plus gaps in French, Dutch, Spanish, Italian, and Portuguese.
- **Zero-rebuild compatibility on existing `v3` shards (`Shard::effective_langs`):** All newly added expand-only language tables activate automatically at query time on existing shards built with `langs = 0`.
- **Custom build-time street synonyms (`--street-synonyms <file.tsv>`, `src/main.rs`, `src/build.rs`, `src/format.rs`):** Optional TSV file (`abbr<TAB>canonical` or `cc<TAB>abbr<TAB>canonical`, capped at 4,096 pairs/shard) persisted in `Meta.synonyms` (`skip_serializing_if = "Vec::is_empty"`), applied symmetrically at build and query time with zero extra `tachyon serve` flags and zero overhead when unused.

### Fixed
- **Cyrillic UTF-8 byte-length guard in `is_street_kind` (`src/text.rs`):** Raised the length guard from 12 to 24 bytes so multi-byte Cyrillic thoroughfare kinds (`переулок`, `проспект`, `набережная`, `даңғылы`) participate in soft street-kind matching.
- **Prefix-less OSM street matching (`src/search.rs`, `src/world.rs`):** Prevented an unmatched generic street-kind token (`ulice` in Czech, `ulica` in Polish) from starving distinctive street tokens in `gather` or rejecting the country shard in `World::guess`.
- **Fast bit-dispatch for language tables (`src/text.rs`):** Replaced linear table scanning with `trailing_zeros()` bit-iteration (`O(popcount(langs))`), cutting single-language table checks to 1 iteration.

### Verification (`v0.1.28` vs `v0.1.29`, release build)
- **Tests:** `104/104` tests passing (including `multilingual_street_abbreviations_legacy_shards_and_custom_synonyms` across PL, CZ, RU, KZ, HU, GR, ID, EG, IL, LT, TR and custom TSV synonyms), Clippy clean (`-D warnings`).
- **Sealed accuracy benchmarks (`idx-v3b/world`):** `AT view-8` `1,358/1,437` (`+0.000`), `DE view-8` `1,372/1,463` (`+0.000`), `GR view-8` `1,150/1,232` (`+0.000`).
- **Interleaved A/B throughput (`DE view-8`, `de.idx`):** `1w/1c` `+2.56%` RPS (p50 `0.217 -> 0.195 ms`), `8w/16c` `+0.29%` RPS (p50 `0.795 -> 0.791 ms`).

## 0.1.28 (2026-12-12)

Security and supply-chain hardening release covering the HTTP server parser, Docker Compose runtime, and CI/CD workflows. Zero hot-path performance or accuracy changes against `v0.1.27`, 100% compatible with existing `v3` shards (no shard rebuild required).

### Security & Hardening
- **Strict HTTP request-line validation (`src/serve.rs`):** Enforces an exact 3-token request line (`METHOD TARGET HTTP/1.0|HTTP/1.1`), requires origin-form targets starting with `/` without ASCII control characters (returning `400 Bad Request` on malformed lines), and emits `Allow: GET, HEAD` (or `GET, HEAD, OPTIONS` when CORS is configured) on `405 Method Not Allowed`.
- **Hardened Docker Compose runtime (`compose.yml`):** Added `read_only: true`, `cap_drop: [ALL]`, and `security_opt: [no-new-privileges:true]` to both `init-shards` and `tachyon`, plus strict 64-character lowercase hex `sha256` digest validation before fetching shard blobs.
- **Supply-chain CI/CD pinning (`.github/workflows/{ci,codeql,release}.yml`):** Pinned all third-party GitHub Actions to full commit SHAs with version comments and added `cargo clippy --all-targets --all-features -- -D warnings` as a blocking CI check.
- **Socket-level security tests (`tests/roundtrip.rs`):** Added end-to-end TCP socket test `http_server_hardening_rejects_smuggling_oversized_and_malformed_requests` verifying `Transfer-Encoding` smuggling rejection (`501`), non-zero `Content-Length` forced connection close, malformed request lines (`400`), `405 Allow`, oversized URI (`414`) and header (`431`) caps, malformed percent-encoding/NUL safety, and `&debug=1` answer-cache isolation (`103/103` tests passing).

## 0.1.27 (2026-12-11)

Added build-time sidecar name injection (`--extra-names`, `#42`), documented and polished multi-language name indexing (`--name-langs`, `#41`), and added an opt-in zero-overhead query debug mode (`&debug=1` on `/api` and `/structured`, plus `tachyon query --debug`, `#43`). Zero hot-path CPU or accuracy regressions against `v0.1.26`, 100% compatible with existing `v3` shards (no shard rebuild required unless using `--name-langs` or `--extra-names`). Thanks to @Alligattor and @KozinV for the clear real-world feedback.

### Added
- **Sidecar extra names at build time (`#42`, `src/dump.rs`, `src/osm.rs`, `src/main.rs`):** Added `--extra-names <file>` to `tachyon build` (works with both `--dump` and `--pbf`). Reads a TSV/CSV file mapping `(osm_type, osm_id)` to additional searchable names (3 columns `osm_type, osm_id, value` or 4 columns `osm_type, osm_id, field, value`, supporting `node`/`way`/`relation` or `N`/`W`/`R`, `#` comments, optional headers, quoted CSV fields, and semicolon-separated values), folds them into the index alongside `alt_name`/`old_name`, and reports matched/loaded counts at build end.
- **Opt-in query diagnostics (`#43`, `src/search.rs`, `src/world.rs`, `src/serve.rs`, `src/main.rs`):** Added `&debug=1` (also `true`/`yes`) on `/api` and `/structured`, plus `--debug` on `tachyon query`. Computed cold only for the final `<= limit` hits (and bypassing the answer cache so normal cached responses stay untouched), adding `properties.debug` with `shard`, `score`, `importance`, overall `match` (`exact`/`prefix`/`typo`/`phonetic`/`class`/`partial`), `max_edit_distance`, `matched_fields` (`name`, `alt`, `name:en`/`de`/`fr`/`it`, `street`, `class`, `adm_near`, `adm_far`, `postcode`, `housenumber`), `postcode_match`, `housenumber_match`, and per-word breakdown (`word`, `field`, `match`, `edit_distance`, `matched`).

### Improved
- **Multi-language build indexing (`#41`, `src/main.rs`, `src/dump.rs`, `src/osm.rs`, `README.md`, `docs/pipeline.md`):** Documented the existing `--name-langs <codes>` build flag (e.g. `--name-langs es,sv` so `Gerona` finds `Girona` and `Helsingfors` finds `Helsinki`), normalized whitespace/casing and empty tokens in `--name-langs`, and matched language codes case-insensitively in both `--dump` and `--pbf` builds.
- **Tests (`src/dump.rs`, `tests/roundtrip.rs`):** Added unit tests for `parse_extra_names` (TSV, CSV quotes, 3/4 columns, error handling) and end-to-end integration test `build_name_langs_extra_names_and_debug_explain` (`102/102` tests passing).

### Verification (`v0.1.26` vs `v0.1.27`, release build)
- **Sealed accuracy benchmarks:** `AT view-8` `1,358/1,437` (`+0.000`), `DE view-8` `1,372/1,463` (`+0.000`), `AT rev-8` `329/434` (`+0.000`) - zero regressions.
- **Warm interleaved A/B throughput (`A -> B -> A -> B`, `--cache 0`):** `DE forward` `10,470.0 req/s` (`0.0%` CPU, `-0.3%` p99), `DE typo/half` `9,991.6 req/s` (`+0.6%` RPS, `-1.6%` p99), `AT reverse` `11,769.6 req/s` (`-0.1%` p99).

## 0.1.26 (2026-12-11)

Fixed bilingual slash-name place ranking (`San Sebastian`, `Dingle`) and comma-separated country abbreviation qualifiers (`Cambridge, UK`, `Cambridge, USA`, `Dubai, UAE`) from `#38`, plus made the release workflow publish Linux binaries even if GitHub's macOS runner pool times out. Zero accuracy or throughput regressions against `v0.1.25` (100% compatible with existing `v3` shards, no rebuild needed). Thanks to @kamenxrider for the detailed follow-up retest on `#38`.

### Fixed
- **Bilingual slash-name place ranking (`#38`, `src/search.rs`):** Places with bilingual primary names like `Donostia / San Sebastián` (`name:en = "San Sebastián"`) or `Dingle / Daingean Uí Chúis` (`name:en = "Dingle"`) keep their English/local words inside the primary name (`j < nw`), which deduplicates them out of alternate-name tokens (`alt_mask == 0`). Checking translated display names for places (`e.kind == 0`) when `exact_name_mask != 0` restores full-name coverage and exact-name scoring without extra work on streets or POIs (`San Sebastian` moves to #1 globally, `Dingle` in Ireland enters the top 4).
- **Trailing country-abbreviation qualifiers (`#38`, `src/text.rs`, `src/world.rs`):** Added `text::strip_country_qualifier()` for unambiguous trailing comma-separated country abbreviations (`", UK"` / `", U.K."` -> `gb`, `", USA"` / `", U.S.A."` -> `us`, `", UAE"` / `", U.A.E."` -> `ae`) when text precedes the comma, and routed explicit country-filtered queries straight to the matching country shard in `World::search_traced()`. `"Cambridge, UK"` now routes straight to `gb.idx` and returns Cambridge city at #1 instead of `"HSBC UK"` / `"Citystay UK"`, while non-comma queries like `"HSBC UK"` stay untouched.
- **Resilient release workflow (`.github/workflows/release.yml`):** Split `build-linux` (required) and `build-macos` (`continue-on-error: true`) so `publish` always attaches the Linux tarballs and `SHA256SUMS` even if GitHub's `macos-latest` runner fails to provision.
- **Tests (`src/text.rs`, `tests/roundtrip.rs`):** Added unit tests for `strip_country_qualifier()` and integration test `bilingual_slash_places_and_country_abbreviation_qualifiers` (`100/100` tests passing).

### Verification (`v0.1.25` vs `v0.1.26`, release build)
- **Sealed accuracy benchmarks:** `AT view-8` `1,358/1,437` (`+0.000`), `DE view-8` `1,372/1,463` (`+0.000`), `AT rev-8` `329/434` (`+0.000`) - zero regressions.
- **Warm interleaved A/B throughput (`A -> B -> A -> B`, `--cache 0`):** `DE forward` `10,582.1 req/s` (`-2.4%` CPU, `-0.9%` p99), `DE typo/half` `10,058.8 req/s` (`+0.5%` RPS, `-2.6%` CPU), `AT reverse` `12,270.2 req/s` (`+1.9%` RPS, `-2.4%` p99), `Planet 220` `8,011.6 req/s` (`-3.7%` CPU).

## 0.1.25 (2026-12-11)

Major real-world address accuracy improvements for numeric postcodes, comma-separated street/city swaps, Spanish/Latin American address conventions, and unit/apartment suffixes, plus cross-shard landmark address enrichment from PR `#40`. Zero accuracy regressions across `AT view-8` (`1,358/1,437`), `DE view-8` (`1,372/1,463`), and `AT rev-8` (`329/434`), zero throughput regression, and 100% compatible with existing `v3` shards (no shard rebuild needed). Thanks to @weiserhase for PR `#40`, Torsten Schneider for the 29,503-address German evaluation dataset, and Denis Berroeta for the Chilean address geocoding write-up.

### Fixed
- **Stronger numeric postcode disambiguation and leading-zero rescue (`src/search.rs`):** Raised exact numeric postcode scoring (`+0.3 -> +1.5`, matching UK/NL postcode weight) and added same-length mismatch penalties (`-0.8` within the same 2-digit postcode region, `-1.5` in a different region) so same-named streets or towns in another postcode (such as `13593 Berlin` vs `10963 Berlin` or `93489 Schorndorf` vs `73614 Schorndorf`) no longer outrank the requested postcode. Added a `+1.0` rescue for 4-digit queries matching a 5-digit postcode with a stripped leading zero (e.g. Excel-exported eastern German postcodes like `7980 -> 07980` or `1809 -> 01809`, checked after house-number matching so 4-digit house numbers stay unaffected). Entries without an OSM postcode are not penalized.
- **Comma street/city swap guard (`src/search.rs`):** When a comma separates `<street>, <city>` and a street-kind token or genuine street suffix (`STREET_KIND_*`, excluding topographic town suffixes like `-berg` or `-hof`) appears strictly before the comma, candidate streets that match only post-comma words in their display name (e.g. `Erlangenstr. 16, 90765 Fuerth` matching `Fürther Straße, 91058 Erlangen`) are penalized (`-2.5`), excluded from `full` short-circuiting so typo lookup finds the real street, and blocked from handing out house numbers.
- **Cross-shard landmark address lookup (`#40`, `src/world.rs`):** Merged PR `#40` (`World::country_copy()`) so landmarks returned from `world.idx` still pull `street` and `housenumber` from their owning country shard even when `search_view` did not query that shard, and gated the grid lookup to `e.kind == 2` (POIs/landmarks) so city/place hits never fault in foreign shard grid cells.

### Improved
- **House-number prefixes, glued abbreviation dots, and apartment/unit suffixes (`src/text.rs`):**
  - Strips attached and standalone house-number markers (`N°681`, `Nº 681`, `Nr. 12`, `No. 12`) cleanly into `Parsed::nums`.
  - Splits missing spaces after street abbreviation dots before house numbers (`Giesbergstr.27`, `Hauptstr.12a`).
  - Strips trailing apartment, floor, and unit designators + numbers (`DEPTO 503`, `DPTO`, `APT`, `APTO`, `TOP 5`, `STIEGE 2`, `TÜR 12`, `WHG 4`, `SUITE 200`, `UNIT 5`, `PISO 3`, `OF 204`) only after a house number has already been parsed, preserving street names such as `Top Street 5`.
- **Spanish/Latin American street abbreviations (`src/text.rs`):** Added `pje`/`psje -> pasaje`, `gral -> general`, `pdte -> presidente` to `ABBR_ES` and `pasaje` to `STREET_KIND_ES` (mapped to full OSM forms so existing `v3` shards benefit immediately without rebuilding).
- **Tests (`src/text.rs`, `tests/roundtrip.rs`):** Added unit tests for `N°`/`Nr.`/`No.`, `str.27`, unit/apartment stripping, and Spanish abbreviations, plus integration tests for numeric postcode disambiguation, leading-zero rescue, comma swap guard, and town-first `-berg` queries (`99/99` tests passing).

### Evaluation (`v0.1.24` vs `v0.1.25`, release build)
- **29,503-address German outlier set (117 previously >10 km hits):** Fixed **89 of 115** outliers (`<1 km`: `2 -> 80`, `<5 km`: `2 -> 91`, `>=10 km`: `115 -> 24`, with 0 regressions; 52/80 five-digit PLZ hits and 28/37 Excel-truncated 4-digit leading-zero PLZ hits now land under 1 km).
- **Sealed accuracy benchmarks:** `AT view-8` `1,358/1,437` (`+0.000`), `DE view-8` `1,372/1,463` (`+0.000`), `AT rev-8` `329/434` (`+0.000`) - zero regressions.
- **Warm interleaved A/B throughput (`A -> B -> A -> B`, `--cache 0`):** `DE forward` `10,628.6 req/s` (`+0.1%` RPS, `-0.6%` CPU), `DE typo/half` `10,067.7 req/s` (`-0.5%`), `AT reverse` `12,025.1 req/s` (`-0.2%` CPU).

## 0.1.24 (2026-12-11)

Fixed landmark hits from `world.idx` losing `street` and `housenumber` properties when the country shard carries them (`#39`). Zero accuracy or throughput regressions against `v0.1.23`, 100% compatible with existing `v3` shards (no shard rebuild needed). Thanks to @bator for the clear A/B comparison and bug report.

### Fixed
- **Prefer country-shard copy over `world.idx` in `World::merge()` (`#39`, `src/world.rs`):** `world.idx` strips `street` and `housenumber` fields during builds to stay compact, whereas country shards retain the full address. When both `world.idx` and a country shard returned the same landmark on an equal score, stable sorting kept `world.idx` first and deduplicated away the richer country-shard hit. `World::merge()` now breaks ties in favor of country shards and upgrades `world.idx` hits in place (even at `limit=1`) when the country-shard duplicate arrives with a slightly lower score, preserving the winning rank score while restoring full `street` and `housenumber` properties (`Keleti pályaudvar`, `Parlament, Budapest`, `Tour Eiffel`, `Brandenburger Tor`, `Kölner Dom`).
- **Tests (`tests/roundtrip.rs`):** Added regression test `world_shard_landmark_prefers_country_shard_address` covering exact-score ties, in-place upgrades at `limit=1`, and fallback to `world.idx` when the country shard is absent (`97/97` tests passing).

### Before vs after (`v0.1.23` vs `v0.1.24`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.23` | `v0.1.24` | Delta |
| --- | ---: | ---: | ---: |
| **Planet 220 (`mixed-view-8`)** | 8,480.6 req/s (765 us/q, p99 7.42 ms) | **8,444.9 req/s (763 us/q, p99 7.34 ms)** | **-0.3% CPU, -1.1% p99** |
| **DE forward (`de-view-8`)** | 11,076.2 req/s (p99 4.58 ms) | **11,096.6 req/s (p99 4.55 ms)** | **+0.2% RPS, -0.6% p99** |
| **AT / DE view-8 + AT rev-8 accuracy** | 1,358 / 1,372 / 329 | **1,358 / 1,372 / 329** | **+0.000 (0 regressions)** |

## 0.1.23 (2026-12-11)

Improved exact-street vs 1-edit typo ranking so a neighbouring street with a 1-character edit cannot outrank an exact existing street when a house number is unmapped or the map centre sits closer to the typo neighbour. Statistically significant accuracy gain on `AT view-8` (`+4` rank-1 hits, MRR `0.9553 -> 0.9568`), zero regressions on `DE view-8` / `AT rev-8` / throughput, 100% compatible with existing `v3` shards.

### Fixed
- **Exact street vs 1-edit typo neighbour (`src/search.rs`):** Tracked non-typo name matches (`clean_name_mask`, covering exact words and live prefixes) separately from edit/phonetic matches (`name_typo`). Applied a uniform `-0.50` typo margin across feature kinds and scaled street house-number bonuses (`0.4x`) on typo-matched or kind-swapped streets. An exact existing street now stays rank #1 over a closer or higher-importance 1-edit neighbour (even when the requested house number is missing from OSM), while genuine typos with no exact match continue to resolve to the matching street and house number.
- **Tests (`tests/roundtrip.rs`):** Added synthetic regression test covering exact street vs nearby higher-importance 1-edit neighbour with missing house number, existing house number, bare street, and genuine typo (`96/96` tests passing).

### Before vs after (`v0.1.22` vs `v0.1.23`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.22` | `v0.1.23` | Delta |
| --- | ---: | ---: | ---: |
| **AT view-8 accuracy** | 1,354/1,437 (MRR 0.9553) | **1,358/1,437 (MRR 0.9568)** | **+4 rank-1 hits** |
| **DE view-8 / AT rev-8 accuracy** | 1,372 / 329 | **1,372 / 329** | **+0.000 (0 regressions)** |
| **Planet 220 (`mixed-view-8`)** | 8,341.7 req/s (p99 7.82 ms) | **8,411.3 req/s (p99 7.51 ms)** | **+0.8% RPS, -1.6% CPU, -4.0% p99** |
| **DE forward (`de-view-8`)** | 10,858.8 req/s (p99 4.74 ms) | **10,892.5 req/s (p99 4.61 ms)** | **+0.3% RPS, -2.4% CPU, -2.8% p99** |

## 0.1.22 (2026-12-11)

Codebase cleanup, bug fixes, and zero-warning clippy pass. Fixed positional post-comma word tracking when the same word appears before and after a comma, fixed thread-local `WORDS` cache thrashing across multi-shard queries, added zero-allocation ASCII fast paths in query folding/parsing, removed dead code, and eliminated all 18 clippy warnings across all targets and features. Zero accuracy or throughput regressions against `v0.1.21`, 100% compatible with existing `v3` shards.

### Fixed
- **Positional `after_comma_mask` (`src/text.rs`, `src/search.rs`):** `text::Parsed` now records the exact byte offset (`comma_at`) after the first comma instead of re-parsing the post-comma substring on every shard and matching words by value. Queries where the same word appears both before and after a comma (such as `Am Graben 5, Wesel am Rhein`) no longer mark pre-comma street words as post-comma place words.
- **Thread-local `WORDS` cache thrashing (`src/search.rs`, `src/text.rs`):** Expanded `WORDS` to a 4-slot cache (keyed by text and `comma_at`) and trimmed the trailing space from `Parsed::text`, stopping `words_of(&p.q)` and `words_of(&parsed.text)` from evicting each other on every shard of a multi-shard query.

### Improved
- **ASCII fast paths (`src/text.rs`):** Added a byte-level ASCII fast path in `fold()`, skipped heap allocations in `normalize_numbers()` / `parse_for()` on ASCII queries, and avoided per-word `char_indices().collect()` allocations on ASCII tokens.
- **Cleanup and 0 clippy warnings (`src/`):** Removed unused `World::hit_tags()` and `Shard::level_bytes()`, replaced the 8-tuple / 5-tuple dedup entries in `World::merge()` with named structs (`SeenHit`, `SeenNum`), unified HTTP response formatting in `serve.rs` (`write_http_response`), factored class-word scoring into a cold helper (`score_class_words`), grouped `osm::to_place()` geometry args (`OsmGeom`), clarified `compose.yml` shard comments, and resolved all 18 `cargo clippy --all-targets --all-features -- -D warnings` warnings.
- **Tests (`src/text.rs`, `src/search.rs`):** Added unit tests for `Parsed::comma_at`, ASCII `fold()` parity, and positional `after_comma_mask` (`95/95` tests passing).

## 0.1.21 (2026-12-11)

German place-name qualifier normalization for abbreviated prepositions (`Limburg a d Lahn`, `Bad Homburg v d Hoehe`, `Au i d Hallertau`, `Altdorf b. Nuernberg`), municipal spa/resort prefixes (`Kurort Oybin`, `Ostseebad Boltenhagen`), and overspecific post-comma city suffixes (`Wesel am Rhein`, `Bad Wildbad im Schwarzwald`). Zero accuracy or throughput regressions against `v0.1.20`, 100% compatible with existing `v3` shards.

### Improved
- **German place-qualifier normalization (`src/search.rs`):** Added a zero-allocation pre-pass (`strip_de_place_qualifiers`, gated to `DE` shards on queries with 3+ words):
  - Drops two-token abbreviated German place prepositions (`a d`, `v d`, `i d`) between words so addresses match both full (`Limburg an der Lahn`, `Bad Homburg vor der Höhe`, `Bernstadt auf dem Eigen`) and abbreviated (`Wörth a.d.Isar`) OSM city names without letting POIs that literally carry `a. d.` outrank the actual street.
  - Drops municipal spa/resort prefixes (`Kurort`, `Luftkurort`, `Ostseebad`, `Nordseebad`, `Seebad`, `Heilbad`, `Kneippkurort`) in multi-word address queries so streets in towns whose `addr:city` omits the prefix (`Oybin`, `Boltenhagen`, `Binz`) outrank the city node, while standalone town queries (`Kurort Oybin`) stay unchanged.
  - Drops prepositions strictly between two post-comma place words (`Wesel am Rhein`, `Bad Wildbad im Schwarzwald`, `Altdorf b. Nuernberg`, `Gmund a. Tegernsee`) without touching town-first street prefixes (`Wesel, Am Graben`).
- **Tests (`tests/roundtrip.rs`):** Added regression test covering all three German address patterns (`94/94` tests passing).

### Before vs after (`v0.1.20` vs `v0.1.21`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.20` | `v0.1.21` | Delta |
| --- | ---: | ---: | ---: |
| **Planet 220 (`mixed-view-8`)** | 8,480.1 req/s (p99 7.49 ms) | **8,518.4 req/s (p99 7.38 ms)** | **+0.5% RPS, -0.9% CPU, -1.5% p99** |
| **DE typo/half (`de-view-8`)** | 10,310.4 req/s (481 us/q CPU) | **10,266.3 req/s (477 us/q CPU)** | **-0.9% CPU, -0.2% p99** |
| **AT / DE view-8 + AT rev-8 accuracy** | 1,354 / 1,372 / 329 | **1,354 / 1,372 / 329** | **+0.000 (0 regressions)** |

## 0.1.20 (2026-12-11)

Fixed positionless street routing when `world.idx` matches generic street-kind words (`Mariahilfer Strasse`), ensured exact multi-word full-name landmarks (`Central Park`) outrank `kind_town` admin matches (`Yamashita Park`), and documented planet dump build RAM needs in `README.md` (`#38`). Zero accuracy or throughput regressions against `v0.1.19`, 100% compatible with existing `v3` shards. Thanks to @kamenxrider for the detailed benchmark and bug report.

### Fixed
- **Positionless street routing (`#38`, `src/world.rs`):** `World::named()` now skips generic thoroughfare kind words (`strasse`, `gasse`, `street`, `road`, `avenue`, `rue`, `via`, etc.) when non-kind words are present so a query like `Mariahilfer Strasse` does not route to unrelated countries matching `strasse` in `world.idx`. In addition, when `named()` / `world.idx` routing yields zero hits (`hits.is_empty() && guessed == 0`), `World::search_traced()` retries once via `World::guess()`. `Mariahilfer Strasse` and `Mariahilfer Straße` without a city or map position now return `Mariahilfer Straße` in Vienna at rank #1.
- **Exact multi-word landmarks vs `kind_town` (`#38`, `src/search.rs`):** Added a `+0.70` bonus for `full_exact` multi-word entries where every query word matches an exact display-name word and calibrated `kind_town` (`near_town`) from `1.85` to `1.40`. Exact full-name landmarks like `Central Park` now clearly outrank parks that only match one word via their admin area (`Yamashita Park` in Yokohama's `Naka`/`Central` ward, `Burnaby Lake Regional Park` in `Central Valley`, `Park C` in `Central Huron`), while keeping `kind in town` queries (`Apotheke Mödling`, `96/110` AT and `97/110` DE) intact.
- **Docs (`README.md`):** Documented peak RAM needs (~14 to 16 GB at `--threads 2` to `4`) for full planet dump builds alongside `--only` and prebuilt GHCR shards.
- **Tests (`tests/roundtrip.rs`):** Added regression test covering both parts of `#38` (`93/93` tests passing).

### Before vs after (`v0.1.19` vs `v0.1.20`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.19` | `v0.1.20` | Delta |
| --- | ---: | ---: | ---: |
| **DE forward (`de-view-8`)** | 11,140.7 req/s (p99 4.50 ms) | **11,175.0 req/s (p99 4.48 ms)** | **+0.3% RPS, -0.5% p99** |
| **DE typo/half (`de-view-8`)** | 10,340.2 req/s (481 us/q CPU) | **10,379.6 req/s (472 us/q CPU)** | **+0.4% RPS, -1.8% CPU** |
| **AT reverse (`at-reverse-8`)** | 13,532.5 req/s (p99 4.40 ms) | **13,762.8 req/s (p99 4.37 ms)** | **+1.7% RPS, -0.8% p99** |
| **Planet 220 (`mixed-view-8`)** | 8,470.6 req/s (p99 7.47 ms) | **8,457.0 req/s (p99 7.26 ms)** | **-0.2% RPS, -0.4% CPU, -2.7% p99** |
| **AT / DE view-8 + AT rev-8 accuracy** | 1,353 / 1,373 / 329 | **1,354 / 1,372 / 329** | **level (+1 AT, 0 regressions)** |

## 0.1.19 (2026-12-11)

Fixed positionless multi-shard routing when running without `world.idx` and cross-shard `without_words` score inversion (`#37`). Zero accuracy or throughput regressions against `v0.1.18`, 100% compatible with existing `v3` shards. Thanks to @bator for the bug report.

### Fixed
- **Admin- and posting-weighted shard ranking in `World::guess()` (`#37`, `src/world.rs`):** In multi-country deployments without `world.idx`, `World::guess()` previously picked the top 6 matching shards strictly by total shard entry count (`s.meta.entries`), silently truncating smaller country shards like `hu.idx` whenever more than 6 larger shards happened to carry incidental street or POI mentions (`Bela-Bartok-Weg`, `Budapester Straße`). `guess()` now ranks matching shards using in-RAM `LEVEL0` admin-area coverage (`AdmWords` + `AdmMemOff`) and rarest-word posting/admin weight (`max_adm_bytes.min(100_000) + min_post * 16`). Positionless queries such as `Bartók Béla út, Budapest`, `Liszt Ferenc tér, Budapest`, and `Liszt Ferenc tér` now route directly to `hu.idx` even across 50+ European shards without `world.idx`.
- **Cross-shard `without_words` penalty (`#37`, `src/search.rs`):** Aligned `LEFT_OUT_PENALTY` (`0.4 -> 2.0`) with `missing_cost` (`2.0`) in `run()`, while keeping the extra `0.4` penalty for unmatched kept words inside `partial`. Dropping 2 of 4 words in a foreign shard's `without_words` fallback (e.g. `ro.idx` dropping `út` and `Szeged` for `Bartók Béla út 10, Szeged`) can no longer outscore a shard that matched 3 of 4 words directly (`hu.idx`).
- **Tests (`tests/roundtrip.rs`):** Added multi-shard regression test without `world.idx` verifying admin and native shard ranking across 8 shards (`92/92` tests passing).

### Before vs after (`v0.1.18` vs `v0.1.19`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.18` | `v0.1.19` | Delta |
| --- | ---: | ---: | ---: |
| **Planet 220 (`mixed-view-8`)** | 8,521.5 req/s (p99 7.36 ms) | **8,541.4 req/s (p99 7.40 ms)** | **+0.2% RPS** |
| **DE typo/half (`de-view-8`)** | 10,335.1 req/s (p99 4.49 ms) | **10,405.2 req/s (p99 4.44 ms)** | **+0.7% RPS, -1.2% p99** |
| **AT / DE view-8 + AT rev-8 accuracy** | 1,353 / 1,373 / 329 | **1,353 / 1,373 / 329** | **+0.000 (0 regressions)** |

## 0.1.18 (2026-12-11)

Soft street-kind equivalence (`#34`), prevention of unrelated-street house-number bleed (`#35`), and Dutch postcode parsing in full addresses (`#36`). Zero throughput or accuracy regressions against `v0.1.17` across 20,852 sealed queries, 100% compatible with existing `v3` shards. Thanks to @devskale (`#34`, `#35`) and @Danferno (`#36`) for the sharp bug reports.

### Fixed
- **Soft street-kind equivalence (`#34`, `src/text.rs`, `src/search.rs`):** Added language-aware generic thoroughfare kinds (`Straße`, `Gasse`, `Weg`, `Allee`, `Platz`, `Promenade`, etc. via `text::is_street_kind`). When a street matches at least one distinctive non-kind word in its own name, an unmatched street-kind word is scored as a soft kind mismatch (`0.30`, `-0.50` penalty) rather than a `-2.0` missing word. `Mela-Köhler-Gasse 5, 1220 Wien` now ranks `Mela-Köhler-Straße` #1 (and runs 6.2x faster: `2,146 us -> 343 us`) while exact street-kind matches keep priority whenever both exist.
- **No house numbers from unrelated streets (`#35`, `src/search.rs`):** A street whose name only matched a generic street-kind word (`only_street_kind`, e.g. `Hainbuchenweg` matching only locality `Wildgarten` in `adm` plus generic suffix `weg`) or that missed a distinctive query word without full display-name coverage no longer hands out `type=house` numbers. `Wildgartenweg 7, Wien` now returns `Wildgartenallee 7` #1 with and without a map bias, and queries for nonexistent streets no longer hand out houses from other streets.
- **Dutch postcodes in full addresses (`#36`, `src/text.rs`, `src/search.rs`, `src/world.rs`):** Added NL postcode parsing (`3521 CB` / `3521CB`, gated to NL shards via `text::parse_for` so 4-digit postcodes or house numbers followed by two-letter words like `3100 St Pölten`, `1010 Am Graben`, and `1234 NE Main St` in other countries stay untouched) and 4-digit NL district matching (`3521` vs `3512`). `Croeselaan 18 3521 CB Utrecht Nederland` now matches `Croeselaan 18` directly in one pass (`2,267 us -> 274 us`, 8.3x faster) while rejecting unrelated POIs in other postcode districts (`Domkerk`, `3512 JC`).
- **Tests (`src/text.rs`, `tests/roundtrip.rs`):** Added unit and integration regression tests covering `#34`, `#35`, and `#36` (`91/91` tests passing).

### Before vs after (`v0.1.17` vs `v0.1.18`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.17` | `v0.1.18` | Delta |
| --- | ---: | ---: | ---: |
| **DE forward (`de-view-8`)** | 11,140.1 req/s (p99 4.52 ms) | **11,145.3 req/s (p99 4.51 ms)** | **+0.0% RPS, -0.3% p99** |
| **DE typo/half (`de-view-8`)** | 10,472.4 req/s (p99 4.40 ms) | **10,457.8 req/s (p99 4.39 ms)** | **-0.1% RPS, -0.3% p99** |
| **AT reverse (`at-reverse-8`)** | 13,373.7 req/s (108 us/q CPU) | **13,417.9 req/s (107 us/q CPU)** | **+0.3% RPS, -0.8% CPU** |
| **Planet 220 (`mixed-view-8`)** | 8,487.3 req/s (p99 7.66 ms) | **8,472.5 req/s (p99 7.57 ms)** | **-0.2% RPS, -0.9% CPU, -1.2% p99** |
| **AT / DE view-8 + AT rev-8 accuracy** | 1,353 / 1,373 / 329 | **1,353 / 1,373 / 329** | **+0.000 (0 regressions)** |
| **Sealed suites (20,852 queries)** | 4,878 / 4,849 / 4,959 / 4,912 | **4,877 / 4,850 / 4,957 / 4,912** | **level (0 regressions)** |

## 0.1.17 (2026-12-11)

SWAR 3-to-8-byte varint decoding (`PR #33`), faster planar distance math without `fmod`/`hypot`, and top-k selection replacing full sorts on large result sets (-8.6% to -16.7% search/reverse CPU on top of `v0.1.16`, 0 accuracy regressions, 100% compatible with existing `v3` shards). Thanks to @weiserhase (Jan Keller, PR #33 and Issue #32 profiling).

### Performance
- **Branchless 3-to-8-byte varint fast-path (PR #33):** `format::get` now loads 8 bytes at once (`b.get(p..p + 8)`), finds the first terminating byte with a clear high bit, and packs the 7-bit groups via SWAR bit shifts with zero `unsafe`. `Shard::ent_raw` reads directly inside the `EntData` section (with `assert!(p <= next_p)`) so trailing varints of a record also hit the 8-byte fast-path. Verified against `get_slow` across 20,000 randomized fuzz rounds and all 7-bit boundary values.
- **Faster distance math (`src/search.rs`):** Removed `fmod` (`% 360.0`) on normal longitudes and replaced libm `hypot` with `(dx * dx + dy * dy).sqrt()` in `search::metres`. Hoisted per-query `kx = 111_320.0 * lat.to_radians().cos()` and `kind_scale` out of the `Score` candidate loop (`metres_kx`).
- **Top-k selection (`src/search.rs`, `src/world.rs`):** Replaced full `sort_by` with `select_nth_unstable_by` + deterministic tie-breaking when candidate counts exceed `3 * top_k` in forward search and `3 * limit` in `/reverse`, falling back to sorting the tail only if deduplication needs more hits.

### Before vs after (`v0.1.16` vs `v0.1.17`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.16` | `v0.1.17` | Delta |
| --- | ---: | ---: | ---: |
| **DE forward (`de-view-8`)** | 10,820.6 req/s (342 us/q CPU) | **11,231.4 req/s (312 us/q CPU)** | **+3.8% RPS, -8.6% CPU** |
| **DE typo/half (`de-view-8`)** | 10,042.2 req/s (533 us/q CPU) | **10,365.5 req/s (474 us/q CPU)** | **+3.2% RPS, -11.1% CPU** |
| **AT reverse (`at-reverse-8`)** | 13,109.5 req/s (127 us/q CPU) | **13,758.9 req/s (106 us/q CPU)** | **+5.0% RPS, -16.7% CPU** |
| **Planet 220 (`mixed-view-8`)** | 8,249.5 req/s (813 us/q CPU) | **8,309.4 req/s (790 us/q CPU)** | **+0.7% RPS, -2.8% CPU** |
| **AT / DE forward + AT reverse accuracy** | 1,353 / 1,373 / 329 | **1,353 / 1,373 / 329** | **+0.000 (0 regressions)** |

## 0.1.16 (2026-12-11)

Hot-path search, reverse, and SIMD performance release (-29.6% whole-planet search CPU, +18.3% planet throughput, -30.6% planet p99 latency, -14.1% reverse CPU, 0 accuracy regressions), ARM64 NEON typo/prefix SIMD support, and backwards-compatible `AdmWords` shard compaction (~220+ MB saved across the 220 planet shards).

### Performance and compaction
- **Search scoring and cache-hierarchy optimizations (`src/search.rs`, `src/format.rs`):**
  - Added a 2048-bit L1-resident bit-filter in `Marks::get` to reject non-matching candidate tokens without touching the main slot table, and narrowed epoch stamps in `Marks`, `IdSet`, and `ClsCache` from `u32` to `u16` to halve cache footprint.
  - Replaced single-entry stack caches for `e.class` and `e.adm` with bounded per-query thread-local caches: a direct-indexed `ClsCache` (capped at 4096 classes with uncached fallback) and a split 512-slot `AdmCache` (8 KB L1 metadata separated from float score arrays).
  - Added two-stage software prefetching (`Shard::prefetch_ent`) across ascending candidate IDs in `Score` and a 1- and 2-byte inline varint fast-path in `format::get` with a `#[cold]` multi-byte slow-path.
  - Skipped the `num_word` inner token check when no numeric query token exists in the shard dictionary.
- **Hardware `POPCNT` and ARM64 NEON SIMD (`src/scan.rs`):**
  - Switched the `x86_64` `avx2,popcnt,bmi1` typo and prefix scans from the serial `more_than` bit-clearing loop to hardware `count_ones()` (`POPCNT`).
  - Added an `aarch64` NEON 16-lane length filter (`typo_neon` / `prefix_neon`) with hardware `cnt` popcount for ARM64 servers and Apple Silicon.
- **Reverse geocoding hot-path (`src/world.rs`, `src/format.rs`):**
  - Replaced SipHash `HashSet` in `RevScratch` with `FxHashSet`, reused an ascending `Shard::ent_cursor` across each grid cell, and compared squared planar metres (`dist_sq` / `seg_dist_sq`) inside the inner loop instead of per-house `cos()` + `hypot()` calls.
- **Keep-alive HTTP buffer reuse (`src/serve.rs`):**
  - Reused per-connection `head`, `line`, and `resp` buffers and sliced the request line without per-request allocations, while capping retained capacities (`resp > 64 KB`, `head`/`line > 4 KB`) after oversized responses.
- **Backwards-compatible `AdmWords` shard compaction (`src/build.rs`):**
  - Words whose total `AdmMem` bytes exceed `ADM_WORDS_WALK_CAP` (300 KB, such as country and state names repeated across tens of thousands of admin tuples and never walked by `Gather`) now store only their largest tuples until the sum exceeds `ADM_WORDS_WALK_CAP`. Preserves 100% `v3` compatibility, byte-reproducible builds, and identical search/Gather decisions while saving ~10.8 MB on `de.idx`, ~53.8 MB on `us.idx`, and ~220+ MB across all 220 planet shards.
- **Docs:** Updated `README.md` and `docs/benchmark.md` planet footprint figures (`~10.6 GiB` across 220 prebuilt GHCR shards after `v0.1.13` house-number `osm_id`).

### Before vs after (`v0.1.15` vs `v0.1.16`, release build)

Measured on the same machine and existing `v3` shards (warm interleaved `A -> B -> A -> B`, 8 server workers, 16 load clients, `--cache 0`):

| Metric | `v0.1.15` | `v0.1.16` | Delta |
| --- | ---: | ---: | ---: |
| **Planet 220 (`mixed-view-8`) throughput** | 7,138.7 req/s | **8,443.6 req/s** | **+18.3%** |
| **Planet 220 (`mixed-view-8`) CPU / query** | 1,271 us/q | **895 us/q** | **-29.6%** |
| **Planet 220 (`mixed-view-8`) p99 latency** | 11.78 ms | **8.18 ms** | **-30.6%** |
| **DE forward (`de-view-8`) CPU / query** | 418 us/q | **341 us/q** | **-18.4%** |
| **DE typo/half (`de-view-8`) CPU / query** | 678 us/q | **551 us/q** | **-18.8%** |
| **AT reverse (`at-reverse-8`) CPU / query** | 200 us/q | **172 us/q** | **-14.1%** |
| **DE shard size (rebuilt from same dump)** | 683.6 MB | **672.8 MB** | **-10.8 MB (~220+ MB planet)** |
| **AT / DE forward + AT reverse accuracy** | 1,353 / 1,373 / 329 | **1,353 / 1,373 / 329** | **+0.000 (0 regressions)** |

## 0.1.15 (2026-12-10)

Morsel-driven parallel `build --dump` pipeline (~2.3x to ~4x faster dump builds with byte-identical shards and built-in zstd/pzstd decompression) and kind-aware result deduplication so a street no longer suppresses a nearby same-named locality or station. Thanks to @weiserhase (Jan Keller, PR #31) and @heldchen (Thomas, #30).

### Performance and fixes
- **Morsel-driven parallel dump builder (PR #31):** One-pass JSON line parsing without `#[serde(untagged)]` buffering, batch-local string/key/adm/class numbering on reader threads merged in deterministic dump order, parallel per-country shard builders and section writers, 4 MB block reads with 1 MB Linux stdin pipe sizing, and native `.zst` / multi-frame `pzstd` decompression directly inside `tachyon build --dump <file.zst>` with bounded 64 MB frame and line limits. Produces 100 % byte-identical `.idx` shards (`sha256` verified on Greece and all 220 planet shards).
- **Short pipe read handling for zstd magic detection:** `src/main.rs` now reads up to 4 initial bytes in a loop before checking `dump::is_zstd`, so compressed pipes delivering fewer than 4 bytes on the first `read()` are never misclassified as plain text.
- **Kind-aware forward-search deduplication (#30):** Both per-shard deduplication (`src/search.rs`) and cross-shard merge (`src/world.rs`) now include `e.kind` in the 400 m same-name collapse check while still deduplicating identical `(osm_type, osm_id)` records across shards and same-kind duplicates (such as two pieces of one street or a station and its platform). Fixes `q=Len&limit=50` where the residential street `Len` previously suppressed the `place=locality` `Len` (Arosa, node `7471421788`) 152 m away. Works immediately on existing `v3` shards without rebuilding.
- **Prebuilt GHCR shards workflow:** Updated `.github/workflows/shards.yml` to pass `.jsonl.zst` dumps directly to `tachyon build --dump` instead of piping through external `zstd -dc`.

### Before vs after (`v0.1.14` vs `v0.1.15`, release build)

Measured on the same machine:

| Metric | `v0.1.14` | `v0.1.15` | Delta |
| --- | ---: | ---: | ---: |
| **Greece dump build (`dump-gr`, 642,913 objects)** | 5.23 s | **2.24 s** (byte-identical `sha256`) | **2.33x faster** |
| **Planet dump build (PR #31, 220 shards, `--threads 30`)** | 1,679 s | **430 s** (all 220 shards byte-identical) | **3.90x faster** |
| **CH `q=Len&limit=50` (#30, existing `ch.idx`)** | `place=locality` `Len` (`7471421788`) suppressed | **present at rank #3** (street #1, locality #3) | **Fixed (#30)** |
| **AT sealed drawn accuracy** (`at-drawn-20261208`, 5,216 queries) | 4,959 / 5,216 (MRR 0.9593) | **4,959 / 5,216 (MRR 0.9593)** | **+0.000 (0 regressions)** |

## 0.1.14 (2026-12-10)

Locality-qualified postcode search (`9490 Vaduz`, `8001 Zürich`, `8200 Schaffhausen`), country-shaped postcode routing (`1012 AB`, `SW1A 1AA`, `K1A 0B1`, `00-001`, `1000-001`), world-shard landmark routing and translated-name full-exact scoring for POIs, typo/prefix coverage on alternate names (`Lisbn` -> Lisbon), and calibrated category-in-town scoring (+7 net on AT sealed drawn and +14 net on DE sealed view). Thanks to @heldchen (Thomas, #28) and @kamenxrider (#29).

### Fixes and improvements
- **Postcode + locality search (#28, #29):** In `src/search.rs`, when a query mixes text words with a 3+ digit number that exists in the shard dictionary (such as `place=postcode` features like `9490`, `8001`, `8200`, or `1012`), `run()` now also gathers postings for that dictionary number (bounded to 512 entries when <= `CAP_BYTES`). Fixes `9490 Vaduz`, `8001 Zürich`, and `8200 Schaffhausen` under `osm_tag=place:postcode` as well as Dutch postcodes (`1012 AB` Amsterdam) on existing `v3` shards without rebuilding.
- **No-position landmark and postcode routing (#29):**
  - Added `postcode_country()` in `src/world.rs` to route unambiguous country postcode shapes straight to their country shard (`NL`, `GB`, `CA`, `PL`, `PT`).
  - `World::named()` now includes `world.idx` POIs (`kind == 2`) alongside places (`kind == 0`).
  - Positionless multi-shard searches query `world.idx` first (zero extra `world.idx` work) and include the countries of its top hits in the routed country shards, fixing `Eiffel Tower` (`fr`), `Eiffel Tower Paris` (`fr`), `Colosseum` (`it`), `Acropolis` (`gr`), `Via del Corso` (`it`), `Lisbn` (`pt`), and `Temple Bar` (`ie`).
  - Lowered `worldwide()` POI importance threshold in `src/main.rs` from `0.45` to `0.38` (so global landmarks like Marina Bay Sands are included on rebuilt `world.idx`) and added `"province"` to `PLACE_VALUES` in `src/dump.rs` (so `Tokyo` / `place=province` builds as `Kind::Place`).
- **Translated-name POI scoring and alternate-name typo/prefix coverage (#29):**
  - Extended translated-name `full_exact` promotion in `src/search.rs` from `kind == 0` to `kind == 0 || kind == 2`, so landmarks matched by their full English/translated name (`Eiffel Tower` -> `Tour Eiffel`, `Colosseum` -> `Colosseo`, `Acropolis` -> `Ακρόπολη`) outrank small local replicas and namesakes.
  - Tracked `alt_any_mask` so prefix and typo matches on alternate/English names (`Lisbn` -> `Lisboa`/`Lisbon`, `Toky` -> `Tokyo`) retain alternate-name coverage instead of dropping to `cov = 0`.
- **Category-in-town calibration (#29):**
  - Required at least 4 characters on the trailing query word before a prefix match can trigger a category word (`cls`), preventing abbreviated street suffixes (`"street"` -> `"st"`) from matching `"bus stop"` on queries like `Baker Street`.
  - Scaled `kind_town` bonus from `2.5` to `1.85` (for city/district/locality matches) and `1.1` (for distant county/state matches), so exact full-name landmarks (`Central Park`, `Temple Bar`) outrank accidental category+region coincidences while improving sealed AT and DE accuracy overall.

### Before vs after (`v0.1.12` vs `v0.1.14`, release build)

Measured on the same machine and existing `v3` shards (no shard rebuild; 3 alternating A/B throughput runs median, 8 server workers on CPUs 0-7, 16 load clients on CPUs 8-15, `--answer-cache-mb 0`):

| Metric | `v0.1.12` | `v0.1.14` | Delta |
| --- | ---: | ---: | ---: |
| **`9490 Vaduz` / `8001 Zürich` / `8200 Schaffhausen` (`osm_tag=place:postcode`, #28)** | 0 / 0 / 0 hits | **3 / 3 rank #1** | **Fixed (#28)** |
| **World no-position landmarks, lettered postcodes, typos, exact names (#29, 220 shards)** | 0 / 12 rank #1 | **12 / 12 rank #1** (`Eiffel Tower`, `Eiffel Tower Paris`, `Acropolis`, `Central Park`, `Colosseum`, `1012 AB`, `SW1A 1AA`, `K1A 0B1`, `Lisbn`, `Via del Corso`, `Temple Bar`, `Baker Street`) | **Fixed (#29)** |
| **AT sealed drawn accuracy** (`at-drawn-20261208`, 5,216 queries) | 4,952 / 5,216 | **4,959 / 5,216** | **+7 net** (stat. significant) |
| **DE sealed view accuracy** (`de-view-20261208`, 5,210 queries) | 4,836 / 5,210 | **4,850 / 5,210** | **+14 net** (stat. significant) |
| **AT forward load (`/api`, 16 clients)** | 28,477 req/s (p50 0.33 ms) | **28,603 req/s** (p50 0.33 ms) | **+0.44 %** |
| **`/reverse` unfiltered (16 clients)** | 5,707 req/s (p50 2.89 ms) | **5,670 req/s** (p50 2.91 ms) | -0.65 % (within noise) |

## 0.1.13 (2026-12-10)

Delimited text-table imports (`--txt`), UK postcode parsing and extra-word address fallback, `/reverse?layer=address` (every house number within radius, up to `limit=500`), preserved `osm_type` and `osm_id` on house-number hits, house-number grid-cell indexing fix, and extended 6-hour full-planet GHCR shard builds. Thanks to @tobwen (PR #26), @franklintra (PR #27), @devskale (#24), and @bator (#25).

### Features and fixes
- **Delimited text tables as a build source (`--txt`, PR #26):** `tachyon build --txt <file|-> --cc <code> --out <dir>` reads a delimited CSV/TSV/semicolon table with a header row (`.tsv`/`.tab` forces tab, otherwise sniffed from the first line; `--txt-separator` overrides; `--txt-mapping map.json` remaps header columns without changing values). Supports `name`, `street`, `housenumber`, `postcode`, `city`, `district`, `county`, `state`, `locality`, `lat`, `lon`, `importance`, `kind`, `type`, `key`/`value`, and `name_de`/`name_fr`/`name_it`/`name_en`, plus RFC 4180 quoting, UTF-8 validation with line numbers, skipped-row summaries, and `--register-at` composition.
- **UK postcodes and extra-word address fallback (PR #27):** Recognises split UK postcodes (such as `SW1A 1AA`) and adds a bounded fallback when an address query contains extra trailing words beyond the indexed street/place tokens.
- **`/reverse?layer=address` (#24):** Returns only house-number features (`osm_key=place`, `osm_value=house`, `type=house`) sorted by distance within `radius`, excluding streets, places, and named POIs. Lifts the per-street `keep=5` cap and the 3 km street-centroid guard, skips street polyline decoding when only addresses are requested, defaults `limit` to `50` and raises the cap to `500` exclusively for `layer=address`. Existing `layer=house`, `limit=1`, and unfiltered `/reverse` behaviour is unchanged. Works immediately on existing `v3` shards.
- **Preserve `osm_type` and `osm_id` on house-number hits (#25):** Added optional backwards-compatible shard sections `Sec::NumOsmOff` and `Sec::NumOsmData` storing per-type zigzag delta-encoded `(osm_type, osm_id)` for streets with OSM house numbers (~3.2 bytes/house, +1.6 % total size on `gr.idx`: 49.0 MB -> 49.8 MB). When an address register (`--register-at`) and OSM share a house number, the OSM identity is preserved, and dedicated `Kind::House` objects take precedence over named POIs at the same number. Read only during JSON formatting (zero search/reverse hot-path overhead); older shards without `NumOsmData` continue to open and serve seamlessly.
- **House-number grid-cell indexing fix:** Fixed `Builder::finish` passing `1e-7`-degree coordinates instead of `1e-5`-degree units when adding street house numbers to spatial grid cells (`push_cell(unit(hx), unit(hy))`), ensuring long streets without polylines are indexed in every cell their houses occupy.
- **Prebuilt GHCR planet shards workflow:** Raised `.github/workflows/shards.yml` job timeout from 180 to 360 minutes so the full-planet build (~360M objects + BEV Austria) completes with headroom.

### Before vs after (`v0.1.12` vs `v0.1.13`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, 16 load clients on CPUs 8-15, `--answer-cache-mb 0`):

| Metric | `v0.1.12` | `v0.1.13` | Delta |
| --- | ---: | ---: | ---: |
| **`/reverse?layer=address&limit=500` (Vienna Grillgasse 22, 100 m / 200 m / 500 m)** | not supported | **30 / 104 / 500 houses** (`non_house=0`, 7,139 req/s, p50 2.28 ms) | **Added (#24)** |
| **House-number `osm_type` / `osm_id` (rebuilt `gr.idx`, 180,304 houses)** | omitted | **preserved** (`+0.79 MB` / `+1.6 %` shard size, ~3.2 B/house) | **Fixed (#25)** |
| **AT forward load (`/api`, 16 clients)** | 29,022 req/s (p50 0.32 ms) | **29,028 req/s** (p50 0.32 ms) | **+0.02 % (unchanged)** |
| **`/reverse` unfiltered (16 clients)** | 5,755 req/s (p50 2.87 ms) | **5,680 req/s** (p50 2.90 ms) | -1.30 % (within noise) |
| **`/reverse?layer=street&limit=50` (16 clients)** | 7,897 req/s (p50 1.98 ms) | **7,766 req/s** (p50 2.01 ms) | -1.66 % (within noise) |
| **AT sealed accuracy** (`at-view-20261208`) | identical | **identical (+0.000)** | 0 regressions |
| **AT reverse accuracy** (`at-reverse-8`, 434 queries) | 329/434 | **329/434 (+0.000)** | 0 regressions |
| **DE sealed accuracy** (`de-view-20261208`) | identical | **identical (+0.000)** | 0 regressions |

## 0.1.12 (2026-12-10)

In-search filtering for `/api` and `/structured` (+79 % faster filtered forward search and no more post-filter truncation), zero-allocation `photon_json` and `keeps`, thread-local `/reverse` scratch (+10 % to +24 % faster `/reverse`), `bbox` whitespace/inversion validation, and street polylines for direct `--pbf` builds.

### Fixes and performance
- **In-search filtering for `/api` and `/structured`:** Added optional `Query::filter` and pushed `layer`, `osm_tag`, and `country` evaluation directly into `search::run` (using precomputed `allow_atype` flags and a reused per-class cache in `Scratch`) before candidate scoring and hit collection, plus deeper per-word posting walks on common filtered single-word queries. Fixes filtered forward queries like `q=Wien&osm_tag=amenity:cafe` returning `0` hits when the top unfiltered entries are other tags, and speeds up filtered `/api` requests by +79 %. Works immediately on existing `v3` shards without rebuilding.
- **Zero-allocation `World::photon_json` and `World::keeps`:** Replaced the temporary `Vec<(&'static str, String, bool)>` + sort + dedup loop in `World::photon_json` with direct streaming output in fixed alphabetical key order (`city` through `type`), eliminating 12-16 heap allocations per returned feature while staying byte-identical to `photon_json_tree`. Rewrote `World::keeps` to inspect class/country strings via borrowed scratch buffers with zero heap allocations.
- **Thread-local scratch in `World::reverse_filtered`:** Reused `HashSet`, `Vec`, per-class cache, and string buffers across requests via `REV_SCRATCH` (with zero-allocation `country` checks), lifting `/reverse` unfiltered throughput by +10 % and `/reverse?layer=street&limit=50` by +24 %.
- **`bbox` parsing and validation:** Trimmed whitespace when parsing `bbox` coordinates in `src/serve.rs` (matching `bad_params`, so `bbox=16.36, 48.20, 16.38, 48.22` is no longer silently dropped to `None`) and rejected inverted boxes (`west > east` or `south > north`) with HTTP 400.
- **Street polylines on `--pbf` builds:** `src/osm.rs` now populates `Place::lines` from each street way's sampled nodes (zero extra PBF reads or node memory), bringing direct `--pbf` shards to `/reverse` street-polyline parity with dump builds.

### Before vs after (`v0.1.11` vs `v0.1.12`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, `--answer-cache-mb 0`, no shard rebuild):

| Metric | `v0.1.11` | `v0.1.12` | Delta |
| --- | ---: | ---: | ---: |
| **`/api/?q=Wien&osm_tag=amenity:cafe&limit=10`** | 0 hits (`[]`) | **10 hits** (`Kaffee Alt Wien`, ...) | **Fixed** |
| **`/api/?q=Hauptstrasse&bbox=16.36, 48.20, 16.38, 48.22`** | 5 Austria-wide hits (`bbox` dropped) | **1 hit** (`Wiedner Hauptstrasse`) | **Fixed** |
| **Inverted `bbox` (`west > east`)** | HTTP 200 (`[]`) | **HTTP 400** | **Fixed** |
| **`/api?q=Wien&layer=street&limit=10` throughput** | 5,246 req/s | **9,415 req/s** | **+79.48 %** |
| **`/reverse?layer=street&limit=50` throughput** | 15,739 req/s | **19,565 req/s** | **+24.30 %** |
| **`/reverse` unfiltered throughput** | 16,698 req/s | **18,387 req/s** | **+10.12 %** |
| **`/reverse?osm_tag=amenity` throughput** | 22,244 req/s | **22,926 req/s** | **+3.07 %** |
| **AT forward load (`at-drawn-7`, 16 clients)** | 24,448 req/s (p50 0.4 ms) | **24,862 req/s** (p50 0.4 ms) | **+1.69 %** |
| **AT sealed accuracy** (`at-drawn-20261208`, 5,216 queries) | 4,952/5,216 (MRR 0.9582) | **4,952/5,216 (MRR 0.9582)** | 0 regressions |
| **AT reverse accuracy** (`at-reverse-8`, 434 queries) | 329/434 (MRR 0.8218) | **329/434 (MRR 0.8218)** | 0 regressions |

## 0.1.11 (2026-12-10)

Spatial candidate gathering for `bbox`-only forward searches and full-length street polyline coverage for `/reverse`. Thanks to @heldchen (Thomas, #23) and @devskale (#18, PR #22).

### Fixes and performance
- **Forward search with `bbox` without `lat`/`lon` (#23):** For common query words whose posting list exceeds `CAP_BYTES` (such as `Hauptstrasse` in Switzerland), `search::run` previously walked spatial grid cells only when both `lon` and `lat` were supplied, so a `bbox`-only query (`q=Hauptstrasse&bbox=7.29489,47.12259,7.29889,47.12659`) discarded the local street before the bounding-box check ran. Added `in_bbox()` to walk the grid cells inside the bounding box directly (falling back to `around()` at the map or box centre for large boxes > 256 cells, and scanning all cell entries on tiny boxes <= 9 cells if the posting set overflows), and filtered `World::route` place-name picks against `bbox` shards so out-of-box namesakes never starve in-box shards. Works immediately on existing `v3` shards without rebuilding.
- **Full-length street polylines for `/reverse` (#18, PR #22):** `tachyon build` previously kept only the first 16 line pieces per merged street in dump order (8 per dump entry, 32 points each), leaving long streets like Simmeringer Hauptstrasse in Vienna blind along parts of their length on `/reverse?layer=street`. The builder now retains up to 512 pieces per street (16 per dump entry, 64 simplified points each) and subsamples streets with more than 64 lines round-robin across 2D 4x4 sub-cell spatial buckets (protecting both east-west and north-south side arms and U-turns within a single cell, with deterministic bucket ordering). Backwards-compatible with existing `v3` shards (rebuild shards to populate the wider street geometry; adds ~0.36 % to `at.idx`).

### Before vs after (`v0.1.10` vs `v0.1.11`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, 16 load clients on CPUs 8-15, `--answer-cache-mb 0`):

| Metric | `v0.1.10` | `v0.1.11` | Delta |
| --- | ---: | ---: | ---: |
| **CH+LI `q=Hauptstrasse` + `bbox` only (#23)** (Aegerten) | 0 hits (`X-Shards: ch`) | **1 hit (`902308771`, Hauptstrasse, Aegerten)** | **Fixed (#23)** |
| **Vienna long-street `/reverse` coverage (#18, PR #22, rebuilt `at.idx`)** | 242 blind points across 213 streets | **0 blind points** (2D 4x4 sub-cell bucketing) | **Fixed (#18)** |
| **AT forward accuracy** (`at-drawn-7`, 979 queries) | 952/979 (MRR 0.9825) | **952/979 (MRR 0.9825)** | 0 regressions |
| **AT forward throughput** (`at.idx`, 16 clients) | 24,516 req/s (p50 0.4 ms / p95 2.0 ms) | 24,442 req/s (p50 0.4 ms / p95 2.0 ms) | -0.30 % (unchanged) |

## 0.1.10 (2026-12-10)

Numeric postcode prefix autocomplete and dictionary-aware multi-shard routing for numeric-only queries. Thanks to @heldchen (Thomas, #21).

### Fixes and performance
- **Numeric postcode prefix autocomplete (#21):** When a query contains only numeric tokens (such as `949` or `800` while typing a postcode), `search_shard` already clears `nums` and searches the tokens against the shard dictionary, and now also sets `last_text = true` so the trailing numeric token enables prefix expansion (`dict.prefix_range`). Exact lookups (`9490`, `8001`) keep full-exact ranking, street + house number queries (`Mariahilfer Strasse 120`) are untouched, and the fix works immediately on existing `v3` shards without rebuilding.
- **Numeric-only multi-shard routing (#21):** In `World::guess`, digit tokens are only skipped when the query also contains text words (for house numbers). For numeric-only queries like `949` or `800`, `guess()` now checks each shard's `WordBloom` and dictionary prefix range so only shards that actually index matching postcodes/numbers are queried (`X-Shards: li` for `949` and `X-Shards: ch` for `800` instead of fanning out to both).

### Before vs after (`v0.1.9` vs `v0.1.10`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, 16 load clients on CPUs 8-15, `--answer-cache-mb 0`, no shard rebuild):

| Metric | `v0.1.9` | `v0.1.10` | Delta |
| --- | ---: | ---: | ---: |
| **CH+LI `q=949` (`osm_tag=place:postcode`)** | 0 hits (`X-Shards: ch,li`) | **9 hits (`9490`-`9498`, `X-Shards: li`)** | **Fixed (#21), 1 shard** |
| **CH+LI `q=800` (`osm_tag=place:postcode`)** | 0 hits (`X-Shards: ch,li`) | **7 hits (`8001`-`8008`, `X-Shards: ch`)** | **Fixed (#21), 1 shard** |
| **CH+LI `q=9490` / `q=8001`** | 1 hit (`X-Shards: ch,li`) | **1 hit (`X-Shards: li` / `ch`)** | **Half shards queried** |
| **AT sealed accuracy** (`at-drawn-20261208`, 5,216 queries) | 4,952 Top-1 (MRR 0.9582) | **4,952 Top-1 (MRR 0.9582)** | 0 regressions |
| **AT forward throughput** (`at.idx`, 16 clients) | 24,519 req/s (p50 0.4 ms / p95 2.0 ms) | 24,447 req/s (p50 0.4 ms / p95 2.0 ms) | -0.29 % (unchanged) |

## 0.1.9 (2026-12-10)

Preserved `address_type` for non-place, non-street features (fixing postcode centres being classified as `type=house` instead of `type=other` and excluded by `layer=other`), Homebrew tap installation, and resumable planet downloads for the prebuilt shard workflow. Thanks to @heldchen (Thomas, #20).

### Fixes and packaging
- **Preserve POI `address_type` and `layer` classification (#20):** `Builder::add` now records `format::atype(&p.atype)` in the low 4 bits of `Ent::rank` for `Kind::Poi` entries (0 extra bytes in the shard format, defaulting to `0` = `house` when omitted) and `osm.rs` assigns matching `address_type` values (`other` for `place=postcode`, `natural=*`, `leisure=park|nature_reserve`; `locality` for `place=square`) on direct PBF builds. `World::reverse_filtered`, `World::photon_json`, `World::photon_json_tree`, and `World::hit_tags` now read `ATYPE[(e.rank & 15).min(8)]` uniformly for places and POIs, so `place:postcode` features (such as `9490` Vaduz, `8001` Zurich, `8200` Schaffhausen, `104 31` Athens) return `type=other`, match `layer=other`, and are excluded from `layer=house`. Fully backwards-compatible with existing `v3` shards (rebuild shards to pick up the stored `address_type` bits).
- **Homebrew tap:** Added `brew install marselnenaj/tap/tachyon` to `README.md`.
- **Prebuilt OCI shards workflow:** Switched `.github/workflows/shards.yml` from single-stream piping to resumable downloads (`curl -C -` with automatic retries) so transient TLS resets during full-planet builds never abort the build.

### Before vs after (`v0.1.8` vs `v0.1.9`, release build)

Measured on the same machine (3 alternating A/B runs median, 8 server workers on CPUs 0-7, `--answer-cache-mb 0`, `at.idx`):

| Metric | `v0.1.8` | `v0.1.9` | Delta |
| --- | ---: | ---: | ---: |
| **Postcode classification (#20)** (`104 31` Athens, rebuilt `gr.idx`) | `type=house`, excluded by `layer=other` | **`type=other`**, returned by `layer=other`, excluded by `layer=house` | **Fixed (#20)** |
| **`/api` forward throughput** (`at.idx`, 8 workers) | 23,126 req/s | **23,558 req/s** | +1.87 % |
| **`/reverse` unfiltered throughput** (`at.idx`, 8 workers) | 17,352 req/s | 17,309 req/s | -0.25 % (unchanged) |
| **`/reverse?layer=street` throughput** (`at.idx`, 8 workers) | 16,490 req/s | 16,474 req/s | -0.10 % (unchanged) |
| **`/reverse?layer=other` throughput** (`at.idx`, 8 workers) | 22,902 req/s | **23,267 req/s** | +1.59 % |
| **`/reverse?osm_tag=amenity` throughput** (`at.idx`, 8 workers) | 22,707 req/s | 22,501 req/s | -0.91 % (unchanged) |
| **AT reverse accuracy** (`at-reverse-8`, existing `at.idx`) | 329/434 (MRR 0.8218) | 329/434 (MRR 0.8218) | 0 regressions |

## 0.1.8 (2026-12-10)

In-search filtering for `/reverse` (fixing `layer` / `osm_tag` truncation and speeding up filtered reverse lookups by +47 % to +66 %), consistent decimal MB formatting across CLI commands, and `/reverse` radius unit docs. Thanks to @devskale (#17) and @rxolve (#16).

### Fixes and performance
- **In-search `/reverse` filtering (#17):** Added `World::reverse_filtered` and wired `GET /reverse` directly into it instead of pulling a fixed 200-candidate pool and post-filtering. Excluded layers (such as house numbers when `layer=street` or `osm_tag=amenity` is requested) no longer fill the candidate pool or trigger house-number scans, precomputed layer flags reject non-matching kinds before distance math, and a lazy per-class cache evaluates each distinct `osm_tag` class at most once per shard instead of once per visited entry. Works immediately on existing `v3` shards without rebuilding.
- **Consistent decimal `MB` output (#16):** `tachyon build` and `tachyon serve` now format byte sizes as decimal `MB` (`bytes as f64 / 1e6`, one decimal place) matching `tachyon info`, so all three commands report the same number and small shards show `0.5 MB` instead of `0 MB`.
- **Docs (#17):** Documented `radius` unit and bounds (`km`, default `1.0`, clamped `0.01`-`5.0`) in the `GET /reverse` endpoint table in `README.md`.

### Before vs after (`v0.1.7` vs `v0.1.8`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, load generator on CPUs 8-15, `--answer-cache-mb 0`, no shard rebuild):

| Metric | `v0.1.7` | `v0.1.8` | Delta |
| --- | ---: | ---: | ---: |
| **Grillgasse 22, Wien (`layer=street`, `limit=50`, `radius=0.5`)** | 17 unique streets (357 us) | **50 unique streets** (**233 us**) | **Fixed (#17), -35 % latency** |
| **`/reverse?layer=street` throughput** (`at.idx`, 8 workers) | 25,861 req/s (p50 0.21 ms / p95 1.00 ms) | **38,113 req/s** (**p50 0.14 ms / p95 0.70 ms**) | **+47.38 %** |
| **`/reverse?osm_tag=amenity` throughput** (`at.idx`, 8 workers) | 27,696 req/s (p50 0.18 ms / p95 1.01 ms) | **45,916 req/s** (**p50 0.09 ms / p95 0.68 ms**) | **+65.79 %** |
| **`/reverse` unfiltered throughput** (`at.idx`, 8 workers) | 31,401 req/s (p50 0.14 ms / p95 0.97 ms) | 31,070 req/s (p50 0.14 ms / p95 0.99 ms) | -1.05 % (p50 unchanged) |
| **`/api` DE forward throughput** (`de.idx`, 8 workers) | 13,677 req/s (p50 0.21 ms / p95 2.21 ms) | 13,652 req/s (p50 0.21 ms / p95 2.22 ms) | -0.18 % (unchanged) |
| **AT / GR reverse accuracy** (`at-reverse-8`, `gr-reverse-8`) | 329/434 (AT), 328/440 (GR) | 329/434 (AT), 328/440 (GR) | 0 regressions |

## 0.1.7 (2026-12-10)

Per-house postcode preservation on multi-postcode streets, typo-tolerant routing for regional multi-shard deployments without a map position, and consensus voting for localized admin names. Thanks to @heldchen (Thomas, #14, #15).

### Fixes and data quality
- **Per-house postcode preservation (#14):** When a street spans multiple postcodes or merges an early segment carrying a minority/PO-box postcode (e.g. `Bahnhofstrasse 21, 8200 Schaffhausen` returning `8201` or `Bahnhofstrasse 17, 8001 Zurich` returning `8021`), `Builder::attach_houses` now assigns the majority house postcode to the main street and splits houses with a different explicit postcode into dedicated postcode pieces so every house returns its exact postcode from the dump (requires rebuilding shards; adds only +0.09 % entries on Germany).
- **Typo-tolerant routing on regional multi-shard deployments (#15):** When searching without `lat`/`lon` across multiple country shards without `world.idx` (e.g. `ch.idx` + `li.idx`, or any regional setup with up to 16 country shards) or with a regional `bbox`, fall back to typo-tolerant search across the bounded candidate shards whenever exact-word routing finds no hits. Exact queries keep their single-shard fast path (`X-Shards: ch`), and large planet deployments without a regional `bbox` never fan out. Works immediately on existing `v3` shards without rebuilding.
- **Consensus voting for localized admin names:** Replaced first-seen `or_insert` in `Builder` with per-`(adm, field, lang)` majority voting against the local name so a single mistagged border object in a Photon dump (e.g. a shop with `addr:city=Ismaning` inside `Unterfohring`) cannot poison the shared admin tuple for an entire town. Also keeps country names ahead of translated state/county names in `far` and trims 4-word builder-time dictionary compounds (already handled at query time since `v0.1.2`), shrinking rebuilt `de.idx` from 605 MB to 590 MB and trimming 246k noise words.

### Before vs after (`v0.1.6` vs `v0.1.7`, release build)

Measured on the same machine (3 alternating A/B runs median, 8 server workers on CPUs 0-7, load generator on CPUs 8-15, `--answer-cache-mb 0`):

| Metric | `v0.1.6` | `v0.1.7` | Delta |
| --- | ---: | ---: | ---: |
| **Swiss house postcodes (#14)** (rebuilt CH+LI) | `8201` (Schaffhausen), `8021` (Zurich) | **`8200`** (Schaffhausen), **`8001`** (Zurich) | **Fixed (#14)** |
| **Multi-shard typo without map position (#15)** (`ch+li`, `lausanme`) | Empty (`X-Shards` empty) | **`Lausanne`** (`X-Shards: ch,li`, exact `lausanne` stays `ch`) | **Fixed (#15)** |
| **DE sealed accuracy** (5,210 queries, existing shard) | 4,836 Top-1 (92.82 %), MRR 0.9386 | **4,836** Top-1 (**92.82 %**), MRR **0.9386** | 0 regressions |
| **DE sealed accuracy** (5,210 queries, rebuilt `de.idx`) | 4,836 Top-1 (old shard) | **4,834** Top-1 (rebuilt shard, 590 MB) | Level (`+0.000 [-0.001, +0.001]`) |
| **DE throughput** (`de.idx`, 8 workers) | 13,748 req/s (p50 0.21 ms / p95 2.21 ms) | 13,740 req/s (p50 0.21 ms / p95 2.21 ms) | -0.06 % (unchanged) |
| **AT throughput** (`at.idx`, 8 workers) | 28,982 req/s (p50 0.12 ms / p95 1.13 ms) | 28,991 req/s (p50 0.12 ms / p95 1.13 ms) | +0.03 % (unchanged) |
| **World throughput** (220 shards, DE load) | 8,504 req/s (p50 0.41 ms / p95 3.31 ms) | 8,504 req/s (p50 0.40 ms / p95 3.31 ms) | +0.00 % (unchanged) |

## 0.1.6 (2026-12-10)

English/translated place-name ranking fix, localized administrative fields (`city`, `district`, `county`, `state`, `locality`), and byte-reproducible PBF and Austrian address-register builds. Thanks to @weiserhase (Jan Keller, #8, #9, PR #11, PR #12) and @kamenxrider (#10).

### Search and multilingual output
- **Translated place-name ranking (#10):** Score exact translated place names (`name:en`, `name:de`, `name:fr`, `name:it`, such as `Rome`, `Athens`, `Venice`, `Naples`, `Warsaw`, `Brussels`, `Cologne`, `Vienna`, `Munich`, `Milan`, `Florence`, `Prague`) on par with primary local names instead of docking them behind small US/foreign namesakes. Works immediately on existing `v3` shards without rebuilding.
- **Localized administrative fields (#10):** Added optional backwards-compatible `Sec::AdmLangNames` section (section 32) to `v3` shards storing translated `city`, `district`, `county`, `state`, and `locality` names (`en`, `de`, `fr`, `it`) from both GraphHopper dumps and OSM PBF boundaries, indexed for cross-language search and returned when `?lang=` is requested (e.g. `Athens&lang=en` returns `state: "Attica"` and `county: "Regional Unit of Central Athens"`, while omitting `lang` preserves the local script). Older `v3` shards without section 32 continue to open seamlessly.

### Reproducible builds and hardening
- **Deterministic PBF builds (#8, PR #12 by @weiserhase):** Sort boundary relations by relation ID and hand parsed PBF place batches to the builder in block order so builds are byte-identical across runs and `--threads` counts.
- **Bounded sliding-window backpressure on PBF builds:** Gate worker block claims behind a `Condvar` sliding window (`max(threads * 2, 64)` blocks) with error/drop wakeups so out-of-order waiting batches stay memory-capped on large extracts without risking a channel deadlock.
- **Deterministic `--register-at` builds (#9, PR #11 by @weiserhase):** Sort register `most` and `above` street maps by street ID before numbering place tuples, plus a roundtrip regression test in `tests/roundtrip.rs` verifying byte-identical register builds.

### Before vs after (`v0.1.5` vs `v0.1.6`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, load generator on CPUs 8-15, `--answer-cache-mb 0`, no shard rebuild):

| Metric | `v0.1.5` | `v0.1.6` | Delta |
| --- | ---: | ---: | ---: |
| **European cities in English** (220-shard planet) | Local US namesakes outranked `Rome`, `Athens`, `Venice`, `Naples`, etc. | **12 / 12 Top-1** (`Rome`, `Athens`, `Venice`, `Naples`, `Warsaw`, `Brussels`, `Cologne`, `Vienna`, `Munich`, `Milan`, `Florence`, `Prague`) | **Fixed (#10)** |
| **GR sealed accuracy** (4,575 queries) | 4,281 Top-1 (93.57 %), MRR 0.9524 | **4,296** Top-1 (**93.90 %**), MRR **0.9550** | **+15 Top-1 / +11 Top-3** (`latin letters` 332 -> 348/400, significant) |
| **JP sealed accuracy** (5,291 queries) | 4,904 Top-1 (92.69 %), MRR 0.9415 | **4,907** Top-1 (**92.74 %**), MRR **0.9418** | **+3 Top-1** (0 regressions) |
| **AT / DE sealed accuracy** (10,426 queries) | 4,871 / 4,836 Top-1 | 4,871 / 4,836 Top-1 | 0 regressions |
| **DE throughput** (`de.idx`, 8 workers) | 13,681 req/s (p50 0.21 ms / p95 2.20 ms) | 13,723 req/s (p50 0.21 ms / p95 2.20 ms) | +0.31 % (unchanged) |
| **AT throughput** (`at.idx`, 8 workers) | 28,658 req/s (p50 0.12 ms / p95 1.14 ms) | 28,599 req/s (p50 0.12 ms / p95 1.14 ms) | -0.21 % (unchanged) |
| **World throughput** (220 shards, DE load) | 8,340 req/s (p50 0.42 ms / p95 3.36 ms) | 8,323 req/s (p50 0.42 ms / p95 3.36 ms) | -0.20 % (unchanged) |

## 0.1.5 (2026-12-09)

- **macOS build fix:** Gate Linux-only `memmap2::Advice::PopulateRead` behind `#[cfg(target_os = "linux")]` in `Shard::warm` so `aarch64-apple-darwin` (Apple Silicon) builds cleanly alongside `linux-x86_64-musl` and `linux-aarch64-musl` with prebuilt tarballs + `SHA256SUMS` attached to GitHub Releases.

## 0.1.4 (2026-12-09)

HTTP server DoS hardening, optional `--cors-origin` support, multi-house reverse geocoding, and automated prebuilt release binaries.

### Security and HTTP server
- **Optional `--cors-origin <origin>`:** Supports `*` or a single origin (e.g. `https://example.com`), validates against CRLF/whitespace header injection at startup, handles `OPTIONS` preflight with `204 No Content`, and emits proper `Vary: Origin` / `Vary: Origin, Accept-Encoding` headers. Off by default so reverse proxies do not duplicate headers.
- **DoS and parameter hardening:** Caps query parameters (`MAX_PARAMS = 64`) and `osm_tag`/`layer` filters (`16` each) to block CPU amplification from huge query strings, enforces geographic coordinate bounds (`lat` in `[-90, 90]`, `lon` in `[-180, 180]`, valid `bbox`), bounds leading blank lines (`MAX_BLANK_LINES = 4`), adds a 100 ms write timeout on `503` connection-cap rejections, guards the active connection counter with RAII `ConnGuard` so panics cannot leak connection slots, and recovers cleanly from poisoned locks on `/health`, `/status`, and `/metrics`.

### Reverse geocoding and releases
- **Multi-house reverse lookup (`World::reverse`):** Keep up to `limit` (capped at 5) nearest house numbers per street using a fixed stack buffer instead of dropping all but one house per street, lifting house-level Top-3 recall in Austria from 77.3 % to 90.9 % and in Greece from 70.0 % to 90.0 % with zero heap allocation and no shard rebuild.
- **Prebuilt release binaries:** Added `.github/workflows/release.yml` to automatically attach static `linux-x86_64-musl`, `linux-aarch64-musl`, and `macos-arm64` tarballs plus `SHA256SUMS` to every GitHub release.

### Before vs after (`v0.1.3` vs `v0.1.4`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, load generator on CPUs 8-15, `--answer-cache-mb 0`, no shard rebuild):

| Metric | `v0.1.3` | `v0.1.4` | Delta |
| --- | ---: | ---: | ---: |
| **AT reverse house Top-3** (`at-reverse-8`, 110 houses) | 85 / 110 (77.3 %), total MRR 0.8091 | **100 / 110 (90.9 %)**, total MRR **0.8218** | **+15 houses Top-3 (+13.6 pts)** |
| **GR reverse house Top-3** (`gr-reverse-8`, 110 houses) | 77 / 110 (70.0 %), total MRR 0.8087 | **99 / 110 (90.0 %)**, total MRR **0.8303** | **+22 houses Top-3 (+20.0 pts)** |
| **DE throughput** (`de.idx`, 8 workers) | 13,717 req/s (p50 0.21 ms / p95 2.20 ms) | 13,744 req/s (p50 0.21 ms / p95 2.19 ms) | +0.20 % (unchanged) |
| **AT throughput** (`at.idx`, 8 workers) | 28,593 req/s (p50 0.12 ms / p95 1.14 ms) | 28,648 req/s (p50 0.12 ms / p95 1.14 ms) | +0.19 % (unchanged) |
| **World throughput** (220 shards, DE load) | 8,457 req/s (p50 0.41 ms / p95 3.30 ms) | 8,469 req/s (p50 0.41 ms / p95 3.34 ms) | +0.14 % (unchanged) |

## 0.1.3 (2026-12-09)

Fix for abbreviated English street directionals (`N`/`S`/`E`/`W`, `NE`/`NW`/`SE`/`SW`) without requiring any shard rebuild (thanks to @Gerry9000, #7).

### Fixes
- **Directional guard in house-number parser (#7):** Keep single-letter cardinal directionals (`N`, `S`, `E`, `W`) in `Parsed.text` when followed by street words (`350 N State St Salt Lake City`, `Salt Lake City, 350 N State St`, `Salt Lake City 350 N State St`, `1200 E Main St`) instead of attaching them to the house number (`350n`), while preserving spaced European house-number suffixes (`Hauptstraße 12 e`, `Hauptstraße 12 e, Wien`, `Hauptstraße 12 e Wien`, `12 e, Wien`, `12 A Hauptstraße`, `Mariahilfer Straße 12 a, Wien`).
- **Query-time English directional expansion (#7):** Expand cardinal and intercardinal directionals (`n` <-> `north`, `s` <-> `south`, `e` <-> `east`, `w` <-> `west`, `ne` <-> `northeast`, `nw` <-> `northwest`, `se` <-> `southeast`, `sw` <-> `southwest`) in `expand_inner` and `World::guess` on English shards (`EN`), plus terminal prefix completion (`northw` -> `nw`). Works immediately on existing `v3` shards without rebuilding, keeps `'s` possessives (`St. James's Square`) separate from `south`, and preserves exact tie-breaking for literal letter streets (`Avenue N`).
- **Regression tests:** Added parser, directional alias, and roundtrip tests covering `350 N State St`, `Salt Lake City, 350 N State St`, `350 N. State St`, `350 State St N`, `N State St`, `350 NW Glisan St`, and `Avenue N`.

### Before vs after (`v0.1.2` vs `v0.1.3`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, load generator on CPUs 8-15, `--answer-cache-mb 0`, no shard rebuild):

| Metric | `v0.1.2` | `v0.1.3` | Delta |
| --- | ---: | ---: | ---: |
| **US abbreviated directional checks** (`us.idx` / World) | Wrong direction / POI (`South State St`, `Sip N Dip`, `Northeast Glisan St`) | **Exact Top-1 parity** (`North State Street 350`, `Northwest Glisan Street`, `East Main Street 1200`, `Avenue N`) | **Fixed (#7)** |
| **US accuracy (`mixed-view-8`, `us`)** | 130 / 154 Top-1, MRR 0.8491 | 130 / 154 Top-1, MRR 0.8491 | 0 regressions |
| **DE throughput** (`de.idx`, 8 workers) | 13,705 req/s (p50 0.21 ms / p95 2.20 ms) | 13,695 req/s (p50 0.21 ms / p95 2.21 ms) | -0.07 % (unchanged) |
| **AT throughput** (`at.idx`, 8 workers) | 28,560 req/s (p50 0.12 ms / p95 1.14 ms) | 28,545 req/s (p50 0.12 ms / p95 1.14 ms) | -0.05 % (unchanged) |
| **World throughput** (220 shards, DE load) | 8,411 req/s (p50 0.41 ms / p95 3.34 ms) | 8,346 req/s (p50 0.41 ms / p95 3.37 ms) | -0.77 % |
| **US throughput** (`us.idx`, 8 workers) | 7,976 req/s (p50 0.60 ms / p95 3.27 ms) | 7,700 req/s (p50 0.68 ms / p95 3.27 ms) | -3.46 % (p95 unchanged) |

## 0.1.2 (2026-12-09)

Query-time compound suffix splitting for hyphenated street names typed without hyphens (no shard rebuild required), stronger first-letter typo recall on German/Austrian streets, and benchmark docs cleanup.

### Search and routing
- **Half-hyphenated street names without hyphens:** Split German and Dutch compound street tokens at query time when all resulting parts exist in the shard dictionary (e.g. `Franz Josefskai` -> `Franz-Josefs-Kai`, `Maria Theresienstraße` / `Maria Theresienstr` -> `Maria-Theresien-Straße`, `Kurt Schumacherstraße` -> `Kurt-Schumacher-Straße`, `Karl Marxallee` -> `Karl-Marx-Allee`, `Otto Suhrallee` -> `Otto-Suhr-Allee`, `Sankt Veitgasse` -> `St.-Veit-Gasse`). Works immediately on existing `v3` shards without rebuilding.
- **World shard routing:** `World::guess` recognizes split compound suffixes (including prefixes on the trailing word), routing queries like `Franz Josefskai Wien` and `Maria Theresienstraße Innsbruck` directly to the right country shard.
- **First-letter typo recovery on compounds:** When a typo scan still fails to find a full match, fall back to splitting unknown compound street words only on shards that know the remaining query words.
- **Builder:** Widen joined compound indexing for future shard builds from 2-3 words to 2-4 words (up to 40 characters).
- **Docs and bench scripts:** Cleaned remaining internal references and broken doc links in `docs/benchmark.md` and `bench/`.

### Before vs after (`v0.1.1` vs `v0.1.2`, release build)

Measured on the same machine and existing `v3` shards (3 alternating A/B runs median, 8 server workers on CPUs 0-7, load generator on CPUs 8-15, `--answer-cache-mb 0`, no shard rebuild):

| Metric | `v0.1.1` | `v0.1.2` | Delta |
| --- | ---: | ---: | ---: |
| **AT sealed accuracy** (5,216 queries) | 4,844 Top-1 (92.87 %), 4,972 Top-3, MRR 0.9414 | **4,871** Top-1 (**93.39 %**), **5,003** Top-3, MRR **0.9469** | **+27 Top-1 / +31 Top-3** (0 regressions, `typo/first` 93 -> 119/160) |
| **DE sealed accuracy** (5,210 queries) | 4,818 Top-1 (92.48 %), 4,919 Top-3, MRR 0.9349 | **4,836** Top-1 (**92.82 %**), **4,940** Top-3, MRR **0.9386** | **+18 Top-1 / +21 Top-3** (0 regressions, `typo/first` 93 -> 110/160) |
| **Half-hyphenated DACH street checks** (AT/DE/World) | 0 / 12 Top-1 | **12 / 12 Top-1** | **+12 / 12** |
| **DE throughput** (`de.idx`, 8 workers) | 13,887 req/s (p50 0.21 ms / p95 2.18 ms / p99 3.15 ms) | 13,739 req/s (p50 0.21 ms / p95 2.20 ms / p99 3.22 ms) | -1.1 % (p50 unchanged) |
| **AT throughput** (`at.idx`, 8 workers) | 29,435 req/s (p50 0.12 ms / p95 1.11 ms / p99 1.71 ms) | 28,529 req/s (p50 0.12 ms / p95 1.14 ms / p99 1.74 ms) | -3.1 % (p50 unchanged) |
| **World throughput** (220 shards, DE load) | 9,001 req/s (p50 0.39 ms / p95 3.10 ms / p99 5.35 ms) | 8,801 req/s (p50 0.40 ms / p95 3.16 ms / p99 5.74 ms) | -2.2 % |

## 0.1.1 (2026-12-09)

Security hardening, search/reverse fixes, and official multi-arch Docker support.

### Security
- **Reverse lookup DoS fix:** Deduplicate visited entries in `World::reverse` with a `HashSet` and cap visited entries per request (`25,000`), eliminating quadratic CPU exhaustion on large-radius reverse lookups near dense cities.
- **HTTP server hardening:** Keep `force_close` separate from `Connection: keep-alive` so requests with a `Content-Length` body can never smuggle a follow-up request, and enforce a 5-second total request-head deadline against slowloris clients.
- **Shard validation on open:** Validate all internal offset tables (`PostOff`, `AdmOff`, `AdmMemOff`, `ClsOff`, `StrBlocks`, `DictBlocks`, `GridOff`, `EntBlocks`, `GeomOff`) and word-metadata section lengths in `Shard::open` so malformed shards are rejected before going live.
- **Builder and PBF hardening:** Sanitize `country_code` before constructing shard filenames (`^[a-z0-9_]{1,16}$`), bound PBF header and decompressed blob sizes (`64 KB` / `64 MB`), cap in-flight dump parser batches, and prune stale multi-part shard files after rebuilds.
- **Zero-query-logging privacy:** Remove query words from `TACHYON_TRACE` output (keep word count, timings, and counts only).
- **Load generator hardening:** Enforce bounded line, header, trailer, and body limits with zero-allocation draining and proper chunk-extension parsing.

### Fixes and performance
- **Spaced house-number suffixes (thanks to @webworkerJoshua, #6):** Parse spaced single-letter suffixes (`"Mariahilfer Straße 12 a"` -> `"12a"`) without merging across commas, abbreviations (`"a. M."`), or standalone postcodes.
- **Geographic correctness:** Wrap longitude differences across +/-180 degrees in `metres()`, scale reverse-search longitude ring radius and early-exit reach by `cos(lat)` for high latitudes, check `bbox` on final matched house coordinates, widen PBF midpoint sums to `i64`, and index stored house cells in the grid for register-only streets.
- **Zero-allocation house scoring:** Remove per-candidate `String` allocations in `eq_norm_num` and `in_range`.
- **Container & Docker support (thanks to @Niek):** Minimal `FROM scratch` static musl `Dockerfile`, multi-arch `linux/amd64` and `linux/arm64` GHCR publishing (`ghcr.io/marselnenaj/tachyon`), and native POSIX `SIGTERM`/`SIGINT` handling in `tachyon serve` so containers stop immediately without `--init`.
- **Dependencies & CI:** Updated `serde` (`1.0.230`), `memmap2` (`0.9.12`), added RustSec `cargo audit`, CodeQL for Rust, Dependabot, Greptile reviews, and `SECURITY.md`.

## 0.1.0 (2026-12-09)

Initial public release of **Tachyon**, a self-hosted world geocoder written in Rust with a drop-in Photon HTTP API.

### Index and storage (`TACHYON\x03`)
- One read-only, memory-mapped shard file per country plus `world.idx` for globally known places (full planet: 220 shards + `world.idx`, 9.57 GiB on disk vs 98.3 GB for Photon 1.3.0; built in ~22 minutes from a Photon planet dump).
- Entries ordered by rank so top matches sit at the front of every posting list.
- 64-bit letter masks and letter-pair hashes with runtime-dispatched AVX2 + POPCNT typo scanning.
- Compact per-shard Bloom filter (`Sec::WordBloom`, ~1.25 bytes/word in level-0 warm data) so irrelevant countries are skipped in RAM without faulting dictionaries from disk under tight memory caps.
- Simplified street polylines (`Sec::GeomOff`, `Sec::GeomData`) with multi-cell grid indexing and 20 m street tie-break bias for `/reverse`.
- Multi-language display names (`Sec::LangNames` for `de`, `fr`, `it`), `locality` support, German phonetic codes, Latin transliteration for Greek and Cyrillic, half-width katakana folding, CJK character-pair search and Japanese block-address parsing.
- Sources: OpenStreetMap via streamed Photon JSON dumps, raw `.osm.pbf` extracts with built-in boundary resolution, and Austria's BEV address register (`--register-at`).

### HTTP API and serving
- Drop-in Photon-compatible `/api`, `/reverse`, `/structured`, `/status`, plus `/health` and Prometheus `/metrics` (`tachyon_*`).
- Search-as-you-type with prefixes, typos, compound splitting/joining, abbreviations, `osm_tag` and `layer` filters, `bbox`, and map-view bias (`lat`, `lon`, `zoom`).
- Bounded worker pool with overload-gated queue shedding, per-session superseding (`429` on stale keystrokes), background warm-up (`MADV_POPULATE_READ`), page-fault watchdog (`io_mode`), and zero-downtime live shard hot-swap.
- HTTP `Accept-Encoding: gzip` compression (-74.9 % response size), bounded HTTP header checks (`414`/`431`/`501`), and zero query logging.

### Benchmark summary
- **Planet load (8 GB RAM cap, 8 cores, open loop, answer cache off):** 1,000 req/s at 0.95 ms p50 / 7.20 ms p99 (1.35 cores, 181 MB own heap); sustained capacity 3,250 req/s (1.54 ms p50 / 10.18 ms p99, 0 errors) vs Photon 1.3.0 < 50 req/s; 2,000 req/s burst 100 % answered vs 2.5 %; 6,500 req/s burst (2x capacity) holds 1.86 ms p50 / 13.31 ms p99 on answered requests and recovers in 1 s.
- **Planet under 2 GB RAM cap (`memory.max = 2G`):** 625 req/s sustained with 0 errors and 0 OOMs (1.67 ms p50, 29.5 ms p95, 1.08 cores, 192 MB own heap).
- **Sealed search accuracy (20,292 queries across AT, DE, GR, JP):** Austria 92.9 % (+7.5 pts vs Photon), Germany 92.5 % (+8.1 pts), Greece 93.6 % (+3.4 pts, behind in none), Japan 92.7 % (+12.8 pts, behind in none), 9-country neighbours 92.6 % (+8.0 pts).
- **Reverse geocoding:** Austria 75.8 % vs Photon 56.9 % (+18.9 pts, 0.6 ms cold p50), Greece 74.5 % vs 60.2 % (+14.3 pts, 0.3 ms cold p50).
- **Five-engine regional comparison (8 GB cap, 8 cores, DE/BY):** Tachyon 92.5 % / >= 3,000 req/s vs Photon 1.3.0 84.4 % / 50-100 req/s, Nominatim 5.3.3 64.2 % / 200 req/s, Pelias 63.6 % / 200 req/s, Typesense 30.2 61.2 % / < 25 req/s.
