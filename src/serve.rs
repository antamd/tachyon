//! The service: Photon's `/api` and `/reverse`, plus `/health` and `/metrics`.
//!
//! No query is logged. The data is the file or directory `--data` names; when it changes (a link pointed at a
//! new directory, a shard replaced), the new shards are opened beside the old ones and take over without a
//! restart.
//!
//! HTTP/1.1 by hand, GET only, keep-alive, each answer in one write with TCP_NODELAY: a client waiting for a
//! delayed ACK between head and body would cost 40 ms an answer.
use crate::search::Query;
use crate::stage::{self, Stage};
use crate::world::{Filter, World};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// upper bounds of the time buckets, in microseconds
const BUCKETS: [u64; 10] = [250, 500, 1_000, 2_000, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000];
const MAX_CONNECTIONS: usize = 512;
const MAX_PARAMS: usize = 64;
const MAX_FILTER_ITEMS: usize = 16;
const MAX_BLANK_LINES: usize = 4;

const RECENT: usize = 1024;
struct Recent {
    us: Vec<AtomicU32>,
    next: AtomicUsize,
}
impl Default for Recent {
    fn default() -> Recent {
        Recent { us: (0..RECENT).map(|_| AtomicU32::new(0)).collect(), next: AtomicUsize::new(0) }
    }
}
impl Recent {
    fn push(&self, us: u64) {
        let i = self.next.fetch_add(1, Relaxed) % RECENT;
        self.us[i].store(us.min(u32::MAX as u64) as u32, Relaxed);
    }
    fn all(&self) -> Vec<u32> {
        let n = self.next.load(Relaxed).min(RECENT);
        self.us[..n].iter().map(|v| v.load(Relaxed)).collect()
    }
}

#[derive(Default)]
struct Stats {
    requests: AtomicU64,
    answered: AtomicU64,
    empty: AtomicU64,
    bad: AtomicU64,
    errors: AtomicU64,
    micros: AtomicU64,
    buckets: [AtomicU64; BUCKETS.len() + 1],
    /// the times of the last searches, a ring
    recent: Recent,
    reloads: AtomicU64,
    reload_failed: AtomicU64,
    connections: AtomicUsize,
    refused: AtomicU64,
    /// nanoseconds and calls per stage of a request (`stage::NAMES`)
    stage_ns: [AtomicU64; stage::N],
    stage_calls: [AtomicU64; stage::N],
    /// bytes read ahead (warm start and swaps)
    warmed: AtomicU64,
    /// requests answered without a search: past the queue's deadline, replaced by a newer one of the session
    shed: [AtomicU64; 2],
    /// searches answered from the answer cache
    cached: AtomicU64,
}

impl Stats {
    /// Adds what this thread's stages took since the last time.
    fn add_stages(&self) {
        let (ns, calls) = stage::take();
        for i in 0..stage::N {
            if calls[i] > 0 {
                self.stage_ns[i].fetch_add(ns[i], Relaxed);
                self.stage_calls[i].fetch_add(calls[i], Relaxed);
            }
        }
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() => {
                match std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn params(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|x| !x.is_empty())
        .take(MAX_PARAMS)
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (decode(k), decode(v))
        })
        .collect()
}

/// Validates `--cors-origin` against empty values, malformed origins, and HTTP header injection (CR/LF/control bytes).
pub fn validate_cors_origin(origin: &str) -> Result<String, &'static str> {
    let o = origin.trim();
    if o.is_empty() || o.bytes().any(|b| b < 0x21 || b == 0x7f) || !(o == "*" || o.starts_with("http://") || o.starts_with("https://")) {
        return Err("invalid --cors-origin: must be '*' or an http(s):// origin without whitespace or control characters");
    }
    Ok(o.to_string())
}

struct Answer {
    status: u16,
    ctype: &'static str,
    body: String,
    extra: String,
}
fn answer(status: u16, ctype: &'static str, body: String) -> Answer {
    Answer { status, ctype, body, extra: String::new() }
}

struct Shared {
    current: RwLock<Arc<World>>,
    stats: Stats,
    started: Instant,
    /// searches waiting for a worker: the request's target, when it came, where its answer goes
    queue: Mutex<VecDeque<Job>>,
    ready: Condvar,
    workers: usize,
    /// a search that waited longer is answered 503 without being searched
    queue_ms: u64,
    /// level 0 of every shard read ahead (or no warming asked for)
    warm_done: std::sync::atomic::AtomicBool,
    /// active warming threads (startup or reload): read directly with Acquire/Release instead of a racy bool
    warming_active: AtomicUsize,
    /// high major page-fault rate observed by the watchdog
    io_faults: std::sync::atomic::AtomicBool,
    /// concurrent `POST /batch` executions in flight
    batch_active: AtomicUsize,
    /// optional validated `Access-Control-Allow-Origin` value (empty when disabled)
    cors_origin: String,
}

struct ConnGuard<'a>(&'a Shared);
impl Drop for ConnGuard<'_> {
    fn drop(&mut self) {
        self.0.stats.connections.fetch_sub(1, Relaxed);
    }
}

struct BatchGuard<'a>(&'a Shared);
impl Drop for BatchGuard<'_> {
    fn drop(&mut self) {
        self.0.batch_active.fetch_sub(1, std::sync::atomic::Ordering::Release);
    }
}

impl Shared {
    #[inline]
    fn io_mode_active(&self) -> bool {
        self.warming_active.load(std::sync::atomic::Ordering::Acquire) > 0 || self.io_faults.load(std::sync::atomic::Ordering::Acquire)
    }
}

struct WarmGuard<'a>(&'a Shared);
impl<'a> WarmGuard<'a> {
    fn new(sh: &'a Shared) -> WarmGuard<'a> {
        sh.warming_active.fetch_add(1, std::sync::atomic::Ordering::Release);
        WarmGuard(sh)
    }
}
impl Drop for WarmGuard<'_> {
    fn drop(&mut self) {
        self.0.warming_active.fetch_sub(1, std::sync::atomic::Ordering::Release);
    }
}

/// Ensures a single-flight answer-cache ticket is always completed even if the search panics.
struct FlightGuard<'a> {
    answers: &'a crate::memo::Answers,
    key: &'a str,
    ticket: Option<crate::memo::FlightTicket>,
}
impl Drop for FlightGuard<'_> {
    fn drop(&mut self) {
        if let Some(t) = self.ticket.take() {
            self.answers.fill(self.key, &t, None);
        }
    }
}

/// Collision-free canonical cache key from known query parameters only (length-prefixed).
fn cache_key(path: &str, ps: &[(String, String)]) -> String {
    let ep = if path.starts_with("/search") {
        "/search"
    } else if path.starts_with("/structured") {
        "/structured"
    } else {
        "/api"
    };
    let mut k = String::with_capacity(64);
    k.push_str(ep);
    let single: &[&str] = if ep == "/search" {
        &[
            "q",
            "street",
            "housenumber",
            "postcode",
            "postalcode",
            "city",
            "district",
            "county",
            "state",
            "country",
            "countrycode",
            "countrycodes",
            "lat",
            "lon",
            "limit",
            "zoom",
            "lang",
            "accept-language",
            "bbox",
            "viewbox",
            "bounded",
            "format",
            "addressdetails",
            "interpolate",
        ]
    } else if ep == "/structured" {
        &[
            "street",
            "housenumber",
            "postcode",
            "postalcode",
            "city",
            "district",
            "county",
            "state",
            "country",
            "countrycode",
            "countrycodes",
            "lat",
            "lon",
            "limit",
            "zoom",
            "lang",
            "bbox",
            "debug",
            "interpolate",
            "match",
        ]
    } else {
        &[
            "q",
            "street",
            "housenumber",
            "postcode",
            "postalcode",
            "city",
            "district",
            "county",
            "state",
            "country",
            "countrycode",
            "countrycodes",
            "lat",
            "lon",
            "limit",
            "zoom",
            "lang",
            "bbox",
            "debug",
            "interpolate",
            "match",
        ]
    };
    for &name in single {
        if let Some((_, v)) = ps.iter().find(|(a, _)| a == name) {
            k.push('\0');
            k.push_str(name);
            k.push(':');
            k.push_str(&v.len().to_string());
            k.push(':');
            k.push_str(v);
        }
    }
    for &name in &["osm_tag", "layer"] {
        for (_, v) in ps.iter().filter(|(a, _)| a == name) {
            k.push('\0');
            k.push_str(name);
            k.push(':');
            k.push_str(&v.len().to_string());
            k.push(':');
            k.push_str(v);
        }
    }
    k
}

/// Validates and normalizes comma-separated ISO-3166-1 alpha-2 country codes (`at`, `at,de,fr`, max 16).
fn parse_country_codes(raw: &str) -> Result<Option<String>, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let mut codes: Vec<String> = Vec::new();
    for part in trimmed.split(',') {
        let c = part.trim().to_ascii_lowercase();
        if c.is_empty() {
            continue;
        }
        if c.len() != 2 || !c.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err("countrycodes must be comma-separated 2-letter ISO codes");
        }
        if !codes.contains(&c) {
            if codes.len() >= 16 {
                return Err("too many countrycodes (max 16)");
            }
            codes.push(c);
        }
    }
    Ok((!codes.is_empty()).then(|| codes.join(",")))
}

/// Extracts a 2-letter primary language code from a Nominatim `accept-language` header or parameter (`de-AT,de;q=0.9` -> `de`).
fn parse_accept_lang(raw: &str) -> String {
    let first = raw.split([',', ';']).next().unwrap_or("").trim();
    let base = first.split(['-', '_']).next().unwrap_or("").trim().to_ascii_lowercase();
    if base.len() == 2 && base.bytes().all(|b| b.is_ascii_lowercase()) {
        base
    } else {
        String::new()
    }
}

