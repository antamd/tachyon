//! tachyon: a geocoder for the whole world that runs on a small server.
//!
//!   tachyon build --dump <photon dump .jsonl or .jsonl.zst, or - for stdin> --out <dir> [--only at,de] [--world]
//!                 [--register [cc:]<path>] [--register-dir <dir>] [--register-at <dir>]
//!   tachyon build --pbf <extract.osm.pbf> --cc <country code> --out <dir>
//!                 [--register [cc:]<path>] [--register-dir <dir>] [--register-at <dir>] [--name-langs es,sv] [--extra-names names.tsv] [--street-synonyms syn.tsv] [--threads <cores - 2>] [--stamp <text>]
//!   tachyon build --txt <table.csv|table.tsv|-> --cc <country code> --out <dir>
//!                 [--txt-separator tab] [--txt-mapping map.json] [--register [cc:]<path>] [--register-dir <dir>] [--register-at <dir>]
//!   All three build sources accept [--allow-values cc:key:value:field=file] [--exclude-values cc:key:value:field=file]
//!   tachyon serve --data <dir or shard> [--listen 127.0.0.1:8789] [--expand-cache-mb 32] [--workers <cpus>] [--io-workers <cpus>]
//!                 [--warm at,de | --no-warm] [--queue-ms 250] [--answer-cache-mb 0]
//!   tachyon query --data <dir or shard> [--at lon,lat] [--zoom 12] [--lang en] [--limit 10] [--json] [--debug] [--interpolate] [--repeat 5] <words...>
//!   tachyon reverse --data <dir or shard> --at lon,lat
//!   tachyon batch --data <dir or shard> --in <file.csv|file.tsv|-> --out <out.csv|-> [--col q] [--lon-col lon] [--lat-col lat]
//!                 [--sep auto|comma|tab|semicolon] [--lang en] [--threads 4] [--interpolate] [--reverse] [--radius-km 1.0]
//!   tachyon check --data <dir or shard> --expect <file>   exit 1 unless every line's first answer is as expected
//!   tachyon load  --at host:port --paths <file> --clients 8 --seconds 10   a load generator for the benchmark
//!   tachyon load  --at host:port --schedule <file> --out <file> [--connections 256] [--give-up-ms 10000] [--session]
//!                 the same in an open loop: each line of the schedule is "microseconds<TAB>path[<TAB>session]"
//!   tachyon info  --data <dir or shard>                    what is in the shards and how large each part is
//!   tachyon healthcheck [--addr 127.0.0.1:8789] [--path /health] [--timeout-ms 2000]  exit 0 when /health returns 200
//!   tachyon --version | -V | version                        print the running Tachyon version
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod value_filter;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tachyon::build::{number_batch, Builder, Kind, LocalBatch, Place};
use tachyon::{batch, dump, format, load, osm, register, register_at, search, serve, text, txt, world};

