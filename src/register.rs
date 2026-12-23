//! Universal official address register reader for `tachyon build`.
//!
//! Enriches OpenStreetMap shards with authoritative open government address registers before OSM
//! records are merged in (the same mechanism as `register_at`, generalised globally).
//!
//! Supported formats (plain, `.gz`, or `.zst`, auto-detected from header/structure):
//! - **Austria (BEV)** relational directory (`GEMEINDE.csv`, `STRASSE.csv`, `ADRESSE.csv`, MGI EPSG:31254..31256)
//! - **Overture Maps Addresses** GeoJSON / GeoJSONSeq / NDJSON (`country`, `street`, `number`, `postcode`, `address_levels`)
//! - **OpenAddresses** CSV and GeoJSON (`LON`, `LAT`, `NUMBER`, `STREET`, `CITY`, `DISTRICT`, `POSTCODE`)
//! - **France (BAN)** CSV (`nom_voie`, `numero`, `rep`, `code_postal`, `nom_commune`, WGS84 / Lambert-93 EPSG:2154)
//! - **Switzerland (swisstopo)** CSV (`STN_LABEL`, `ADR_NUMBER`, `ZIP_LABEL`, `COM_NAME`, LV95 EPSG:2056)
//! - **Netherlands (Kadaster BAG)** CSV/GeoJSON (`openbareruimtenaam`, `huisnummer`, `huisletter`, `huisnummertoevoeging`, `postcode`, `woonplaatsnaam`, WGS84 / RD New EPSG:28992)
//! - **Germany (Open-Data state Hauskoordinaten)** CSV (WGS84 / ETRS89 UTM 32N EPSG:25832 & 33N EPSG:25833)
//! - **Denmark (DAR / DAWA)** CSV (`vejnavn`, `husnr`, `postnr`, `postnrnavn`, WGS84 / UTM 32N)
//! - **Norway (Kartverket Matrikkelen)** CSV (`adressenavn`, `adressenummer`, `adressebokstav`, `postnummer`, `poststed`, WGS84 / UTM 32N/33N)
//! - **USA (USDOT NAD)** CSV (`Add_Number`, `St_PreDir`, `St_Name`, `St_PosTyp`, `St_PosDir`, `Post_Comm`, `Post_Code`)
//! - **Canada (StatCan ODA / NAR)** CSV (`STREET_NO`, `STREET_NAME`, `STREET_TYPE`, `STREET_DIR`, `CITY`, `POSTAL_CODE`)
//! - **New Zealand (LINZ)** CSV (`full_road_name` / `road_name`, `full_address_number` / `address_number`, `town_city`, `suburb_locality`, WGS84 / WKT)
//! - **Australia (Geoscape G-NAF)** CSV/PSV (`NUMBER_FIRST`, `STREET_NAME`, `STREET_TYPE_CODE`, `LOCALITY_NAME`, `POSTCODE`)
//! - **Czechia (CUZK RUIAN)** CSV (`Ulice`, `Cislo domovni`, `Cislo orientacni`, `PSC`, `Obec`, WGS84 / S-JTSK EPSG:5514)
//! - **Poland (GUGiK PRG)** CSV (`ulica`, `numer`, `kod`, `miejscowosc`, WGS84 / PUWG 1992 EPSG:2180)
//! - Any other open government CSV/TSV/GeoJSON register with standard address columns.
use crate::batch::{detect_sep, split_csv_line};
use crate::build::{Builder, RegisterAddress, RegisterStreet};
use crate::register_at;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

/// Summary returned after reading one register into a builder.
#[derive(Clone, Debug, Default)]
pub struct RegisterInfo {
    pub source_label: String,
    pub streets: usize,
    pub numbers: u64,
}

/// One configured register source (`cc: None` means auto-detect country per record or match the active shard).
#[derive(Clone, Debug)]
pub struct RegisterSpec {
    pub cc: Option<String>,
    pub path: PathBuf,
}

impl RegisterSpec {
    /// Parses `[cc:]<path>` (note: single-letter Windows drive prefixes like `C:\...` are kept intact as paths).
    pub fn parse(raw: &str) -> Self {
        if let Some((left, right)) = raw.split_once(':') {
            let cc = left.trim().to_ascii_lowercase();
            let valid_cc = (2..=4).contains(&cc.len()) && cc.bytes().all(|b| b.is_ascii_lowercase());
            if valid_cc && !right.is_empty() && !Path::new(raw).exists() {
                return Self { cc: Some(cc), path: PathBuf::from(right) };
            }
        }
        Self { cc: infer_cc_from_path(Path::new(raw)), path: PathBuf::from(raw) }
    }

    /// True if this spec applies to country shard `cc`.
    pub fn matches_cc(&self, cc: &str) -> bool {
        match &self.cc {
            Some(c) => c == cc,
            None => true,
        }
    }
}

/// Infers an ISO-3166-1 alpha-2 country code from a filename or directory name like `fr.csv.gz`, `ch_2056.csv`,
/// `at/`, or `adresses-france.csv.gz`. Returns `None` for multi-country files (`overture.ndjson.zst`, `addresses.csv`).
pub fn infer_cc_from_path(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let stem = name
        .trim_end_matches(".zst")
        .trim_end_matches(".gz")
        .trim_end_matches(".geojsonseq")
        .trim_end_matches(".geojson")
        .trim_end_matches(".ndjson")
        .trim_end_matches(".jsonl")
        .trim_end_matches(".csv")
        .trim_end_matches(".tsv")
        .trim_end_matches(".psv");
    if stem.len() == 2 && stem.bytes().all(|b| b.is_ascii_lowercase()) {
        return Some(stem.to_string());
    }
    let first = stem.split(['-', '_', '.']).next().unwrap_or("");
    if first.len() == 2 && first.bytes().all(|b| b.is_ascii_lowercase()) {
        return Some(first.to_string());
    }
    if stem.contains("adresses-france") || stem.contains("france") {
        return Some("fr".into());
    }
    if stem.contains("gebaeudeadressverzeichnis_ch") || stem.contains("swisstopo") {
        return Some("ch".into());
    }
    if stem.starts_with("openaddress-be") {
        return Some("be".into());
    }
    None
}

/// Discovers all register files and subdirectories inside `dir` (non-recursive except BEV directories).
pub fn scan_dir(dir: &Path) -> io::Result<Vec<RegisterSpec>> {
    let mut entries: Vec<PathBuf> = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        entries.push(p);
    }
    entries.sort();
    let mut specs = Vec::new();
    for p in entries {
        if p.is_dir() {
            if is_bev_dir(&p) {
                specs.push(RegisterSpec { cc: Some("at".into()), path: p });
            } else {
                // Allow per-country subdirectories like `registers/de/by.csv.gz`, `registers/de/nw.csv.gz`
                let dir_cc = infer_cc_from_path(&p);
                let mut sub: Vec<PathBuf> = std::fs::read_dir(&p)?
                    .filter_map(|e| e.ok().map(|x| x.path()))
                    .filter(|x| !x.file_name().and_then(|n| n.to_str()).unwrap_or("").starts_with('.') && x.is_file())
                    .collect();
                sub.sort();
                for f in sub {
                    let cc = dir_cc.clone().or_else(|| infer_cc_from_path(&f));
                    specs.push(RegisterSpec { cc, path: f });
                }
            }
        } else if p.is_file() {
            specs.push(RegisterSpec { cc: infer_cc_from_path(&p), path: p });
        }
    }
    Ok(specs)
}

fn is_bev_dir(p: &Path) -> bool {
    p.is_dir() && p.join("GEMEINDE.csv").is_file() && p.join("STRASSE.csv").is_file() && p.join("ADRESSE.csv").is_file()
}

// ============================================================================
// Pure-Rust Coordinate Reference System (CRS) -> WGS 84 (lon, lat) converters
// ============================================================================

/// Swiss LV95 / CH1903+ (`EPSG:2056`) to WGS 84 `(lon, lat)` using swisstopo's official approximate
/// transformation (accurate to < 1 m across Switzerland and Liechtenstein).
pub fn lv95_to_wgs84(e: f64, n: f64) -> Option<(f64, f64)> {
    if !(2_450_000.0..=2_860_000.0).contains(&e) || !(1_050_000.0..=1_320_000.0).contains(&n) {
        return None;
    }
    let y = (e - 2_600_000.0) / 1_000_000.0;
    let x = (n - 1_200_000.0) / 1_000_000.0;
    let lon = 2.6779094 + 4.728982 * y + 0.791484 * y * x + 0.1306 * y * x * x - 0.0436 * y * y * y;
    let lat = 16.9023892 + 3.238272 * x - 0.270978 * y * y - 0.002528 * x * x - 0.0447 * y * y * x - 0.0140 * x * x * x;
    Some((lon * 100.0 / 36.0, lat * 100.0 / 36.0))
}

