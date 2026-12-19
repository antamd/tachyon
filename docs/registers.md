# Official Open Address Registers

Tachyon can enrich OpenStreetMap shards with authoritative open government address registers during `tachyon build`. Register streets and house numbers are loaded before OSM (`--dump`, `--pbf`, or `--txt`) so OSM merges names, importance, polylines, and any OSM-only house numbers onto the official coordinates while filling every OSM address gap.

Every loaded register records its attribution string automatically in the shard's `Meta.sources` (`tachyon info`).

## Usage

Pass one or more `--register [cc:]<path>` flags, or point `--register-dir <dir>` at a directory of per-country files:

```sh
# Single country with PBF + official register (plain, .gz, or .zst)
tachyon build --pbf france-latest.osm.pbf --cc fr \
  --register fr:adresses-france.csv.gz --out shards

# Full planet dump enriched with a folder of national registers and/or Overture Maps
tachyon build --dump planet.pz.zst --register-dir ./registers --out world --world --threads 8

# Backwards-compatible Austrian BEV flag (equivalent to --register at:/path/to/bev)
tachyon build --pbf austria-latest.osm.pbf --cc at --register-at ./bev-at --out shards
```

Inside `--register-dir`, Tachyon automatically matches:
- `at/` (BEV directory containing `GEMEINDE.csv`, `STRASSE.csv`, `ADRESSE.csv`)
- Per-country files named `<cc>.csv[.gz|.zst]`, `<cc>_*.csv`, `<cc>.geojson[.gz|.zst]`, `<cc>.ndjson.zst`
- Per-country subdirectories (for example `registers/de/by.csv.gz`, `registers/de/nw.csv.gz`)
- Multi-country feeds without a country prefix (for example `overture.ndjson.zst`), filtered per record by `properties.country`

## Built-in Coordinate Reference Systems (no external GDAL/PROJ needed)

Tachyon converts national projected coordinates straight to WGS 84 in pure Rust:

| CRS | EPSG | Countries |
| --- | --- | --- |
| WGS 84 / ETRS89 / NZGD2000 / GDA94 | `4326`, `4258`, `4167`, `4283` | Global |
| Austria MGI Gauss-Krueger | `31254`, `31255`, `31256` | Austria (`at`) |
| Switzerland LV95 / CH1903+ | `2056` | Switzerland (`ch`), Liechtenstein (`li`) |
| Netherlands Amersfoort / RD New | `28992` | Netherlands (`nl`) |
| France RGF93 / Lambert-93 | `2154` | France (`fr`) |
| ETRS89 / WGS84 UTM Zones 31N-35N | `25831`-`25835`, `32601`-`32660` | Germany (`de`), Denmark (`dk`), Norway (`no`), Sweden (`se`), Finland (`fi`) |
| Poland PUWG 1992 | `2180` | Poland (`pl`) |
| Czechia / Slovakia S-JTSK Krovak | `5514` | Czechia (`cz`), Slovakia (`sk`) |

## Supported Open National & Global Registers

### 1. Global Aggregators (50+ countries, 475M+ official addresses)

| Source | Coverage | Format | License | Portal |
| --- | --- | --- | --- | --- |
| **Overture Maps Addresses** | 475M+ addresses across 50+ countries (AT, AU, BE, BR, CA, CH, CZ, DE, DK, EE, ES, FI, FR, IT, NL, NO, NZ, PL, US, ...) | GeoJSONSeq / NDJSON (`.ndjson.zst` via `duckdb` or `overturemaps` CLI from public S3 GeoParquet) | Upstream per-country open licenses (`CC0`, `CC BY 4.0`, `OGL`, `Etalab 2.0`), preserved in `sources` | https://overturemaps.org |
| **OpenAddresses** | 50+ countries (national + municipal open registers) | CSV / GeoJSON (`.csv.gz`, `.geojson.gz`) | Upstream per-source open licenses | https://batch.openaddresses.io |

Exporting one or more countries (or all 32 open-licensed Overture countries not covered by direct presets) from Overture Maps public S3 into per-country Tachyon-ready `.ndjson.zst` files (automatically excluding proprietary, non-commercial, and revocable licenses):

```sh
bash scripts/fetch-registers.sh registers overture:PT,IT,ES,FI
# or all 32 open-licensed Overture countries at once:
bash scripts/fetch-registers.sh registers overture:all
```

Each requested country is written to `registers/<cc>.ndjson.zst` in a single DuckDB S3 scan so `--register-dir` matches each file directly to its country shard.

### 2. Direct Official National Registers (auto-detected)