/// the shard files this run has written
static FRESH: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn arg(args: &[String], k: &str) -> Option<String> {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1).cloned())
}
fn opt_arg(args: &[String], k: &str) -> Option<String> {
    let i = args.iter().position(|a| a == k)?;
    match args.get(i + 1) {
        Some(v) => Some(v.clone()),
        None => die(2, format!("{k} requires a value")),
    }
}
fn parse_opt<T: std::str::FromStr>(args: &[String], k: &str, default: T) -> T {
    match opt_arg(args, k) {
        Some(v) => v.parse::<T>().unwrap_or_else(|_| die(2, format!("invalid value for {k}: {v:?}"))),
        None => default,
    }
}
fn parse_at_lon_lat(raw: &str) -> (f64, f64) {
    let mut parts = raw.split(',');
    let (Some(lon_s), Some(lat_s), None) = (parts.next(), parts.next(), parts.next()) else {
        die(2, "--at expects lon,lat");
    };
    let (Ok(lon), Ok(lat)) = (lon_s.trim().parse::<f64>(), lat_s.trim().parse::<f64>()) else {
        die(2, "--at expects numeric lon,lat");
    };
    if !lon.is_finite() || !lat.is_finite() || !(-180.0..=180.0).contains(&lon) || !(-90.0..=90.0).contains(&lat) {
        die(2, "--at lon must be in [-180, 180] and lat in [-90, 90]");
    }
    (lon, lat)
}
fn args_all(args: &[String], k: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == k {
            if let Some(v) = args.get(i + 1) {
                out.push(v.clone());
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    out
}
fn flag(args: &[String], k: &str) -> bool {
    args.iter().any(|a| a == k)
}

fn die(code: i32, msg: impl std::fmt::Display) -> ! {
    eprintln!("{msg}");
    std::process::exit(code)
}

fn req_arg(args: &[String], k: &str, usage: &str) -> String {
    arg(args, k).unwrap_or_else(|| die(2, usage))
}

/// Whether a place belongs into the world shard: what people search for from anywhere.
fn worldwide(p: &Place) -> bool {
    match p.kind {
        // every town, village and part of a town: a question that names one finds its country
        Kind::Place => !matches!(p.value.as_str(), "isolated_dwelling" | "farm" | "locality" | "islet"),
        Kind::Poi => p.importance >= 0.38,
        _ => false,
    }
}

fn is_safe_cc(cc: &str) -> bool {
    !cc.is_empty() && cc.len() <= 16 && cc.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn sanitize_cc(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if is_safe_cc(&lower) {
        lower
    } else {
        "xx".into()
    }
}

fn prune_stale_parts(out: &Path) {
    let fresh: Vec<PathBuf> = FRESH.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut built_ccs: std::collections::HashSet<String> = std::collections::HashSet::new();
    for p in &fresh {
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            let cc = stem.split('.').next().unwrap_or(stem);
            built_ccs.insert(cc.to_string());
        }
    }
    let Ok(entries) = std::fs::read_dir(out) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if fresh.contains(&p) || p.extension().and_then(|e| e.to_str()) != Some("idx") {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        if let Some((cc, part)) = stem.split_once('.') {
            if built_ccs.contains(cc) && part.chars().all(|c| c.is_ascii_digit()) {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}

/// One batch of the dump, made ready on a reading thread.
struct Mapped {
    /// in the dump's order
    pieces: Vec<Piece>,
    /// the batch's places for the world shard
    world: Option<LocalBatch>,
    /// places read (before `--only`)
    places: u64,
}
#[allow(clippy::large_enum_variant)] // (events are rare: a header and the countries)
enum Piece {
    Event(dump::Event),
    /// a run of one country's places, numbered for its shard
    Shard(String, LocalBatch),
}

/// Tells the reading a builder has ended when dropped, so also when it panics: then it is not waited for forever.
struct Ended(std::sync::mpsc::Sender<()>);
impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// A builder on its own thread; runs `then` once all batches are added.
struct Worker<T> {
    tx: std::sync::mpsc::SyncSender<LocalBatch>,
    handle: std::thread::JoinHandle<T>,
}
impl<T: Send + 'static> Worker<T> {
    fn start(mut b: Builder, then: impl FnOnce(Builder) -> T + Send + 'static) -> Result<Worker<T>, std::io::Error> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<LocalBatch>(16);
        // frees batches off the builder thread
        let (bin, bin_rx) = std::sync::mpsc::sync_channel::<LocalBatch>(16);
        std::thread::Builder::new().name(format!("free {}", b.cc)).spawn(move || bin_rx.into_iter().for_each(drop))?;
        let handle = std::thread::Builder::new().name(format!("build {}", b.cc)).stack_size(8 << 20).spawn(move || {
            for mut batch in rx {
                b.add_local(&mut batch);
                let _ = bin.send(batch);
            }
            drop(bin);
            then(b)
        })?;
        Ok(Worker { tx, handle })
    }
    fn send(&self, batch: LocalBatch) {
        if !batch.is_empty() && self.tx.send(batch).is_err() {
            die(1, "a shard's builder stopped unexpectedly");
        }
    }
    fn close(self) -> std::thread::JoinHandle<T> {
        drop(self.tx);
        self.handle
    }
}

fn finish(b: Builder, out: &Path, stamp: &str) {
    if b.is_empty() {
        return;
    }
    let t = Instant::now();
    let cc = b.cc.clone();
    if !is_safe_cc(&cc) {
        eprintln!("invalid country code for shard file name: {cc:?}");
        std::process::exit(1);
    }
    // (a country that comes a second time in a dump that is not sorted gets a second file)
    let file = {
        let mut fresh = FRESH.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = out.join(format!("{cc}.idx"));
        let mut part = 2;
        while fresh.contains(&file) {
            file = out.join(format!("{cc}.{part}.idx"));
            part += 1;
        }
        fresh.push(file.clone());
        file
    };
    match b.finish(&file, stamp) {
        Ok(s) => eprintln!(
            "{cc}: {} entries ({} places, {} streets of which {} parts of a town, {} objects), {} house numbers, {} words, {:.1} MB, written in {:.1} s",
            s.entries,
            s.places,
            s.streets,
            s.street_parts,
            s.pois,
            s.house_numbers,
            s.words,
            s.bytes as f64 / 1e6,
            t.elapsed().as_secs_f64()
        ),
        Err(e) => {
            eprintln!("{cc}: {e}");
            std::process::exit(1)
        }
    }
}

/// Fails when the arguments name more than one data source: one build reads one of them.
fn one_source(args: &[String]) {
    let given: Vec<&str> = ["--dump", "--pbf", "--txt"].into_iter().filter(|f| args.iter().any(|a| a == f)).collect();
    if given.len() > 1 {
        eprintln!("{} cannot be combined: pass one of --dump, --pbf or --txt", given.join(" and "));
        std::process::exit(2)
    }
}

/// The country of the shard being built: `--cc`, in lower case, checked because it becomes part of a
/// file name. `source` names the flag that needs it, for the error message.
fn country_arg(args: &[String], source: &str) -> String {
    let Some(cc) = arg(args, "--cc").map(|c| c.to_ascii_lowercase()) else {
        eprintln!("{source} needs --cc <the country's ISO code>");
        std::process::exit(2)
    };
    if !is_safe_cc(&cc) {
        eprintln!("--cc must be 1..16 lowercase ASCII letters, digits or '_'");
        std::process::exit(2)
    }
    cc
}

/// Reads any configured official address registers matching `b.cc` directly into the builder.
fn add_registers(b: &mut Builder, regs: &[register::RegisterSpec]) {
    let cc = b.cc.clone();
    for spec in regs {
        if !spec.matches_cc(&cc) {
            continue;
        }
        match register::read_into(&spec.path, &cc, b) {
            Ok(info) => {
                if info.numbers > 0 {
                    if !b.sources.iter().any(|s| s == &info.source_label) {
                        b.sources.push(info.source_label.clone());
                    }
                    eprintln!("{}: register {}: {} streets, {} house numbers", b.cc, spec.path.display(), info.streets, info.numbers);
                }
            }
            Err(e) => {
                eprintln!("{}: register {}: {e}", b.cc, spec.path.display());
                std::process::exit(1)
            }
        }
    }
    b.finish_registers();
}

/// The column mapping of `--txt-mapping`: a JSON object of header name to header name, for example
/// `{"straße": "street"}`. It renames columns only; values in the table are never changed.
fn txt_mapping(args: &[String]) -> HashMap<String, String> {
    let Some(path) = arg(args, "--txt-mapping") else {
        // arg() returns None both for an absent flag and for one at the end without a value
        if flag(args, "--txt-mapping") {
            eprintln!("--txt-mapping needs a value");
            std::process::exit(2)
        }
        return HashMap::new();
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("--txt-mapping {path}: {e}");
            std::process::exit(1)
        }
    };
    let mapping: HashMap<String, String> = match serde_json::from_str(&text) {
        Ok(map) => map,
        Err(e) => {
            eprintln!("--txt-mapping {path}: {e}");
            std::process::exit(1)
        }
    };
    // A target the reader does not know can never match a column: say so instead of doing nothing.
    let mut targets: Vec<(&String, &String)> = mapping.iter().collect();
    targets.sort_unstable();
    for (from, to) in targets {
        if !txt::is_column(to) {
            eprintln!("--txt-mapping: {from:?} maps to {to:?}, which is not a known column");
        }
    }
    mapping
}

/// Asks for a 1 MB pipe when the dump comes through one: with the usual 64 KB, the decompressor and the reading
/// thread wake each other some 15000 times a second. Nothing happens when stdin is not a pipe.
#[cfg(target_os = "linux")]
fn grow_stdin_pipe() {
    extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    const F_SETPIPE_SZ: i32 = 1031;
    // SAFETY: fcntl on fd 0 changes only the pipe's size and fails harmlessly on anything else
    unsafe {
        fcntl(0, F_SETPIPE_SZ, 1 << 20);
    }
}
#[cfg(not(target_os = "linux"))]
fn grow_stdin_pipe() {}

fn build(args: &[String]) {
    one_source(args);
    // flags only the text lane reads: say so when another source is given
    if arg(args, "--txt").is_none() {
        for ignored in ["--txt-separator", "--txt-mapping"] {
            if flag(args, ignored) {
                eprintln!("{ignored} does not apply without --txt and is ignored");
            }
        }
    }
    let out = PathBuf::from(req_arg(args, "--out", "--out <dir>"));
    // (--format 3: shards a server before format 4 can read)
    match arg(args, "--format").as_deref() {
        None if flag(args, "--format") => {
            eprintln!("--format needs a value (3, 4, or 4.1)");
            std::process::exit(2)
        }
        None | Some("4") => {}
        Some("3") => tachyon::build::FORMAT.store(3, std::sync::atomic::Ordering::Relaxed),
        // (format 4 in its first layout, before its hot rows were bit-packed: what v0.2.0-rc.1 writes)
        Some("4.1") => tachyon::build::REV.store(1, std::sync::atomic::Ordering::Relaxed),
        Some(v) => {
            eprintln!("--format {v}: expected 3, 4, or 4.1");
            std::process::exit(2)
        }
    }
    // (--profile mobile|light|address: compact shards for offline mobile apps, Pi, or low-RAM servers)
    let mut opts = match arg(args, "--profile").as_deref() {
        None if flag(args, "--profile") => {
            eprintln!("--profile needs a value (full, mobile, light, or address)");
            std::process::exit(2)
        }
        None | Some("full") => tachyon::build::BuildOptions::full(),
        Some("mobile" | "light") => tachyon::build::BuildOptions::mobile(),
        Some("address") => tachyon::build::BuildOptions::address(),
        Some(v) => {
            eprintln!("--profile {v}: expected full, mobile, light, or address");
            std::process::exit(2)
        }
    };
    if flag(args, "--no-house-osm") {
        opts.house_osm = false;
    }
    if flag(args, "--no-sounds") {
        opts.sounds = false;
    }
    if flag(args, "--no-word-pairs") {
        opts.word_pairs = false;
    }
    if flag(args, "--no-geom") {
        opts.geom = false;
    }
    if flag(args, "--no-houses") {
        opts.houses = false;
    }
    if flag(args, "--no-pois") {
        opts.poi_mode = tachyon::build::PoiMode::None;
    }
    if flag(args, "--no-osm-ids") {
        opts.keep_osm_id = false;
    }
    tachyon::build::set_default_options(opts);
    let states: Option<Vec<String>> =
        arg(args, "--state").map(|s| s.split(',').map(|x| text::fold(x.trim())).filter(|x| !x.is_empty()).collect());
    if states.is_none() && flag(args, "--state") {
        eprintln!("--state needs a comma-separated list of state names");
        std::process::exit(2)
    }
    let state_matches = |p: &Place, states: &[String]| -> bool {
        if !p.state.is_empty() && states.iter().any(|s| text::fold(&p.state) == *s) {
            return true;
        }
        p.kind == tachyon::build::Kind::Place
            && matches!(p.atype.as_str(), "state" | "country")
            && p.names.iter().any(|n| states.iter().any(|s| text::fold(n) == *s))
    };
    let rules = value_filter::parse(args).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    // Reuse the state filter's fast path when neither option is set.
    let select = (states.is_some() || !rules.is_empty())
        .then_some(|p: &Place| states.as_deref().is_none_or(|st| state_matches(p, st)) && value_filter::keep(&rules, p));
    if let Err(e) = std::fs::create_dir_all(&out) {
        die(1, format!("cannot create output directory {}: {e}", out.display()));
    }
    let only: Option<Vec<String>> = arg(args, "--only").map(|s| s.split(',').map(|c| c.trim().to_lowercase()).collect());
    let skip: Option<Vec<String>> =
        arg(args, "--skip").map(|s| s.split(',').map(|c| c.trim().to_lowercase()).filter(|c| !c.is_empty()).collect());
    if skip.is_none() && flag(args, "--skip") {
        eprintln!("--skip needs a comma-separated list of country codes");
        std::process::exit(2)
    }
    let jobs_override: Option<usize> = match arg(args, "--jobs") {
        Some(v) => match v.parse::<usize>() {
            Ok(n) if (1..=8).contains(&n) => Some(n),
            _ => {
                eprintln!("--jobs must be an integer between 1 and 8");
                std::process::exit(2)
            }
        },
        None if flag(args, "--jobs") => {
            eprintln!("--jobs needs a number between 1 and 8");
            std::process::exit(2)
        }
        None => None,
    };
    let mut registers: Vec<register::RegisterSpec> = Vec::new();
    if let Some(dir) = arg(args, "--register-at") {
        registers.push(register::RegisterSpec { cc: Some("at".into()), path: PathBuf::from(dir) });
    }
    for raw in args_all(args, "--register") {
        registers.push(register::RegisterSpec::parse(&raw));
    }
    if let Some(dir) = arg(args, "--register-dir") {
        match register::scan_dir(Path::new(&dir)) {
            Ok(found) => registers.extend(found),
            Err(e) => {
                eprintln!("--register-dir {dir}: {e}");
                std::process::exit(1)
            }
        }
    } else if flag(args, "--register-dir") {
        eprintln!("--register-dir needs a directory path");
        std::process::exit(2)
    }
    let stamp = arg(args, "--stamp").unwrap_or_default();
    let name_langs: Vec<String> = if let Some(l) = arg(args, "--name-langs") {
        let raw: Vec<String> = l.split(',').map(str::to_string).collect();
        let langs = dump::normalize_name_langs(&raw);
        let _ = dump::NAME_LANGS.set(langs.clone());
        langs
    } else {
        Vec::new()
    };
    let mut extra_loaded: Option<(usize, usize)> = None;
    if let Some(path) = arg(args, "--extra-names") {
        match dump::load_extra_names(Path::new(&path)) {
            Ok((map, rows)) => {
                let objs = map.len();
                let _ = dump::EXTRA_NAMES.set(map);
                extra_loaded = Some((objs, rows));
            }
            Err(e) => {
                eprintln!("--extra-names {path}: {e}");
                std::process::exit(1)
            }
        }
    } else if flag(args, "--extra-names") {
        eprintln!("--extra-names needs a file path");
        std::process::exit(2)
    }
    let street_synonyms = if let Some(path) = arg(args, "--street-synonyms") {
        match text::load_synonyms(Path::new(&path)) {
            Ok(map) => Some(map),
            Err(e) => {
                eprintln!("--street-synonyms {path}: {e}");
                std::process::exit(1)
            }
        }
    } else if flag(args, "--street-synonyms") {
        eprintln!("--street-synonyms needs a file path");
        std::process::exit(2)
    } else {
        None
    };
    // (by default all cores but two, which the builders and the thread handing them batches in order need)
    let threads: usize = arg(args, "--threads")
        .and_then(|t| t.parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1)));
    if let Some(pbf) = arg(args, "--pbf") {
        let cc = country_arg(args, "--pbf <extract.osm.pbf>");
        let t = Instant::now();
        let mut b = Builder::new(&cc, text::country_langs(&cc));
        b.name_langs = name_langs.clone();
        if let Some(ref map) = street_synonyms {
            b.synonyms = text::synonyms_for_cc(map, &cc);
        }
        b.sources.push("OpenStreetMap (ODbL), read from the raw extract".into());
        b.data_date = stamp.clone();
        add_registers(&mut b, &registers);
        let langs = dump::NAME_LANGS.get().cloned().unwrap_or_default();
        let st = osm::read(
            Path::new(&pbf),
            &cc,
            threads,
            &langs,
            |m| eprintln!("{cc}: {m} ({:.0} s)", t.elapsed().as_secs_f64()),
            |mut p| {
                if cc == "at" && p.city == "Wien" {
                    if let Some(d) = register_at::wien_district(&p.postcode) {
                        p.district = d.to_string();
                    }
                }
                if select.is_some_and(|keep| !keep(&p)) {
                    return;
                }
                b.add(&p)
            },
        )
        .unwrap_or_else(|e| die(1, format!("reading {pbf}: {e}")));
        eprintln!(
            "{cc}: {} places from {} blocks, {} boundaries, {} nodes kept ({:.0} s)",
            st.places,
            st.blobs,
            st.boundaries,
            st.nodes_kept,
            t.elapsed().as_secs_f64()
        );
        finish(b, &out, &stamp);
        prune_stale_parts(&out);
        value_filter::report(&rules);
        if let Some((objs, rows)) = extra_loaded {
            eprintln!("extra names: {} objects matched ({rows} names for {objs} objects loaded)", dump::extra_names_applied());
        }
        return;
    }
    if let Some(table) = arg(args, "--txt") {
        let cc = country_arg(args, "--txt <file>");
        // The text lane reads one file on one thread; these flags belong to other sources.
        for ignored in ["--threads", "--only", "--world"] {
            if flag(args, ignored) {
                eprintln!("{ignored} does not apply to --txt and is ignored");
            }
        }
        let separator = match arg(args, "--txt-separator") {
            Some(v) => match txt::separator(&v) {
                Some(s) => Some(s),
                None => {
                    eprintln!("--txt-separator: one ASCII character, or tab, comma, semicolon, pipe or space");
                    std::process::exit(2)
                }
            },
            // the flag at the end of the arguments has no value that arg() could return
            None if flag(args, "--txt-separator") => {
                eprintln!("--txt-separator needs a value");
                std::process::exit(2)
            }
            None => None,
        };
        let mapping = txt_mapping(args);
        let t = Instant::now();
        let mut b = Builder::new(&cc, text::country_langs(&cc));
        b.name_langs = name_langs.clone();
        if let Some(ref map) = street_synonyms {
            b.synonyms = text::synonyms_for_cc(map, &cc);
        }
        let label = if table == "-" { "stdin" } else { table.as_str() };
        b.sources.push(format!("delimited text table {label} (the table's own licence)"));
        b.data_date = stamp.clone();
        add_registers(&mut b, &registers);
        // An explicit separator wins; otherwise the extension picks tab for .tsv/.tab and the first line is sniffed.
        let delimiter =
            separator.or_else(|| match Path::new(&table).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
                Some("tsv" | "tab") => Some(b'\t'),
                _ => None,
            });
        let input: Box<dyn std::io::BufRead> = if table == "-" {
            Box::new(std::io::stdin().lock())
        } else {
            match std::fs::File::open(&table) {
                Ok(f) => Box::new(std::io::BufReader::with_capacity(1 << 20, f)),
                Err(e) => {
                    eprintln!("{cc}: {table}: {e}");
                    std::process::exit(1)
                }
            }
        };
        let st = match txt::read(input, delimiter, &mapping, &cc, |p| {
            if select.is_some_and(|keep| !keep(&p)) {
                return;
            }
            b.add(&p);
        }) {
            Ok(st) => st,
            Err(e) => {
                // a malformed table is the user's data, not a bug: say what is wrong and stop
                eprintln!("{cc}: {label}: {e}");
                std::process::exit(1)
            }
        };
        eprintln!(
            "{cc}: {} rows, {} places, {} skipped: {} without a coordinate, {} without a name and street ({:.0} s)",
            st.rows,
            st.places,
            st.skipped(),
            st.no_coordinate,
            st.no_name,
            t.elapsed().as_secs_f64()
        );
        if st.control > 0 {
            eprintln!(
                "{cc}: {} rows hold control characters (kept as data: check line endings and the encoding of the source)",
                st.control
            );
        }
        finish(b, &out, &stamp);
        prune_stale_parts(&out);
        value_filter::report(&rules);
        if let Some((objs, rows)) = extra_loaded {
            eprintln!("extra names: {} objects matched ({rows} names for {objs} objects loaded)", dump::extra_names_applied());
        }
        return;
    }
    // the dump: stdin, plain text, zstd, or zstd of many frames (pzstd), which the reading threads decompress
    let dump = arg(args, "--dump").unwrap_or_else(|| {
        eprintln!("--dump <file or ->");
        std::process::exit(2)
    });
    let file = (dump != "-").then(|| std::fs::File::open(&dump).unwrap_or_else(|e| die(1, format!("{dump}: {e}"))));
    // Only a regular file is mapped (read-only, and not changed while the build runs); a named pipe or a
    // process substitution is read as a stream, like stdin.
    let frames = file
        .as_ref()
        .filter(|f| f.metadata().is_ok_and(|m| m.is_file()))
        // SAFETY: `f` is a regular file opened read-only and not modified while the build reads it.
        .and_then(|f| unsafe { memmap2::Mmap::map(f) }.ok());
    let multi = frames.as_ref().is_some_and(|m| dump::is_multi_frame(m));
    let input: Box<dyn std::io::Read + Send> = if multi {
        Box::new(std::io::empty())
    } else {
        let mut stream: Box<dyn std::io::Read + Send> = match file {
            None => {
                grow_stdin_pipe();
                Box::new(std::io::stdin())
            }
            Some(f) => Box::new(f),
        };
        // zstd or plain text, told by the first four bytes (loop so short pipe reads never miss the magic)
        let mut head = [0u8; 4];
        let mut n = 0usize;
        while n < 4 {
            match std::io::Read::read(&mut stream, &mut head[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => die(1, format!("reading {dump}: {e}")),
            }
        }
        let chained = std::io::Read::chain(std::io::Cursor::new(head[..n].to_vec()), stream);
        let stream = std::io::BufReader::with_capacity(1 << 20, chained);
        if dump::is_zstd(&head[..n]) {
            Box::new(zstd::stream::read::Decoder::with_buffer(stream).unwrap_or_else(|e| die(1, format!("zstd decoder for {dump}: {e}"))))
        } else {
            Box::new(stream)
        }
    };
    let t = Instant::now();
    // one builder thread per shard, so a country finishes while the next is read (`--jobs 1` caps peak RAM on small hosts)
    let jobs = jobs_override.unwrap_or_else(|| (threads / 2).clamp(2, 8));
    let with_world = flag(args, "--world");
    let world = with_world.then(|| {
        let mut wb = Builder::new("world", 0);
        wb.name_langs = name_langs.clone();
        Worker::start(wb, |b| b).unwrap_or_else(|e| die(1, format!("cannot spawn world builder thread: {e}")))
    });
    // On the reading threads (DuckDB's morsels): everything about a place that needs no other place, numbering
    // included. Here, in the dump's order: the batches go to their shard's builder.
    let only = &only;
    let skip = &skip;
    let map = |events: Vec<dump::Event>| -> Mapped {
        let mut m = Mapped { pieces: Vec::new(), world: None, places: 0 };
        let (mut shard_cc, mut shard, mut world_places) = (String::new(), Vec::new(), Vec::new());
        let flush = |m: &mut Mapped, cc: &str, shard: &mut Vec<Place>| {
            if !shard.is_empty() {
                let lb = number_batch(text::country_langs(cc), std::mem::take(shard));
                m.pieces.push(Piece::Shard(cc.to_string(), lb));
            }
        };
        for ev in events {
            let mut p = match ev {
                dump::Event::Place(p) => p,
                ev => {
                    flush(&mut m, &shard_cc, &mut shard);
                    m.pieces.push(Piece::Event(ev));
                    continue;
                }
            };
            m.places += 1;
            p.cc = sanitize_cc(&p.cc);
            if only.as_ref().is_some_and(|o| !o.contains(&p.cc)) {
                continue;
            }
            if select.is_some_and(|keep| !keep(&p)) {
                continue;
            }
            if p.cc == "at" && p.city == "Wien" {
                if let Some(d) = register_at::wien_district(&p.postcode) {
                    p.district = d.to_string();
                }
            }
            if with_world && worldwide(&p) {
                let mut q = p.clone();
                q.housenumber.clear();
                q.street.clear();
                q.keys = None;
                world_places.push(q);
            }
            if skip.as_ref().is_some_and(|sk| sk.contains(&p.cc)) {
                continue;
            }
            if p.cc != shard_cc {
                flush(&mut m, &shard_cc, &mut shard);
                shard_cc = p.cc.clone();
            }
            shard.push(p);
        }
        flush(&mut m, &shard_cc, &mut shard);
        if !world_places.is_empty() {
            m.world = Some(number_batch(0, world_places));
        }
        m
    };
    let mut cur: Option<(String, Worker<()>)> = None;
    // (wait for whichever builder ends first: waiting for the oldest stalled reading behind a large country)
    let (ended_tx, ended_rx) = std::sync::mpsc::channel::<()>();
    let mut running: Vec<std::thread::JoinHandle<()>> = Vec::new();
    let mut live = 0usize;
    let mut done: Vec<String> = Vec::new();
    let mut date = String::new();
    let mut countries = std::collections::BTreeMap::new();
    let mut seen = 0u64;
    let mut each = |m: Mapped| {
        if (seen + m.places) / 5_000_000 > seen / 5_000_000 {
            eprintln!("{} objects read ({:.0} s)", (seen + m.places) / 5_000_000 * 5_000_000, t.elapsed().as_secs_f64());
        }
        seen += m.places;
        for piece in m.pieces {
            let (cc, lb) = match piece {
                Piece::Event(dump::Event::Header(d)) => {
                    date = d;
                    continue;
                }
                Piece::Event(dump::Event::Countries(c)) => {
                    countries.extend(c);
                    continue;
                }
                Piece::Event(dump::Event::Place(_)) => unreachable!("places are numbered on the reading threads"),
                Piece::Shard(cc, lb) => (cc, lb),
            };
            if cur.as_ref().is_none_or(|c| c.0 != cc) {
                if let Some((cc, w)) = cur.take() {
                    done.push(cc);
                    running.push(w.close());
                }
                while live >= jobs {
                    if ended_rx.recv().is_err() {
                        die(1, "a shard's builder terminated unexpectedly");
                    }
                    live -= 1;
                }
                if done.contains(&cc) {
                    eprintln!("the dump is not sorted by country: {cc} comes again and gets another shard");
                }
                let mut b = Builder::new(&cc, text::country_langs(&cc));
                b.name_langs = name_langs.clone();
                if let Some(ref map) = street_synonyms {
                    b.synonyms = text::synonyms_for_cc(map, &cc);
                }
                b.data_date = date.clone();
                b.sources.push("OpenStreetMap (ODbL) via a Photon dump".into());
                if let Some(c) = countries.get(&cc) {
                    b.countries.insert(cc.clone(), c.clone());
                }
                add_registers(&mut b, &registers);
                let (out, stamp, ended) = (out.clone(), stamp.clone(), Ended(ended_tx.clone()));
                let worker = Worker::start(b, move |b| {
                    let _ended = ended;
                    finish(b, &out, &stamp);
                })
                .unwrap_or_else(|e| die(1, format!("cannot spawn builder thread for {cc}: {e}")));
                cur = Some((cc.clone(), worker));
                live += 1;
            }
            if let Some((_, w)) = cur.as_ref() {
                w.send(lb);
            }
        }
        if let (Some(w), Some(lb)) = (world.as_ref(), m.world) {
            w.send(lb);
        }
    };
    let res = match &frames {
        Some(data) if multi => dump::read_frames(data, threads, map, &mut each),
        _ => dump::read_batches(input, threads, map, &mut each),
    };
    let (lines, bad) = res.unwrap_or_else(|e| die(1, format!("reading {dump}: {e}")));
    if let Some((_, w)) = cur.take() {
        running.push(w.close());
    }
    for h in running {
        if h.join().is_err() {
            die(1, "a shard's builder thread panicked");
        }
    }
    if let Some(w) = world {
        let mut w = w.close().join().unwrap_or_else(|_| die(1, "the world shard's builder thread panicked"));
        w.data_date = date.clone();
        w.sources.push("OpenStreetMap (ODbL) via a Photon dump".into());
        w.countries = countries.clone();
        finish(w, &out, &stamp);
    }
    prune_stale_parts(&out);
    value_filter::report(&rules);
    if let Some((objs, rows)) = extra_loaded {
        eprintln!("extra names: {} objects matched ({rows} names for {objs} objects loaded)", dump::extra_names_applied());
    }
    eprintln!("{lines} lines, {bad} unreadable, {seen} objects, {:.1} s", t.elapsed().as_secs_f64());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("");
    let open = || {
        let data = arg(&args, "--data").unwrap_or_else(|| {
            eprintln!("--data <dir or shard>");
            std::process::exit(2)
        });
        match world::World::open(Path::new(&data)) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
    };
    match cmd {
        "build" => build(&args),
        "serve" => {
            let data = req_arg(&args, "--data", "--data <dir or shard>");
            let memo = parse_opt(&args, "--expand-cache-mb", world::MEMO_MB);
            let default_workers = std::thread::available_parallelism().map_or(4, |n| n.get());
            let workers = parse_opt(&args, "--workers", default_workers);
            if workers > 256 {
                die(2, "--workers must be <= 256");
            }
            // warm start: on unless --no-warm; --warm at,de names the countries read ahead first
            let warm = (!flag(&args, "--no-warm"))
                .then(|| arg(&args, "--warm").map(|v| v.split(',').map(|c| c.trim().to_lowercase()).collect()).unwrap_or_default());
            // (--exit-after: end cleanly after so many seconds, which a profiling build needs to write its profile)
            if let Some(raw) = opt_arg(&args, "--exit-after") {
                let secs: u64 = raw.parse().unwrap_or_else(|_| die(2, format!("invalid --exit-after: {raw:?}")));
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(secs));
                    std::process::exit(0);
                });
            }
            let queue_ms = parse_opt(&args, "--queue-ms", 250u64);
            let answer_cache_mb = parse_opt(&args, "--answer-cache-mb", 0usize);
            // extra workers (by default as many again) search only while the data is not all in memory: being read
            // ahead, or larger than the memory the process may use, when searches wait for the disk
            let io_workers = parse_opt(&args, "--io-workers", workers);
            if io_workers > 256 {
                die(2, "--io-workers must be <= 256");
            }
            let cors_origin = opt_arg(&args, "--cors-origin");
            let o = serve::Options { memo_mb: memo, workers, io_workers, warm, queue_ms, answer_cache_mb, cors_origin };
            serve::run(&data, &opt_arg(&args, "--listen").unwrap_or_else(|| "127.0.0.1:8789".into()), &o);
        }
        "load" if arg(&args, "--schedule").is_some() => {
            let at = req_arg(&args, "--at", "--at host:port");
            let file = req_arg(&args, "--schedule", "--schedule <file>");
            // each line: microseconds, the path, and optionally the session the request belongs to, which
            // --session sends along as the parameter `session` (only to an engine that reads it)
            let session = flag(&args, "--session");
            let raw = std::fs::read_to_string(&file).unwrap_or_else(|e| die(1, format!("{file}: {e}")));
            let mut schedule: Vec<(u64, String)> = Vec::new();
            for (idx, l) in raw.lines().enumerate() {
                let mut f = l.split('\t');
                let Some(t_str) = f.next() else { continue };
                let Some(p_str) = f.next() else { continue };
                let t: u64 = t_str.parse().unwrap_or_else(|e| die(2, format!("{file}:{}: invalid microseconds {t_str:?}: {e}", idx + 1)));
                let mut path = p_str.to_string();
                if let (true, Some(s)) = (session, f.next()) {
                    path.push_str(if path.contains('?') { "&session=" } else { "?session=" });
                    path.push_str(s);
                }
                schedule.push((t, path));
            }
            let connections = parse_opt(&args, "--connections", 256usize);
            let give_up = parse_opt(&args, "--give-up-ms", 10_000u64);
            let out_path = req_arg(&args, "--out", "--out <file>");
            let mut out = std::fs::File::create(&out_path).unwrap_or_else(|e| die(1, format!("{out_path}: {e}")));
            load::open_loop(&at, &schedule, connections, give_up, &mut out);
        }
        "load" => {
            // for the benchmark: tachyon load --at 127.0.0.1:8789 --paths <file of request paths> --clients 8 --seconds 10
            let at = req_arg(&args, "--at", "--at host:port");
            let file = req_arg(&args, "--paths", "--paths <file>");
            let paths: Vec<String> = std::fs::read_to_string(&file)
                .unwrap_or_else(|e| die(1, format!("{file}: {e}")))
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect();
            let clients = parse_opt(&args, "--clients", 1usize);
            let seconds = parse_opt(&args, "--seconds", 10.0f64);
            load::run(&at, &paths, clients, seconds);
        }
        "info" => {
            let w = open();
            for s in &w.shards {
                println!(
                    "{}  {} entries, {} house numbers, {} words, {} strings, {:.1} MB, data of {}",
                    s.meta.cc,
                    s.meta.entries,
                    s.meta.house_numbers,
                    s.meta.words,
                    s.meta.strings,
                    s.file_len() as f64 / 1e6,
                    s.meta.data_date
                );
                if flag(&args, "--sections") {
                    const NAMES: [&str; 39] = [
                        "",
                        "meta",
                        "string blocks",
                        "strings",
                        "word blocks",
                        "words",
                        "word masks",
                        "word lengths",
                        "posting offsets",
                        "postings",
                        "entry blocks",
                        "entries",
                        "place offsets",
                        "places",
                        "class offsets",
                        "classes",
                        "house numbers",
                        "grid keys",
                        "grid offsets",
                        "grid",
                        "sounds",
                        "prefix keys",
                        "prefix entries",
                        "coverage",
                        "word pairs",
                        "place words",
                        "place member offsets",
                        "place members",
                        "geom offsets",
                        "street lines",
                        "lang names",
                        "word bloom",
                        "adm lang names",
                        "house osm offsets",
                        "house osm ids",
                        "entry hot rows",
                        "entry hot offsets",
                        "entry cold records",
                        "entry cold offsets",
                    ];
                    for (id, len) in s.section_sizes() {
                        println!("    {:16} {:>10.2} MB", NAMES[id as usize], len as f64 / 1e6);
                    }
                }
            }
            println!("total {:.1} MB in {} shards", w.bytes() as f64 / 1e6, w.shards.len());
        }
        "query" => {
            let mut w = open();
            if let Some(raw) = opt_arg(&args, "--expand-cache-mb") {
                let mb: usize = raw.parse().unwrap_or_else(|_| die(2, format!("invalid --expand-cache-mb: {raw:?}")));
                w.memo = tachyon::memo::Memo::new(mb.saturating_mul(1 << 20));
            }
            let at = opt_arg(&args, "--at").map(|s| parse_at_lon_lat(&s));
            let zoom = opt_arg(&args, "--zoom").map(|s| {
                let z: f64 = s.parse().unwrap_or_else(|_| die(2, format!("invalid --zoom: {s:?}")));
                if !z.is_finite() {
                    die(2, "--zoom must be finite");
                }
                z.clamp(0.0, 22.0)
            });
            let lang = opt_arg(&args, "--lang").unwrap_or_default();
            let limit = parse_opt(&args, "--limit", 10usize).clamp(1, 500);
            let repeat = parse_opt(&args, "--repeat", 1usize).max(1);
            let mut q = Vec::new();
            let mut i = 2;
            while i < args.len() {
                if matches!(args[i].as_str(), "--data" | "--at" | "--zoom" | "--lang" | "--limit" | "--repeat" | "--expand-cache-mb") {
                    i += 2;
                    continue;
                }
                if !matches!(args[i].as_str(), "--json" | "--debug" | "--interpolate") {
                    q.push(args[i].clone());
                }
                i += 1;
            }
            let p = search::Query {
                q: q.join(" "),
                lon: at.map(|(lon, _)| lon),
                lat: at.map(|(_, lat)| lat),
                limit,
                bbox: None,
                typos: true,
                zoom,
                filter: None,
                interpolate: flag(&args, "--interpolate"),
            };
            let mut took = std::time::Duration::MAX;
            let mut hits = Vec::new();
            // (--repeat: the fastest of several runs, the first of which pages the data in)
            for _ in 0..repeat {
                let t = Instant::now();
                hits = w.search(&p);
                took = took.min(t.elapsed());
            }
            let debug = flag(&args, "--debug");
            if flag(&args, "--json") {
                println!("{}", if debug { w.photon_json_debug(&hits, &lang, &p) } else { w.photon_json(&hits, &lang) });
            } else {
                for h in &hits {
                    if debug {
                        let d = search::explain_hit(&w.shards[h.shard as usize], &p, h);
                        let wsum: Vec<String> = d
                            .words
                            .iter()
                            .map(|w| match w.edit_distance {
                                Some(ed) => format!("{}->{}:{}({})", w.word, w.field, w.match_type, ed),
                                None => format!("{}->{}:{}", w.word, w.field, w.match_type),
                            })
                            .collect();
                        println!(
                            "{:6.2}  {}  [shard={} match={} imp={:.2} fields={} words={}]",
                            h.score,
                            line(&w, h),
                            d.shard,
                            d.match_type,
                            d.importance,
                            d.matched_fields.join("+"),
                            wsum.join(",")
                        );
                    } else {
                        println!("{:6.2}  {}", h.score, line(&w, h));
                    }
                }
            }
            eprintln!("{} µs", took.as_micros());
        }
        "reverse" => {
            let w = open();
            let raw = req_arg(&args, "--at", "--at lon,lat");
            let (lon, lat) = parse_at_lon_lat(&raw);
            let t = Instant::now();
            let hits = w.reverse(lon, lat, 5, 1.0);
            let took = t.elapsed();
            for h in &hits {
                println!("{:5.0} m  {}", h.score, line(&w, h));
            }
            eprintln!("{} µs", took.as_micros());
        }
        "check" => {
            let w = open();
            let file = req_arg(&args, "--expect", "--expect <file>");
            let text = std::fs::read_to_string(&file).unwrap_or_else(|e| die(1, format!("{file}: {e}")));
            let mut bad = 0;
            // each line: the query, a tab, "lon,lat" or nothing, a tab, what the first answer must contain
            for l in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
                let f: Vec<&str> = l.split('\t').collect();
                if f.len() < 3 {
                    continue;
                }
                let at: Vec<f64> = f[1].split(',').filter_map(|v| v.trim().parse().ok()).collect();
                let p = search::Query {
                    q: f[0].into(),
                    lon: at.first().copied(),
                    lat: at.get(1).copied(),
                    limit: 5,
                    bbox: None,
                    typos: true,
                    zoom: None,
                    filter: None,
                    interpolate: false,
                };
                let first = w.search(&p).first().map(|h| line(&w, h)).unwrap_or_default();
                let ok = text::fold(&first).contains(&text::fold(f[2]));
                if !ok {
                    bad += 1;
                }
                println!("{} {:?} -> {first:?}", if ok { "ok  " } else { "FAIL" }, f[0]);
            }
            std::process::exit(if bad > 0 { 1 } else { 0 });
        }
        "batch" => {
            let w = open();
            let input = arg(&args, "--in").unwrap_or_else(|| "-".into());
            let output = arg(&args, "--out").unwrap_or_else(|| "-".into());
            let sep = match arg(&args, "--sep").as_deref() {
                None | Some("auto") => None,
                Some("comma" | ",") => Some(b','),
                Some("tab" | "tsv" | "\\t") => Some(b'\t'),
                Some("semicolon" | ";") => Some(b';'),
                Some(other) => {
                    eprintln!("unknown --sep {other:?} (use auto, comma, tab, or semicolon)");
                    std::process::exit(2);
                }
            };
            let opts = batch::BatchOpts {
                col: opt_arg(&args, "--col"),
                lon_col: opt_arg(&args, "--lon-col"),
                lat_col: opt_arg(&args, "--lat-col"),
                sep,
                lang: opt_arg(&args, "--lang").unwrap_or_default(),
                threads: parse_opt(&args, "--threads", 0usize),
                interpolate: flag(&args, "--interpolate"),
                reverse: flag(&args, "--reverse"),
                radius_km: parse_opt(&args, "--radius-km", 1.0f64),
            };
            match batch::run_files(&w, &input, &output, &opts) {
                Ok(st) => {
                    let pct = if st.rows > 0 { st.matched as f64 * 100.0 / st.rows as f64 } else { 0.0 };
                    let rps = if st.elapsed_secs > 0.0 { st.rows as f64 / st.elapsed_secs } else { 0.0 };
                    eprintln!(
                        "batch: {} rows, {} matched ({:.1}%){}, {:.0} rows/s in {:.2} s",
                        st.rows,
                        st.matched,
                        pct,
                        if st.interpolated > 0 { format!(", {} interpolated", st.interpolated) } else { String::new() },
                        rps,
                        st.elapsed_secs
                    );
                }
                Err(e) => {
                    eprintln!("batch: {e}");
                    std::process::exit(1);
                }
            }
        }
        "healthcheck" => {
            let addr = arg(&args, "--addr").unwrap_or_else(|| "127.0.0.1:8789".into());
            let path = arg(&args, "--path").unwrap_or_else(|| "/health".into());
            let timeout_ms = arg(&args, "--timeout-ms").and_then(|v| v.parse::<u64>().ok()).unwrap_or(2000).clamp(100, 30_000);
            if let Err(e) = probe_health(&addr, &path, std::time::Duration::from_millis(timeout_ms)) {
                die(1, format!("healthcheck: {e}"));
            }
        }
        "version" | "--version" | "-V" => {
            println!("tachyon {}", env!("CARGO_PKG_VERSION"));
        }
        _ => {
            eprintln!("tachyon build | serve | query | reverse | batch | check | info | healthcheck | version   (see the README)");
            std::process::exit(2);
        }
    }
}