/// Dutch Amersfoort / RD New (`EPSG:28992`) to WGS 84 `(lon, lat)` using Kadaster's official
/// Schreutelkamp & Strang van Hees polynomial (accurate to < 0.5 m across the Netherlands).
pub fn rd_new_to_wgs84(x: f64, y: f64) -> Option<(f64, f64)> {
    if !(-10_000.0..=300_000.0).contains(&x) || !(280_000.0..=640_000.0).contains(&y) {
        return None;
    }
    let dx = (x - 155_000.0) * 1e-5;
    let dy = (y - 463_000.0) * 1e-5;
    const KP: &[(i32, i32, f64)] = &[
        (0, 1, 3235.65389),
        (2, 0, -32.58297),
        (0, 2, -0.24750),
        (2, 1, -0.84978),
        (0, 3, -0.06550),
        (2, 2, -0.01709),
        (1, 0, -0.00738),
        (4, 0, 0.00530),
        (2, 3, -0.00039),
        (4, 1, 0.00033),
        (1, 1, -0.00012),
    ];
    const KQ: &[(i32, i32, f64)] = &[
        (1, 0, 5260.52916),
        (1, 1, 105.94684),
        (1, 2, 2.45656),
        (3, 0, -0.81885),
        (1, 3, 0.05594),
        (3, 1, -0.05607),
        (0, 1, 0.01199),
        (3, 2, -0.00256),
        (1, 4, 0.00128),
        (0, 2, 0.00022),
        (2, 0, -0.00022),
        (5, 0, 0.00026),
    ];
    let sum_lat: f64 = KP.iter().map(|&(p, q, k)| k * dx.powi(p) * dy.powi(q)).sum();
    let sum_lon: f64 = KQ.iter().map(|&(p, q, k)| k * dx.powi(p) * dy.powi(q)).sum();
    Some((5.38720621 + sum_lon / 3600.0, 52.15517440 + sum_lat / 3600.0))
}

/// Generic Transverse Mercator inverse on WGS 84 / GRS 80 (accurate to < 1 mm).
/// Used for ETRS89/WGS84 UTM zones (DE, DK, NO, SE, FI, etc.) and Poland PUWG 1992 (`EPSG:2180`).
pub fn tm_wgs84_inverse(easting: f64, northing: f64, lon0_deg: f64, k0: f64, false_e: f64, false_n: f64) -> Option<(f64, f64)> {
    const A: f64 = 6_378_137.0;
    const F: f64 = 1.0 / 298.257223563;
    let n = F / (2.0 - F);
    let a = A / (1.0 + n) * (1.0 + n * n / 4.0 + n.powi(4) / 64.0);
    let beta = [n / 2.0 - 2.0 * n * n / 3.0 + 37.0 * n.powi(3) / 96.0, n * n / 48.0 + n.powi(3) / 15.0, 17.0 * n.powi(3) / 480.0];
    let delta = [2.0 * n - 2.0 * n * n / 3.0 - 2.0 * n.powi(3), 7.0 * n * n / 3.0 - 8.0 * n.powi(3) / 5.0, 56.0 * n.powi(3) / 15.0];
    let xi = (northing - false_n) / (k0 * a);
    let eta = (easting - false_e) / (k0 * a);
    let (mut xi2, mut eta2) = (xi, eta);
    for (j, &b) in beta.iter().enumerate() {
        let m = 2.0 * (j + 1) as f64;
        xi2 -= b * (m * xi).sin() * (m * eta).cosh();
        eta2 -= b * (m * xi).cos() * (m * eta).sinh();
    }
    let chi = (xi2.sin() / eta2.cosh()).clamp(-1.0, 1.0).asin();
    let mut lat = chi;
    for (j, &d) in delta.iter().enumerate() {
        lat += d * (2.0 * (j + 1) as f64 * chi).sin();
    }
    let lon = lon0_deg.to_radians() + eta2.sinh().atan2(xi2.cos());
    let (lon_d, lat_d) = (lon.to_degrees(), lat.to_degrees());
    (lon_d.is_finite() && lat_d.is_finite() && (-180.0..=180.0).contains(&lon_d) && (-90.0..=90.0).contains(&lat_d))
        .then_some((lon_d, lat_d))
}

/// ETRS89 / WGS84 UTM Northern hemisphere (zone 1..=60, e.g. 32 for `EPSG:25832`, 33 for `EPSG:25833`) to WGS 84.
/// Also accepts German 8-digit prefixed eastings (`32_390_000` -> zone 32, easting `390_000`).
pub fn utm_north_to_wgs84(mut easting: f64, northing: f64, mut zone: u32) -> Option<(f64, f64)> {
    if easting >= 1_000_000.0 {
        let prefix = (easting / 1_000_000.0).floor() as u32;
        if (1..=60).contains(&prefix) {
            zone = prefix;
            easting -= (prefix as f64) * 1_000_000.0;
        }
    }
    if !(1..=60).contains(&zone) || !(100_000.0..=900_000.0).contains(&easting) || !(0.0..=10_000_000.0).contains(&northing) {
        return None;
    }
    let lon0 = (zone as f64 - 1.0) * 6.0 - 180.0 + 3.0;
    tm_wgs84_inverse(easting, northing, lon0, 0.9996, 500_000.0, 0.0)
}

/// Poland PUWG 1992 (`EPSG:2180`) to WGS 84 `(lon, lat)` (accurate to < 1 mm).
pub fn puwg1992_to_wgs84(easting: f64, northing: f64) -> Option<(f64, f64)> {
    if !(140_000.0..=900_000.0).contains(&easting) || !(120_000.0..=820_000.0).contains(&northing) {
        return None;
    }
    tm_wgs84_inverse(easting, northing, 19.0, 0.9993, 500_000.0, -5_300_000.0)
}

/// France RGF93 / Lambert-93 (`EPSG:2154`) to WGS 84 `(lon, lat)` (accurate to < 1 mm).
pub fn lambert93_to_wgs84(x: f64, y: f64) -> Option<(f64, f64)> {
    if !(50_000.0..=1_300_000.0).contains(&x) || !(6_000_000.0..=7_200_000.0).contains(&y) {
        return None;
    }
    const E: f64 = 0.0818191910428158; // GRS80 eccentricity
    const N: f64 = 0.725_607_765_053_267;
    const C: f64 = 11_754_255.426096;
    const XS: f64 = 700_000.0;
    const YS: f64 = 12_655_612.049876;
    const LON0: f64 = 3.0_f64 * std::f64::consts::PI / 180.0;
    let dx = x - XS;
    let dy = y - YS;
    let r = dx.hypot(dy);
    let gamma = dx.atan2(-dy);
    let lon = LON0 + gamma / N;
    let lat_iso = -(r / C).ln() / N;
    let mut lat = 2.0 * lat_iso.exp().atan() - std::f64::consts::FRAC_PI_2;
    for _ in 0..7 {
        let esin = E * lat.sin();
        lat = 2.0 * (lat_iso.exp() * ((1.0 + esin) / (1.0 - esin)).powf(E / 2.0)).atan() - std::f64::consts::FRAC_PI_2;
    }
    Some((lon.to_degrees(), lat.to_degrees()))
}

/// Czechia / Slovakia S-JTSK Krovak (`EPSG:5514`) to WGS 84 `(lon, lat)` (accurate to ~1 m).
/// Accepts either standard negative East North (`x = -743000, y = -1043000`) or RUIAN positive `Y, X` (`y = 743000, x = 1043000`).
pub fn sjtsk_to_wgs84(y_west: f64, x_south: f64) -> Option<(f64, f64)> {
    let (y, x) = (y_west.abs(), x_south.abs());
    if !(150_000.0..=950_000.0).contains(&y) || !(900_000.0..=1_400_000.0).contains(&x) {
        return None;
    }
    const A_B: f64 = 6_377_397.155_08;
    const E2_B: f64 = 0.006674372230614;
    let e = E2_B.sqrt();
    let r = x.hypot(y);
    const PHI0: f64 = 49.5 * std::f64::consts::PI / 180.0;
    const UQ: f64 = (59.0 + 42.0 / 60.0 + 42.6969 / 3600.0) * std::f64::consts::PI / 180.0;
    const S0: f64 = 78.5 * std::f64::consts::PI / 180.0;
    const K0: f64 = 0.9999;
    let alpha = (1.0 + (E2_B / (1.0 - E2_B)) * PHI0.cos().powi(4)).sqrt();
    let u0 = (PHI0.sin() / alpha).asin();
    let k = ((u0 / 2.0 + std::f64::consts::FRAC_PI_4).tan())
        / ((PHI0 / 2.0 + std::f64::consts::FRAC_PI_4).tan().powf(alpha)
            * ((1.0 - e * PHI0.sin()) / (1.0 + e * PHI0.sin())).powf(alpha * e / 2.0));
    let n = S0.sin();
    let r_sphere = A_B * (1.0 - E2_B).sqrt() / (1.0 - E2_B * PHI0.sin().powi(2));
    let rho0 = K0 * r_sphere * S0.cos() / S0.sin();
    let ad = std::f64::consts::FRAC_PI_2 - UQ;
    let theta = y.atan2(x);
    let d_rot = theta / n;
    let s_ob = 2.0 * ((rho0 / r).powf(1.0 / n) * (S0 / 2.0 + std::f64::consts::FRAC_PI_4).tan()).atan() - std::f64::consts::FRAC_PI_2;
    let u = (ad.cos() * s_ob.sin() - ad.sin() * s_ob.cos() * d_rot.cos()).clamp(-1.0, 1.0).asin();
    let dv = (s_ob.cos() * d_rot.sin() / u.cos()).clamp(-1.0, 1.0).asin();
    let lam_ferro = 42.5_f64.to_radians() - dv / alpha;
    let lam_b = lam_ferro - (17.0_f64 + 40.0 / 60.0).to_radians();
    let mut phi_b = u;
    for _ in 0..8 {
        let t = ((u / 2.0 + std::f64::consts::FRAC_PI_4).tan() / k).powf(1.0 / alpha)
            * ((1.0 + e * phi_b.sin()) / (1.0 - e * phi_b.sin())).powf(e / 2.0);
        phi_b = 2.0 * t.atan() - std::f64::consts::FRAC_PI_2;
    }
    // 7-parameter Helmert shift Bessel 1841 -> WGS 84 (EPSG:1623)
    const DX: f64 = 589.0;
    const DY: f64 = 76.0;
    const DZ: f64 = 480.0;
    let nb = A_B / (1.0 - E2_B * phi_b.sin().powi(2)).sqrt();
    let (xb, yb, zb) = (nb * phi_b.cos() * lam_b.cos() + DX, nb * phi_b.cos() * lam_b.sin() + DY, nb * (1.0 - E2_B) * phi_b.sin() + DZ);
    const WGS_A: f64 = 6_378_137.0;
    const WGS_F: f64 = 1.0 / 298.257223563;
    let e2w = WGS_F * (2.0 - WGS_F);
    let p = xb.hypot(yb);
    let mut lat = zb.atan2(p * (1.0 - e2w));
    for _ in 0..4 {
        let nw = WGS_A / (1.0 - e2w * lat.sin().powi(2)).sqrt();
        let h = p / lat.cos() - nw;
        lat = zb.atan2(p * (1.0 - e2w * nw / (nw + h)));
    }
    let (lon_d, lat_d) = (yb.atan2(xb).to_degrees(), lat.to_degrees());
    ((11.5..=23.5).contains(&lon_d) && (47.5..=51.5).contains(&lat_d)).then_some((lon_d, lat_d))
}