| Country | Official Register | Approx. Addresses | Native Format & CRS | License | Portal |
| --- | --- | ---: | --- | --- | --- |
| **AT** | BEV Adressregister (`Adresse Relationale Tabellen`) | 2.6M | 4-CSV directory, MGI `EPSG:31254`-`31256` | CC BY 4.0 | https://www.bev.gv.at |
| **FR** | IGN / Etalab Base Adresse Nationale (BAN) | 26M | `adresses-france.csv.gz` (`;`), WGS84 / Lambert-93 | Licence Ouverte / Etalab 2.0 | https://adresse.data.gouv.fr |
| **CH** | swisstopo Amtliches Gebaeudeadressverzeichnis | 3.3M | `amtliches-gebaeudeadressverzeichnis_ch_2056.csv` (`;`), LV95 `EPSG:2056` | swisstopo Open Data | https://www.swisstopo.admin.ch |
| **NL** | Kadaster BAG (Basisregistratie Adressen en Gebouwen) | 9.8M | CSV / GeoJSON, WGS84 / RD New `EPSG:28992` | CC0 | https://www.pdok.nl |
| **DE** | Open-Data Bundeslaender Hauskoordinaten (BE, BB, BY, HH, HE, MV, NI, NW, RP, SH, SN, ST, TH, ...) | 20M+ | CSV (`;`/`,`), ETRS89 UTM32N/33N (`EPSG:25832`/`25833`) or WGS84 | DL-DE-BY-2.0 / CC BY 4.0 | State geoportals / OpenAddresses |
| **DK** | Klimadatastyrelsen DAR / DAWA Adgangsadresser | 2.5M | CSV, WGS84 / UTM32N | CC BY 4.0 | https://datafordeler.dk |
| **NO** | Kartverket Matrikkelen Adresse | 2.4M | CSV, WGS84 / UTM33N | CC BY 4.0 | https://www.geonorge.no |
| **US** | USDOT National Address Database (NAD) | 75M+ | CSV, WGS84 | Public Domain / CC0 | https://www.transportation.gov/gis/national-address-database |
| **CA** | Statistics Canada ODA / National Address Register | 16M | CSV, WGS84 | Open Government Licence Canada | https://www.statcan.gc.ca |
| **AU** | Geoscape G-NAF | 15.5M | PSV/CSV (`\|`/`,`), GDA94/WGS84 | Open EULA | https://data.gov.au |
| **NZ** | Toitu Te Whenua LINZ NZ Street Addresses | 2.3M | CSV (WGS84 or WKT `POINT`), NZGD2000 | CC BY 4.0 | https://data.linz.govt.nz |
| **CZ** | CUZK RUIAN Adresni mista | 2.9M | CSV, S-JTSK `EPSG:5514` / WGS84 | Open Data | https://vdp.cuzk.cz |
| **PL** | GUGiK PRG (Panstwowy Rejestr Granic) | 8.5M | CSV / GeoJSON, PUWG 1992 `EPSG:2180` / WGS84 | Open Data | https://www.geoportal.gov.pl |
| **BE** | BeST Address (Flanders / Wallonia / Brussels) | 4.8M | Trilingual CSV (`streetname_nl/fr/de`, WGS84) | Open Data / CC0 | https://opendata.bosa.be |
| **HR** | DGU Adrese INSPIRE (Registar prostornih jedinica) | 1.7M | GML 3.2.1 in an ATOM zip, ETRS89-LAEA `EPSG:3035` (converted to WGS84 CSV by `fetch-registers.sh hr`) | Otvorena dozvola RH | https://data.gov.hr/ckan/dataset/adrese-inspire |
| **LU** | ACT BD-Adresses (CACLR) | 0.2M | CSV (`;`, WGS84 `lon_wgs84`/`lat_wgs84`) | CC0 | https://data.public.lu |
| **EE / LV / LT / FI / SE** | National Cadastral Address Registers (Maa-amet ADS, VZD, RC, MML, Lantmateriet) | 12M+ | CSV / GeoJSON via national portals or Overture Maps | CC0 / CC BY 4.0 | National Open Data Portals |
| **ES / IT / BR / PT** | CartoCiudad (IGN), ANNCSU, IBGE CNEFE, DGT | 120M+ | CSV / GeoJSON via national portals or Overture Maps | CC BY 4.0 / Open Data | National Open Data Portals |

See [scripts/fetch-registers.sh](../scripts/fetch-registers.sh) for direct download presets (`at`, `be`, `ch`, `cz`, `fr`, `hr`, `lu`, `all`) and the DuckDB Overture helper (`overture:all` or `overture:NL,DK,NO`). The weekly [Prebuilt Shards](../.github/workflows/shards.yml) workflow automatically enriches 39 countries (7 direct national registers: `at`, `be`, `ch`, `cz`, `fr`, `hr`, `lu` plus 32 open-licensed Overture Maps countries: `au`, `br`, `ca`, `cl`, `co`, `de`, `dk`, `ee`, `es`, `fi`, `hk`, `is`, `it`, `jp`, `li`, `lt`, `lv`, `mx`, `nc`, `nl`, `no`, `nz`, `pf`, `pl`, `pt`, `rs`, `sg`, `si`, `sk`, `tw`, `us`, `uy`) alongside OpenStreetMap.