/// A hit as one line of text.
fn line(w: &world::World, h: &search::Hit) -> String {
    let s = &w.shards[h.shard as usize];
    let e = s.ent(h.ent);
    let mut out = s.str(e.name).unwrap_or_default();
    if h.num != format::NONE {
        if let Some(n) = s.num(&e, h.num) {
            out = format!("{out} {}", n.0);
        }
    } else if h.interp != 0 {
        out = format!("{out} ~{}", h.interp);
    }
    let class = s.class(e.class);
    let mut parts = vec![s.str(e.postcode).unwrap_or_default()];
    if e.adm != format::NONE {
        let a = s.adm(e.adm);
        parts.extend([
            s.str(a.city).unwrap_or_default(),
            s.str(a.district).unwrap_or_default(),
            s.str(a.state).unwrap_or_default(),
            s.str(a.cc).unwrap_or_default().to_uppercase(),
        ]);
    }
    parts.retain(|p| !p.is_empty());
    format!("{out} | {} | {}={}", parts.join(", "), s.str(class.key).unwrap_or_default(), s.str(class.value).unwrap_or_default())
}

/// Performs a lightweight HTTP GET health probe without external tools (used by `Dockerfile` `HEALTHCHECK`).
fn probe_health(addr: &str, path: &str, timeout: std::time::Duration) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};

    if !path.starts_with('/') || path.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return Err(format!("invalid healthcheck path {path:?}"));
    }
    let addrs: Vec<_> = addr.to_socket_addrs().map_err(|e| format!("resolve {addr}: {e}"))?.collect();
    if addrs.is_empty() {
        return Err(format!("no addresses resolved for {addr}"));
    }
    let mut last_err = None;
    let mut stream = None;
    for sock in addrs {
        match TcpStream::connect_timeout(&sock, timeout) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    let mut s = match stream {
        Some(s) => s,
        None => return Err(format!("connect {addr}: {}", last_err.map_or_else(|| "unknown error".into(), |e| e.to_string()))),
    };
    let _ = s.set_read_timeout(Some(timeout));
    let _ = s.set_write_timeout(Some(timeout));
    let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).map_err(|e| format!("write {addr}: {e}"))?;
    let mut line = String::new();
    BufReader::new(s.take(256)).read_line(&mut line).map_err(|e| format!("read {addr}: {e}"))?;
    let mut parts = line.split_whitespace();
    let proto = parts.next().unwrap_or("");
    let code = parts.next().unwrap_or("");
    if (proto == "HTTP/1.1" || proto == "HTTP/1.0") && code == "200" {
        Ok(())
    } else {
        Err(format!("unexpected status from {addr}{path}: {:?}", line.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    fn serve_once(response: &'static [u8]) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let h = std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 256];
                let _ = s.read(&mut buf);
                let _ = s.write_all(response);
            }
        });
        (addr, h)
    }

    #[test]
    fn healthcheck_accepts_200_and_rejects_errors() {
        let (ok_addr, h1) = serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
        assert!(probe_health(&ok_addr, "/health", Duration::from_secs(1)).is_ok());
        h1.join().unwrap();

        let (err_addr, h2) = serve_once(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");
        assert!(probe_health(&err_addr, "/health", Duration::from_secs(1)).is_err());
        h2.join().unwrap();

        assert!(probe_health("127.0.0.1:1", "/health\r\nX-Inject: 1", Duration::from_millis(200)).is_err());
    }
}