/// Converts a pair of numeric coordinates `(x, y)` to WGS 84 `(lon, lat)` according to country and value ranges.
fn resolve_coords(x: f64, y: f64, cc: &str, epsg: Option<u32>) -> Option<(f64, f64)> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    if let Some(code) = epsg {
        return match code {
            4326 | 4258 | 4167 | 4283 => {
                ((-180.0..=180.0).contains(&x) && (-90.0..=90.0).contains(&y) && (x != 0.0 || y != 0.0)).then_some((x, y))
            }
            31254..=31256 => register_at::to_wgs84(x, y, code),
            2056 => lv95_to_wgs84(x, y),
            28992 => rd_new_to_wgs84(x, y),
            2154 => lambert93_to_wgs84(x, y),
            2180 => puwg1992_to_wgs84(x, y),
            5514 => sjtsk_to_wgs84(x, y),
            25831..=25836 => utm_north_to_wgs84(x, y, code - 25800),
            32601..=32660 => utm_north_to_wgs84(x, y, code - 32600),
            _ => None,
        };
    }
    // WGS 84 geographic degrees
    if (-180.0..=180.0).contains(&x) && (-90.0..=90.0).contains(&y) && (x != 0.0 || y != 0.0) {
        return Some((x, y));
    }
    // Auto-detect national projected coordinates when clearly outside degree range
    match cc {
        "ch" | "li" => lv95_to_wgs84(x, y),
        "nl" => rd_new_to_wgs84(x, y),
        "fr" => lambert93_to_wgs84(x, y),
        "pl" => puwg1992_to_wgs84(x, y),
        "cz" | "sk" => sjtsk_to_wgs84(x, y),
        "de" => utm_north_to_wgs84(x, y, 32),
        "dk" => utm_north_to_wgs84(x, y, 32),
        "no" => utm_north_to_wgs84(x, y, 33),
        "se" => utm_north_to_wgs84(x, y, 33),
        "fi" => utm_north_to_wgs84(x, y, 35),
        _ => None,
    }
}

/// Parses a WKT point string such as `"POINT (174.7762 -41.2865)"` or `"SRID=4326;POINT(16.37 48.20)"`.
fn parse_wkt_point(wkt: &str) -> Option<(f64, f64)> {
    let s = wkt.trim();
    let start = s.find('(')?;
    let end = s[start + 1..].find(')')?;
    let mut parts = s[start + 1..start + 1 + end].split_whitespace();
    let x: f64 = parts.next()?.parse().ok()?;
    let y: f64 = parts.next()?.parse().ok()?;
    Some((x, y))
}

/// Maximum line length for register CSV/NDJSON files (1 MB).
const MAX_REG_LINE: usize = 1 << 20;

#[inline]
fn cp1252_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        0x81 | 0x8D | 0x8F | 0x90 | 0x9D => '\u{FFFD}',
        _ => b as char,
    }
}

/// Decodes a register line as UTF-8 on the fast path, falling back to Windows-1252 / Latin-1 for any
/// stray non-UTF-8 bytes so a single bad upstream byte never aborts a multi-hour shard build.
pub(crate) fn decode_utf8_or_cp1252(raw: &[u8], out: &mut String) {
    out.clear();
    if let Ok(s) = std::str::from_utf8(raw) {
        out.push_str(s);
        return;
    }
    let mut rest = raw;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(err) => {
                let (valid, after) = rest.split_at(err.valid_up_to());
                if let Ok(s) = std::str::from_utf8(valid) {
                    out.push_str(s);
                }
                let bad_len = err.error_len().unwrap_or(after.len()).max(1);
                for &b in &after[..bad_len] {
                    out.push(cp1252_char(b));
                }
                rest = &after[bad_len..];
            }
        }
    }
}

pub(crate) fn read_line_resilient(
    mut rd: &mut dyn BufRead,
    raw: &mut Vec<u8>,
    out: &mut String,
    max_len: usize,
    label: &str,
) -> io::Result<usize> {
    use std::io::Read;
    raw.clear();
    out.clear();
    let n = (&mut rd).take((max_len + 1) as u64).read_until(b'\n', raw)?;
    if n > max_len {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{label} line exceeds 1 MB")));
    }
    if n > 0 {
        decode_utf8_or_cp1252(raw, out);
    }
    Ok(n)
}

fn read_reg_line(rd: &mut dyn BufRead, raw: &mut Vec<u8>, out: &mut String) -> io::Result<usize> {
    read_line_resilient(rd, raw, out, MAX_REG_LINE, "register")
}

/// Opens a plain, `.gz`, or `.zst` file as a buffered reader.
fn open_reader(path: &Path) -> io::Result<Box<dyn BufRead>> {
    let f = File::open(path)?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "gz" => Ok(Box::new(BufReader::with_capacity(256 * 1024, flate2::read::MultiGzDecoder::new(f)))),
        "zst" => {
            let mut dec = zstd::stream::read::Decoder::new(f)?;
            dec.window_log_max(24)?;
            Ok(Box::new(BufReader::with_capacity(256 * 1024, dec)))
        }
        _ => Ok(Box::new(BufReader::with_capacity(256 * 1024, f))),
    }
}

/// Reads any supported official address register at `path` for country `cc` and hands each grouped
/// `RegisterStreet` to `each` in deterministic order.
///
/// For production shard builds, prefer [`read_into`] which streams rows directly into [`Builder`] without
/// buffering the whole country in an intermediate hash map.
pub fn read(path: &Path, cc: &str, mut each: impl FnMut(RegisterStreet)) -> io::Result<RegisterInfo> {
    // 1. Austrian BEV relational directory
    if is_bev_dir(path) {
        let mut info = RegisterInfo::default();
        let date = register_at::read(path, |s| {
            info.streets += 1;
            info.numbers += s.numbers.len() as u64;
            each(s);
        })?;
        info.source_label = if date.is_empty() {
            "Österreichisches Adressregister, BEV (CC BY 4.0)".into()
        } else {
            format!("Österreichisches Adressregister, BEV (CC BY 4.0), {date}")
        };
        return Ok(info);
    }

    let mut grouper = StreetGrouper::new(cc);
    let source_label = stream_rows(path, cc, |row| grouper.push(row))?;
    let (streets, numbers) = grouper.flush(each);
    Ok(RegisterInfo { source_label, streets, numbers })
}

/// Streams any supported official address register at `path` for country `cc` directly into `builder`
/// without allocating an intermediate `StreetGrouper` hash map of heap `String`s.
///
/// Multiple register files for the same country merge cleanly onto existing street drafts; call
/// `builder.finish_registers()` after all registers for the shard have been read (also called
/// automatically before OSM records or `Builder::finish`).
pub fn read_into(path: &Path, cc: &str, builder: &mut Builder) -> io::Result<RegisterInfo> {
    if is_bev_dir(path) {
        let mut info = RegisterInfo::default();
        let date = register_at::read(path, |s| {
            info.streets += 1;
            info.numbers += s.numbers.len() as u64;
            builder.add_register_street(s);
        })?;
        info.source_label = if date.is_empty() {
            "Österreichisches Adressregister, BEV (CC BY 4.0)".into()
        } else {
            format!("Österreichisches Adressregister, BEV (CC BY 4.0), {date}")
        };
        return Ok(info);
    }

    let mut streets = 0usize;
    let mut numbers = 0u64;
    let source_label = stream_rows(path, cc, |r| {
        let (created, added) = builder.add_register_address(RegisterAddress {
            street: r.street,
            alt_streets: r.alt_streets,
            number: r.number,
            postcode: r.postcode,
            city: r.city,
            district: r.district,
            cc,
            lon: r.lon,
            lat: r.lat,
        });
        if created {
            streets += 1;
        }
        if added {
            numbers += 1;
        }
    })?;
    Ok(RegisterInfo { source_label, streets, numbers })
}