/// Parses a Nominatim `viewbox=x1,y1,x2,y2` into normalized `[west, south, east, north]`.
fn parse_viewbox(raw: &str) -> Result<[f64; 4], &'static str> {
    let parts: Vec<&str> = raw.split(',').collect();
    if parts.len() != 4 {
        return Err("viewbox must be four numbers: x1,y1,x2,y2");
    }
    let mut vals = [0.0f64; 4];
    for (dst, s) in vals.iter_mut().zip(parts) {
        let v = s.trim().parse::<f64>().ok().filter(|x| x.is_finite()).ok_or("viewbox must be four numbers: x1,y1,x2,y2")?;
        *dst = v;
    }
    let (west, east) = (vals[0].min(vals[2]), vals[0].max(vals[2]));
    let (south, north) = (vals[1].min(vals[3]), vals[1].max(vals[3]));
    if !(-180.0..=180.0).contains(&west)
        || !(-180.0..=180.0).contains(&east)
        || !(-90.0..=90.0).contains(&south)
        || !(-90.0..=90.0).contains(&north)
    {
        return Err("viewbox coordinates out of range");
    }
    Ok([west, south, east, north])
}

/// Assembles a structured query string and updates `filter` (country/implicit layer) from query parameters.
fn build_structured_query<'a>(get: &impl Fn(&str) -> Option<&'a str>, filter: &mut Filter) -> Result<String, &'static str> {
    if let Some(raw_cc) = get("countrycodes").or_else(|| get("countrycode")) {
        filter.country = parse_country_codes(raw_cc)?;
    }
    let part = |k: &str| get(k).unwrap_or("").trim().to_string();
    let p_street = part("street");
    let p_hn = part("housenumber");
    let p_pc = get("postcode").or_else(|| get("postalcode")).unwrap_or("").trim().to_string();
    let p_city = part("city");
    let p_dist = part("district");
    let p_county = part("county");
    let p_state = part("state");
    let p_country = part("country");
    if filter.layers.is_empty() && p_street.is_empty() && p_hn.is_empty() && p_pc.is_empty() && p_dist.is_empty() {
        if !p_city.is_empty() {
            filter.layers.push("city".into());
        } else if !p_county.is_empty() {
            filter.layers.push("county".into());
        } else if !p_state.is_empty() {
            filter.layers.push("state".into());
        }
    }
    let mut parts: Vec<String> = Vec::new();
    let street = format!("{p_street} {p_hn}").trim().to_string();
    for x in [street, format!("{p_pc} {p_city}").trim().to_string(), p_dist, p_county, p_state, p_country] {
        if !x.is_empty() {
            parts.push(x);
        }
    }
    if parts.is_empty() {
        if let Some(c) = &filter.country {
            if !c.contains(',') {
                parts.push(c.clone());
            }
        }
    }
    Ok(parts.join(", ").chars().take(200).collect())
}

fn has_structured_param<'a>(get: &impl Fn(&str) -> Option<&'a str>) -> bool {
    ["street", "housenumber", "postcode", "postalcode", "city", "district", "county", "state", "country"]
        .iter()
        .any(|&k| get(k).is_some_and(|v| !v.trim().is_empty()))
}

/// Maximum HTTP request body accepted by `POST /batch` (64 KB).
const MAX_BATCH_BODY: usize = 65_536;
/// Maximum number of queries accepted in a single `POST /batch` JSON array.
const MAX_BATCH_ITEMS: usize = 100;

#[derive(serde::Deserialize)]
struct BatchItem {
    #[serde(default)]
    q: String,
    lon: Option<f64>,
    lat: Option<f64>,
    zoom: Option<f64>,
    limit: Option<usize>,
    #[serde(default)]
    lang: String,
    bbox: Option<[f64; 4]>,
    #[serde(default)]
    layer: Vec<String>,
    #[serde(default)]
    osm_tag: Vec<String>,
    #[serde(default)]
    interpolate: bool,
    #[serde(default)]
    reverse: bool,
    radius: Option<f64>,
}

struct Job {
    target: String,
    body: Option<Vec<u8>>,
    came: Instant,
    reply: mpsc::SyncSender<Answer>,
    /// the session a request belongs to (`session=`), whose newer keystroke replaces it while it waits
    session: Option<u64>,
}

/// A search that waited longer than this is not searched: 503 and `Retry-After` (one keystroke's distance).
const OLDEST_FIRST_MS: u128 = 20;

fn shed(reason: usize, st: &Stats) -> Answer {
    st.shed[reason].fetch_add(1, Relaxed);
    let mut a = if reason == SHED_REPLACED {
        answer(429, "application/json", r#"{"message":"replaced by a newer request of the session"}"#.into())
    } else {
        answer(503, "application/json", r#"{"message":"busy"}"#.into())
    };
    a.extra = "Retry-After: 1\r\n".into();
    a
}
const SHED_DEADLINE: usize = 0;
const SHED_REPLACED: usize = 1;

/// Geographic parameter checks shared across Photon (`/api`, `/structured`, `/reverse`) and Nominatim (`/search`).
fn bad_geo_params<'a>(get: &impl Fn(&str) -> Option<&'a str>) -> Option<&'static str> {
    let num = |k: &str| get(k).map(|v| v.trim().parse::<f64>().ok().filter(|x| x.is_finite()));
    match (num("lat"), num("lon")) {
        (Some(None), _) | (_, Some(None)) => return Some("lat and lon must be numbers"),
        (Some(Some(_)), None) | (None, Some(Some(_))) => return Some("lat and lon go together"),
        (Some(Some(lat)), Some(Some(lon))) if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) => {
            return Some("lat must be in [-90, 90] and lon in [-180, 180]");
        }
        _ => {}
    }
    if let Some(b) = get("bbox") {
        if let Err(m) = crate::world::parse_bbox(b) {
            return Some(m);
        }
    }
    None
}

/// What Photon refuses with 400: a position that is not a number or comes without its other half, a `bbox` that
/// is not four numbers, a language it does not know, a `geometry` that is not true or false.
fn bad_params<'a>(get: &impl Fn(&str) -> Option<&'a str>) -> Option<&'static str> {
    if let Some(m) = bad_geo_params(get) {
        return Some(m);
    }
    if let Some(l) = get("lang") {
        if !matches!(l, "" | "default" | "local" | "en" | "de" | "fr" | "it") {
            return Some("unknown lang");
        }
    }
    if let Some(g) = get("geometry") {
        if !matches!(g, "true" | "false") {
            return Some("geometry must be true or false");
        }
    }
    None
}

/// The session number in a request's target, if any.
fn session_of(target: &str) -> Option<u64> {
    let q = target.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.strip_prefix("session=")).and_then(|v| v.parse().ok())
}

/// A search worker: takes the oldest waiting search, answers it. The workers are the only threads that search, so
/// the search scratch (marks and sets, 1.4 MB) is one per worker, not one per connection. An extra worker
/// (`extra`) searches only while the data is not all in memory, when searches wait for page faults, not for a CPU.
fn worker(sh: &Shared, extra: bool) {
    loop {
        if extra && !sh.io_mode_active() {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let job = 'take: {
            let mut q = sh.queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                // past their deadline: answered at once, not searched
                while q.front().is_some_and(|j| j.came.elapsed().as_millis() >= sh.queue_ms as u128) {
                    if let Some(j) = q.pop_front() {
                        let _ = j.reply.send(shed(SHED_DEADLINE, &sh.stats));
                    }
                }
                // oldest first while the oldest has waited briefly; under a queue, newest first
                let j =
                    if q.front().is_some_and(|j| j.came.elapsed().as_millis() >= OLDEST_FIRST_MS) { q.pop_back() } else { q.pop_front() };
                if let Some(j) = j {
                    break 'take Some(j);
                }
                if extra {
                    // (looks again whether the data has come into memory meanwhile)
                    let (g, _) = sh.ready.wait_timeout(q, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner());
                    q = g;
                    if !sh.io_mode_active() && q.is_empty() {
                        break 'take None;
                    }
                } else {
                    q = sh.ready.wait(q).unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        let Some(job) = job else { continue };
        let i = Stage::Queue as usize;
        sh.stats.stage_ns[i].fetch_add(job.came.elapsed().as_nanos() as u64, Relaxed);
        sh.stats.stage_calls[i].fetch_add(1, Relaxed);
        let a = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(body) = job.body {
                handle_batch(sh, &body)
            } else {
                handle(sh, &job.target)
            }
        })) {
            Ok(a) => a,
            Err(_) => {
                sh.stats.errors.fetch_add(1, Relaxed);
                eprintln!("tachyon: a worker request panicked");
                answer(500, "application/json", r#"{"message":"error"}"#.into())
            }
        };
        let _ = job.reply.send(a);
    }
}

/// A search through the workers, or anything else at once.
fn dispatch(sh: &Shared, target: &str) -> Answer {
    dispatch_job(sh, target, None)
}

fn dispatch_batch(sh: &Shared, body: Vec<u8>) -> Answer {
    dispatch_job(sh, "/batch", Some(body))
}

fn is_search_path(target: &str) -> bool {
    let path_only = target.split_once('?').map_or(target, |(p, _)| p);
    matches!(
        path_only,
        "/api"
            | "/api/"
            | "/reverse"
            | "/reverse/"
            | "/reverse.php"
            | "/structured"
            | "/structured/"
            | "/search"
            | "/search/"
            | "/search.php"
    )
}

