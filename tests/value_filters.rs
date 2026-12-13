//! Build through the CLI and inspect the resulting shards, including the world shard.
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tachyon::format::Shard;

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tachyon-values-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn build(&self, args: &[&str], code: i32) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_tachyon"))
            .current_dir(&self.0)
            .args(["build", "--out", "shards"])
            .args(args)
            .output()
            .unwrap();
        let log = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {log}");
        log
    }

    fn shard(&self, cc: &str) -> Shard {
        Shard::open(&self.0.join(format!("shards/{cc}.idx"))).unwrap()
    }

    fn names(&self, cc: &str) -> Vec<String> {
        let shard = self.shard(cc);
        let mut names: Vec<_> = (0..shard.n_ents).map(|i| shard.str(shard.ent_name(i)).unwrap()).collect();
        names.sort();
        names
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn dump_filters_before_world_and_leaves_addresses_alone() {
    let f = Fixture::new("dump");
    fs::write(f.0.join("codes"), "\u{feff}  # codes\r\n\r\n  0012 \r\n3003\r\n").unwrap();
    fs::write(f.0.join("extra=values"), "8001").unwrap();
    fs::write(f.0.join("except"), "3003\nHidden").unwrap();
    let input = r#"{"type":"Place","content":[
{"osm_key":"place","osm_value":"postcode","name":{"name":"0012"},"country_code":"CH","centroid":[7,47]},
{"osm_key":"place","osm_value":"postcode","name":{"name":"0012"},"country_code":"ch","centroid":[8,47]},
{"osm_key":"place","osm_value":"postcode","name":{"name":"12","name:en":"0012"},"country_code":"ch","centroid":[7,47]},
{"osm_key":"place","osm_value":"postcode","name":{"name":"3003"},"country_code":"ch","centroid":[7,47]},
{"osm_key":"place","osm_value":"postcode","name":{"name":"8001"},"country_code":"ch","centroid":[7,47]},
{"osm_key":"place","osm_value":"house","address":{"street":"Main Road"},"housenumber":"7","postcode":"3003","country_code":"ch","centroid":[7,47]},
{"osm_key":"place","osm_value":"city","name":{"name":"Hidden"},"country_code":"ch","centroid":[7,47]},
{"osm_key":"place","osm_value":"city","name":{"name":"Visible"},"country_code":"ch","centroid":[7,47]},
{"osm_key":"place","osm_value":"postcode","name":{"name":"3003"},"country_code":"li","centroid":[9,47]}]}"#;
    fs::write(f.0.join("dump"), input.replace('\n', "") + "\n").unwrap();
    let log = f.build(
        &[
            "--dump",
            "dump",
            "--world",
            "--threads",
            "4",
            "--exclude-values",
            "ch:place:postcode:name=except",
            "--allow-values",
            "CH:place:postcode:name=codes",
            "--allow-values",
            "ch:place:postcode:name=extra=values",
            "--exclude-values",
            "ch:place:city:name=except",
        ],
        0,
    );
    assert!(log.contains("ch:place:postcode:name: 3 kept, 2 excluded"), "{log}");
    assert_eq!(f.names("ch"), ["0012", "0012", "8001", "Main Road", "Visible"]);
    assert_eq!(f.names("li"), ["3003"]);
    let world = f.names("world");
    assert!(world.iter().any(|n| n == "Visible"));
    assert!(!world.iter().any(|n| n == "Hidden"));
    let ch = f.shard("ch");
    let street = (0..ch.n_ents).map(|i| ch.ent(i)).find(|e| e.nnum > 0).unwrap();
    assert_eq!(ch.num(&street, 0).unwrap().0, "7");
}

#[test]
fn table_checks_all_fields_after_state_selection() {
    let f = Fixture::new("table");
    fs::write(f.0.join("codes"), "0012").unwrap();
    fs::write(f.0.join("streets"), "Main").unwrap();
    fs::write(f.0.join("cities"), "Bern").unwrap();
    fs::write(
        f.0.join("table.csv"),
        "name,key,value,state,city,street,postcode,lat,lon
Good,shop,bakery,A,Bern,,0012,47,7
WrongCase,shop,bakery,A,bern,,0012,47,7
NoCode,shop,bakery,A,Bern,,,47,7
Blocked,shop,bakery,A,Bern,Main,0012,47,7
Outside,shop,bakery,B,Bern,,0012,47,7
Unrelated,shop,cafe,A,Bern,Main,0012,47,7
",
    )
    .unwrap();
    let log = f.build(
        &[
            "--txt",
            "table.csv",
            "--cc",
            "CH",
            "--state",
            "A",
            "--allow-values",
            "ch:shop:bakery:postcode=codes",
            "--allow-values",
            "ch:shop:bakery:city=cities",
            "--exclude-values",
            "ch:shop:bakery:street=streets",
        ],
        0,
    );
    for field in ["postcode", "city", "street"] {
        assert!(log.contains(&format!("ch:shop:bakery:{field}: 3 kept, 1 excluded")), "{log}");
    }
    assert_eq!(f.names("ch"), ["Good", "Unrelated"]);
}

#[test]
fn bad_rules_fail_before_building() {
    let f = Fixture::new("errors");
    fs::write(f.0.join("empty"), " # no values\r\n").unwrap();
    for (rule, message) in [
        ("bad", "needs"),
        ("ch:place:city:name:extra=empty", "needs"),
        ("../:place:city:name=empty", "needs"),
        ("ch::city:name=empty", "needs"),
        ("ch:place::name=empty", "needs"),
        ("ch:place:city:name=", "needs"),
        ("ch:place:city:alias=empty", "unknown field"),
        ("ch:place:city:name=empty", "empty allowlist"),
        ("ch:place:city:name=missing", "missing"),
    ] {
        let log = f.build(&["--dump", "-", "--allow-values", rule], 2);
        assert!(log.contains(message), "{log}");
    }
    assert!(f.build(&["--dump", "-", "--exclude-values"], 2).contains("--exclude-values"));
    assert!(!f.0.join("shards").exists());
}

#[test]
fn pbf_filters_the_primary_name() {
    // A tiny uncompressed OSMData block. All lengths, IDs and coordinates fit in one varint byte.
    fn bytes(tag: u8, data: &[u8]) -> Vec<u8> {
        assert!(data.len() < 128);
        [&[tag << 3 | 2, data.len() as u8], data].concat()
    }
    let strings = ["", "name", "place", "village", "North", "South"].into_iter().flat_map(|s| bytes(1, s.as_bytes())).collect::<Vec<_>>();
    // Two nodes with packed keys [name, place] and values [North/South, village].
    let nodes = [4, 5].into_iter().flat_map(|i| bytes(1, &[8, 2 * i, 18, 2, 1, 2, 26, 2, i, 3, 64, 2, 72, 2])).collect::<Vec<_>>();
    let blob = bytes(1, &[bytes(1, &strings), bytes(2, &nodes)].concat());
    let header = [bytes(1, b"OSMData"), vec![24, blob.len() as u8]].concat();
    let f = Fixture::new("pbf");
    fs::write(f.0.join("data.pbf"), [(header.len() as u32).to_be_bytes().to_vec(), header, blob].concat()).unwrap();
    let path = if cfg!(windows) { "blocked" } else { "blocked:values" };
    fs::write(f.0.join(path), "North").unwrap();
    let log = f.build(&["--pbf", "data.pbf", "--cc", "ch", "--exclude-values", &format!("ch:place:village:name={path}")], 0);
    assert!(log.contains("ch:place:village:name: 1 kept, 1 excluded"), "{log}");
    assert_eq!(f.names("ch"), ["South"]);
}