fn stream_rows(path: &Path, cc: &str, sink: impl FnMut(AddrRow<'_>)) -> io::Result<String> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    let inner = name.trim_end_matches(".zst").trim_end_matches(".gz");
    if inner.ends_with(".geojson") || inner.ends_with(".geojsonseq") || inner.ends_with(".ndjson") || inner.ends_with(".jsonl") {
        stream_ndjson(path, cc, sink)
    } else {
        stream_delimited(path, cc, sink)
    }
}

/// Groups `(street, postcode, city, district)` records into deterministic `RegisterStreet`s.
struct StreetGrouper {
    cc: String,
    groups: HashMap<(String, String, String), RegisterStreet>,
    numbers: u64,
}

struct AddrRow<'a> {
    street: &'a str,
    alt_streets: &'a [&'a str],
    number: &'a str,
    postcode: &'a str,
    city: &'a str,
    district: &'a str,
    lon: f64,
    lat: f64,
}

impl StreetGrouper {
    fn new(cc: &str) -> Self {
        Self { cc: cc.to_string(), groups: HashMap::new(), numbers: 0 }
    }

    fn push(&mut self, r: AddrRow<'_>) {
        let st = r.street.trim();
        let hn = r.number.trim();
        if st.is_empty() || hn.is_empty() {
            return;
        }
        let pc = r.postcode.trim();
        let ci = r.city.trim();
        let di = r.district.trim();
        let key = (st.to_lowercase(), pc.to_lowercase(), ci.to_lowercase());
        let entry = self.groups.entry(key).or_insert_with(|| RegisterStreet {
            names: vec![st.to_string()],
            postcode: pc.to_string(),
            city: ci.to_string(),
            district: di.to_string(),
            cc: self.cc.clone(),
            numbers: Vec::new(),
        });
        for &alt in r.alt_streets {
            let alt = alt.trim();
            if !alt.is_empty() && !entry.names.iter().any(|n| n.eq_ignore_ascii_case(alt)) {
                entry.names.push(alt.to_string());
            }
        }
        if entry.district.is_empty() && !di.is_empty() {
            entry.district = di.to_string();
        }
        if hn.len() <= 64 {
            entry.numbers.push((hn.to_string(), r.lon, r.lat));
            self.numbers += 1;
        }
    }

    fn flush(self, mut each: impl FnMut(RegisterStreet)) -> (usize, u64) {
        let n_streets = self.groups.len();
        let mut n_nums = 0u64;
        let mut all: Vec<_> = self.groups.into_iter().collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, mut s) in all {
            s.numbers.sort_by(|a, b| a.0.cmp(&b.0));
            s.numbers.dedup_by(|a, b| a.0 == b.0);
            n_nums += s.numbers.len() as u64;
            each(s);
        }
        (n_streets, n_nums)
    }
}

/// Lenient borrowed string wrapper for typed GeoJSON/NDJSON deserialization: borrows unescaped strings
/// directly from the line buffer (zero heap alloc), accepts integer house numbers/postcodes, and ignores
/// `null` or unexpected JSON types without aborting the feature.
#[derive(Default)]
struct OptStr<'a>(Option<Cow<'a, str>>);

impl<'a> OptStr<'a> {
    #[inline]
    fn as_trimmed(&self) -> Option<&str> {
        self.0.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for OptStr<'a> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct OptStrVisitor;
        impl<'de> Visitor<'de> for OptStrVisitor {
            type Value = OptStr<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("string, integer, or null")
            }
            fn visit_borrowed_str<E: de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
                Ok(OptStr(Some(Cow::Borrowed(v))))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(OptStr(Some(Cow::Owned(v.to_owned()))))
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(OptStr(Some(Cow::Owned(v))))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(OptStr(Some(Cow::Owned(v.to_string()))))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(OptStr(Some(Cow::Owned(v.to_string()))))
            }
            fn visit_f64<E: de::Error>(self, _v: f64) -> Result<Self::Value, E> {
                Ok(OptStr(None))
            }
            fn visit_bool<E: de::Error>(self, _v: bool) -> Result<Self::Value, E> {
                Ok(OptStr(None))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(OptStr(None))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(OptStr(None))
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                OptStr::deserialize(d)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(OptStr(None))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(OptStr(None))
            }
        }
        d.deserialize_any(OptStrVisitor)
    }
}

/// Parses GeoJSON point `coordinates: [lon, lat, ...]` directly without allocating a `Vec<f64>`.
#[derive(Default)]
struct OptCoords(Option<(f64, f64)>);

impl<'de> Deserialize<'de> for OptCoords {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct CoordsVisitor;
        impl<'de> Visitor<'de> for CoordsVisitor {
            type Value = OptCoords;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("coordinate array [lon, lat]")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let Some(lon) = seq.next_element::<f64>().ok().flatten() else {
                    while seq.next_element::<IgnoredAny>()?.is_some() {}
                    return Ok(OptCoords(None));
                };
                let Some(lat) = seq.next_element::<f64>().ok().flatten() else {
                    while seq.next_element::<IgnoredAny>()?.is_some() {}
                    return Ok(OptCoords(None));
                };
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(OptCoords(Some((lon, lat))))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(OptCoords(None))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(OptCoords(None))
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                OptCoords::deserialize(d)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(OptCoords(None))
            }
        }
        d.deserialize_any(CoordsVisitor)
    }
}

/// Parses one Overture Maps `address_levels` element: either `"New York"` or `{"value": "New York", ...}`.
#[derive(Default)]
struct AddressLevel<'a>(Option<Cow<'a, str>>);

impl<'de: 'a, 'a> Deserialize<'de> for AddressLevel<'a> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct LevelVisitor;
        impl<'de> Visitor<'de> for LevelVisitor {
            type Value = AddressLevel<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("address level string or object")
            }
            fn visit_borrowed_str<E: de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
                Ok(AddressLevel(Some(Cow::Borrowed(v))))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(AddressLevel(Some(Cow::Owned(v.to_owned()))))
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(AddressLevel(Some(Cow::Owned(v))))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut val = None;
                while let Some(k) = map.next_key::<Cow<'de, str>>()? {
                    if k == "value" {
                        val = map.next_value::<OptStr<'de>>()?.0;
                    } else {
                        let _ = map.next_value::<IgnoredAny>()?;
                    }
                }
                Ok(AddressLevel(val))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(AddressLevel(None))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(AddressLevel(None))
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
                AddressLevel::deserialize(d)
            }
        }
        d.deserialize_any(LevelVisitor)
    }
}

#[derive(Deserialize, Default)]
struct GeoSource<'a> {
    #[serde(default, borrow)]
    dataset: OptStr<'a>,
}

#[derive(Deserialize, Default)]
struct GeoGeometry {
    #[serde(default)]
    coordinates: OptCoords,
}

#[derive(Deserialize, Default)]
struct GeoProps<'a> {
    #[serde(default, borrow)]
    country: OptStr<'a>,
    #[serde(default, borrow)]
    street: OptStr<'a>,
    #[serde(default, borrow)]
    openbareruimtenaam: OptStr<'a>,
    #[serde(default, borrow)]
    nom_voie: OptStr<'a>,
    #[serde(default, borrow)]
    vejnavn: OptStr<'a>,
    #[serde(default, borrow)]
    ulica: OptStr<'a>,
    #[serde(default, borrow)]
    number: OptStr<'a>,
    #[serde(default, borrow)]
    housenumber: OptStr<'a>,
    #[serde(default, borrow)]
    huisnummer: OptStr<'a>,
    #[serde(default, borrow)]
    numero: OptStr<'a>,
    #[serde(default, borrow)]
    husnr: OptStr<'a>,
    #[serde(default, borrow)]
    postcode: OptStr<'a>,
    #[serde(default, borrow)]
    postal_code: OptStr<'a>,
    #[serde(default, borrow)]
    code_postal: OptStr<'a>,
    #[serde(default, borrow)]
    plz: OptStr<'a>,
    #[serde(default, borrow)]
    postnr: OptStr<'a>,
    #[serde(default, borrow)]
    city: OptStr<'a>,
    #[serde(default, borrow)]
    woonplaatsnaam: OptStr<'a>,
    #[serde(default, borrow)]
    nom_commune: OptStr<'a>,
    #[serde(default, borrow)]
    locality: OptStr<'a>,
    #[serde(default, borrow)]
    postnrnavn: OptStr<'a>,
    #[serde(default, borrow)]
    district: OptStr<'a>,
    #[serde(default, borrow)]
    suburb: OptStr<'a>,
    #[serde(default, borrow)]
    region: OptStr<'a>,
    #[serde(default, borrow)]
    address_levels: Option<Vec<AddressLevel<'a>>>,
    #[serde(default, borrow)]
    sources: Option<Vec<GeoSource<'a>>>,
}

#[derive(Deserialize)]
struct GeoFeature<'a> {
    #[serde(default)]
    geometry: Option<GeoGeometry>,
    #[serde(default, borrow)]
    properties: Option<GeoProps<'a>>,
}

#[inline]
fn first_str<'a>(opts: &[&'a OptStr<'a>]) -> &'a str {
    for o in opts {
        if let Some(s) = o.as_trimmed() {
            return s;
        }
    }
    ""
}