fn dispatch_job(sh: &Shared, target: &str, body: Option<Vec<u8>>) -> Answer {
    let search = body.is_some() || is_search_path(target);
    if !search || sh.workers == 0 {
        return match body {
            Some(b) => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle_batch(sh, &b))) {
                Ok(a) => a,
                Err(_) => {
                    sh.stats.errors.fetch_add(1, Relaxed);
                    eprintln!("tachyon: a batch request panicked");
                    answer(500, "application/json", r#"{"message":"error"}"#.into())
                }
            },
            None => handle(sh, target),
        };
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let session = if body.is_none() { session_of(target) } else { None };
    {
        let mut q = sh.queue.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sid) = session {
            // a newer keystroke of the same person: the waiting one is answered 429 and never searched
            if let Some(k) = q.iter().position(|j| j.session == Some(sid)) {
                if let Some(old) = q.remove(k) {
                    let _ = old.reply.send(shed(SHED_REPLACED, &sh.stats));
                }
            }
        }
        // bound queue depth only under genuine overload (head already waiting >= 50 ms) so brief jitter never
        // sheds under capacity, while sustained overload still frees connections fast
        let max_q = (sh.workers * 16).max(128);
        if q.front().is_some_and(|j| j.came.elapsed().as_millis() >= 50) {
            while q.len() >= max_q {
                if let Some(old) = q.pop_front() {
                    let _ = old.reply.send(shed(SHED_DEADLINE, &sh.stats));
                }
            }
        }
        q.push_back(Job { target: target.to_string(), body, came: Instant::now(), reply: tx, session });
    }
    sh.ready.notify_one();
    rx.recv().unwrap_or_else(|_| answer(500, "application/json", r#"{"message":"error"}"#.into()))
}

fn handle_batch(sh: &Shared, body: &[u8]) -> Answer {
    const MAX_BATCH_TIME: Duration = Duration::from_secs(5);
    let st = &sh.stats;
    st.requests.fetch_add(1, Relaxed);
    let max_concurrent_batches = if sh.workers > 1 { (sh.workers / 2).max(1) } else { usize::MAX };
    if sh.batch_active.fetch_add(1, std::sync::atomic::Ordering::AcqRel) >= max_concurrent_batches {
        sh.batch_active.fetch_sub(1, std::sync::atomic::Ordering::Release);
        return shed(SHED_DEADLINE, st);
    }
    let _bg = BatchGuard(sh);
    let t = Instant::now();
    let items: Vec<BatchItem> = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => {
            st.bad.fetch_add(1, Relaxed);
            return answer(400, "application/json", r#"{"message":"invalid json array"}"#.into());
        }
    };
    if items.len() > MAX_BATCH_ITEMS {
        st.bad.fetch_add(1, Relaxed);
        return answer(400, "application/json", r#"{"message":"too many batch items (max 100)"}"#.into());
    }
    let w = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
    let mut out = String::with_capacity(2 + items.len() * 256);
    out.push('[');
    for (idx, item) in items.iter().enumerate() {
        if t.elapsed() >= MAX_BATCH_TIME {
            return shed(SHED_DEADLINE, st);
        }
        if idx > 0 {
            out.push(',');
        }
        let lon = item.lon.filter(|v| v.is_finite() && (-180.0..=180.0).contains(v));
        let lat = item.lat.filter(|v| v.is_finite() && (-90.0..=90.0).contains(v));
        let tags: Vec<&str> = item.osm_tag.iter().take(MAX_FILTER_ITEMS).map(String::as_str).collect();
        let layers: Vec<&str> = item.layer.iter().take(MAX_FILTER_ITEMS).map(String::as_str).collect();
        let filter = Filter::parse(&tags, &layers);
        let active_filter = (!filter.is_empty()).then(|| Arc::new(filter));
        let limit = item.limit.unwrap_or(1).clamp(1, 50);
        if item.reverse {
            if let (Some(x), Some(y)) = (lon, lat) {
                let rad = item.radius.filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0).clamp(0.01, 5.0);
                let hits = w.reverse_filtered(x, y, limit, rad, active_filter.as_deref());
                out.push_str(&w.photon_json(&hits, &item.lang));
            } else {
                out.push_str(r#"{"features":[],"type":"FeatureCollection"}"#);
            }
            continue;
        }
        let q: String = item.q.trim().chars().take(200).collect();
        if q.is_empty() {
            out.push_str(r#"{"features":[],"type":"FeatureCollection"}"#);
            continue;
        }
        let bbox = item.bbox.and_then(|b| crate::world::validate_bbox(b).ok());
        let zoom = item.zoom.filter(|z| z.is_finite()).map(|z| z.clamp(0.0, 22.0));
        let ask = if active_filter.is_some() { (limit * 2).max(20) } else { limit };
        let (lon_opt, lat_opt) = match (lon, lat) {
            (Some(x), Some(y)) => (Some(x), Some(y)),
            _ => (None, None),
        };
        let p = Query {
            q,
            lon: lon_opt,
            lat: lat_opt,
            limit: ask,
            bbox,
            typos: true,
            zoom,
            filter: active_filter.clone(),
            interpolate: item.interpolate,
        };
        let mut hits = w.search(&p);
        if let Some(flt) = active_filter.as_deref() {
            hits.retain(|h| w.keeps(flt, h));
            hits.truncate(limit);
        }
        out.push_str(&w.photon_json(&hits, &item.lang));
    }
    out.push(']');
    let us = t.elapsed().as_micros() as u64;
    st.answered.fetch_add(1, Relaxed);
    st.micros.fetch_add(us, Relaxed);
    st.buckets[BUCKETS.iter().position(|&x| us <= x).unwrap_or(BUCKETS.len())].fetch_add(1, Relaxed);
    st.recent.push(us);
    answer(200, "application/json; charset=utf-8", out)
}

fn handle(sh: &Shared, target: &str) -> Answer {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let st = &sh.stats;
    match path {
        "/api" | "/api/" | "/structured" | "/structured/" | "/search" | "/search/" | "/search.php" => {
            st.requests.fetch_add(1, Relaxed);
            let t_parse = Instant::now();
            let ps = params(query);
            let get = |k: &str| ps.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
            let all = |k: &str| ps.iter().filter(|(x, _)| x == k).take(MAX_FILTER_ITEMS).map(|(_, v)| v.as_str()).collect::<Vec<_>>();
            let mut filter = Filter::parse(&all("osm_tag"), &all("layer"));
            let is_nominatim = path.starts_with("/search");
            let structured =
                path.starts_with("/structured") || (get("q").is_none_or(|v| v.trim().is_empty()) && has_structured_param(&get));
            let q: String = if structured {
                match build_structured_query(&get, &mut filter) {
                    Ok(s) => s,
                    Err(m) => {
                        st.bad.fetch_add(1, Relaxed);
                        return answer(400, "application/json", format!(r#"{{"message":"{m}"}}"#));
                    }
                }
            } else {
                if let Some(raw_cc) = get("countrycodes").or_else(|| get("countrycode")) {
                    match parse_country_codes(raw_cc) {
                        Ok(cc) => filter.country = cc,
                        Err(m) => {
                            st.bad.fetch_add(1, Relaxed);
                            return answer(400, "application/json", format!(r#"{{"message":"{m}"}}"#));
                        }
                    }
                }
                get("q").unwrap_or("").chars().take(200).collect()
            };
            let nom_format = if is_nominatim {
                match get("format").unwrap_or("jsonv2") {
                    "jsonv2" | "json" => "jsonv2",
                    "geojson" => "geojson",
                    _ => {
                        st.bad.fetch_add(1, Relaxed);
                        return answer(400, "application/json", r#"{"error":"unsupported format; use jsonv2, json, or geojson"}"#.into());
                    }
                }
            } else {
                "photon"
            };
            let addressdetails = !matches!(get("addressdetails"), Some("0" | "false"));
            let f = |k: &str| get(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite());
            let mut lon = f("lon");
            let mut lat = f("lat");
            let mut bbox = get("bbox").and_then(|b| crate::world::parse_bbox(b).ok());
            if is_nominatim {
                if let Some(vb_raw) = get("viewbox") {
                    match parse_viewbox(vb_raw) {
                        Ok(vb) => {
                            if matches!(get("bounded"), Some("1" | "true")) {
                                bbox = Some(vb);
                            } else if lon.is_none() && lat.is_none() {
                                lon = Some((vb[0] + vb[2]) * 0.5);
                                lat = Some((vb[1] + vb[3]) * 0.5);
                            }
                        }
                        Err(m) => {
                            st.bad.fetch_add(1, Relaxed);
                            return answer(400, "application/json", format!(r#"{{"message":"{m}"}}"#));
                        }
                    }
                }
            }
            if q.trim().is_empty() {
                st.bad.fetch_add(1, Relaxed);
                let msg = if structured || is_nominatim { r#"{"message":"missing query"}"# } else { r#"{"message":"missing q"}"# };
                return answer(400, "application/json", msg.into());
            }
            let param_err = if is_nominatim { bad_geo_params(&get) } else { bad_params(&get) };
            if let Some(m) = param_err {
                st.bad.fetch_add(1, Relaxed);
                return answer(400, "application/json", format!(r#"{{"message":"{m}"}}"#));
            }
            let limit = get("limit").and_then(|v| v.parse().ok()).unwrap_or(10).clamp(1, 50);
            let zoom = f("zoom").map(|z| z.clamp(0.0, 22.0));
            let active_filter = (!filter.is_empty()).then(|| Arc::new(filter));
            // Filter runs inside search::run, so we only need a modest buffer for cross-shard dedup.
            let ask = if active_filter.is_some() { (limit * 2).max(20) } else { limit };
            let interpolate = matches!(get("interpolate"), Some("1" | "true" | "yes"));
            let p = Query { q, lon, lat, limit: ask, bbox, typos: true, zoom, filter: active_filter.clone(), interpolate };
            let lang = if is_nominatim {
                get("accept-language")
                    .map(parse_accept_lang)
                    .filter(|s| !s.is_empty())
                    .or_else(|| get("lang").map(parse_accept_lang))
                    .unwrap_or_default()
            } else {
                get("lang").unwrap_or("").to_string()
            };
            let debug = !is_nominatim && matches!(get("debug"), Some("1" | "true" | "yes"));
            let want_match = !is_nominatim && matches!(get("match"), Some("1" | "true" | "yes"));
            stage::add(Stage::Parse, t_parse);
            let w = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            let t = Instant::now();
            // the answer cache: canonical known parameters only, length-prefixed (collision-free); bypass for debug=1
            let key = if !debug && w.answers.enabled() { cache_key(path, &ps) } else { String::new() };
            let ticket = if debug {
                None
            } else {
                match w.answers.get(&key) {
                    crate::memo::Lookup::Hit(a) => {
                        let us = t.elapsed().as_micros() as u64;
                        st.answered.fetch_add(1, Relaxed);
                        st.cached.fetch_add(1, Relaxed);
                        if a.0 == "[]" || a.0.starts_with("{\"features\":[]") {
                            st.empty.fetch_add(1, Relaxed);
                        }
                        st.micros.fetch_add(us, Relaxed);
                        st.buckets[BUCKETS.iter().position(|&x| us <= x).unwrap_or(BUCKETS.len())].fetch_add(1, Relaxed);
                        st.recent.push(us);
                        return Answer {
                            status: 200,
                            ctype: "application/json; charset=utf-8",
                            body: a.0.clone(),
                            extra: format!("X-Search-Micros: {us}\r\nX-Shards: {}\r\n", a.1),
                        };
                    }
                    crate::memo::Lookup::Miss(t) => t,
                }
            };
            let mut guard = FlightGuard { answers: &w.answers, key: &key, ticket };
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let t_search = Instant::now();
                let (mut hits, asked) = w.search_traced(&p);
                if let Some(flt) = active_filter.as_deref() {
                    hits.retain(|h| w.keeps(flt, h));
                    hits.truncate(limit);
                }
                stage::add(Stage::Search, t_search);
                let asked: Vec<&str> = asked.iter().map(|&i| w.shards[i].meta.cc.as_str()).collect();
                let t_json = Instant::now();
                let body = if nom_format == "jsonv2" {
                    w.nominatim_json(&hits, &lang, addressdetails, false)
                } else if want_match {
                    w.photon_json_match(&hits, &lang, &p, debug)
                } else if debug {
                    w.photon_json_debug(&hits, &lang, &p)
                } else {
                    w.photon_json(&hits, &lang)
                };
                stage::add(Stage::Json, t_json);
                (hits.len(), body, asked.join(","))
            }));
            let us = t.elapsed().as_micros() as u64;
            st.add_stages();
            if let Some(ticket) = guard.ticket.take() {
                w.answers.fill(&key, &ticket, res.as_ref().ok().map(|(_, body, asked)| Arc::new((body.clone(), asked.clone()))));
            }
            match res {
                Ok((n, body, asked)) => {
                    st.answered.fetch_add(1, Relaxed);
                    if n == 0 {
                        st.empty.fetch_add(1, Relaxed);
                    }
                    st.micros.fetch_add(us, Relaxed);
                    st.buckets[BUCKETS.iter().position(|&x| us <= x).unwrap_or(BUCKETS.len())].fetch_add(1, Relaxed);
                    st.recent.push(us);
                    // (which shards were asked: for the benchmark, and to see why an answer came or did not)
                    Answer {
                        status: 200,
                        ctype: "application/json; charset=utf-8",
                        body,
                        extra: format!("X-Search-Micros: {us}\r\nX-Shards: {asked}\r\n"),
                    }
                }
                Err(_) => {
                    st.errors.fetch_add(1, Relaxed);
                    eprintln!("tachyon: a search failed");
                    answer(500, "application/json", r#"{"message":"error"}"#.into())
                }
            }
        }
        "/reverse" | "/reverse/" | "/reverse.php" => {
            st.requests.fetch_add(1, Relaxed);
            let ps = params(query);
            let get = |k: &str| ps.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
            let rev_format = match get("format") {
                None | Some("geojson") => "photon",
                Some("jsonv2") | Some("json") => "jsonv2",
                Some(_) => {
                    st.bad.fetch_add(1, Relaxed);
                    return answer(400, "application/json", r#"{"error":"unsupported format; use jsonv2, json, or geojson"}"#.into());
                }
            };
            let addressdetails = !matches!(get("addressdetails"), Some("0" | "false"));
            let param_err = if rev_format == "jsonv2" { bad_geo_params(&get) } else { bad_params(&get) };
            if let Some(m) = param_err {
                st.bad.fetch_add(1, Relaxed);
                return answer(400, "application/json", format!(r#"{{"message":"{m}"}}"#));
            }
            let f = |k: &str| get(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite());
            let (Some(lon), Some(lat)) = (f("lon"), f("lat")) else {
                st.bad.fetch_add(1, Relaxed);
                return answer(400, "application/json", r#"{"message":"missing lon or lat"}"#.into());
            };
            let radius = f("radius").unwrap_or(1.0).clamp(0.01, 5.0);
            let all = |k: &str| ps.iter().filter(|(x, _)| x == k).take(MAX_FILTER_ITEMS).map(|(_, v)| v.as_str()).collect::<Vec<_>>();
            let mut filter = Filter::parse(&all("osm_tag"), &all("layer"));
            if let Some(qsf) = get("query_string_filter") {
                if let Some((fk, fv)) = qsf.split_once(':') {
                    let fv = fv.trim();
                    if !fv.is_empty() {
                        match fk.trim() {
                            "osm_key" => filter.include.push((Some(fv.to_string()), None)),
                            "osm_value" => filter.include.push((None, Some(fv.to_string()))),
                            "type" => filter.layers.push(fv.to_string()),
                            _ => {}
                        }
                    }
                }
            }
            let (default_limit, max_limit) = if filter.addresses_only() { (50, 500) } else { (1, 50) };
            let limit = if rev_format == "jsonv2" {
                1
            } else {
                get("limit").and_then(|v| v.parse().ok()).unwrap_or(default_limit).clamp(1, max_limit)
            };
            let lang = if rev_format == "jsonv2" {
                get("accept-language")
                    .map(parse_accept_lang)
                    .filter(|s| !s.is_empty())
                    .or_else(|| get("lang").map(parse_accept_lang))
                    .unwrap_or_default()
            } else {
                get("lang").unwrap_or("").to_string()
            };
            let w = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            let t = Instant::now();
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let t_search = Instant::now();
                let hits = w.reverse_filtered(lon, lat, limit, radius, (!filter.is_empty()).then_some(&filter));
                stage::add(Stage::Search, t_search);
                let t_json = Instant::now();
                let body =
                    if rev_format == "jsonv2" { w.nominatim_json(&hits, &lang, addressdetails, true) } else { w.photon_json(&hits, &lang) };
                stage::add(Stage::Json, t_json);
                (hits.len(), body)
            }));
            let us = t.elapsed().as_micros() as u64;
            st.add_stages();
            match res {
                Ok((n, body)) => {
                    st.answered.fetch_add(1, Relaxed);
                    if n == 0 {
                        st.empty.fetch_add(1, Relaxed);
                    }
                    st.micros.fetch_add(us, Relaxed);
                    st.buckets[BUCKETS.iter().position(|&x| us <= x).unwrap_or(BUCKETS.len())].fetch_add(1, Relaxed);
                    st.recent.push(us);
                    Answer { status: 200, ctype: "application/json; charset=utf-8", body, extra: format!("X-Search-Micros: {us}\r\n") }
                }
                Err(_) => {
                    st.errors.fetch_add(1, Relaxed);
                    answer(500, "application/json", r#"{"message":"error"}"#.into())
                }
            }
        }
        "/status" | "/status/" => {
            // as Photon answers it: whether it is up, the date of its data, and the running Tachyon version
            let w = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            let date = w.shards.iter().map(|s| s.meta.data_date.as_str()).max().unwrap_or("").to_string();
            answer(
                200,
                "application/json",
                serde_json::json!({ "status": "Ok", "import_date": date, "version": env!("CARGO_PKG_VERSION") }).to_string(),
            )
        }
        "/health" => {
            let w = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            let mut r = st.recent.all();
            r.sort_unstable();
            let pct = |p: f64| if r.is_empty() { 0.0 } else { r[((r.len() as f64 * p) as usize).min(r.len() - 1)] as f64 / 1000.0 };
            let age = SystemTime::now().duration_since(w.loaded_at).map(|d| d.as_secs()).unwrap_or(0);
            let shards: Vec<_> = w
                .shards
                .iter()
                .map(|s| serde_json::json!({ "cc": s.meta.cc, "built": s.meta.built, "data": s.meta.data_date, "entries": s.meta.entries, "numbers": s.meta.house_numbers, "bytes": s.file_len() }))
                .collect();
            let ready = sh.warm_done.load(Relaxed);
            let body = serde_json::json!({
                "ok": true, "ready": ready, "version": env!("CARGO_PKG_VERSION"), "warmedBytes": st.warmed.load(Relaxed), "uptime": sh.started.elapsed().as_secs(),
                "index": { "source": w.source, "entries": w.entries(), "numbers": w.house_numbers(), "bytes": w.bytes(), "loadedSecondsAgo": age, "shards": shards },
                "requests": st.requests.load(Relaxed), "answered": st.answered.load(Relaxed), "empty": st.empty.load(Relaxed),
                "bad": st.bad.load(Relaxed), "errors": st.errors.load(Relaxed), "reloads": st.reloads.load(Relaxed),
                "reloadFailed": st.reload_failed.load(Relaxed), "connections": st.connections.load(Relaxed), "refused": st.refused.load(Relaxed),
                "ms": { "p50": pct(0.5), "p95": pct(0.95), "p99": pct(0.99), "of": r.len() },
            });
            // (503 until the sections every question touches are read: a balancer waits, searches are answered)
            answer(if ready { 200 } else { 503 }, "application/json", body.to_string())
        }
        "/metrics" => {
            let w = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            let mut m = String::new();
            let c = |m: &mut String, name: &str, help: &str, kind: &str, v: String| {
                m.push_str(&format!("# HELP {name} {help}\n# TYPE {name} {kind}\n{name} {v}\n"));
            };
            m.push_str(&format!(
                "# HELP tachyon_build_info Build version of the running Tachyon binary.\n# TYPE tachyon_build_info gauge\ntachyon_build_info{{version=\"{}\"}} 1\n",
                env!("CARGO_PKG_VERSION")
            ));
            c(&mut m, "tachyon_requests_total", "Searches asked.", "counter", st.requests.load(Relaxed).to_string());
            c(&mut m, "tachyon_empty_total", "Searches answered with nothing found.", "counter", st.empty.load(Relaxed).to_string());
            c(&mut m, "tachyon_errors_total", "Searches that failed.", "counter", st.errors.load(Relaxed).to_string());
            c(
                &mut m,
                "tachyon_reload_failed_total",
                "New data that failed to open.",
                "counter",
                st.reload_failed.load(Relaxed).to_string(),
            );
            c(&mut m, "tachyon_index_shards", "Shards in use.", "gauge", w.shards.len().to_string());
            c(&mut m, "tachyon_index_entries", "Entries in the shards in use.", "gauge", w.entries().to_string());
            c(&mut m, "tachyon_index_numbers", "House numbers in the shards in use.", "gauge", w.house_numbers().to_string());
            c(&mut m, "tachyon_index_bytes", "Size of the shards in use.", "gauge", w.bytes().to_string());
            let loaded = w.loaded_at.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            c(&mut m, "tachyon_index_loaded_timestamp_seconds", "When the shards in use were opened.", "gauge", loaded.to_string());
            m.push_str(
                "# HELP tachyon_search_seconds Time to answer a search, in this process.\n# TYPE tachyon_search_seconds histogram\n",
            );
            let mut cum = 0;
            for (i, b) in BUCKETS.iter().enumerate() {
                cum += st.buckets[i].load(Relaxed);
                m.push_str(&format!("tachyon_search_seconds_bucket{{le=\"{}\"}} {cum}\n", *b as f64 / 1e6));
            }
            cum += st.buckets[BUCKETS.len()].load(Relaxed);
            m.push_str(&format!(
                "tachyon_search_seconds_bucket{{le=\"+Inf\"}} {cum}\ntachyon_search_seconds_sum {}\ntachyon_search_seconds_count {cum}\n",
                st.micros.load(Relaxed) as f64 / 1e6
            ));
            m.push_str("# HELP tachyon_shed_total Requests answered without a search.\n# TYPE tachyon_shed_total counter\n");
            m.push_str(&format!("tachyon_shed_total{{reason=\"deadline\"}} {}\n", st.shed[SHED_DEADLINE].load(Relaxed)));
            m.push_str(&format!("tachyon_shed_total{{reason=\"replaced\"}} {}\n", st.shed[SHED_REPLACED].load(Relaxed)));
            c(
                &mut m,
                "tachyon_answer_cache_hits_total",
                "Searches answered from the answer cache.",
                "counter",
                st.cached.load(Relaxed).to_string(),
            );
            c(
                &mut m,
                "tachyon_ready",
                "1 when every shard's most used sections are read ahead.",
                "gauge",
                (sh.warm_done.load(Relaxed) as u8).to_string(),
            );
            c(
                &mut m,
                "tachyon_io_mode",
                "1 while the data is not all in memory and the extra workers search too.",
                "gauge",
                (sh.io_mode_active() as u8).to_string(),
            );
            c(
                &mut m,
                "tachyon_warmed_bytes_total",
                "Bytes read ahead at start and before swaps.",
                "counter",
                st.warmed.load(Relaxed).to_string(),
            );
            m.push_str("# HELP tachyon_shard_asked_total Searches each shard was asked.\n# TYPE tachyon_shard_asked_total counter\n");
            for (i, s) in w.shards.iter().enumerate() {
                let n = w.asked[i].load(Relaxed);
                if n > 0 {
                    m.push_str(&format!("tachyon_shard_asked_total{{cc=\"{}\"}} {n}\n", s.meta.cc));
                }
            }
            m.push_str("# HELP tachyon_stage_seconds_total Time spent in each stage of searches, summed over all threads.\n# TYPE tachyon_stage_seconds_total counter\n");
            for (i, name) in stage::NAMES.iter().enumerate() {
                m.push_str(&format!("tachyon_stage_seconds_total{{stage=\"{name}\"}} {}\n", st.stage_ns[i].load(Relaxed) as f64 / 1e9));
            }
            m.push_str("# HELP tachyon_stage_calls_total How often each stage ran.\n# TYPE tachyon_stage_calls_total counter\n");
            for (i, name) in stage::NAMES.iter().enumerate() {
                m.push_str(&format!("tachyon_stage_calls_total{{stage=\"{name}\"}} {}\n", st.stage_calls[i].load(Relaxed)));
            }
            answer(200, "text/plain; version=0.0.4", m)
        }
        _ => answer(404, "application/json", r#"{"message":"not here"}"#.into()),
    }
}

fn reason(s: u16) -> &'static str {
    match s {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Payload Too Large",
        414 => "URI Too Long",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

const MAX_HEAD: usize = 16384;

/// RFC 9110 §5.6.2 HTTP field-name token character (`tchar`).
#[inline]
fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(b, b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~')
}

/// Checks whether an `Accept-Encoding` header value enables `gzip` (respecting `;q=0` / `;q=0.0`).
fn accepts_gzip_encoding(v: &str) -> bool {
    for part in v.split(',') {
        let mut segs = part.split(';');
        let Some(coding) = segs.next() else { continue };
        if !coding.trim().eq_ignore_ascii_case("gzip") {
            continue;
        }
        let mut q = 1.0f32;
        for param in segs {
            if let Some((pk, pv)) = param.split_once('=') {
                if pk.trim().eq_ignore_ascii_case("q") {
                    q = pv.trim().parse::<f32>().unwrap_or(0.0);
                }
            }
        }
        if q > 0.0 {
            return true;
        }
    }
    false
}

/// Reads one HTTP line with a hard byte bound so an unbounded line without `\n` cannot exhaust memory.
/// Returns `Ok(None)` when the line exceeds `max` bytes.
#[cfg(test)]
fn read_line_limited<R: BufRead>(rd: &mut R, out: &mut String, max: usize) -> std::io::Result<Option<usize>> {
    out.clear();
    let n = rd.take((max + 1) as u64).read_line(out)?;
    if n == 0 {
        return Ok(Some(0));
    }
    if out.len() > max || (!out.ends_with('\n') && n > max) {
        return Ok(None);
    }
    Ok(Some(n))
}

struct ConnReader {
    rd: BufReader<TcpStream>,
    raw: Vec<u8>,
    cur_timeout: Duration,
}

impl ConnReader {
    fn new(stream: TcpStream, initial_timeout: Duration) -> Self {
        Self { rd: BufReader::with_capacity(8192, stream), raw: Vec::with_capacity(256), cur_timeout: initial_timeout }
    }

    #[inline]
    fn has_buffered(&self) -> bool {
        !self.rd.buffer().is_empty()
    }

    /// Reads one HTTP line enforcing both `max` bytes and a cumulative deadline across trickle reads.
    /// Fast-paths lines already buffered in `BufReader` with zero syscalls and zero allocations.
    /// When `deadline` is `None` (waiting for a new request line on an idle keep-alive socket), waits up to
    /// `first_byte_timeout` for the first byte and then enforces `trickle_timeout` for the rest of the line.
    fn read_line_with_deadline(
        &mut self,
        out: &mut String,
        max: usize,
        first_byte_timeout: Duration,
        trickle_timeout: Duration,
        mut deadline: Option<Instant>,
    ) -> std::io::Result<Option<usize>> {
        out.clear();
        // Fast path: line is already sitting in `BufReader`'s internal buffer (common case for all headers after
        // the request line arrives in a single TCP segment). No `Instant::now()`, no `setsockopt`, no `raw` copy.
        {
            let buf = self.rd.buffer();
            if let Some(nl) = buf.iter().position(|&b| b == b'\n') {
                let take = nl + 1;
                if take > max {
                    self.rd.consume(take.min(max + 1));
                    return Ok(None);
                }
                let Ok(s) = std::str::from_utf8(&buf[..take]) else {
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "non-utf8 header"));
                };
                out.push_str(s);
                self.rd.consume(take);
                return Ok(Some(take));
            }
        }
        self.raw.clear();
        loop {
            if self.rd.buffer().is_empty() {
                let want = if let Some(dl) = deadline {
                    let Some(left) = dl.checked_duration_since(Instant::now()) else {
                        return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "line deadline exceeded"));
                    };
                    left.max(Duration::from_millis(1))
                } else {
                    first_byte_timeout
                };
                if self.cur_timeout != want {
                    let _ = self.rd.get_ref().set_read_timeout(Some(want));
                    self.cur_timeout = want;
                }
            }
            let buf = match self.rd.fill_buf() {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            if buf.is_empty() {
                if self.raw.is_empty() {
                    return Ok(Some(0));
                }
                return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "truncated line"));
            }
            let nl = buf.iter().position(|&b| b == b'\n');
            let take = nl.map_or(buf.len(), |i| i + 1);
            if self.raw.len().saturating_add(take) > max {
                let consume = take.min(max.saturating_sub(self.raw.len()) + 1);
                self.rd.consume(consume);
                return Ok(None);
            }
            if self.raw.is_empty() && nl.is_some() {
                let Ok(s) = std::str::from_utf8(&buf[..take]) else {
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "non-utf8 header"));
                };
                out.push_str(s);
                self.rd.consume(take);
                return Ok(Some(take));
            }
            if deadline.is_none() {
                deadline = Some(Instant::now() + trickle_timeout);
            }
            self.raw.extend_from_slice(&buf[..take]);
            self.rd.consume(take);
            if nl.is_some() {
                match std::str::from_utf8(&self.raw) {
                    Ok(s) => {
                        out.push_str(s);
                        return Ok(Some(self.raw.len()));
                    }
                    Err(_) => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "non-utf8 header")),
                }
            }
        }
    }

    /// Reads exactly `body.len()` bytes before `deadline`, enforcing a cumulative timeout across trickle reads.
    fn read_body_with_deadline(&mut self, body: &mut [u8], deadline: Instant) -> bool {
        let mut read = 0usize;
        while read < body.len() {
            if self.rd.buffer().is_empty() {
                let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                    return false;
                };
                let want = left.max(Duration::from_millis(1));
                if self.cur_timeout != want {
                    let _ = self.rd.get_ref().set_read_timeout(Some(want));
                    self.cur_timeout = want;
                }
            }
            match self.rd.read(&mut body[read..]) {
                Ok(0) => return false,
                Ok(n) => read += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
        }
        true
    }
}

/// Wraps a `TcpStream` to enforce a cumulative write deadline across partial writes (blocks slow-read DoS).
/// Assumes the underlying stream already has `base_timeout` set so single-syscall writes incur zero extra syscalls.
struct DeadlineWriter<'a> {
    stream: &'a mut TcpStream,
    base_timeout: Duration,
    deadline: Option<Instant>,
    tightened: bool,
}
impl<'a> DeadlineWriter<'a> {
    #[inline]
    fn new(stream: &'a mut TcpStream, base_timeout: Duration) -> Self {
        Self { stream, base_timeout, deadline: None, tightened: false }
    }
}
impl Drop for DeadlineWriter<'_> {
    fn drop(&mut self) {
        if self.tightened {
            let _ = self.stream.set_write_timeout(Some(self.base_timeout));
        }
    }
}
impl Write for DeadlineWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Some(dl) = self.deadline {
            let Some(left) = dl.checked_duration_since(Instant::now()) else {
                return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "write deadline exceeded"));
            };
            let _ = self.stream.set_write_timeout(Some(left.max(Duration::from_millis(1))));
            self.tightened = true;
        }
        let n = self.stream.write(buf)?;
        if n < buf.len() && self.deadline.is_none() {
            self.deadline = Some(Instant::now() + self.base_timeout);
        }
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

struct RespOpts<'a> {
    method: &'a str,
    accepts_gzip: bool,
    vary_origin: bool,
    cors_hdr: &'a str,
    close: bool,
}

fn write_http_response(resp: &mut Vec<u8>, out: &mut impl Write, a: &Answer, o: RespOpts<'_>) -> std::io::Result<()> {
    resp.clear();
    let conn = if o.close { "close" } else { "keep-alive" };
    if o.accepts_gzip && o.method == "GET" && a.status != 204 && a.body.len() > 1024 {
        let mut enc = flate2::write::GzEncoder::new(Vec::with_capacity(a.body.len() / 2), flate2::Compression::fast());
        if let Ok(gz) = enc.write_all(a.body.as_bytes()).and_then(|()| enc.finish()) {
            let vary = if o.vary_origin { "Origin, Accept-Encoding" } else { "Accept-Encoding" };
            let _ = write!(
                resp,
                "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Encoding: gzip\r\nVary: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{}{}Connection: {}\r\n\r\n",
                a.status,
                reason(a.status),
                a.ctype,
                vary,
                gz.len(),
                o.cors_hdr,
                a.extra,
                conn,
            );
            resp.extend_from_slice(&gz);
            return out.write_all(resp);
        }
    }
    let body = if o.method == "HEAD" || a.status == 204 { b"".as_slice() } else { a.body.as_bytes() };
    let vary = if o.vary_origin { "Vary: Origin\r\n" } else { "" };
    if a.status == 204 {
        let _ = write!(
            resp,
            "HTTP/1.1 204 No Content\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{}{}{}Connection: {}\r\n\r\n",
            vary, o.cors_hdr, a.extra, conn,
        );
    } else {
        let _ = write!(
            resp,
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{}{}{}Connection: {}\r\n\r\n",
            a.status,
            reason(a.status),
            a.ctype,
            a.body.len(),
            vary,
            o.cors_hdr,
            a.extra,
            conn,
        );
        resp.extend_from_slice(body);
    }
    out.write_all(resp)
}

fn connection(sh: &Shared, stream: TcpStream) {
    const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
    const HEADER_TIMEOUT: Duration = Duration::from_secs(5);
    const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(IDLE_TIMEOUT));
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let Ok(mut out) = stream.try_clone() else { return };
    let mut rd = ConnReader::new(stream, IDLE_TIMEOUT);
    let mut line = String::with_capacity(256);
    let mut head = String::with_capacity(256);
    let mut resp = Vec::with_capacity(4096);
    let mut blanks = 0usize;
    let cors = !sh.cors_origin.is_empty();
    let cors_hdr = if cors { format!("Access-Control-Allow-Origin: {}\r\n", sh.cors_origin) } else { String::new() };
    let vary_origin = cors && sh.cors_origin != "*";
    loop {
        match rd.read_line_with_deadline(&mut line, MAX_HEAD, IDLE_TIMEOUT, HEADER_TIMEOUT, None) {
            Ok(Some(0)) | Err(_) => return,
            Ok(None) => {
                let _ = out.write_all(b"HTTP/1.1 414 URI Too Long\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                return;
            }
            Ok(Some(_)) => {}
        }
        if line == "\r\n" || line == "\n" {
            blanks += 1;
            if blanks > MAX_BLANK_LINES {
                return;
            }
            continue;
        }
        blanks = 0;
        let mut header_deadline: Option<Instant> = None;
        let req_line = line.strip_suffix("\r\n").or_else(|| line.strip_suffix('\n')).unwrap_or(&line);
        if req_line.contains('\r') {
            let _ = out.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return;
        }
        let mut parts = req_line.split(' ');
        let (method, target, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if method.is_empty()
            || !method.bytes().all(is_tchar)
            || !target.starts_with('/')
            || target.bytes().any(|b| b < 0x21 || b == 0x7f)
            || !matches!(version, "HTTP/1.0" | "HTTP/1.1")
            || parts.next().is_some()
        {
            let _ = out.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return;
        }
        // the headers: bounded size and total deadline, strict RFC 9112 framing, reject Transfer-Encoding
        let mut size = line.len();
        let mut close = version != "HTTP/1.1";
        let mut saw_close_any = false;
        let mut force_close = false;
        let mut accepts_gzip = false;
        let mut content_length: Option<usize> = None;
        let mut bad_req = false;
        loop {
            let rem = MAX_HEAD.saturating_sub(size);
            let dl = if !rd.has_buffered() {
                Some(*header_deadline.get_or_insert_with(|| Instant::now() + HEADER_TIMEOUT))
            } else {
                header_deadline
            };
            match rd.read_line_with_deadline(&mut head, rem, HEADER_TIMEOUT, HEADER_TIMEOUT, dl) {
                Ok(Some(0)) | Err(_) => return,
                Ok(None) => {
                    let _ =
                        out.write_all(b"HTTP/1.1 431 Request Header Fields Too Large\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    return;
                }
                Ok(Some(n)) => size += n,
            }
            if head == "\r\n" || head == "\n" {
                break;
            }
            let h = head.strip_suffix("\r\n").or_else(|| head.strip_suffix('\n')).unwrap_or(&head);
            if h.contains('\r') || h.starts_with(' ') || h.starts_with('\t') {
                bad_req = true;
                break;
            }
            let Some((k, v)) = h.split_once(':') else {
                bad_req = true;
                break;
            };
            if k.is_empty() || !k.bytes().all(is_tchar) {
                bad_req = true;
                break;
            }
            if k.eq_ignore_ascii_case("transfer-encoding") {
                let _ = out.write_all(b"HTTP/1.1 501 Not Implemented\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                return;
            }
            if k.eq_ignore_ascii_case("connection") {
                let mut saw_close = false;
                let mut saw_keep_alive = false;
                for tok in v.split(',') {
                    let tok = tok.trim_matches(|c| c == ' ' || c == '\t');
                    if tok.eq_ignore_ascii_case("close") {
                        saw_close = true;
                    } else if tok.eq_ignore_ascii_case("keep-alive") {
                        saw_keep_alive = true;
                    }
                }
                if saw_close {
                    saw_close_any = true;
                    close = true;
                } else if saw_keep_alive && !saw_close_any {
                    close = false;
                }
            }
            if k.eq_ignore_ascii_case("content-length") {
                let cv = v.trim_matches(|c| c == ' ' || c == '\t');
                if cv.is_empty() || !cv.bytes().all(|b| b.is_ascii_digit()) {
                    bad_req = true;
                } else {
                    match cv.parse::<usize>() {
                        Ok(cl) => {
                            if let Some(prev) = content_length {
                                if prev != cl {
                                    bad_req = true;
                                }
                            } else {
                                content_length = Some(cl);
                            }
                        }
                        Err(_) => bad_req = true,
                    }
                }
            }
            if k.eq_ignore_ascii_case("accept-encoding") && accepts_gzip_encoding(v) {
                accepts_gzip = true;
            }
        }
        if bad_req {
            let _ = out.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return;
        }
        let path_only = target.split_once('?').map_or(target, |(p, _)| p);
        let is_post_batch = method == "POST" && matches!(path_only, "/batch" | "/batch/");
        if !is_post_batch && content_length.is_some_and(|n| n > 0) {
            force_close = true;
        }
        let a = if method == "GET" || method == "HEAD" {
            dispatch(sh, target)
        } else if is_post_batch {
            match content_length {
                None => {
                    force_close = true;
                    answer(411, "application/json", r#"{"message":"content-length required"}"#.into())
                }
                Some(cl) if cl > MAX_BATCH_BODY => {
                    force_close = true;
                    answer(413, "application/json", r#"{"message":"payload too large (max 64 KB)"}"#.into())
                }
                Some(cl) => {
                    let mut body = vec![0u8; cl];
                    let body_deadline = Instant::now() + HEADER_TIMEOUT;
                    if !rd.read_body_with_deadline(&mut body, body_deadline) {
                        return;
                    }
                    dispatch_batch(sh, body)
                }
            }
        } else if method == "OPTIONS" && cors {
            Answer {
                status: 204,
                ctype: "text/plain",
                body: String::new(),
                extra: "Access-Control-Allow-Methods: GET, POST, HEAD, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Max-Age: 86400\r\n".into(),
            }
        } else {
            let allow = if matches!(path_only, "/batch" | "/batch/") {
                if cors {
                    "Allow: POST, OPTIONS\r\n"
                } else {
                    "Allow: POST\r\n"
                }
            } else if cors {
                "Allow: GET, HEAD, OPTIONS\r\n"
            } else {
                "Allow: GET, HEAD\r\n"
            };
            Answer { status: 405, ctype: "text/plain", body: "method not allowed".into(), extra: allow.into() }
        };
        let close = close || force_close;
        let t_write = Instant::now();
        let mut dw = DeadlineWriter::new(&mut out, WRITE_TIMEOUT);
        let written =
            write_http_response(&mut resp, &mut dw, &a, RespOpts { method, accepts_gzip, vary_origin, cors_hdr: &cors_hdr, close });
        drop(dw);
        if is_search_path(target) {
            let i = Stage::Write as usize;
            sh.stats.stage_ns[i].fetch_add(t_write.elapsed().as_nanos() as u64, Relaxed);
            sh.stats.stage_calls[i].fetch_add(1, Relaxed);
        }
        if written.is_err() || close {
            return;
        }
        // Release oversized per-connection buffers after large responses (e.g. /metrics or limit=500)
        if resp.capacity() > 65_536 {
            resp = Vec::with_capacity(4096);
        }
        if head.capacity() > 4096 {
            head = String::with_capacity(256);
        }
        if line.capacity() > 4096 {
            line = String::with_capacity(256);
        }
        if rd.raw.capacity() > 4096 {
            rd.raw = Vec::with_capacity(256);
        }
    }
}

/// Fingerprint derived from the actually opened `World` (closes TOCTOU between directory scan and `open`).
fn world_fingerprint(w: &World) -> String {
    let mut out = w.source.clone();
    for s in &w.shards {
        let (path, ino, len, sec, nsec) = &s.ident;
        out.push_str(&format!("|{}:{ino}:{len}:{sec}:{nsec}", path.display()));
    }
    out
}

/// What the data looks like on disk right now: its real path and every shard's identity (inode, size and mtime).
fn fingerprint(p: &std::path::Path) -> Option<String> {
    let real = std::fs::canonicalize(p).ok()?;
    let mut out = real.display().to_string();
    let mut files = vec![];
    if real.is_dir() {
        for f in std::fs::read_dir(&real).ok()? {
            let f = f.ok()?.path();
            if f.extension().is_some_and(|e| e == "idx") && std::fs::metadata(&f).is_ok_and(|m| m.is_file()) {
                files.push(f);
            }
        }
        files.sort();
    } else {
        files.push(real);
    }
    for f in files {
        let m = std::fs::metadata(&f).ok()?;
        let (path, ino, len, sec, nsec) = crate::format::file_ident(&f, &m);
        out.push_str(&format!("|{}:{ino}:{len}:{sec}:{nsec}", path.display()));
    }
    Some(out)
}

/// How a server runs.
#[derive(Clone)]
pub struct Options {
    /// the expansion memo's budget
    pub memo_mb: usize,
    /// search threads (0: every connection searches on its own thread)
    pub workers: usize,
    /// more search threads that search only while the data is not all in memory
    pub io_workers: usize,
    /// warm the data at start and before a swap; the countries to warm first after the world shard
    pub warm: Option<Vec<String>>,
    /// how long a search may wait for a worker before it is answered 503
    pub queue_ms: u64,
    /// the answer cache's budget (0: off)
    pub answer_cache_mb: usize,
    /// optional `Access-Control-Allow-Origin` header value (`None`: disabled)
    pub cors_origin: Option<String>,
}

/// What the page cache may hold for this process: the smaller of its cgroup's cap and the memory available,
/// less 15 %. When `subtract_current` is true (during a hot reload while old shards are still resident), the
/// cgroup's current usage is subtracted so warming does not evict live pages.
fn memory_budget(subtract_current: bool) -> usize {
    let num = |t: &str| t.trim().parse::<u64>().ok();
    let avail = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|m| m.lines().find(|l| l.starts_with("MemAvailable:")).and_then(|l| l.split_whitespace().nth(1).and_then(num)))
        .map_or(u64::MAX, |kb| kb * 1024);
    let cg =
        std::fs::read_to_string("/proc/self/cgroup").ok().and_then(|c| c.lines().find_map(|l| l.strip_prefix("0::").map(str::to_string)));
    let cap = cg
        .as_deref()
        .and_then(|g| std::fs::read_to_string(format!("/sys/fs/cgroup{g}/memory.max")).ok())
        .and_then(|v| num(&v))
        .unwrap_or(u64::MAX);
    let head = if subtract_current && cap != u64::MAX {
        let cur = cg
            .as_deref()
            .and_then(|g| std::fs::read_to_string(format!("/sys/fs/cgroup{g}/memory.current")).ok())
            .and_then(|v| num(&v))
            .unwrap_or(0);
        cap.saturating_sub(cur)
    } else {
        cap
    };
    (avail.min(head) / 100 * 85) as usize
}

/// Process major page faults from `/proc/self/stat`.
fn process_majflt() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(9)?.parse().ok()
}

/// Warms the shards `which` of a world at a level, in order, within the budget; stops early if `w` is superseded.
fn warm(sh: &Shared, w: &Arc<World>, which: &[usize], level: u8, budget: &mut usize) {
    for &i in which {
        if !Arc::ptr_eq(w, &sh.current.read().unwrap_or_else(|e| e.into_inner())) {
            break;
        }
        let n = w.shards[i].warm(level, budget);
        sh.stats.warmed.fetch_add(n as u64, Relaxed);
        if *budget == 0 {
            break;
        }
    }
}

/// Warms a newly opened world before it becomes `sh.current`.
fn warm_pending(sh: &Shared, w: &World, which: &[usize], level: u8, budget: &mut usize) {
    for &i in which {
        let n = w.shards[i].warm(level, budget);
        sh.stats.warmed.fetch_add(n as u64, Relaxed);
        if *budget == 0 {
            break;
        }
    }
}

#[cfg(unix)]
extern "C" fn handle_stop(_sig: i32) {
    // Async-signal-safe immediate exit: tachyon serve holds read-only mmap shards and no writable state,
    // so PID 1 containers and systemd units stop cleanly on SIGTERM/SIGINT without needing --init.
    unsafe extern "C" {
        fn _exit(status: i32) -> !;
    }
    // SAFETY: `_exit` is async-signal-safe and immediately terminates the process with status 0.
    unsafe { _exit(0) };
}

#[cfg(unix)]
fn install_signal_handlers() {
    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    // SAFETY: `handle_stop` is an async-signal-safe `extern "C"` handler that only calls `_exit(0)`.
    unsafe {
        signal(SIGTERM, handle_stop);
        signal(SIGINT, handle_stop);
    }
}

/// Serves `data` on `listen`.
pub fn run(data: &str, listen: &str, o: &Options) {
    #[cfg(unix)]
    install_signal_handlers();
    let path = std::path::PathBuf::from(data);
    let t = Instant::now();
    let (memo_bytes, answer_bytes) = (o.memo_mb.saturating_mul(1 << 20), o.answer_cache_mb.saturating_mul(1 << 20));
    let open = move |p: &std::path::Path, old: Option<&World>| {
        World::open_keeping(p, old).map(|mut w| {
            w.memo = crate::memo::Memo::new(memo_bytes);
            w.answers = crate::memo::Answers::new(answer_bytes);
            w
        })
    };
    let first = match open(&path, None) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("tachyon: cannot open the data: {e}");
            std::process::exit(1)
        }
    };
    let initial_loaded = world_fingerprint(&first);
    eprintln!(
        "tachyon: {} opened in {:.3} s ({} shards, {} entries, {} house numbers, {:.1} MB on disk)",
        first.source,
        t.elapsed().as_secs_f64(),
        first.shards.len(),
        first.entries(),
        first.house_numbers(),
        first.bytes() as f64 / 1e6
    );
    let cors_origin = match &o.cors_origin {
        Some(raw) => match validate_cors_origin(raw) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("tachyon: {e}");
                std::process::exit(2);
            }
        },
        None => String::new(),
    };
    let workers = o.workers.min(256);
    let io_workers = o.io_workers.min(256);
    let sh = Arc::new(Shared {
        current: RwLock::new(Arc::new(first)),
        started: Instant::now(),
        stats: Stats::default(),
        queue: Mutex::new(VecDeque::new()),
        ready: Condvar::new(),
        workers,
        queue_ms: o.queue_ms,
        warm_done: std::sync::atomic::AtomicBool::new(o.warm.is_none()),
        warming_active: AtomicUsize::new(0),
        io_faults: std::sync::atomic::AtomicBool::new(false),
        batch_active: AtomicUsize::new(0),
        cors_origin,
    });
    for k in 0..workers + if workers > 0 { io_workers } else { 0 } {
        let sh = sh.clone();
        let extra = k >= workers;
        if let Err(e) = std::thread::Builder::new().stack_size(2 << 20).spawn(move || worker(&sh, extra)) {
            eprintln!("tachyon: cannot spawn worker thread {k}: {e}");
            std::process::exit(1);
        }
    }
    // watchdog: turn extra I/O workers on only when major page faults are actually happening (>= 200/s),
    // and turn them back off once warm (< 50/s) so CPU-bound traffic never oversubscribes the cores
    if workers > 0 && io_workers > 0 {
        let sh = sh.clone();
        std::thread::spawn(move || {
            let mut prev = process_majflt().unwrap_or(0);
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let cur = process_majflt().unwrap_or(prev);
                let delta = cur.saturating_sub(prev);
                prev = cur;
                if delta >= 200 {
                    sh.io_faults.store(true, std::sync::atomic::Ordering::Release);
                } else if delta < 50 && sh.io_faults.load(std::sync::atomic::Ordering::Acquire) {
                    sh.io_faults.store(false, std::sync::atomic::Ordering::Release);
                }
            }
        });
    }

    // warm start: the server answers at once and reads its data ahead behind; /health says ready when every
    // shard's level 0 (the sections every question touches) is in
    if let Some(first) = o.warm.clone() {
        let sh = sh.clone();
        std::thread::spawn(move || {
            let _wg = WarmGuard::new(&sh);
            let t = Instant::now();
            let w = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
            let mut budget = memory_budget(false);
            let order = w.warm_order(&first);
            warm(&sh, &w, &order, 0, &mut budget);
            sh.warm_done.store(true, Relaxed);
            eprintln!(
                "tachyon: ready, {:.1} MB read ahead in {:.1} s",
                sh.stats.warmed.load(Relaxed) as f64 / 1e6,
                t.elapsed().as_secs_f64()
            );
            // then the rest, the shards asked so far first
            let order = w.warm_order(&first);
            warm(&sh, &w, &order, 1, &mut budget);
            eprintln!("tachyon: {:.1} MB read ahead in {:.1} s", sh.stats.warmed.load(Relaxed) as f64 / 1e6, t.elapsed().as_secs_f64());
        });
    }

    // the data watched: when it changes, the new shards are opened beside the old ones (a shard whose file is the
    // same is kept, not opened again), the new ones warmed within remaining headroom, then swapped in
    {
        let sh = sh.clone();
        let mut loaded = initial_loaded;
        let warm_on = o.warm.is_some();
        std::thread::spawn(move || {
            let mut fail_fp = String::new();
            let mut fail_backoff = Duration::from_secs(30);
            let mut next_retry = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(30));
                let Some(k) = fingerprint(&path) else { continue };
                if k == loaded {
                    continue;
                }
                if k == fail_fp && Instant::now() < next_retry {
                    continue;
                }
                let old = sh.current.read().unwrap_or_else(|e| e.into_inner()).clone();
                match open(&path, Some(&old)) {
                    Ok(w) => {
                        let fresh: Vec<usize> =
                            (0..w.shards.len()).filter(|&i| !old.shards.iter().any(|s| Arc::ptr_eq(s, &w.shards[i]))).collect();
                        drop(old);
                        let _wg = if warm_on { Some(WarmGuard::new(&sh)) } else { None };
                        if warm_on {
                            let mut budget = memory_budget(true);
                            warm_pending(&sh, &w, &fresh, 0, &mut budget);
                        }
                        eprintln!("tachyon: switched to {} ({} shards, {} new)", w.source, w.shards.len(), fresh.len());
                        let actual_fp = world_fingerprint(&w);
                        let w = Arc::new(w);
                        *sh.current.write().unwrap_or_else(|e| e.into_inner()) = w.clone();
                        sh.stats.reloads.fetch_add(1, Relaxed);
                        loaded = actual_fp;
                        fail_fp.clear();
                        fail_backoff = Duration::from_secs(30);
                        if warm_on {
                            let mut budget = memory_budget(true);
                            warm(&sh, &w, &fresh, 1, &mut budget);
                        }
                    }
                    Err(e) => {
                        eprintln!("tachyon: kept the data in use, the new data failed: {e}");
                        sh.stats.reload_failed.fetch_add(1, Relaxed);
                        if fail_fp == k {
                            fail_backoff = (fail_backoff * 2).min(Duration::from_secs(300));
                        } else {
                            fail_fp = k;
                            fail_backoff = Duration::from_secs(30);
                        }
                        next_retry = Instant::now() + fail_backoff;
                    }
                }
            }
        });
    }

    let listener = match TcpListener::bind(listen) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tachyon: cannot listen on {listen}: {e}");
            std::process::exit(1)
        }
    };
    eprintln!("tachyon on http://{listen}");
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        // one thread a connection, a cap on how many
        if sh.stats.connections.fetch_add(1, Relaxed) >= MAX_CONNECTIONS {
            sh.stats.connections.fetch_sub(1, Relaxed);
            sh.stats.refused.fetch_add(1, Relaxed);
            let mut s = stream;
            let _ = s.set_write_timeout(Some(Duration::from_millis(100)));
            let _ = s.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        let mine = sh.clone();
        let spawned = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || {
            let _cg = ConnGuard(&mine);
            connection(&mine, stream);
        });
        if spawned.is_err() {
            sh.stats.connections.fetch_sub(1, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_photon_refuses() {
        let check = |q: &str| {
            let ps: Vec<(String, String)> =
                q.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
            let get = |k: &str| ps.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
            bad_params(&get).is_some()
        };
        assert!(!check("q=wien&lat=48.2&lon=16.3&lang=de&bbox=16,48,17,49&geometry=false"));
        assert!(!check("q=wien&bbox=16, 48, 17, 49"));
        assert!(check("q=wien&bbox=17,48,16,49"));
        assert!(check("q=wien&bbox=16,49,17,48"));
        assert!(check("q=wien&lat=abc&lon=16"));
        assert!(check("q=wien&lat=48"));
        assert!(check("q=wien&bbox=1,2,3"));
        assert!(check("q=wien&lat=91&lon=16"));
        assert!(check("q=wien&lat=48&lon=-181"));
        assert!(check("q=wien&bbox=-181,48,17,49"));
        assert!(check("q=wien&lang=xx"));
        assert!(check("q=wien&geometry=1"));
    }

    #[test]
    fn validates_cors_origin_and_caps_params() {
        assert_eq!(validate_cors_origin("*").unwrap(), "*");
        assert_eq!(validate_cors_origin("https://example.com").unwrap(), "https://example.com");
        assert!(validate_cors_origin("").is_err());
        assert!(validate_cors_origin("https://a.com\r\nX-Evil: 1").is_err());
        assert!(validate_cors_origin("https://a.com https://b.com").is_err());
        let flood = (0..200).map(|i| format!("osm_tag=k{i}:v{i}")).collect::<Vec<_>>().join("&");
        assert_eq!(params(&flood).len(), MAX_PARAMS);
    }

    #[test]
    fn reads_the_session() {
        assert_eq!(session_of("/api?q=wien&session=42"), Some(42));
        assert_eq!(session_of("/api?session=7&q=x"), Some(7));
        assert_eq!(session_of("/api?q=wien"), None);
        assert_eq!(session_of("/api?q=session=3"), None);
    }

    #[test]
    fn cache_key_has_no_collisions_and_ignores_unknown_params() {
        let k1 = cache_key("/api", &params("q=Wien%0Alimit=1"));
        let k2 = cache_key("/api", &params("q=Wien&limit=1"));
        assert_ne!(k1, k2);
        let k3 = cache_key("/api", &params("q=Wien&limit=1&foo=bar&session=99"));
        assert_eq!(k2, k3);
    }

    #[test]
    fn read_line_limited_caps_unbounded_input() {
        let mut buf = String::new();
        let big = "A".repeat(MAX_HEAD + 100);
        let mut rd = BufReader::new(big.as_bytes());
        assert_eq!(read_line_limited(&mut rd, &mut buf, MAX_HEAD).unwrap(), None);
        let small = "GET /api?q=wien HTTP/1.1\r\n";
        let mut rd = BufReader::new(small.as_bytes());
        assert_eq!(read_line_limited(&mut rd, &mut buf, MAX_HEAD).unwrap(), Some(small.len()));
    }

    #[test]
    fn read_body_with_deadline_reads_full_body_and_enforces_cumulative_limit() {
        use std::net::TcpStream;

        // 1. Complete body delivered in multiple chunks within the deadline succeeds.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            s.write_all(b"hello ").unwrap();
            std::thread::sleep(Duration::from_millis(15));
            s.write_all(b"world").unwrap();
        });
        let (srv, _) = listener.accept().unwrap();
        let mut rd = ConnReader::new(srv, Duration::ZERO);
        let mut body = vec![0u8; 11];
        assert!(rd.read_body_with_deadline(&mut body, Instant::now() + Duration::from_secs(2)));
        assert_eq!(&body, b"hello world");
        client.join().unwrap();

        // 2. Slow trickle client (1 byte every 25ms for 40 bytes = 1s) is cut off by a 150ms cumulative deadline.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            for _ in 0..40 {
                if s.write_all(b"x").is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        });
        let (srv, _) = listener.accept().unwrap();
        let mut rd = ConnReader::new(srv, Duration::ZERO);
        let mut body = vec![0u8; 40];
        let started = Instant::now();
        assert!(!rd.read_body_with_deadline(&mut body, started + Duration::from_millis(150)));
        assert!(started.elapsed() < Duration::from_millis(700), "trickle read exceeded cumulative deadline");
        drop(rd);
        client.join().unwrap();

        // 3. Truncated body (early EOF) returns false.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            s.write_all(b"short").unwrap();
        });
        let (srv, _) = listener.accept().unwrap();
        let mut rd = ConnReader::new(srv, Duration::ZERO);
        let mut body = vec![0u8; 10];
        assert!(!rd.read_body_with_deadline(&mut body, Instant::now() + Duration::from_secs(2)));
        client.join().unwrap();
    }

    #[test]
    fn http_audit_hardening_slowloris_rfc9112_and_decode() {
        use std::net::TcpStream;

        // 1. Slowloris trickle on request/header line is cut off by cumulative line deadline
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut s = TcpStream::connect(addr).unwrap();
            for _ in 0..40 {
                if s.write_all(b"X").is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        });
        let (srv, _) = listener.accept().unwrap();
        let mut rd = ConnReader::new(srv, Duration::ZERO);
        let mut line = String::new();
        let started = Instant::now();
        let res = rd.read_line_with_deadline(&mut line, MAX_HEAD, Duration::from_secs(2), Duration::from_millis(150), None);
        assert!(res.is_err(), "trickle line should time out");
        assert!(started.elapsed() < Duration::from_millis(700), "trickle line exceeded cumulative deadline");
        drop(rd);
        client.join().unwrap();

        // 2. Percent-decoder rejects leading '+' in hex escape (treats '%' literally and '+' as space)
        assert_eq!(decode("%+1"), "% 1");
        assert_eq!(decode("%20"), " ");

        // 3. Accept-Encoding respects q=0
        assert!(!accepts_gzip_encoding("gzip;q=0"));
        assert!(!accepts_gzip_encoding("gzip; q=0.0, br"));
        assert!(accepts_gzip_encoding("deflate, gzip;q=0.5"));

        // 4. validate_cors_origin rejects CLI flags like --workers
        assert!(validate_cors_origin("--workers").is_err());

        // 5. 204 No Content omits Content-Length
        let mut buf = Vec::new();
        let mut out = Vec::new();
        let a = Answer { status: 204, ctype: "text/plain", body: String::new(), extra: String::new() };
        write_http_response(
            &mut buf,
            &mut out,
            &a,
            RespOpts { method: "OPTIONS", accepts_gzip: false, vary_origin: false, cors_hdr: "", close: false },
        )
        .unwrap();
        let wire = String::from_utf8(out).unwrap();
        assert!(wire.starts_with("HTTP/1.1 204 No Content\r\n"));
        assert!(!wire.contains("Content-Length:"), "{wire}");

        // 6. bad_geo_params rejects out-of-range coords on /search
        let ps = params("q=Berlin&lon=1e10&lat=50");
        let get = |k: &str| ps.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
        assert!(bad_geo_params(&get).is_some());
    }

    #[test]
    fn reverse_jsonv2_validates_geo_params_and_trims_whitespace() {
        let dir = std::env::temp_dir().join(format!("tachyon-serve-rev-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = crate::build::Builder::new("at", crate::text::DE);
        b.add(&crate::build::Place {
            kind: crate::build::Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec!["Wien".into()],
            cc: "at".into(),
            lon: 16.3725,
            lat: 48.2083,
            importance: 0.85,
            osm_type: b'R',
            osm_id: 109166,
            ..Default::default()
        });
        b.finish(&dir.join("at.idx"), "2026-12-12").unwrap();
        let world = World::open_keeping(&dir, None).unwrap();
        let sh = Shared {
            current: RwLock::new(Arc::new(world)),
            stats: Stats::default(),
            started: Instant::now(),
            queue: Mutex::new(VecDeque::new()),
            ready: Condvar::new(),
            workers: 0,
            queue_ms: 100,
            warm_done: std::sync::atomic::AtomicBool::new(true),
            warming_active: AtomicUsize::new(0),
            io_faults: std::sync::atomic::AtomicBool::new(false),
            batch_active: AtomicUsize::new(0),
            cors_origin: String::new(),
        };

        let bad = handle(&sh, "/reverse?format=jsonv2&lat=abc&lon=16.3");
        assert_eq!(bad.status, 400);
        assert!(bad.body.contains("lat and lon must be numbers"), "unexpected body: {}", bad.body);

        let oob = handle(&sh, "/reverse?format=jsonv2&lat=91&lon=16.3");
        assert_eq!(oob.status, 400);
        assert!(oob.body.contains("lat must be in [-90, 90]"), "unexpected body: {}", oob.body);

        let ok = handle(&sh, "/reverse?format=jsonv2&lat=48.2083%20&lon=%2016.3725");
        assert_eq!(ok.status, 200, "unexpected error: {}", ok.body);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