/// Streams Overture Maps Addresses or OpenAddresses GeoJSON / GeoJSONSeq / NDJSON without building a DOM tree.
fn stream_ndjson(path: &Path, cc: &str, mut sink: impl FnMut(AddrRow<'_>)) -> io::Result<String> {
    let mut rd = open_reader(path)?;
    let mut is_overture = false;
    let mut datasets: Vec<String> = Vec::new();
    let mut raw = Vec::new();
    let mut line = String::new();
    loop {
        if read_reg_line(&mut *rd, &mut raw, &mut line)? == 0 {
            break;
        }
        let t = line.trim().trim_start_matches('\u{1e}'); // RFC 7464 GeoJSONSeq RS prefix
        if t.is_empty() || !t.starts_with('{') {
            continue;
        }
        let Ok(feat) = serde_json::from_str::<GeoFeature<'_>>(t) else {
            continue;
        };
        let Some(props) = feat.properties else {
            continue;
        };
        // Country filter when the file carries a country field (e.g. Overture Maps multi-country export)
        if let Some(rec_cc) = props.country.as_trimmed() {
            if !rec_cc.eq_ignore_ascii_case(cc) {
                continue;
            }
        }
        let Some((lon, lat)) = feat.geometry.and_then(|g| g.coordinates.0) else {
            continue;
        };
        let Some((lon, lat)) = resolve_coords(lon, lat, cc, None) else {
            continue;
        };
        let street = first_str(&[&props.street, &props.openbareruimtenaam, &props.nom_voie, &props.vejnavn, &props.ulica]);
        let number = first_str(&[&props.number, &props.housenumber, &props.huisnummer, &props.numero, &props.husnr]);
        let postcode = first_str(&[&props.postcode, &props.postal_code, &props.code_postal, &props.plz, &props.postnr]);
        let mut city = first_str(&[&props.city, &props.woonplaatsnaam, &props.nom_commune, &props.locality, &props.postnrnavn]);
        let mut district = first_str(&[&props.district, &props.suburb, &props.region]);

        // Overture Maps stores sub-country hierarchy in `address_levels` (either `["NY", "New York"]` or `[{"value": ...}]`)
        if city.is_empty() {
            if let Some(ref levels) = props.address_levels {
                is_overture = true;
                let (mut prev, mut last, mut count) = ("", "", 0usize);
                for item in levels {
                    if let Some(s) = item.0.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        prev = last;
                        last = s;
                        count += 1;
                    }
                }
                if count >= 1 {
                    city = last;
                }
                if district.is_empty() && count >= 3 {
                    district = prev;
                }
            }
        }
        if datasets.len() < 4 {
            if let Some(ref srcs) = props.sources {
                is_overture = true;
                for s in srcs {
                    if let Some(ds) = s.dataset.as_trimmed() {
                        if !datasets.iter().any(|x| x == ds) && datasets.len() < 4 {
                            datasets.push(ds.to_string());
                        }
                    }
                }
            }
        }
        sink(AddrRow { street, alt_streets: &[], number, postcode, city, district, lon, lat });
    }
    let source_label = if is_overture {
        if datasets.is_empty() {
            "Overture Maps Addresses (upstream open government licenses)".into()
        } else {
            format!("Overture Maps Addresses ({})", datasets.join(", "))
        }
    } else {
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("register");
        format!("Open address register {fname}")
    };
    Ok(source_label)
}

/// Detected delimited register dialect and column indices.
struct CsvSchema {
    label: &'static str,
    sep: u8,
    street: Option<usize>,
    street_alts: Vec<usize>,
    street_fallback: Option<usize>,
    street_pre_dir: Option<usize>,
    street_type: Option<usize>,
    street_post_dir: Option<usize>,
    number: Option<usize>,
    number_orient: Option<usize>,
    number_suffix: Option<usize>,
    number_extra: Option<usize>,
    postcode: Option<usize>,
    zip_label: Option<usize>,
    city: Option<usize>,
    city_fallbacks: Vec<usize>,
    district: Option<usize>,
    district_fallback: Option<usize>,
    lon: Option<usize>,
    lat: Option<usize>,
    wkt: Option<usize>,
    epsg_col: Option<usize>,
    status_col: Option<usize>,
    fixed_epsg: Option<u32>,
    swap_xy: bool,
    /// Slovak register (Register adries): a house without a street takes its town part's, or else its
    /// town's, name as the street (as OSM `addr:place`), and "Bratislava-Ružinov" splits into city and district
    sk_town: Option<usize>,
}

fn find_any(headers: &[String], names: &[&str]) -> Option<usize> {
    for &want in names {
        if let Some(i) = headers.iter().position(|h| h == want) {
            return Some(i);
        }
    }
    None
}

fn find_all(headers: &[String], names: &[&str]) -> Vec<usize> {
    let mut out = Vec::new();
    for &want in names {
        if let Some(i) = headers.iter().position(|h| h == want) {
            if !out.contains(&i) {
                out.push(i);
            }
        }
    }
    out
}

fn detect_csv_schema(header_line: &str, cc: &str) -> CsvSchema {
    // Strip UTF-8 BOM before CSV splitting so BOM-prefixed quoted headers (`\u{feff}"nom_voie"`) parse cleanly.
    let header_line = header_line.trim_start_matches('\u{feff}');
    // Check pipe separator (Australian G-NAF PSV) in addition to tab / semicolon / comma
    let pipes = header_line.bytes().filter(|&b| b == b'|').count();
    let sep = if pipes >= 3 && !header_line.contains('\t') { b'|' } else { detect_sep(header_line) };
    let headers: Vec<String> = split_csv_line(header_line, sep).into_iter().map(|h| h.trim().to_lowercase()).collect();
    let has = |name: &str| headers.iter().any(|h| h == name);

    // Detect specific national schemas for accurate attribution, CRS, and field assembly
    let (label, fixed_epsg, swap_xy) = if has("nom_voie") && has("code_postal") && has("nom_commune") {
        let epsg = if has("lon") && has("lat") { Some(4326) } else { Some(2154) };
        ("Base Adresse Nationale, IGN/Etalab (Licence Ouverte 2.0)", epsg, false)
    } else if has("stn_label") || (has("adr_easting") && has("adr_northing")) {
        ("Amtliches Gebäudeadressverzeichnis, swisstopo (Open Data)", Some(2056), false)
    } else if has("streetname_nl") && has("streetname_fr") && has("house_number") {
        let epsg = if has("epsg:4326_lon") && has("epsg:4326_lat") { Some(4326) } else { None };
        ("BeST Address, BOSA / Regions of Belgium (Open Data / CC0)", epsg, false)
    } else if has("id_caclr_rue") && has("lon_wgs84") && has("lat_wgs84") {
        ("BD-Adresses (CACLR), ACT Luxembourg (CC0)", Some(4326), false)
    } else if has("openbareruimtenaam") && has("huisnummer") {
        let epsg = if has("lon") || has("longitude") { Some(4326) } else { Some(28992) };
        ("Basisregistratie Adressen en Gebouwen (BAG), Kadaster (CC0)", epsg, false)
    } else if has("vejnavn") && has("husnr") {
        ("Danmarks Adresseregister (DAR), Klimadatastyrelsen (CC BY 4.0)", None, false)
    } else if has("adressenavn") && (has("postnummer") || has("poststed")) {
        ("Matrikkelen Adresse, Kartverket (CC BY 4.0)", None, false)
    } else if has("add_number") && has("st_name") {
        ("National Address Database (NAD), USDOT (Public Domain / CC0)", Some(4326), false)
    } else if has("street_no") && has("street_name") && has("postal_code") {
        ("Open Database of Addresses (ODA), Statistics Canada (OGL Canada)", Some(4326), false)
    } else if has("full_road_name") || (has("road_name") && has("suburb_locality")) {
        ("NZ Street Addresses, Toitū Te Whenua LINZ (CC BY 4.0)", Some(4326), false)
    } else if has("number_first") && has("street_name") && has("locality_name") {
        ("Geocoded National Address File (G-NAF), Geoscape Australia (Open EULA)", Some(4326), false)
    } else if has("supisne_cislo") && has("adrbod_x") {
        ("Register adries, Ministerstvo vnútra SR (CC0)", Some(4326), false)
    } else if has("název ulice") || has("číslo domovní") || (has("ulice") && has("psč")) {
        let epsg = if has("lon") || has("longitude") { Some(4326) } else { Some(5514) };
        ("RÚIAN Address Register, ČÚZK (Open Data)", epsg, false)
    } else if has("miejscowosc") && has("ulica") && has("numer") {
        let epsg = if has("lon") || has("longitude") { Some(4326) } else { Some(2180) };
        ("Państwowy Rejestr Granic (PRG), GUGiK (Open Data)", epsg, false)
    } else if cc == "de" && (has("ostwert") || has("strassenname") || has("hnr")) {
        ("Amtliche Hauskoordinaten (Open Data, DL-DE-BY-2.0 / CC BY 4.0)", None, false)
    } else {
        ("OpenAddresses / Open Government Address Register", None, false)
    };

    let street = find_any(
        &headers,
        &[
            "full_road_name",
            "stn_label",
            "strname",
            "nom_voie",
            "streetname_nl",
            "streetname_fr",
            "streetname_de",
            "rue",
            "openbareruimtenaam",
            "vejnavn",
            "adressenavn",
            "strassenname",
            "straße",
            "strasse",
            "str",
            "st_name",
            "street_name",
            "road_name",
            "název ulice",
            "ulice",
            "ulica",
            "street",
        ],
    );
    let street_alts = find_all(&headers, &["streetname_nl", "streetname_fr", "streetname_de"]);
    let street_fallback = find_any(&headers, &["název části obce", "cast_obce"]);
    let street_pre_dir = find_any(&headers, &["st_predir", "street_pre_dir"]);
    let street_type = find_any(&headers, &["st_postyp", "st_typ", "street_type", "street_type_code", "road_name_type"]);
    let street_post_dir = find_any(&headers, &["st_posdir", "street_dir", "road_name_suffix"]);
    let number = find_any(
        &headers,
        &[
            "full_address_number",
            "adr_number",
            "house_number",
            "numero",
            "huisnummer",
            "husnr",
            "adressenummer",
            "nummer",
            "add_number",
            "street_no",
            "address_number",
            "number_first",
            "číslo domovní",
            "supisne_cislo",
            "číslo orientační",
            "hausnummer",
            "hnr",
            "numer",
            "housenumber",
            "number",
        ],
    );
    let number_orient = if has("číslo domovní") {
        find_any(&headers, &["číslo orientační"])
    } else if has("supisne_cislo") {
        find_any(&headers, &["orientacne_cislo_cele"])
    } else {
        None
    };
    let number_suffix = find_any(
        &headers,
        &[
            "rep",
            "huisletter",
            "adressebokstav",
            "bokstav",
            "address_number_suffix",
            "number_first_suffix",
            "znak čísla orientačního",
            "adz",
            "zusatz",
            "hnr_zusatz",
        ],
    );
    let number_extra = find_any(&headers, &["huisnummertoevoeging"]);
    let postcode = find_any(
        &headers,
        &["code_postal", "postcode", "postal_code", "post_code", "postnr", "postnummer", "plz", "psč", "psc", "kod", "zip"],
    );
    let zip_label = find_any(&headers, &["zip_label"]);
    let city = find_any(
        &headers,
        &[
            "nom_commune",
            "com_name",
            "municipality_name_nl",
            "municipality_name_fr",
            "municipality_name_de",
            "localite",
            "woonplaatsnaam",
            "postnrnavn",
            "poststed",
            "town_city",
            "locality_name",
            "post_comm",
            "inc_muni",
            "csdname",
            "municipality",
            "název obce",
            "obec",
            "miejscowosc",
            "gemeindename",
            "ort",
            "city",
            "locality",
        ],
    );
    let city_fallbacks = find_all(
        &headers,
        &["municipality_name_nl", "municipality_name_fr", "municipality_name_de", "postname_nl", "postname_fr", "commune"],
    );
    let district =
        find_any(&headers, &["suburb_locality", "kommunenavn", "ortsteil", "název momc", "commune", "district", "suburb", "quartier"]);
    let district_fallback = find_any(&headers, &["název části obce", "cast_obce"]);
    let lon = find_any(
        &headers,
        &[
            "epsg:4326_lon",
            "adrbod_x",
            "lon_wgs84",
            "lon",
            "lng",
            "longitude",
            "wgs84koordinat_længde",
            "gd2000_xcoord",
            "adr_easting",
            "ostwert",
            "ost",
            "rw",
            "souřadnice y",
            "e",
            "x",
        ],
    );
    let lat = find_any(
        &headers,
        &[
            "epsg:4326_lat",
            "adrbod_y",
            "lat_wgs84",
            "lat",
            "latitude",
            "wgs84koordinat_bredde",
            "gd2000_ycoord",
            "adr_northing",
            "nordwert",
            "nord",
            "hw",
            "souřadnice x",
            "n",
            "y",
        ],
    );
    let wkt = find_any(&headers, &["geometry_wkt", "wkt", "geom"]);
    let epsg_col = find_any(&headers, &["epsg", "srid"]);
    let status_col = find_any(&headers, &["adr_status", "address_lifecycle", "status"]);

    CsvSchema {
        label,
        sep,
        street,
        street_alts,
        street_fallback,
        street_pre_dir,
        street_type,
        street_post_dir,
        number,
        number_orient,
        number_suffix,
        number_extra,
        postcode,
        zip_label,
        city,
        city_fallbacks,
        district,
        district_fallback,
        lon,
        lat,
        wkt,
        epsg_col,
        status_col,
        fixed_epsg,
        swap_xy,
        sk_town: if has("supisne_cislo") && has("adrbod_x") { find_any(&headers, &["obec"]) } else { None },
    }
}

fn stream_delimited(path: &Path, cc: &str, mut sink: impl FnMut(AddrRow<'_>)) -> io::Result<String> {
    let mut rd = open_reader(path)?;
    let mut raw = Vec::new();
    let mut header = String::new();
    if read_reg_line(&mut *rd, &mut raw, &mut header)? == 0 {
        return Ok(String::new());
    }
    let header_clean = header.trim_end_matches(['\r', '\n']);
    let sc = detect_csv_schema(header_clean, cc);
    let mut line = String::new();
    loop {
        if read_reg_line(&mut *rd, &mut raw, &mut line)? == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            continue;
        }
        let row = split_csv_line(trimmed, sc.sep);
        let get = |idx: Option<usize>| -> &str { idx.and_then(|i| row.get(i)).map(|s| s.trim()).unwrap_or("") };

        // Skip explicitly non-existent / planned / retired / demolished addresses
        let status = get(sc.status_col);
        if !status.is_empty()
            && matches!(
                status.to_ascii_lowercase().as_str(),
                "planned" | "projected" | "proposed" | "archived" | "outdated" | "retired" | "demolished" | "historic"
            )
        {
            continue;
        }

        // Coordinates: explicit (lon/x, lat/y) or WKT POINT
        let epsg = get(sc.epsg_col).parse::<u32>().ok().or(sc.fixed_epsg);
        let raw_xy = match (get(sc.lon).replace(',', ".").parse::<f64>(), get(sc.lat).replace(',', ".").parse::<f64>()) {
            (Ok(x), Ok(y)) => Some(if sc.swap_xy { (y, x) } else { (x, y) }),
            _ => parse_wkt_point(get(sc.wkt)),
        };
        let Some((rx, ry)) = raw_xy else {
            continue;
        };
        let Some((lon, lat)) = resolve_coords(rx, ry, cc, epsg) else {
            continue;
        };

        // Street name (assemble US/CA/AU/NZ component columns, multilingual BE columns, or CZ rural fallback)
        let mut alt_streets: Vec<&str> = Vec::new();
        let mut base_st = get(sc.street);
        if !sc.street_alts.is_empty() {
            for &idx in &sc.street_alts {
                let s = get(Some(idx));
                if !s.is_empty() {
                    if base_st.is_empty() {
                        base_st = s;
                    } else if !s.eq_ignore_ascii_case(base_st) && !alt_streets.iter().any(|x| x.eq_ignore_ascii_case(s)) {
                        alt_streets.push(s);
                    }
                }
            }
        }
        if base_st.is_empty() {
            base_st = get(sc.street_fallback);
        }
        // Slovak town districts are separate municipalities in the register ("Bratislava-Ružinov", "Košice-Sever")
        let (sk_city, sk_district) = match get(sc.sk_town).split_once('-') {
            Some((c @ ("Bratislava" | "Košice"), d)) => (c, d),
            _ => (get(sc.sk_town), ""),
        };
        if base_st.is_empty() {
            base_st = sk_city;
        }
        if base_st.is_empty() {
            continue;
        }
        let pre = get(sc.street_pre_dir);
        let typ = get(sc.street_type);
        let post = get(sc.street_post_dir);
        let street = if pre.is_empty() && typ.is_empty() && post.is_empty() {
            base_st.to_string()
        } else {
            let mut parts = Vec::with_capacity(4);
            if !pre.is_empty() {
                parts.push(pre);
            }
            parts.push(base_st);
            // Match street type only on a whole-word boundary so "First" + "St", "Oxford" + "Rd",
            // "Prospect" + "Ct" keep their street type suffix.
            if !typ.is_empty() && !base_st.split_whitespace().last().is_some_and(|w| w.eq_ignore_ascii_case(typ)) {
                parts.push(typ);
            }
            if !post.is_empty() {
                parts.push(post);
            }
            parts.join(" ")
        };

        // The Slovak register writes date-named streets without a space ("1.mája", "29.augusta"); OSM and
        // street signs write "1. mája", and a query's leading "1." must not read as a house number.
        let street = if sc.sk_town.is_some() { crate::text::space_after_ordinal(&street) } else { street };

        // Postcode & city (handle swisstopo `ZIP_LABEL` = "8001 Zürich" and multilingual BE fallbacks)
        let mut postcode = get(sc.postcode).to_string();
        let mut city = get(sc.city).to_string();
        if city.is_empty() {
            for &idx in &sc.city_fallbacks {
                let c = get(Some(idx));
                if !c.is_empty() {
                    city = c.to_string();
                    break;
                }
            }
        }
        if (postcode.is_empty() || city.is_empty()) && sc.zip_label.is_some() {
            let zl = get(sc.zip_label);
            if let Some((z, loc)) = zl.split_once(' ') {
                if postcode.is_empty() {
                    postcode = z.trim().to_string();
                }
                if city.is_empty() {
                    city = loc.trim().to_string();
                }
            }
        }
        if sc.sk_town.is_some() {
            city = sk_city.to_string();
        }
        let mut district = get(sc.district);
        if district.is_empty() {
            district = get(sc.district_fallback);
        }
        if district.is_empty() {
            district = sk_district;
        }
        if district.eq_ignore_ascii_case(&city) {
            district = "";
        }

        // House number (combine suffix / bis / ter / huisletter / toevoeging, or Czech domovní + orientační)
        let base_hn = get(sc.number);
        let orient = get(sc.number_orient);
        let suf = get(sc.number_suffix);
        let ext = get(sc.number_extra);
        if sc.number_orient.is_some() {
            if base_hn.is_empty() && orient.is_empty() {
                continue;
            }
            if !orient.is_empty() {
                let orient_full = if suf.is_empty() { orient.to_string() } else { format!("{orient}{suf}") };
                if !base_hn.is_empty() {
                    let combined = format!("{base_hn}/{orient_full}");
                    sink(AddrRow {
                        street: &street,
                        alt_streets: &alt_streets,
                        number: &combined,
                        postcode: &postcode,
                        city: &city,
                        district,
                        lon,
                        lat,
                    });
                }
                sink(AddrRow {
                    street: &street,
                    alt_streets: &alt_streets,
                    number: &orient_full,
                    postcode: &postcode,
                    city: &city,
                    district,
                    lon,
                    lat,
                });
            } else {
                sink(AddrRow {
                    street: &street,
                    alt_streets: &alt_streets,
                    number: base_hn,
                    postcode: &postcode,
                    city: &city,
                    district,
                    lon,
                    lat,
                });
            }
            continue;
        }
        if base_hn.is_empty() {
            continue;
        }
        let number = if suf.is_empty() && ext.is_empty() {
            base_hn.to_string()
        } else if !ext.is_empty() {
            format!("{base_hn}{suf}-{ext}")
        } else if suf.chars().count() > 1 {
            format!("{base_hn} {suf}")
        } else {
            format!("{base_hn}{suf}")
        };

        sink(AddrRow { street: &street, alt_streets: &alt_streets, number: &number, postcode: &postcode, city: &city, district, lon, lat });
    }
    Ok(sc.label.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crs_transforms_match_known_landmarks() {
        // Zurich Paradeplatz in Swiss LV95 (EPSG:2056) -> ~ (8.5389, 47.3697)
        let (lon, lat) = lv95_to_wgs84(2_683_063.0, 1_247_113.0).unwrap();
        assert!((lon - 8.5389).abs() < 0.001 && (lat - 47.3697).abs() < 0.001, "LV95: {lon}, {lat}");

        // Amsterdam Dam Square in Dutch RD New (EPSG:28992) -> ~ (4.8926, 52.3731)
        let (lon, lat) = rd_new_to_wgs84(121_313.0, 487_360.0).unwrap();
        assert!((lon - 4.8926).abs() < 0.001 && (lat - 52.3731).abs() < 0.001, "RD New: {lon}, {lat}");

        // Berlin Brandenburg Gate in ETRS89 UTM 33N (EPSG:25833) -> ~ (13.3777, 52.5163)
        let (lon, lat) = utm_north_to_wgs84(389_922.0, 5_819_696.0, 33).unwrap();
        assert!((lon - 13.3777).abs() < 0.001 && (lat - 52.5163).abs() < 0.001, "UTM33N: {lon}, {lat}");
        // Same with German 8-digit zone-prefixed easting
        let (lon2, lat2) = utm_north_to_wgs84(33_389_922.0, 5_819_696.0, 32).unwrap();
        assert!((lon - lon2).abs() < 1e-6 && (lat - lat2).abs() < 1e-6);

        // Paris Eiffel Tower in RGF93 / Lambert-93 (EPSG:2154) -> ~ (2.2945, 48.8583)
        let (lon, lat) = lambert93_to_wgs84(648_236.0, 6_862_271.0).unwrap();
        assert!((lon - 2.2945).abs() < 0.001 && (lat - 48.8583).abs() < 0.001, "L93: {lon}, {lat}");

        // Warsaw Royal Castle in PUWG 1992 (EPSG:2180) -> ~ (21.0143, 52.2479)
        let (lon, lat) = puwg1992_to_wgs84(637_469.3, 488_784.6).unwrap();
        assert!((lon - 21.0143).abs() < 0.0005 && (lat - 52.2479).abs() < 0.0005, "PUWG1992: {lon}, {lat}");

        // Prague Old Town Square in S-JTSK (EPSG:5514) -> ~ (14.4213, 50.0875)
        let (lon, lat) = sjtsk_to_wgs84(742_965.0, 1_043_453.0).unwrap();
        assert!((lon - 14.4213).abs() < 0.005 && (lat - 50.0875).abs() < 0.005, "S-JTSK: {lon}, {lat}");
    }

    #[test]
    fn spec_parsing_and_path_inference() {
        let s = RegisterSpec::parse("fr:/tmp/adresses-france.csv.gz");
        assert_eq!(s.cc.as_deref(), Some("fr"));
        assert_eq!(s.path, PathBuf::from("/tmp/adresses-france.csv.gz"));
        assert_eq!(infer_cc_from_path(Path::new("ch_2056.csv.zst")).as_deref(), Some("ch"));
        assert_eq!(infer_cc_from_path(Path::new("nl.csv.gz")).as_deref(), Some("nl"));
        assert_eq!(infer_cc_from_path(Path::new("openaddress-bebru.csv.gz")).as_deref(), Some("be"));
        assert_eq!(infer_cc_from_path(Path::new("overture-addresses.ndjson.zst")), None);
    }

    #[test]
    fn parses_sk_register_with_village_houses_and_town_districts() {
        let dir = std::env::temp_dir().join(format!("tachyon-reg-sk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sk.csv");
        std::fs::write(
            &path,
            concat!(
                "IDENTIFIKATOR;KRAJ;OKRES;OBEC;CAST_OBCE;ULICA;SUPISNE_CISLO;ORIENTACNE_CISLO_CELE;PSC;ADRBOD_X;ADRBOD_Y\n",
                "1;Banskobystrický;Banská Bystrica;Badín;;;149;;97632;19,1218925;48,6658685\n",
                "2;Košický;Michalovce;Zalužice;Veľké Zalužice;;295;;07216;22,0;48,7\n",
                "3;Bratislavský;Bratislava II;Bratislava-Ružinov;;Bajkalská;1234;5A;82101;17,14;48,15\n",
                "4;Banskobystrický;Banská Bystrica;Banská Bystrica;;9.mája;1788;26;97404;19,15;48,73\n"
            ),
        )
        .unwrap();
        let mut streets = Vec::new();
        let info = read(&path, "sk", |s| streets.push(s)).unwrap();
        assert!(info.source_label.contains("Register adries"), "{}", info.source_label);
        let find = |name: &str| streets.iter().find(|s| s.names[0] == name).unwrap_or_else(|| panic!("no street {name}"));
        // a village house without a street is found by the village's name, as OSM addr:place
        let badin = find("Badín");
        assert_eq!((badin.city.as_str(), badin.numbers[0].0.as_str()), ("Badín", "149"));
        assert!((badin.numbers[0].1 - 19.1218925).abs() < 1e-6 && (badin.numbers[0].2 - 48.6658685).abs() < 1e-6);
        // by its town part's name when it has one
        let part = find("Veľké Zalužice");
        assert_eq!((part.city.as_str(), part.district.as_str()), ("Zalužice", "Veľké Zalužice"));
        // Bratislava's and Košice's districts are towns of their own in the register
        let bajkalska = find("Bajkalská");
        assert_eq!((bajkalska.city.as_str(), bajkalska.district.as_str()), ("Bratislava", "Ružinov"));
        let nums: Vec<_> = bajkalska.numbers.iter().map(|n| n.0.as_str()).collect();
        assert_eq!(nums, vec!["1234/5A", "5A"]);
        // date-named streets as signs and OSM write them
        assert_eq!(find("9. mája").numbers.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_be_lu_and_cz_national_schemas() {
        let dir = std::env::temp_dir().join(format!("tachyon-reg-schemas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // 1. Belgium BOSA BeST (trilingual Brussels + status filter + duplicate box dedup)
        let be_path = dir.join("be.csv");
        std::fs::write(
            &be_path,
            concat!(
                "EPSG:3812_x,EPSG:3812_y,EPSG:4326_lat,EPSG:4326_lon,address_id,box_number,house_number,municipality_id,municipality_name_de,municipality_name_fr,municipality_name_nl,postcode,postname_fr,postname_nl,street_id,streetname_de,streetname_fr,streetname_nl,region_code,status\n",
                "646320,669504,50.83595,4.31653,1,A,475,21001,,Anderlecht,Anderlecht,1070,,,4568,,Chaussée de Mons,Bergense Steenweg,BE-BRU,current\n",
                "646320,669504,50.83595,4.31653,2,B,475,21001,,Anderlecht,Anderlecht,1070,,,4568,,Chaussée de Mons,Bergense Steenweg,BE-BRU,current\n",
                "646320,669504,50.83595,4.31653,3,,477,21001,,Anderlecht,Anderlecht,1070,,,4568,,Chaussée de Mons,Bergense Steenweg,BE-BRU,proposed\n"
            ),
        )
        .unwrap();
        let mut be_streets = Vec::new();
        let be_info = read(&be_path, "be", |s| be_streets.push(s)).unwrap();
        assert!(be_info.source_label.contains("BeST"), "{}", be_info.source_label);
        assert_eq!(be_streets.len(), 1);
        assert_eq!(be_streets[0].names, vec!["Bergense Steenweg", "Chaussée de Mons"]);
        assert_eq!(be_streets[0].numbers.len(), 1);
        assert_eq!(be_streets[0].numbers[0].0, "475");

        // 2. Luxembourg ACT BD-Adresses
        let lu_path = dir.join("lu.csv");
        std::fs::write(
            &lu_path,
            concat!(
                "\u{feff}rue;numero;localite;code_postal;id_caclr_rue;id_caclr_bat;lat_wgs84;lon_wgs84;coord_est_luref;coord_nord_luref;id_geoportail;commune;lau2\n",
                "Kaesfurterstrooss;20;Hupperdange;9755;7984;210309;50.09489;6.06294;72473;128979;058F;Clervaux;0501\n"
            ),
        )
        .unwrap();
        let mut lu_streets = Vec::new();
        let lu_info = read(&lu_path, "lu", |s| lu_streets.push(s)).unwrap();
        assert!(lu_info.source_label.contains("CACLR"), "{}", lu_info.source_label);
        assert_eq!(lu_streets.len(), 1);
        assert_eq!(lu_streets[0].names, vec!["Kaesfurterstrooss"]);
        assert_eq!(lu_streets[0].city, "Hupperdange");
        assert_eq!(lu_streets[0].district, "Clervaux");
        assert_eq!(lu_streets[0].numbers[0].0, "20");

        // 3. Czechia CUZK RUIAN (mixed-case Unicode header, conscription-only + orientation+suffix, rural fallback)
        let cz_path = dir.join("cz.csv");
        std::fs::write(
            &cz_path,
            concat!(
                "Kód ADM;Kód obce;Název obce;Kód MOMC;Název MOMC;Kód obvodu Prahy;Název obvodu Prahy;Kód části obce;Název části obce;Kód ulice;Název ulice;Typ SO;Číslo domovní;Číslo orientační;Znak čísla orientačního;PSČ;Souřadnice Y;Souřadnice X;Platí Od\n",
                "1;500011;Želechovice nad Dřevnicí;;;;;195901;Želechovice nad Dřevnicí;796824;Přílucká;č.p.;1;;;76311;515561.05;1166540.03;2014-02-12\n",
                "2;554782;Praha;500054;Praha 1;19;Praha 1;490130;Nové Město;477273;Václavské náměstí;č.p.;813;57;a;11000;742965.0;1043453.0;2014-02-12\n",
                "3;500099;Horní Ves;;;;;195999;Horní Ves;;;č.p.;12;;;76311;515561.05;1166540.03;2014-02-12\n"
            ),
        )
        .unwrap();
        let mut cz_streets = Vec::new();
        let cz_info = read(&cz_path, "cz", |s| cz_streets.push(s)).unwrap();
        assert!(cz_info.source_label.contains("RÚIAN"), "{}", cz_info.source_label);
        assert_eq!(cz_streets.len(), 3);
        let prague = cz_streets.iter().find(|s| s.city == "Praha").unwrap();
        assert_eq!(prague.names, vec!["Václavské náměstí"]);
        let prague_nums: Vec<&str> = prague.numbers.iter().map(|n| n.0.as_str()).collect();
        assert!(prague_nums.contains(&"813/57a") && prague_nums.contains(&"57a"), "{prague_nums:?}");
        let village = cz_streets.iter().find(|s| s.city == "Horní Ves").unwrap();
        assert_eq!(village.names, vec!["Horní Ves"]);
        assert_eq!(village.numbers[0].0, "12");

        // 4. Street-type word-boundary preservation + BOM before quoted header + Null Island rejection
        let us_path = dir.join("us.csv");
        std::fs::write(
            &us_path,
            concat!(
                "\u{feff}\"street_name\",\"street_type\",\"house_number\",\"postcode\",\"city\",\"lon\",\"lat\"\n",
                "\"First\",\"St\",\"10\",\"10001\",\"New York\",-73.99,40.75\n",
                "\"Oxford\",\"Rd\",\"20\",\"10001\",\"New York\",-73.98,40.76\n",
                "\"Main St\",\"St\",\"30\",\"10001\",\"New York\",-73.97,40.77\n",
                "\"Null Island\",\"Ave\",\"1\",\"00000\",\"Nowhere\",0.0,0.0\n"
            ),
        )
        .unwrap();
        let mut us_streets = Vec::new();
        read(&us_path, "us", |s| us_streets.push(s)).unwrap();
        let names: Vec<&str> = us_streets.iter().map(|s| s.names[0].as_str()).collect();
        assert!(names.contains(&"First St"), "{names:?}");
        assert!(names.contains(&"Oxford Rd"), "{names:?}");
        assert!(names.contains(&"Main St"), "{names:?}");
        assert!(!names.contains(&"Null Island Ave"), "0,0 must be rejected: {names:?}");

        // 5. Zero-DOM typed NDJSON / GeoJSONSeq: Overture string & object address_levels, numeric house numbers,
        // 3D coordinates, null properties, escaped UTF-8 strings, and multi-country filtering
        let nd_path = dir.join("overture.geojsonseq");
        std::fs::write(
            &nd_path,
            concat!(
                "\u{1e}{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[-73.9857,40.7484,12.5]},\"properties\":{\"country\":\"US\",\"street\":\"5th Avenue\",\"number\":350,\"postcode\":10118,\"city\":null,\"address_levels\":[{\"value\":\"NY\"},{\"value\":\"Manhattan\"},{\"value\":\"New York\"}],\"sources\":[{\"dataset\":\"NYC OpenData\",\"record_id\":\"x1\"}],\"ignored\":{\"nested\":[1,2,3]}}}\n",
                "\u{1e}{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[13.3777,52.5163]},\"properties\":{\"country\":\"DE\",\"street\":\"Pariser Platz\",\"number\":\"1\",\"postcode\":\"10117\",\"address_levels\":[\"BE\",\"Berlin\"]}}\n",
                "\u{1e}{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[-73.9855,40.7485]},\"properties\":{\"country\":\"US\",\"street\":\"5th \\\"Midtown\\\" Avenue\",\"number\":\"352\",\"postcode\":\"10118\",\"address_levels\":[\"NY\",\"New York\"]}}\n"
            ),
        )
        .unwrap();
        let mut us_nd = Vec::new();
        let nd_info = read(&nd_path, "us", |s| us_nd.push(s)).unwrap();
        assert!(
            nd_info.source_label.contains("Overture Maps Addresses") && nd_info.source_label.contains("NYC OpenData"),
            "{}",
            nd_info.source_label
        );
        assert_eq!(us_nd.len(), 2);
        let fifth = us_nd.iter().find(|s| s.names[0] == "5th Avenue").unwrap();
        assert_eq!(fifth.city, "New York");
        assert_eq!(fifth.district, "Manhattan");
        assert_eq!(fifth.postcode, "10118");
        assert_eq!(fifth.numbers[0].0, "350");
        assert!(us_nd.iter().any(|s| s.names[0] == "5th \"Midtown\" Avenue" && s.numbers[0].0 == "352"));

        // 6. Streaming `read_into` merges multiple register files for the same country & street without overwriting
        let p1 = dir.join("de_part1.csv");
        let p2 = dir.join("de_part2.csv");
        std::fs::write(&p1, "street,number,postcode,city,lon,lat\nFriedrichstraße,10,10117,Berlin,13.3888,52.5170\n").unwrap();
        std::fs::write(
            &p2,
            "street,number,postcode,city,district,lon,lat\nFRIEDRICHSTRASSE,10,10117,BERLIN,Mitte,13.3888,52.5170\nFriedrichstraße,12,10117,Berlin,Mitte,13.3889,52.5172\n",
        )
        .unwrap();
        let mut b = Builder::new("de", crate::text::country_langs("de"));
        let i1 = read_into(&p1, "de", &mut b).unwrap();
        let i2 = read_into(&p2, "de", &mut b).unwrap();
        b.finish_registers();
        assert_eq!(i1.streets, 1);
        assert_eq!(i1.numbers, 1);
        // Second file merges onto the exact same street (even across `ß`/`SS` + case differences), dedups 10, adds 12
        assert_eq!(i2.streets, 0);
        assert_eq!(i2.numbers, 1);
        let shard_out = dir.join("de_merged.idx");
        let stats = b.finish(&shard_out, "test").unwrap();
        assert_eq!(stats.register_streets, 1);
        assert_eq!(stats.register_numbers, 2);
        let w = crate::world::World::open(&shard_out).unwrap();
        for want_hnr in ["10", "12"] {
            let hits = w.search(&crate::search::Query {
                q: format!("Friedrichstraße {want_hnr}, 10117 Berlin"),
                limit: 3,
                typos: true,
                ..Default::default()
            });
            assert!(!hits.is_empty(), "missing merged house {want_hnr}");
            let j = w.photon_json(&hits, "");
            assert!(j.contains(&format!("\"housenumber\":\"{want_hnr}\"")), "{want_hnr} -> {j}");
        }

        // 7. Non-UTF-8 (Latin-1 / Windows-1252) bytes in an otherwise UTF-8 register CSV decode cleanly
        let fr_bad = dir.join("fr_latin1.csv");
        let mut fr_bytes = b"numero;rep;nom_voie;code_postal;nom_commune;lon;lat\n".to_vec();
        fr_bytes.extend_from_slice(b"12;;Rue de l\x92\xe9glise;75001;Paris;2.3522;48.8566\n");
        fr_bytes.extend_from_slice("14;;Allée des Chênes;75001;Paris;2.3525;48.8568\n".as_bytes());
        std::fs::write(&fr_bad, &fr_bytes).unwrap();
        let mut fr_streets = Vec::new();
        let fr_info = read(&fr_bad, "fr", |s| fr_streets.push(s)).unwrap();
        assert_eq!(fr_info.streets, 2);
        assert_eq!(fr_info.numbers, 2);
        let fr_names: Vec<&str> = fr_streets.iter().map(|s| s.names[0].as_str()).collect();
        assert!(fr_names.contains(&"Rue de l\u{2019}église"), "{fr_names:?}");
        assert!(fr_names.contains(&"Allée des Chênes"), "{fr_names:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
