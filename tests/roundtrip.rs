//! A small town built into a shard and searched: the whole way from a dump or a delimited text
//! table to an answer.
use std::collections::HashMap;
use tachyon::build::Builder;
use tachyon::search::Query;
use tachyon::world::World;
use tachyon::{dump, text, txt};

const DUMP: &str = r#"{"type":"NominatimDumpFile","content":{"version":"0.1.0","generator":"test","data_timestamp":"2026-01-01T00:00:00+00:00","features":{"sorted_by_country":true}}}
{"type":"CountryInfo","content":[{"country_code":"at","name":{"name":"Österreich","name:en":"Austria"}},{"country_code":"gr","name":{"name":"Ελλάς","name:en":"Greece"}},{"country_code":"jp","name":{"name":"日本","name:en":"Japan"}}]}
{"type":"Place","content":[{"object_type":"N","object_id":1,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.7,"name":{"name":"Wien","name:en":"Vienna","name:fr":"Vienne","name:it":"Vienna"},"address":{"state":"Wien"},"country_code":"at","centroid":[16.3725,48.2083],"bbox":[16.18,48.32,16.58,48.11]}]}
{"type":"Place","content":[{"object_type":"W","object_id":2,"osm_key":"highway","osm_value":"pedestrian","address_type":"street","importance":0.3,"name":{"name":"Mariahilfer Straße"},"address":{"city":"Wien","suburb":"Mariahilf","neighbourhood":"Laimgrube","state":"Wien"},"postcode":"1060","country_code":"at","centroid":[16.3530,48.1985],"bbox":[16.34,48.20,16.36,48.19],"geometry":{"type":"LineString","coordinates":[[16.3400,48.1960],[16.3530,48.1985],[16.3600,48.2000]]}}]}
{"type":"Place","content":[{"object_type":"N","object_id":3,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"120","address":{"street":"Mariahilfer Straße","city":"Wien","suburb":"Mariahilf","state":"Wien"},"postcode":"1060","country_code":"at","centroid":[16.3401,48.1961]}]}
{"type":"Place","content":[{"object_type":"N","object_id":4,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"12-16","address":{"street":"Mariahilfer Straße","city":"Wien","suburb":"Mariahilf","state":"Wien"},"postcode":"1060","country_code":"at","centroid":[16.3571,48.1996]}]}
{"type":"Place","content":[{"object_type":"N","object_id":5,"osm_key":"amenity","osm_value":"pharmacy","address_type":"house","importance":0.1,"name":{"name":"Apotheke zum Löwen"},"housenumber":"3","address":{"street":"Thaliastraße","city":"Wien","suburb":"Ottakring","state":"Wien"},"postcode":"1160","country_code":"at","centroid":[16.3301,48.2121]}]}
{"type":"Place","content":[{"object_type":"W","object_id":6,"osm_key":"highway","osm_value":"secondary","address_type":"street","importance":0.2,"name":{"name":"Thaliastraße"},"address":{"city":"Wien","suburb":"Ottakring","state":"Wien"},"postcode":"1160","country_code":"at","centroid":[16.3250,48.2120]}]}
{"type":"Place","content":[{"object_type":"N","object_id":11,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"40","address":{"street":"Thaliastraße","city":"Wien","suburb":"Neulerchenfeld","state":"Wien"},"postcode":"1160","country_code":"at","centroid":[16.3330,48.2118]}]}
{"type":"Place","content":[{"object_type":"W","object_id":12,"osm_key":"highway","osm_value":"primary","address_type":"street","importance":0.3,"name":{"name":"Franz-Josefs-Kai"},"address":{"city":"Wien","suburb":"Innere Stadt","state":"Wien"},"postcode":"1010","country_code":"at","centroid":[16.3760,48.2125]}]}
{"type":"Place","content":[{"object_type":"W","object_id":13,"osm_key":"highway","osm_value":"pedestrian","address_type":"street","importance":0.3,"name":{"name":"Maria-Theresien-Straße"},"address":{"city":"Wien","suburb":"Alsergrund","state":"Wien"},"postcode":"1090","country_code":"at","centroid":[16.3640,48.2155]}]}
{"type":"Place","content":[{"object_type":"N","object_id":14,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"1600","address":{"street":"Thaliastraße","city":"Wien","suburb":"Ottakring","state":"Wien"},"postcode":"1160","country_code":"at","centroid":[16.3100,48.2125]}]}
{"type":"Place","content":[{"object_type":"W","object_id":15,"osm_key":"highway","osm_value":"primary","address_type":"street","importance":0.6,"name":{"name":"Mariahilfer Straße"},"address":{"city":"Graz","state":"Steiermark"},"postcode":"8020","country_code":"at","centroid":[15.4310,47.0720]}]}
{"type":"Place","content":[{"object_type":"N","object_id":7,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.6,"name":{"name":"Graz"},"address":{"state":"Steiermark"},"country_code":"at","centroid":[15.4395,47.0707]}]}
{"type":"Place","content":[{"object_type":"N","object_id":8,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.7,"name":{"name":"Αθήνα","name:en":"Athens"},"address":{"state":"Αττική"},"country_code":"gr","centroid":[23.7275,37.9838]}]}
{"type":"Place","content":[{"object_type":"W","object_id":9,"osm_key":"highway","osm_value":"pedestrian","address_type":"street","importance":0.2,"name":{"name":"Ερμού"},"address":{"city":"Αθήνα","state":"Αττική"},"postcode":"105 63","country_code":"gr","centroid":[23.7300,37.9765]}]}
{"type":"Place","content":[{"object_type":"N","object_id":10,"osm_key":"man_made","osm_value":"tower","address_type":"house","importance":0.5,"name":{"name":"東京タワー","name:en":"Tokyo Tower"},"address":{"city":"港区","state":"東京都"},"country_code":"jp","centroid":[139.7454,35.6586]}]}
"#;

fn world(name: &str) -> World {
    world_in(name, 4)
}

/// The dump built in shard format 3 or 4.
fn world_in(name: &str, format: u8) -> World {
    world_rev(name, format, tachyon::format::V4_REV)
}

/// The dump built in shard format 3 or 4, the latter in layout revision `rev`.
fn world_rev(name: &str, format: u8, rev: u8) -> World {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut date = String::new();
    let mut countries = std::collections::BTreeMap::new();
    let mut builders: Vec<Builder> = Vec::new();
    dump::read(DUMP.as_bytes(), 2, |ev| match ev {
        dump::Event::Header(d) => date = d,
        dump::Event::Countries(c) => countries.extend(c),
        dump::Event::Place(p) => {
            if builders.last().is_none_or(|b| b.cc != p.cc) {
                let mut b = Builder::new(&p.cc, text::country_langs(&p.cc));
                b.format = format;
                b.rev = rev;
                b.countries.insert(p.cc.clone(), countries[&p.cc].clone());
                builders.push(b);
            }
            builders.last_mut().unwrap().add(&p);
        }
    })
    .unwrap();
    assert_eq!(date, "2026-01-01");
    for b in builders {
        let file = dir.join(format!("{}.idx", b.cc));
        b.finish(&file, "test").unwrap();
    }
    World::open(&dir).unwrap()
}

fn first(w: &World, q: &str, at: Option<(f64, f64)>) -> String {
    let p = Query {
        q: q.into(),
        lon: at.map(|a| a.0),
        lat: at.map(|a| a.1),
        limit: 5,
        bbox: None,
        typos: true,
        zoom: None,
        filter: None,
        interpolate: false,
    };
    let hits = w.search(&p);
    let json: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    let p = &json["features"][0]["properties"];
    [&p["name"], &p["street"], &p["housenumber"], &p["city"]].iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" ")
}

const WIEN: Option<(f64, f64)> = Some((16.37, 48.21));

#[test]
fn a_shard_of_the_format_before_holds_and_answers_the_same() {
    for rev in tachyon::format::V4_REV_MIN..=tachyon::format::V4_REV {
        format_3_and_4_hold_and_answer_the_same(rev);
    }
}
fn format_3_and_4_hold_and_answer_the_same(rev: u8) {
    use tachyon::format::{Ent, Shard};
    let (old, new) = (world_in(&format!("format-3-{rev}"), 3), world_rev(&format!("format-4-{rev}"), 4, rev));
    assert!(new.shards.iter().all(|s| s.meta.rev == rev));
    assert_eq!(old.shards.len(), new.shards.len());
    let nums = |s: &Shard, e: &Ent| {
        let mut v = Vec::new();
        s.nums(e, |i, n| {
            v.push((i, n.n, n.rest.to_string(), n.x, n.y));
            true
        });
        v
    };
    for (a, b) in old.shards.iter().zip(&new.shards) {
        assert!(!a.v4 && b.v4);
        assert_eq!(a.n_ents, b.n_ents);
        for id in 0..a.n_ents {
            // every field
            let (x, y) = (a.ent(id), b.ent(id));
            let names = |e: &Ent| (e.name, e.name_en, e.postcode, e.street, e.hnr, e.osm_type, e.osm_id, e.ext, e.num_off, e.nnum);
            let hot = |e: &Ent| (e.kind, e.joined, e.class, e.adm, e.x, e.y, e.imp, e.rank, e.nw, e.nn, e.nx, e.nc);
            assert_eq!(names(&x), names(&y), "entry {id} of {}", a.meta.cc);
            assert_eq!(hot(&x), hot(&y), "entry {id} of {}", a.meta.cc);
            assert_eq!(nums(a, &x), nums(b, &y));
            // what scoring and reverse read without the cold record
            let (mut ta, mut tb) = ([0u32; 96], [0u32; 96]);
            let (mut ca, mut cb) = ((usize::MAX, 0, 0), (usize::MAX, 0, 0));
            let ((ha, na), (hb, nb)) = (a.ent_tokens(id, &mut ta, &mut ca), b.ent_tokens(id, &mut tb, &mut cb));
            assert_eq!(ta[..na], tb[..nb]);
            assert_eq!(hot(&ha), hot(&hb));
            assert_eq!(ha.nnum > 0, hb.nnum > 0);
            if ha.kind == 1 {
                assert_eq!(a.street_ext(&ha), b.street_ext(&hb));
            }
            assert_eq!(a.ent_name(id), b.ent_name(id));
            assert_eq!(ha.has_pc, hb.has_pc);
            let (mut ua, mut ub) = ([0u32; 96], [0u32; 96]);
            assert_eq!(x.tokens(&mut ua), y.tokens(&mut ub));
            assert_eq!(ua, ub);
            assert_eq!(nums(a, &ha), nums(b, &b.ent_cursor(id, &mut cb)));
        }
    }
    for q in ["Wien", "Mariahilfer Straße 120", "Mariahilfer 12", "Thaliastraße 40", "Apotheke", "Athens", "Ερμού", "東京タワー", "Graz"]
    {
        for at in [None, WIEN] {
            let p = Query {
                q: q.into(),
                lon: at.map(|a| a.0),
                lat: at.map(|a| a.1),
                limit: 5,
                bbox: None,
                typos: true,
                zoom: None,
                filter: None,
                interpolate: false,
            };
            assert_eq!(old.photon_json(&old.search(&p), "en"), new.photon_json(&new.search(&p), "en"), "{q}");
        }
    }
    for (lon, lat) in [(16.37, 48.21), (16.3438, 48.1967), (15.44, 47.07), (23.73, 37.98)] {
        assert_eq!(old.photon_json(&old.reverse(lon, lat, 5, 1.0), ""), new.photon_json(&new.reverse(lon, lat, 5, 1.0), ""));
    }
}

/// A file damaged on disk: the two offsets at the end of a hot row (its words, its cold record) are all ones. In
/// layout revision 1 (a `u16` each) they point outside their sections. The shard still opens; reading such an
/// entry and asking questions must not panic.
#[test]
fn a_damaged_hot_row_reads_as_an_entry_without_words() {
    for rev in tachyon::format::V4_REV_MIN..=tachyon::format::V4_REV {
        a_damaged_hot_row_in(rev);
    }
}
fn a_damaged_hot_row_in(rev: u8) {
    use tachyon::format::Sec;
    let good = world_rev(&format!("damaged-src-{rev}"), 4, rev);
    let src = std::env::temp_dir().join(format!("tachyon-test-{}-damaged-src-{rev}", std::process::id()));
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-damaged-{rev}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for s in &good.shards {
        let name = format!("{}.idx", s.meta.cc);
        let mut f = std::fs::read(src.join(&name)).unwrap();
        // the directory: after the magic and the number of sections, (id, offset, length) a section
        let word = |f: &[u8], at: usize| u64::from_le_bytes(f[at..at + 8].try_into().unwrap()) as usize;
        let hot =
            (0..word(&f, 8)).map(|k| 16 + 24 * k).find(|&at| word(&f, at) == Sec::EntHot as usize).map(|at| word(&f, at + 8)).unwrap();
        // (the first block's rows begin the section; the two offsets are the last bits of a row)
        let l = s.hot_layout();
        for i in 0..(s.n_ents as usize).min(16) {
            for bit in i * l.row + l.at[tachyon::format::hf::WORD_AT] as usize..(i + 1) * l.row {
                f[hot + bit / 8] |= 1 << (bit % 8);
            }
        }
        std::fs::write(dir.join(&name), f).unwrap();
    }
    let w = World::open(&dir).unwrap();
    assert_eq!(w.shards.len(), good.shards.len());
    for s in &w.shards {
        for id in 0..s.n_ents.min(16) {
            let (e, mut toks, mut cur) = (s.ent(id), [0u32; 96], (usize::MAX, 0, 0));
            let (n, m) = (e.tokens(&mut toks), s.ent_tokens(id, &mut toks, &mut cur).1);
            if rev == 1 {
                assert_eq!((n, m), (0, 0), "entry {id} of {}", s.meta.cc);
            }
            s.nums(&e, |_, _| true);
        }
    }
    for q in ["Wien", "Mariahilfer Straße 120", "Thaliastraße 40", "Apotheke", "Athens", "東京タワー"] {
        for at in [None, WIEN] {
            let p = Query {
                q: q.into(),
                lon: at.map(|a| a.0),
                lat: at.map(|a| a.1),
                limit: 5,
                bbox: None,
                typos: true,
                zoom: None,
                filter: None,
                interpolate: false,
            };
            w.photon_json(&w.search(&p), "en");
        }
    }
    for (lon, lat) in [(16.37, 48.21), (16.3438, 48.1967), (23.73, 37.98)] {
        w.photon_json(&w.reverse(lon, lat, 5, 1.0), "");
    }
}

#[test]
fn finds_places_streets_and_house_numbers() {
    let w = world("basic");
    assert_eq!(w.shards.len(), 3);
    assert_eq!(first(&w, "Wien", WIEN), "Wien");
    assert_eq!(first(&w, "Graz", WIEN), "Graz");
    assert_eq!(first(&w, "Mariahilfer Straße", WIEN), "Mariahilfer Straße Wien");
    assert_eq!(first(&w, "Mariahilfer Straße 120", WIEN), "Mariahilfer Straße 120 Wien");
}

#[test]
fn an_address_written_out_in_full_leaves_out_the_words_no_entry_has() {
    let w = world("left-out");
    // a company's name before the address, a region after it, and both
    assert_eq!(first(&w, "Kelso Holding, Mariahilfer Straße 120, Wien", WIEN), "Mariahilfer Straße 120 Wien");
    assert_eq!(first(&w, "Mariahilfer Straße 120, Wien, Ostregion", WIEN), "Mariahilfer Straße 120 Wien");
    assert_eq!(first(&w, "Kelso Holding, Mariahilfer Straße 120, Wien, Ostregion", WIEN), "Mariahilfer Straße 120 Wien");
    // with words left out, the postcode must agree: 1060 is the street's, 9999 is another area's
    assert_eq!(first(&w, "Kelso Holding, Mariahilfer Straße 120, 1060 Wien", WIEN), "Mariahilfer Straße 120 Wien");
    assert_ne!(first(&w, "Kelso Holding, Mariahilfer Straße 120, 9999 Wien", WIEN), "Mariahilfer Straße 120 Wien");
    // a number of four digits that is the house number is not a postcode
    assert_eq!(first(&w, "Kelso Holding, Thaliastraße 1600, Wien", WIEN), "Thaliastraße 1600 Wien");
    // the street of the postcode's area answers even where a street of the same name elsewhere ranks higher
    // (here the one in Graz, near the map's centre)
    let p = Query {
        q: "Kelso Holding, Mariahilfer Straße, 1060".into(),
        lon: Some(15.43),
        lat: Some(47.07),
        limit: 1,
        typos: true,
        ..Default::default()
    };
    let hits = w.search(&p);
    let json: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    assert_eq!(json["features"][0]["properties"]["postcode"], "1060");
    // an answer with every word still comes first
    assert_eq!(first(&w, "Apotheke Thaliastraße 3", WIEN), "Apotheke zum Löwen Thaliastraße 3 Wien");
}

#[test]
fn a_house_is_found_by_the_part_of_the_town_it_lies_in() {
    // the street's entry names Ottakring; this house names Neulerchenfeld
    let w = world("parts");
    assert_eq!(first(&w, "Thaliastraße 40, Neulerchenfeld", None), "Thaliastraße 40 Wien");
    assert_eq!(first(&w, "Thaliastraße 40, Wien", None), "Thaliastraße 40 Wien");
}

#[test]
fn forgives_how_people_type() {
    let w = world("typing");
    // written together, with ss, abbreviated, half typed, with a typo, by its sound
    for q in ["mariahilferstrasse", "Mariahilfer Str.", "mariahi", "Mariahilfer Strase", "Mariahlifer Straße"] {
        assert_eq!(first(&w, q, WIEN), "Mariahilfer Straße Wien", "{q}");
    }
    assert_eq!(first(&w, "Daliastraße", WIEN), "Thaliastraße Wien");
    // a number inside a range on the house
    assert_eq!(first(&w, "Mariahilfer Straße 14", WIEN), "Mariahilfer Straße 12-16 Wien");
}

#[test]
fn finds_objects_by_kind_and_street() {
    let w = world("kinds");
    assert!(first(&w, "Apotheke", WIEN).starts_with("Apotheke zum Löwen"));
    assert!(first(&w, "pharmacy", WIEN).starts_with("Apotheke zum Löwen"));
    assert!(first(&w, "Apotheke Thaliastraße", WIEN).starts_with("Apotheke zum Löwen"));
}

#[test]
fn reads_other_scripts() {
    let w = world("scripts");
    let athens = Some((23.73, 37.98));
    assert_eq!(first(&w, "Αθήνα", athens), "Αθήνα");
    assert_eq!(first(&w, "athina", athens), "Αθήνα");
    assert_eq!(first(&w, "Athens", athens), "Αθήνα");
    assert_eq!(first(&w, "ermou athina", athens), "Ερμού Αθήνα");
    let tokyo = Some((139.75, 35.66));
    assert!(first(&w, "東京タワー", tokyo).starts_with("東京タワー"));
    assert!(first(&w, "東京タ", tokyo).starts_with("東京タワー"));
    assert!(first(&w, "Tokyo Tower", tokyo).starts_with("東京タワー"));
}

#[test]
fn answers_what_is_at_a_point() {
    let w = world("reverse");
    let hits = w.reverse(16.3401, 48.1961, 1, 1.0);
    let json: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "en")).unwrap();
    let p = &json["features"][0]["properties"];
    assert_eq!(p["street"], "Mariahilfer Straße");
    assert_eq!(p["housenumber"], "120");
    assert_eq!(p["country"], "Austria");
    assert_eq!(p["countrycode"], "AT");
}

#[test]
fn walks_the_dictionary_as_it_gets_single_words() {
    let w = world("walk");
    for s in &w.shards {
        let dict = s.dict();
        let all: Vec<u32> = (0..dict.len).collect();
        // every word, every other word, and a few far apart
        for ids in [all.clone(), all.iter().copied().step_by(2).collect(), all.iter().copied().step_by(7).collect()] {
            let mut got = Vec::new();
            let mut buf = String::new();
            dict.walk(&ids, &mut buf, |i, t| got.push((i, t.to_string())));
            let want: Vec<(u32, String)> = ids.iter().map(|&i| (i, dict.string(i))).collect();
            assert_eq!(got, want);
        }
    }
}

#[test]
fn opening_again_keeps_the_shards_whose_files_are_the_same() {
    let w = world("keep");
    let dir = std::path::PathBuf::from(&w.source);
    let again = World::open_keeping(&dir, Some(&w)).unwrap();
    assert_eq!(again.shards.len(), w.shards.len());
    assert!(again.shards.iter().all(|s| w.shards.iter().any(|o| std::sync::Arc::ptr_eq(o, s))));
    // a shard replaced by a copy (a new inode) is opened anew, the others are kept
    let at = dir.join("at.idx");
    let copy = dir.join("at.idx.new");
    std::fs::copy(&at, &copy).unwrap();
    std::fs::rename(&copy, &at).unwrap();
    let third = World::open_keeping(&dir, Some(&again)).unwrap();
    let kept = third.shards.iter().filter(|s| again.shards.iter().any(|o| std::sync::Arc::ptr_eq(o, s))).count();
    assert_eq!(kept, w.shards.len() - 1);
    // and a shard warms within its budget
    let mut budget = 1 << 30;
    let n = third.shards[0].warm(0, &mut budget);
    assert!(n > 0 && budget == (1 << 30) - n);
    let mut none = 0;
    assert_eq!(third.shards[0].warm(1, &mut none), 0);
}

#[test]
fn writes_the_same_json_as_the_tree_did() {
    let w = world("json");
    for q in ["Wien", "Mariahilfer Straße 120", "Mariahilfer Straße 14", "Apotheke", "Αθήνα", "東京タワー", "Graz", "Thaliastraße 3"]
    {
        for at in [WIEN, None] {
            let p = Query {
                q: q.into(),
                lon: at.map(|a| a.0),
                lat: at.map(|a| a.1),
                limit: 10,
                bbox: None,
                typos: true,
                zoom: None,
                filter: None,
                interpolate: false,
            };
            let hits = w.search(&p);
            for lang in ["", "en", "de"] {
                assert_eq!(w.photon_json(&hits, lang), w.photon_json_tree(&hits, lang), "{q} {lang}");
            }
        }
    }
    for (lon, lat) in [(16.3401, 48.1961), (23.73, 37.98)] {
        let hits = w.reverse(lon, lat, 5, 1.0);
        assert_eq!(w.photon_json(&hits, "en"), w.photon_json_tree(&hits, "en"));
    }
}

#[test]
fn multilang_locality_filter_and_reverse_street_lines() {
    let w = world("v3");
    // translated names: fr and it
    let p = Query {
        q: "Wien".into(),
        lon: WIEN.map(|a| a.0),
        lat: WIEN.map(|a| a.1),
        limit: 3,
        bbox: None,
        typos: true,
        zoom: None,
        filter: None,
        interpolate: false,
    };
    let hits = w.search(&p);
    let fr: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "fr")).unwrap();
    assert_eq!(fr["features"][0]["properties"]["name"], "Vienne");
    let it: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "it")).unwrap();
    assert_eq!(it["features"][0]["properties"]["name"], "Vienna");
    assert_eq!(w.photon_json(&hits, "fr"), w.photon_json_tree(&hits, "fr"));
    // locality indexed in adm_words
    assert_eq!(first(&w, "Mariahilfer Straße, Laimgrube", None), "Mariahilfer Straße Wien");
    // >32 numbers in query does not panic
    let many_nums = (1..=40).map(|n| n.to_string()).collect::<Vec<_>>().join(" ");
    let q = Query {
        q: format!("Mariahilfer Straße {many_nums}"),
        lon: None,
        lat: None,
        limit: 5,
        bbox: None,
        typos: true,
        zoom: None,
        filter: None,
        interpolate: false,
    };
    let _ = w.search(&q);
    // highway:!footway filter semantics
    let f = tachyon::world::Filter::parse(&["highway:!footway"], &[]);
    assert_eq!(f.include, vec![(Some("highway".into()), None)]);
    assert_eq!(f.exclude, vec![(Some("highway".into()), Some("footway".into()))]);
    // reverse finds street along its polyline far from its centroid (16.3530 -> 16.3450)
    let rev = w.reverse(16.3450, 48.1970, 3, 1.0);
    let rj: serde_json::Value = serde_json::from_str(&w.photon_json(&rev, "")).unwrap();
    assert_eq!(rj["features"][0]["properties"]["name"], "Mariahilfer Straße");
    assert!(rev[0].score < 30.0, "polyline distance should be < 30 m, got {}", rev[0].score);
    // WordBloom: every indexed word and 3-char prefix passes, unknown words are filtered out
    let at = w.shards.iter().find(|s| s.meta.cc == "at").unwrap();
    assert!(at.may_have_word("mariahilfer"));
    assert!(at.may_have_prefix("mar"));
    assert!(at.may_have_word("wien"));
    assert!(!at.may_have_word("zzzzunknownwordxyz123"));
}

#[test]
fn hyphenated_streets_typed_without_hyphens() {
    let w = world("hyphens");
    for q in ["Franz-Josefs-Kai", "Franz Josefs Kai", "Franz Josefskai", "Franz Josefskai Wien"] {
        assert_eq!(first(&w, q, None), "Franz-Josefs-Kai Wien", "{q}");
    }
    for q in [
        "Maria-Theresien-Straße",
        "Maria Theresien Straße",
        "Maria Theresienstraße",
        "Maria Theresienstraße Wien",
        "Maria Theresienstr",
        "Mariatheresienstraße",
    ] {
        assert_eq!(first(&w, q, None), "Maria-Theresien-Straße Wien", "{q}");
    }
}

#[test]
fn english_abbreviated_street_directionals() {
    let us_dump = r#"{"type":"NominatimDumpFile","content":{"version":"0.1.0","generator":"test","data_timestamp":"2026-01-01T00:00:00+00:00","features":{"sorted_by_country":true}}}
{"type":"CountryInfo","content":[{"country_code":"us","name":{"name":"United States"}}]}
{"type":"Place","content":[{"object_type":"N","object_id":101,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.6,"name":{"name":"Salt Lake City"},"address":{"state":"Utah"},"country_code":"us","centroid":[-111.891,40.7608]}]}
{"type":"Place","content":[{"object_type":"W","object_id":102,"osm_key":"highway","osm_value":"secondary","address_type":"street","importance":0.35,"name":{"name":"South State Street"},"address":{"city":"Salt Lake City","state":"Utah"},"postcode":"84111","country_code":"us","centroid":[-111.888,40.761]}]}
{"type":"Place","content":[{"object_type":"N","object_id":103,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"350","address":{"street":"South State Street","city":"Salt Lake City","state":"Utah"},"postcode":"84111","country_code":"us","centroid":[-111.888,40.761]}]}
{"type":"Place","content":[{"object_type":"W","object_id":104,"osm_key":"highway","osm_value":"secondary","address_type":"street","importance":0.30,"name":{"name":"North State Street"},"address":{"city":"Salt Lake City","state":"Utah"},"postcode":"84103","country_code":"us","centroid":[-111.888,40.777]}]}
{"type":"Place","content":[{"object_type":"N","object_id":105,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"350","address":{"street":"North State Street","city":"Salt Lake City","state":"Utah"},"postcode":"84103","country_code":"us","centroid":[-111.888,40.777]}]}
{"type":"Place","content":[{"object_type":"N","object_id":106,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.6,"name":{"name":"Portland"},"address":{"state":"Oregon"},"country_code":"us","centroid":[-122.6765,45.5231]}]}
{"type":"Place","content":[{"object_type":"W","object_id":107,"osm_key":"highway","osm_value":"secondary","address_type":"street","importance":0.30,"name":{"name":"Southwest Glisan Street"},"address":{"city":"Portland","state":"Oregon"},"postcode":"97209","country_code":"us","centroid":[-122.675,45.526]}]}
{"type":"Place","content":[{"object_type":"N","object_id":108,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"350","address":{"street":"Southwest Glisan Street","city":"Portland","state":"Oregon"},"postcode":"97209","country_code":"us","centroid":[-122.675,45.526]}]}
{"type":"Place","content":[{"object_type":"W","object_id":109,"osm_key":"highway","osm_value":"secondary","address_type":"street","importance":0.25,"name":{"name":"Northwest Glisan Street"},"address":{"city":"Portland","state":"Oregon"},"postcode":"97209","country_code":"us","centroid":[-122.675,45.527]}]}
{"type":"Place","content":[{"object_type":"N","object_id":110,"osm_key":"place","osm_value":"house","address_type":"house","importance":0.0,"housenumber":"350","address":{"street":"Northwest Glisan Street","city":"Portland","state":"Oregon"},"postcode":"97209","country_code":"us","centroid":[-122.675,45.527]}]}
{"type":"Place","content":[{"object_type":"W","object_id":111,"osm_key":"highway","osm_value":"residential","address_type":"street","importance":0.30,"name":{"name":"Avenue N"},"address":{"city":"Brooklyn","state":"New York"},"postcode":"11230","country_code":"us","centroid":[-73.95,40.62]}]}
{"type":"Place","content":[{"object_type":"W","object_id":112,"osm_key":"highway","osm_value":"residential","address_type":"street","importance":0.30,"name":{"name":"North Avenue"},"address":{"city":"Brooklyn","state":"New York"},"postcode":"11230","country_code":"us","centroid":[-73.95,40.63]}]}
"#;
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-us-dir", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut countries = std::collections::BTreeMap::new();
    let mut b = Builder::new("us", text::country_langs("us"));
    dump::read(us_dump.as_bytes(), 2, |ev| match ev {
        dump::Event::Header(_) => {}
        dump::Event::Countries(c) => countries.extend(c),
        dump::Event::Place(p) => {
            b.countries.entry(p.cc.clone()).or_insert_with(|| countries[&p.cc].clone());
            b.add(&p);
        }
    })
    .unwrap();
    b.finish(&dir.join("us.idx"), "test").unwrap();
    let w = World::open(&dir).unwrap();
    for q in [
        "350 N State St Salt Lake City",
        "Salt Lake City, 350 N State St",
        "350 N. State St Salt Lake City",
        "350 State St N Salt Lake City",
        "350 North State St Salt Lake City",
    ] {
        assert_eq!(first(&w, q, None), "North State Street 350 Salt Lake City", "{q}");
    }
    assert_eq!(first(&w, "N State St Salt Lake City", None), "North State Street Salt Lake City");
    for q in ["350 NW Glisan St Portland", "350 Northwest Glisan St Portland"] {
        assert_eq!(first(&w, q, None), "Northwest Glisan Street 350 Portland", "{q}");
    }
    // Literal single-letter street names still beat expanded directionals
    assert_eq!(first(&w, "Avenue N Brooklyn", None), "Avenue N Brooklyn");
    // Reverse with limit >= 3 returns multiple adjacent houses on the same street
    let w_at = world("rev-multi");
    let rev = w_at.reverse(16.3485, 48.1978, 5, 2.0);
    let rj: serde_json::Value = serde_json::from_str(&w_at.photon_json(&rev, "")).unwrap();
    let nums: Vec<&str> = rj["features"].as_array().unwrap().iter().filter_map(|f| f["properties"]["housenumber"].as_str()).collect();
    assert!(nums.contains(&"120") && nums.contains(&"12-16"), "expected both houses on street, got {nums:?}");
}

#[test]
fn translated_place_ranking_and_localized_admin_fields() {
    let dump = r#"{"type":"NominatimDumpFile","content":{"version":"0.1.0","generator":"test","data_timestamp":"2026-01-01T00:00:00+00:00","features":{"sorted_by_country":true}}}
{"type":"CountryInfo","content":[{"country_code":"gr","name":{"name":"Ελλάς","name:en":"Greece"}},{"country_code":"it","name":{"name":"Italia","name:en":"Italy"}},{"country_code":"us","name":{"name":"United States","name:en":"United States"}}]}
{"type":"Place","content":[{"object_type":"N","object_id":1,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.85,"name":{"name":"Αθήνα","name:en":"Athens","name:de":"Athen"},"address":{"state":"Αποκεντρωμένη Διοίκηση Αττικής","state:en":"Attica","state:de":"Attika"},"country_code":"gr","centroid":[23.7275,37.9838]}]}
{"type":"Place","content":[{"object_type":"W","object_id":2,"osm_key":"highway","osm_value":"pedestrian","address_type":"street","importance":0.2,"name":{"name":"Ερμού","name:en":"Ermou"},"address":{"city":"Αθήνα","city:en":"Athens","state":"Αποκεντρωμένη Διοίκηση Αττικής","state:en":"Attica"},"country_code":"gr","centroid":[23.7300,37.9765]}]}
{"type":"Place","content":[{"object_type":"N","object_id":3,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.85,"name":{"name":"Roma","name:en":"Rome","name:de":"Rom"},"address":{"state":"Lazio","state:en":"Lazio","state:de":"Latium"},"country_code":"it","centroid":[12.4964,41.9028]}]}
{"type":"Place","content":[{"object_type":"N","object_id":4,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.50,"name":{"name":"Rome"},"address":{"state":"Georgia"},"country_code":"us","centroid":[-85.1647,34.2570]}]}
{"type":"Place","content":[{"object_type":"N","object_id":5,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.50,"name":{"name":"Athens"},"address":{"state":"Georgia"},"country_code":"us","centroid":[-83.3576,33.9519]}]}
"#;
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-i10", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut countries = std::collections::BTreeMap::new();
    let mut builders: Vec<Builder> = Vec::new();
    dump::read(dump.as_bytes(), 2, |ev| match ev {
        dump::Event::Header(_) => {}
        dump::Event::Countries(c) => countries.extend(c),
        dump::Event::Place(p) => {
            if builders.last().is_none_or(|b| b.cc != p.cc) {
                let mut b = Builder::new(&p.cc, text::country_langs(&p.cc));
                b.countries.insert(p.cc.clone(), countries[&p.cc].clone());
                builders.push(b);
            }
            builders.last_mut().unwrap().add(&p);
        }
    })
    .unwrap();
    for b in builders {
        let file = dir.join(format!("{}.idx", b.cc));
        b.finish(&file, "test").unwrap();
    }
    let w = World::open(&dir).unwrap();
    // Issue #10 part 1: major European cities beat smaller US namesakes when queried by English/German name
    let top_en = |q: &str| {
        let p =
            Query { q: q.into(), lon: None, lat: None, limit: 5, bbox: None, typos: true, zoom: None, filter: None, interpolate: false };
        let hits = w.search(&p);
        assert_eq!(w.photon_json(&hits, "en"), w.photon_json_tree(&hits, "en"));
        assert_eq!(w.photon_json(&hits, "de"), w.photon_json_tree(&hits, "de"));
        let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "en")).unwrap();
        j["features"][0]["properties"].clone()
    };
    let rome = top_en("Rome");
    assert_eq!(rome["countrycode"], "IT");
    assert_eq!(rome["name"], "Rome");
    let athens = top_en("Athens");
    assert_eq!(athens["countrycode"], "GR");
    assert_eq!(athens["name"], "Athens");
    // Issue #10 part 2: state and city are localized when lang=en or lang=de is requested
    assert_eq!(athens["state"], "Attica");
    let ermou = top_en("Ermou Athens");
    assert_eq!(ermou["city"], "Athens");
    assert_eq!(ermou["state"], "Attica");
    let p =
        Query { q: "Athen".into(), lon: None, lat: None, limit: 3, bbox: None, typos: true, zoom: None, filter: None, interpolate: false };
    let hits = w.search(&p);
    let de: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
    assert_eq!(de["features"][0]["properties"]["name"], "Athen");
    assert_eq!(de["features"][0]["properties"]["state"], "Attika");
    let local: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    assert_eq!(local["features"][0]["properties"]["state"], "Αποκεντρωμένη Διοίκηση Αττικής");
    // Outlier admin translation on a single border object must not poison the shared adm tuple
    let mut de_b = Builder::new("de", text::country_langs("de"));
    for i in 0..5 {
        de_b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec![format!("Testweg {i}")],
            postcode: "85737".into(),
            city: "Ismaning".into(),
            state: "Bayern".into(),
            cc: "de".into(),
            lon: 11.67 + i as f64 * 0.001,
            lat: 48.22,
            importance: 0.2,
            adm_langs: vec![(0, 1, if i == 0 { "Unterföhring".into() } else { "Ismaning".into() }), (3, 0, "Bavaria".into())],
            ..Default::default()
        });
    }
    let de_path = dir.join("de-consensus.idx");
    de_b.finish(&de_path, "test").unwrap();
    let w_de = World::open(&de_path).unwrap();
    let hits = w_de.search(&Query {
        q: "Testweg 1 Ismaning".into(),
        lon: None,
        lat: None,
        limit: 1,
        bbox: None,
        typos: true,
        zoom: None,
        filter: None,
        interpolate: false,
    });
    let j_de: serde_json::Value = serde_json::from_str(&w_de.photon_json(&hits, "de")).unwrap();
    let j_en: serde_json::Value = serde_json::from_str(&w_de.photon_json(&hits, "en")).unwrap();
    assert_eq!(j_de["features"][0]["properties"]["city"], "Ismaning");
    assert_eq!(j_en["features"][0]["properties"]["state"], "Bavaria");
}

#[test]
fn register_build_is_byte_reproducible() {
    let build_once = |tag: &str| -> Vec<u8> {
        let path = std::env::temp_dir().join(format!("tachyon-test-{}-repro-{tag}.idx", std::process::id()));
        let mut b = Builder::new("at", text::country_langs("at"));
        for k in 0..8u32 {
            b.add_register_street(tachyon::build::RegisterStreet {
                names: vec![format!("Testgasse {k}")],
                postcode: format!("101{k}"),
                city: "Wien".into(),
                district: String::new(),
                cc: "at".into(),
                numbers: vec![("1".into(), 16.37 + k as f64 * 0.001, 48.21)],
            });
            b.add(&tachyon::build::Place {
                kind: tachyon::build::Kind::House,
                street: format!("Testgasse {k}"),
                housenumber: "1".into(),
                postcode: format!("101{k}"),
                city: "Wien".into(),
                district: format!("Bezirk {k}"),
                county: "Wien".into(),
                state: "Wien".into(),
                cc: "at".into(),
                lon: 16.37 + k as f64 * 0.001,
                lat: 48.21,
                ..Default::default()
            });
        }
        b.finish(&path, "2026-01-01").unwrap();
        std::fs::read(&path).unwrap()
    };
    assert_eq!(build_once("a"), build_once("b"));
}

#[test]
fn house_preserves_postcode_when_street_spans_postcodes() {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-house-pc", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("ch", text::country_langs("ch"));
    // Street segment arrives with a minority/PO-box postcode (8021), while most houses have 8001 and one has 8021.
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "pedestrian".into(),
        names: vec!["Bahnhofstrasse".into()],
        postcode: "8021".into(),
        city: "Zürich".into(),
        district: "Altstadt".into(),
        state: "Zürich".into(),
        cc: "ch".into(),
        lon: 8.539,
        lat: 47.372,
        importance: 0.25,
        osm_type: b'W',
        osm_id: 1,
        ..Default::default()
    });
    for (hn, pc, lon) in [("17", "8001", 8.5387), ("19", "8001", 8.5388), ("99", "8021", 8.5391)] {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::House,
            street: "Bahnhofstrasse".into(),
            housenumber: hn.into(),
            postcode: pc.into(),
            city: "Zürich".into(),
            district: "Altstadt".into(),
            state: "Zürich".into(),
            cc: "ch".into(),
            lon,
            lat: 47.372,
            ..Default::default()
        });
    }
    b.finish(&dir.join("ch.idx"), "test").unwrap();
    let w = World::open(&dir).unwrap();
    let top_pc = |q: &str| -> (String, String) {
        let p =
            Query { q: q.into(), lon: None, lat: None, limit: 3, bbox: None, typos: true, zoom: None, filter: None, interpolate: false };
        let hits = w.search(&p);
        let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
        let props = &j["features"][0]["properties"];
        (props["housenumber"].as_str().unwrap_or("").into(), props["postcode"].as_str().unwrap_or("").into())
    };
    assert_eq!(top_pc("bahnhofstrasse 17 8001 zurich"), ("17".into(), "8001".into()));
    assert_eq!(top_pc("bahnhofstrasse 99 8021 zurich"), ("99".into(), "8021".into()));
    assert_eq!(top_pc("bahnhofstrasse 17 zurich"), ("17".into(), "8001".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multi_shard_typo_lookup_without_map_position() {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-multishard-typo", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ch = Builder::new("ch", text::country_langs("ch"));
    ch.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "city".into(),
        names: vec!["Lausanne".into()],
        state: "Vaud".into(),
        cc: "ch".into(),
        lon: 6.6327,
        lat: 46.5218,
        importance: 0.7,
        osm_type: b'R',
        osm_id: 1685018,
        atype: "city".into(),
        ..Default::default()
    });
    ch.finish(&dir.join("ch.idx"), "test").unwrap();
    let mut li = Builder::new("li", text::country_langs("li"));
    li.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "town".into(),
        names: vec!["Vaduz".into()],
        cc: "li".into(),
        lon: 9.5209,
        lat: 47.1410,
        importance: 0.6,
        osm_type: b'R',
        osm_id: 1155956,
        atype: "city".into(),
        ..Default::default()
    });
    li.finish(&dir.join("li.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    // Exact query still routes only to the matching shard
    let (hits_exact, asked_exact) = w.search_traced(&Query {
        q: "lausanne".into(),
        lon: None,
        lat: None,
        limit: 1,
        bbox: None,
        typos: true,
        zoom: None,
        filter: None,
        interpolate: false,
    });
    assert_eq!(hits_exact.len(), 1);
    assert_eq!(asked_exact.len(), 1);
    assert_eq!(w.shards[asked_exact[0]].meta.cc, "ch");

    // Typo query without map position (no bbox and with bbox) still finds Lausanne
    for bbox in [None, Some([6.02, 45.77, 10.44, 47.83])] {
        let hits = w.search(&Query {
            q: "lausanme".into(),
            lon: None,
            lat: None,
            limit: 1,
            bbox,
            typos: true,
            zoom: None,
            filter: None,
            interpolate: false,
        });
        assert!(!hits.is_empty(), "expected typo hit for bbox={bbox:?}");
        let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "fr")).unwrap();
        assert_eq!(j["features"][0]["properties"]["name"], "Lausanne");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reverse_filtered_layer_street_not_crowded_out_by_houses() {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-rev-filter", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::country_langs("at"));
    let (lon0, lat0) = (16.41362, 48.17258);
    // 30 streets with 10 houses each (300 houses total > old 200 pre-filter pool) plus 1 cafe POI
    for s in 0..30u32 {
        let slon = lon0 + (s as f64) * 0.00012;
        let slat = lat0 + ((s % 5) as f64) * 0.00010;
        let name = format!("Testgasse {s}");
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec![name.clone()],
            postcode: "1110".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: slon,
            lat: slat,
            importance: 0.2,
            osm_type: b'W',
            osm_id: 1000 + s as u64,
            ..Default::default()
        });
        for h in 1..=10u32 {
            b.add(&tachyon::build::Place {
                kind: tachyon::build::Kind::House,
                street: name.clone(),
                housenumber: h.to_string(),
                postcode: "1110".into(),
                city: "Wien".into(),
                cc: "at".into(),
                lon: slon + (h as f64) * 0.00001,
                lat: slat,
                ..Default::default()
            });
        }
    }
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "cafe".into(),
        names: vec!["Kaffee Simmering".into()],
        postcode: "1110".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: lon0 + 0.0025,
        lat: lat0 + 0.0010,
        importance: 0.1,
        osm_type: b'N',
        osm_id: 9999,
        ..Default::default()
    });
    b.finish(&dir.join("at.idx"), "test").unwrap();
    let w = World::open(&dir).unwrap();

    let f_street = tachyon::world::Filter::parse(&[], &["street"]);
    let streets = w.reverse_filtered(lon0, lat0, 50, 0.5, Some(&f_street));
    assert_eq!(streets.len(), 30);
    assert!(streets.iter().all(|h| w.keeps(&f_street, h)));

    let f_house = tachyon::world::Filter::parse(&[], &["house"]);
    let houses = w.reverse_filtered(lon0, lat0, 20, 0.5, Some(&f_house));
    assert_eq!(houses.len(), 20);
    assert!(houses.iter().all(|h| w.keeps(&f_house, h)));

    let f_cafe = tachyon::world::Filter::parse(&["amenity:cafe"], &[]);
    let cafes = w.reverse_filtered(lon0, lat0, 10, 0.5, Some(&f_cafe));
    assert_eq!(cafes.len(), 1);
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&cafes, "de")).unwrap();
    assert_eq!(j["features"][0]["properties"]["name"], "Kaffee Simmering");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn poi_preserves_address_type_and_layer_filter() {
    let sample = r#"{"type":"NominatimDumpFile","content":{"data_timestamp":"2026-11-29T00:00:00Z"}}
{"type":"CountryInfo","content":{"li":{"name":"Liechtenstein","en":"Liechtenstein","de":"Liechtenstein"}}}
{"type":"Place","content":[{"object_type":"R","object_id":1,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.45,"name":{"name":"Vaduz"},"country_code":"li","centroid":[9.5215,47.1415]}]}
{"type":"Place","content":[{"object_type":"N","object_id":2,"osm_key":"place","osm_value":"postcode","address_type":"other","importance":0.12,"name":{"name":"9490"},"address":{"city":"Vaduz"},"country_code":"li","centroid":[9.5220,47.1410]}]}
{"type":"Place","content":[{"object_type":"W","object_id":3,"osm_key":"place","osm_value":"square","address_type":"locality","importance":0.10,"name":{"name":"Peter-Kaiser-Platz"},"address":{"city":"Vaduz"},"country_code":"li","centroid":[9.5222,47.1412]}]}
{"type":"Place","content":[{"object_type":"N","object_id":4,"osm_key":"amenity","osm_value":"cafe","address_type":"house","importance":0.10,"name":{"name":"Café Vaduz"},"address":{"street":"Städtle","city":"Vaduz"},"housenumber":"10","postcode":"9490","country_code":"li","centroid":[9.5221,47.1411]}]}
{"type":"Place","content":[{"object_type":"N","object_id":5,"osm_key":"shop","osm_value":"bakery","importance":0.08,"name":{"name":"Bäckerei Vaduz"},"address":{"street":"Städtle","city":"Vaduz"},"postcode":"9490","country_code":"li","centroid":[9.5223,47.1413]}]}
"#;
    let dir = std::env::temp_dir().join(format!("tachyon-test-atype-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("li", 0);
    dump::read(std::io::Cursor::new(sample), 1, |ev| match ev {
        dump::Event::Header(d) => b.data_date = d,
        dump::Event::Countries(c) => b.countries = c,
        dump::Event::Place(p) => b.add(&p),
    })
    .unwrap();
    b.finish(&dir.join("li.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let hits = w.search(&Query { q: "9490".into(), limit: 10, ..Default::default() });
    let f_pc_other = tachyon::world::Filter::parse(&["place:postcode"], &["other"]);
    let f_pc_house = tachyon::world::Filter::parse(&["place:postcode"], &["house"]);
    let other_hits: Vec<_> = hits.iter().copied().filter(|h| w.keeps(&f_pc_other, h)).collect();
    let house_hits: Vec<_> = hits.iter().copied().filter(|h| w.keeps(&f_pc_house, h)).collect();
    assert_eq!(other_hits.len(), 1);
    assert!(house_hits.is_empty());
    assert_eq!(w.photon_json(&other_hits, "de"), w.photon_json_tree(&other_hits, "de"));
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&other_hits, "de")).unwrap();
    assert_eq!(j["features"][0]["properties"]["name"], "9490");
    assert_eq!(j["features"][0]["properties"]["type"], "other");
    assert_eq!(j["features"][0]["properties"]["osm_key"], "place");
    assert_eq!(j["features"][0]["properties"]["osm_value"], "postcode");

    // Reverse layer filtering respects POI address_type as well
    let rev_other = w.reverse_filtered(9.5220, 47.1410, 10, 0.5, Some(&f_pc_other));
    assert_eq!(rev_other.len(), 1);
    assert!(w.reverse_filtered(9.5220, 47.1410, 10, 0.5, Some(&f_pc_house)).is_empty());

    let f_loc = tachyon::world::Filter::parse(&[], &["locality"]);
    let rev_loc = w.reverse_filtered(9.5220, 47.1410, 10, 0.5, Some(&f_loc));
    assert_eq!(rev_loc.len(), 1);
    let jl: serde_json::Value = serde_json::from_str(&w.photon_json(&rev_loc, "de")).unwrap();
    assert_eq!(jl["features"][0]["properties"]["name"], "Peter-Kaiser-Platz");
    assert_eq!(jl["features"][0]["properties"]["type"], "locality");

    // Normal POI with address_type=house and POI without address_type both remain layer=house
    let f_house = tachyon::world::Filter::parse(&[], &["house"]);
    let rev_house = w.reverse_filtered(9.5220, 47.1410, 10, 0.5, Some(&f_house));
    let house_names: Vec<String> = serde_json::from_str::<serde_json::Value>(&w.photon_json(&rev_house, "de")).unwrap()["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["properties"]["name"].as_str().map(str::to_string))
        .collect();
    assert!(house_names.contains(&"Café Vaduz".to_string()));
    assert!(house_names.contains(&"Bäckerei Vaduz".to_string()));
    assert!(!house_names.contains(&"9490".to_string()));
    assert!(!house_names.contains(&"Peter-Kaiser-Platz".to_string()));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn numeric_postcode_prefix_autocomplete_across_shards() {
    let sample_ch = r#"{"type":"NominatimDumpFile","content":{"data_timestamp":"2026-11-29T00:00:00Z"}}
{"type":"CountryInfo","content":{"ch":{"name":"Schweiz","en":"Switzerland","de":"Schweiz"}}}
{"type":"Place","content":[{"object_type":"N","object_id":10,"osm_key":"place","osm_value":"postcode","address_type":"other","importance":0.12,"name":{"name":"8001"},"address":{"city":"Zürich"},"country_code":"ch","centroid":[8.5417,47.3769]}]}
{"type":"Place","content":[{"object_type":"N","object_id":11,"osm_key":"place","osm_value":"postcode","address_type":"other","importance":0.12,"name":{"name":"8002"},"address":{"city":"Zürich"},"country_code":"ch","centroid":[8.5320,47.3660]}]}
{"type":"Place","content":[{"object_type":"N","object_id":12,"osm_key":"place","osm_value":"postcode","address_type":"other","importance":0.12,"name":{"name":"8004"},"address":{"city":"Zürich"},"country_code":"ch","centroid":[8.5240,47.3750]}]}
"#;
    let sample_li = r#"{"type":"NominatimDumpFile","content":{"data_timestamp":"2026-11-29T00:00:00Z"}}
{"type":"CountryInfo","content":{"li":{"name":"Liechtenstein","en":"Liechtenstein","de":"Liechtenstein"}}}
{"type":"Place","content":[{"object_type":"N","object_id":20,"osm_key":"place","osm_value":"postcode","address_type":"other","importance":0.12,"name":{"name":"9490"},"address":{"city":"Vaduz"},"country_code":"li","centroid":[9.5220,47.1410]}]}
{"type":"Place","content":[{"object_type":"N","object_id":21,"osm_key":"place","osm_value":"postcode","address_type":"other","importance":0.12,"name":{"name":"9494"},"address":{"city":"Schaan"},"country_code":"li","centroid":[9.5100,47.1660]}]}
"#;
    let dir = std::env::temp_dir().join(format!("tachyon-test-pc-pfx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (cc, raw) in [("ch", sample_ch), ("li", sample_li)] {
        let mut b = Builder::new(cc, 0);
        dump::read(std::io::Cursor::new(raw), 1, |ev| match ev {
            dump::Event::Header(d) => b.data_date = d,
            dump::Event::Countries(c) => b.countries = c,
            dump::Event::Place(p) => b.add(&p),
        })
        .unwrap();
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    }

    let w = World::open(&dir).unwrap();
    let f_pc = tachyon::world::Filter::parse(&["place:postcode"], &[]);
    let names_for = |q: &str| -> (Vec<String>, Vec<String>) {
        let (hits, asked) = w.search_traced(&Query { q: q.into(), limit: 20, ..Default::default() });
        let kept: Vec<_> = hits.into_iter().filter(|h| w.keeps(&f_pc, h)).collect();
        let j: serde_json::Value = serde_json::from_str(&w.photon_json(&kept, "de")).unwrap();
        let names = j["features"].as_array().unwrap().iter().filter_map(|f| f["properties"]["name"].as_str().map(str::to_string)).collect();
        let shards = asked.into_iter().map(|i| w.shards[i].meta.cc.clone()).collect();
        (names, shards)
    };

    let (n949, s949) = names_for("949");
    assert!(n949.contains(&"9490".to_string()) && n949.contains(&"9494".to_string()), "got {n949:?}");
    assert_eq!(s949, vec!["li"]);

    let (n9490, _) = names_for("9490");
    assert_eq!(n9490, vec!["9490"]);

    let (n800, s800) = names_for("800");
    assert!(n800.contains(&"8001".to_string()) && n800.contains(&"8002".to_string()) && n800.contains(&"8004".to_string()), "got {n800:?}");
    assert_eq!(s800, vec!["ch"]);

    let (n8001, _) = names_for("8001");
    assert_eq!(n8001, vec!["8001"]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reverse_finds_long_street_along_its_whole_length() {
    // issue #18 / PR #22: a street merged from many OSM ways kept only the first 16 line pieces in dump
    // order, so /reverse missed the street everywhere its dropped pieces ran
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-rev-long-street", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::country_langs("at"));
    let (lon0, lat0) = (16.41362f64, 48.17258f64);
    for s in 0..80u32 {
        let ax = lon0 - (s as f64) * 0.00040;
        let (bx, by) = (ax + 0.00040, lat0 + 0.00002);
        let pt = |x: f64, y: f64| ((x * 1e5).round() as i32, (y * 1e5).round() as i32);
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Langegasse".into()],
            postcode: "1110".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: ax,
            lat: lat0,
            importance: 0.2,
            osm_type: b'W',
            osm_id: 1000 + s as u64,
            lines: vec![vec![pt(ax, lat0), pt(bx, by)]],
            ..Default::default()
        });
    }
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "cafe".into(),
        names: vec!["Westend Cafe".into()],
        city: "Wien".into(),
        cc: "at".into(),
        lon: lon0 - 0.035,
        lat: lat0,
        importance: 0.1,
        osm_type: b'N',
        osm_id: 9999,
        ..Default::default()
    });
    b.finish(&dir.join("at.idx"), "test").unwrap();
    let w = World::open(&dir).unwrap();
    let name = |h: &tachyon::search::Hit| w.shards[h.shard as usize].strs().string(w.shards[h.shard as usize].ent(h.ent).name);
    for (lon, label) in [(lon0, "east end"), (lon0 - 0.016, "middle"), (lon0 - 0.031, "west end")] {
        let hits = w.reverse(lon, lat0, 5, 0.5);
        let names: Vec<String> = hits.iter().map(name).collect();
        assert!(names.iter().any(|n| n == "Langegasse"), "street must be found at its {label}, got {names:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reverse_finds_ew_and_ns_side_arms_within_one_cell() {
    // 95 dense pieces on a main arm + 5 on an east-west side arm + 5 on a north-south side arm,
    // all within a single grid cell: 2D sub-cell bucketing preserves both side arms
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-rev-side-arms", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::country_langs("at"));
    let (lon0, lat0) = (16.41100f64, 48.17100f64);
    let pt = |x: f64, y: f64| ((x * 1e5).round() as i32, (y * 1e5).round() as i32);
    let add = |b: &mut Builder, ax: f64, ay: f64, bx: f64, by: f64, id: u64| {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Ugasse".into()],
            postcode: "1110".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: ax,
            lat: ay,
            importance: 0.2,
            osm_type: b'W',
            osm_id: id,
            lines: vec![vec![pt(ax, ay), pt(bx, by)]],
            ..Default::default()
        });
    };
    for s in 0..95u32 {
        let ax = lon0 + (s as f64) * 0.00001;
        add(&mut b, ax, lat0, ax + 0.00001, lat0, 1000 + s as u64);
    }
    // east-west side arm in same grid cell
    for s in 0..5u32 {
        let ax = lon0 + 0.0055 + (s as f64) * 0.00004;
        add(&mut b, ax, lat0, ax + 0.00004, lat0, 2000 + s as u64);
    }
    // north-south side arm at same longitude in same grid cell
    for s in 0..5u32 {
        let ay = lat0 + 0.0055 + (s as f64) * 0.00004;
        add(&mut b, lon0, ay, lon0, ay + 0.00004, 3000 + s as u64);
    }
    b.finish(&dir.join("at.idx"), "test").unwrap();
    let w = World::open(&dir).unwrap();
    let f = tachyon::world::Filter::parse(&[], &["street"]);
    for (lon, lat, label) in [(lon0 + 0.0056, lat0, "east-west arm"), (lon0, lat0 + 0.0056, "north-south arm")] {
        let hits = w.reverse_filtered(lon, lat, 5, 0.1, Some(&f));
        let names: Vec<String> =
            hits.iter().map(|h| w.shards[h.shard as usize].strs().string(w.shards[h.shard as usize].ent(h.ent).name)).collect();
        assert!(names.iter().any(|n| n == "Ugasse"), "{label} must keep lines of its own, got {names:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bbox_only_finds_common_street_without_center() {
    // issue #23: a very common word ("Hauptstrasse", exceeding CAP_BYTES) with only bbox and no
    // lat/lon must still find the local street inside the box instead of returning 0 hits
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-bbox-common", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("ch", text::country_langs("ch"));
    // Add 9,000 higher-importance "Hauptstrasse" streets elsewhere in Switzerland so the posting list
    // exceeds CAP_BYTES (16 KB) and the local low-importance street is far past the top-40 global cap.
    for i in 0..9000u32 {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Hauptstrasse".into()],
            city: format!("Ort{i}"),
            cc: "ch".into(),
            lon: 8.5 + (i % 100) as f64 * 0.002,
            lat: 47.3 + (i / 100) as f64 * 0.002,
            importance: 0.25,
            osm_type: b'W',
            osm_id: 10_000 + i as u64,
            ..Default::default()
        });
    }
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "secondary".into(),
        names: vec!["Hauptstrasse".into()],
        postcode: "2558".into(),
        city: "Aegerten".into(),
        cc: "ch".into(),
        lon: 7.29689,
        lat: 47.12459,
        importance: 0.05,
        osm_type: b'W',
        osm_id: 902308771,
        ..Default::default()
    });
    b.finish(&dir.join("ch.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let hits = w.search(&Query {
        q: "Hauptstrasse".into(),
        limit: 10,
        bbox: Some([7.29489, 47.12259, 7.29889, 47.12659]),
        typos: true,
        ..Default::default()
    });
    assert!(!hits.is_empty(), "bbox-only query for common street must find Aegerten Hauptstrasse");
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
    assert_eq!(j["features"][0]["properties"]["osm_id"], 902308771);
    assert_eq!(j["features"][0]["properties"]["city"], "Aegerten");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn in_search_filter_finds_lower_importance_pois_under_common_word() {
    // When a common word ("Wien") has hundreds of higher-importance entries, in-search filtering
    // must still find lower-importance matching POIs (e.g. osm_tag=amenity:cafe) instead of
    // truncating after taking top unfiltered hits.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-in-search-filter", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::country_langs("at"));
    for i in 0..300u32 {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Poi,
            key: "railway".into(),
            value: "station".into(),
            names: vec![format!("Wien Station {i}")],
            city: "Wien".into(),
            cc: "at".into(),
            lon: 16.37 + (i % 20) as f64 * 0.001,
            lat: 48.20 + (i / 20) as f64 * 0.001,
            importance: 0.5,
            osm_type: b'N',
            osm_id: 1000 + i as u64,
            atype: "house".into(),
            ..Default::default()
        });
    }
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "cafe".into(),
        names: vec!["Cafe Wien".into()],
        city: "Wien".into(),
        cc: "at".into(),
        lon: 16.3738,
        lat: 48.2082,
        importance: 0.05,
        osm_type: b'N',
        osm_id: 99999,
        atype: "house".into(),
        ..Default::default()
    });
    b.finish(&dir.join("at.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let flt = std::sync::Arc::new(tachyon::world::Filter::parse(&["amenity:cafe"], &[]));
    let hits = w.search(&Query { q: "Wien".into(), limit: 10, typos: true, filter: Some(flt.clone()), ..Default::default() });
    assert_eq!(hits.len(), 1);
    assert!(w.keeps(&flt, &hits[0]));
    assert_eq!(w.photon_json(&hits, "de"), w.photon_json_tree(&hits, "de"));
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
    assert_eq!(j["features"][0]["properties"]["name"], "Cafe Wien");
    assert_eq!(j["features"][0]["properties"]["osm_value"], "cafe");

    let _ = std::fs::remove_dir_all(&dir);
}

/// One country shard built from a delimited text table, opened as a world. The caller removes the
/// directory at its end, as the neighbouring tests do.
fn world_from_text(name: &str, table: &str, delimiter: Option<u8>, mapping: &HashMap<String, String>) -> (World, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::country_langs("at"));
    txt::read(table.as_bytes(), delimiter, mapping, "at", |p| b.add(&p)).unwrap();
    b.finish(&dir.join("at.idx"), "test").unwrap();
    (World::open(&dir).unwrap(), dir)
}

/// A small town as a TSV table: a city, a street, one of its houses and a POI.
const TOWN: &str = "name\tstreet\thousenumber\tpostcode\tcity\tdistrict\tlat\tlon\ttype\timportance\tkey\tvalue\n\
                    Wien\t\t\t1010\tWien\t\t48.20835\t16.37208\tcity\t0.6\tplace\tcity\n\
                    Mariahilfer Straße\t\t\t1060\tWien\tMariahilf\t48.1985\t16.3530\tstreet\t0.3\thighway\tpedestrian\n\
                    \tMariahilfer Straße\t120\t1060\tWien\tMariahilf\t48.1961\t16.3401\n\
                    Apotheke zum Löwen\tThaliastraße\t3\t1160\tWien\tOttakring\t48.2121\t16.3301\tpoi\t0.1\tamenity\tpharmacy\n";

#[test]
fn text_table_builds_places_streets_and_houses() {
    let (w, dir) = world_from_text("txt-town", TOWN, None, &HashMap::new());
    assert_eq!(first(&w, "Wien", WIEN), "Wien");
    assert_eq!(first(&w, "Mariahilfer Straße", WIEN), "Mariahilfer Straße Wien");
    assert_eq!(first(&w, "Mariahilfer Straße 120", WIEN), "Mariahilfer Straße 120 Wien");
    assert!(first(&w, "Apotheke", WIEN).starts_with("Apotheke zum Löwen"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_table_mapping_and_separator() {
    // Semicolon separated, the street column written in German. Without the mapping the column is
    // unknown, so the house number has no street and nothing is indexed.
    let table = "name;Straße;housenumber;lat;lon\n;Hauptstraße;7;48.2;16.3\n";
    let at = Some((16.3, 48.2));
    let (plain, plain_dir) = world_from_text("txt-map-plain", table, Some(b';'), &HashMap::new());
    assert_eq!(first(&plain, "Hauptstraße 7", at), "");
    let _ = std::fs::remove_dir_all(&plain_dir);

    let mapping: HashMap<String, String> = [("Straße".to_string(), "street".to_string())].into_iter().collect();
    let (mapped, mapped_dir) = world_from_text("txt-map-mapped", table, Some(b';'), &mapping);
    assert_eq!(first(&mapped, "Hauptstraße 7", at), "Hauptstraße 7");
    let _ = std::fs::remove_dir_all(&mapped_dir);
}

#[test]
fn reverse_layer_address_returns_all_house_numbers_without_pois_or_keep_cap() {
    // issue #24: /reverse?layer=address returns every house number within radius (no keep=5 cap,
    // no 3 km street-centroid guard), excludes POIs/streets, and leaves layer=house unchanged.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-rev-address", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::country_langs("at"));
    let (lon0, lat0) = (16.41362f64, 48.17258f64);
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Grillgasse".into()],
        postcode: "1110".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: lon0,
        lat: lat0,
        importance: 0.2,
        osm_type: b'W',
        osm_id: 100,
        ..Default::default()
    });
    // 20 house numbers within ~60 m on the same street
    for n in 1..=20u32 {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::House,
            key: "place".into(),
            value: "house".into(),
            housenumber: n.to_string(),
            street: "Grillgasse".into(),
            postcode: "1110".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: lon0 + (n as f64) * 0.00003,
            lat: lat0,
            osm_type: b'N',
            osm_id: 1000 + n as u64,
            ..Default::default()
        });
    }
    // Named POI right at the query point (has address, type=house in Photon)
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "cafe".into(),
        names: vec!["Cafe Grillgasse".into()],
        street: "Grillgasse".into(),
        housenumber: "1".into(),
        postcode: "1110".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: lon0,
        lat: lat0,
        importance: 0.1,
        osm_type: b'N',
        osm_id: 9999,
        atype: "house".into(),
        ..Default::default()
    });
    // A long street whose stored centroid is >4 km away, with a house right next to (lon0, lat0)
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "primary".into(),
        names: vec!["Simmeringer Hauptstraße".into()],
        postcode: "1110".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: lon0 + 0.06,
        lat: lat0,
        importance: 0.3,
        osm_type: b'W',
        osm_id: 200,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        housenumber: "200".into(),
        street: "Simmeringer Hauptstraße".into(),
        postcode: "1110".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: lon0 + 0.00010,
        lat: lat0 + 0.00005,
        osm_type: b'W',
        osm_id: 2200,
        ..Default::default()
    });
    b.finish(&dir.join("at.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let f_addr = tachyon::world::Filter::parse(&[], &["address"]);
    assert!(f_addr.addresses_only());
    assert!(f_addr.allows_house_number());

    let hits = w.reverse_filtered(lon0, lat0, 500, 0.15, Some(&f_addr));
    assert_eq!(hits.len(), 21, "expected all 20 Grillgasse houses + 1 far-centroid street house, got {}", hits.len());
    // Sorted by distance ascending, zero POIs, zero streets, every hit passes keeps()
    for pair in hits.windows(2) {
        assert!(pair[0].score <= pair[1].score, "not sorted: {} > {}", pair[0].score, pair[1].score);
    }
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
    for feat in j["features"].as_array().unwrap() {
        let p = &feat["properties"];
        assert_eq!(p["osm_key"], "place");
        assert_eq!(p["osm_value"], "house");
        assert_eq!(p["type"], "house");
        assert!(p.get("name").is_none(), "POI must not appear in layer=address: {p}");
        assert!(p["housenumber"].is_string());
    }
    assert!(hits.iter().all(|h| w.keeps(&f_addr, h)));

    // Existing layer=house still includes the POI and keeps the keep=5 per-street cap unchanged
    let f_house = tachyon::world::Filter::parse(&[], &["house"]);
    let house_hits = w.reverse_filtered(lon0, lat0, 50, 0.15, Some(&f_house));
    let jh: serde_json::Value = serde_json::from_str(&w.photon_json(&house_hits, "de")).unwrap();
    let feats = jh["features"].as_array().unwrap();
    assert!(feats.iter().any(|f| f["properties"]["name"] == "Cafe Grillgasse"));
    let grill_nums = feats.iter().filter(|f| f["properties"]["name"].is_null() && f["properties"]["street"] == "Grillgasse").count();
    assert_eq!(grill_nums, 5, "layer=house must keep existing 5-per-street cap");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn house_number_hits_preserve_osm_type_and_osm_id() {
    // issue #25: house-number hits from both /api and /reverse must preserve osm_type and osm_id
    // (including N/W/R, negative deltas, register merge, and byte-identical photon_json output).
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-house-osm-id", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("hu", text::country_langs("hu"));
    // Register street with two houses (no OSM IDs): house 10 also exists in OSM, house 12 is register-only
    b.add_register_street(tachyon::build::RegisterStreet {
        names: vec!["Andrássy út".into()],
        postcode: "1062".into(),
        city: "Budapest".into(),
        district: "".into(),
        cc: "hu".into(),
        numbers: vec![("10".into(), 19.0600, 47.5030), ("12".into(), 19.0605, 47.5032)],
    });
    // OSM houses of types N, W, R (including a POI sharing house 60 before the dedicated Kind::House)
    for (kind, hn, ot, oid, lon, lat) in [
        (tachyon::build::Kind::House, "10", b'N', 5_000_000_123u64, 19.0600, 47.5030),
        (tachyon::build::Kind::House, "20", b'W', 100_000_500u64, 19.0610, 47.5035),
        (tachyon::build::Kind::House, "22", b'W', 100_000_495u64, 19.0612, 47.5036), // negative delta
        (tachyon::build::Kind::Poi, "60", b'N', 9_999_999u64, 19.0650, 47.5060),
        (tachyon::build::Kind::House, "60", b'R', 2_203_495u64, 19.0651, 47.5061),
    ] {
        let names = if kind == tachyon::build::Kind::Poi { vec!["Terror Haza".into()] } else { vec![] };
        b.add(&tachyon::build::Place {
            kind,
            key: if kind == tachyon::build::Kind::Poi { "tourism".into() } else { "place".into() },
            value: if kind == tachyon::build::Kind::Poi { "museum".into() } else { "house".into() },
            names,
            housenumber: hn.into(),
            street: "Andrássy út".into(),
            postcode: "1062".into(),
            city: "Budapest".into(),
            cc: "hu".into(),
            lon,
            lat,
            osm_type: ot,
            osm_id: oid,
            ..Default::default()
        });
    }
    b.finish(&dir.join("hu.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    // Forward search: Andrássy út 60 -> R 2203495 (dedicated Kind::House wins over POI)
    let hits60 = w.search(&Query { q: "andrassy ut 60".into(), limit: 5, typos: true, ..Default::default() });
    assert_eq!(w.photon_json(&hits60, "en"), w.photon_json_tree(&hits60, "en"));
    let j60: serde_json::Value = serde_json::from_str(&w.photon_json(&hits60, "en")).unwrap();
    let p60 = &j60["features"][0]["properties"];
    assert_eq!(p60["housenumber"], "60");
    assert_eq!(p60["osm_type"], "R");
    assert_eq!(p60["osm_id"], 2_203_495);

    // Reverse search (layer=address) returns all 5 house numbers with exact osm_type/osm_id
    let f_addr = tachyon::world::Filter::parse(&[], &["address"]);
    let rhits = w.reverse_filtered(19.0610, 47.5035, 50, 1.0, Some(&f_addr));
    assert_eq!(w.photon_json(&rhits, "en"), w.photon_json_tree(&rhits, "en"));
    let jr: serde_json::Value = serde_json::from_str(&w.photon_json(&rhits, "en")).unwrap();
    let by_hn: HashMap<String, (Option<String>, Option<u64>)> = jr["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let p = &f["properties"];
            (
                p["housenumber"].as_str().unwrap().to_string(),
                (p.get("osm_type").and_then(|v| v.as_str()).map(str::to_string), p.get("osm_id").and_then(|v| v.as_u64())),
            )
        })
        .collect();
    assert_eq!(by_hn.get("10"), Some(&(Some("N".into()), Some(5_000_000_123))));
    assert_eq!(by_hn.get("12"), Some(&(None, None))); // register-only omits osm_id/osm_type
    assert_eq!(by_hn.get("20"), Some(&(Some("W".into()), Some(100_000_500))));
    assert_eq!(by_hn.get("22"), Some(&(Some("W".into()), Some(100_000_495))));
    assert_eq!(by_hn.get("60"), Some(&(Some("R".into()), Some(2_203_495))));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn postcode_with_locality_and_lettered_postcodes_match() {
    // issue #28: "9490 Vaduz" with osm_tag=place:postcode must find the 9490 postcode feature in Vaduz.
    // issue #29.2: lettered postcodes ("1012 AB", "SW1A 1AA") route straight to nl / gb without lat/lon.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-pc-locality", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Liechtenstein shard
    {
        let mut b = Builder::new("li", text::country_langs("li"));
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Place,
            key: "place".into(),
            value: "town".into(),
            names: vec!["Vaduz".into()],
            postcode: "9490".into(),
            cc: "li".into(),
            lon: 9.5215,
            lat: 47.1410,
            importance: 0.5,
            atype: "city".into(),
            ..Default::default()
        });
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Poi,
            key: "place".into(),
            value: "postcode".into(),
            names: vec!["9490".into()],
            postcode: "9490".into(),
            city: "Vaduz".into(),
            cc: "li".into(),
            lon: 9.5215,
            lat: 47.1410,
            importance: 0.25,
            atype: "other".into(),
            ..Default::default()
        });
        b.finish(&dir.join("li.idx"), "test").unwrap();
    }
    // Netherlands shard
    {
        let mut b = Builder::new("nl", text::country_langs("nl"));
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Poi,
            key: "place".into(),
            value: "postcode".into(),
            names: vec!["1012 AB".into()],
            postcode: "1012 AB".into(),
            city: "Amsterdam".into(),
            cc: "nl".into(),
            lon: 4.895,
            lat: 52.375,
            importance: 0.25,
            atype: "other".into(),
            ..Default::default()
        });
        b.finish(&dir.join("nl.idx"), "test").unwrap();
    }
    // Great Britain shard
    {
        let mut b = Builder::new("gb", text::country_langs("gb"));
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Poi,
            key: "place".into(),
            value: "postcode".into(),
            names: vec!["SW1A 1AA".into()],
            postcode: "SW1A 1AA".into(),
            city: "London".into(),
            cc: "gb".into(),
            lon: -0.1419,
            lat: 51.5014,
            importance: 0.25,
            atype: "other".into(),
            ..Default::default()
        });
        b.finish(&dir.join("gb.idx"), "test").unwrap();
    }
    // Minimal world shard knowing Vaduz -> li
    {
        let mut b = Builder::new("world", 0);
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Place,
            key: "place".into(),
            value: "town".into(),
            names: vec!["Vaduz".into()],
            cc: "li".into(),
            lon: 9.5215,
            lat: 47.1410,
            importance: 0.5,
            atype: "city".into(),
            ..Default::default()
        });
        b.finish(&dir.join("world.idx"), "test").unwrap();
    }

    let w = World::open(&dir).unwrap();
    let flt = std::sync::Arc::new(tachyon::world::Filter::parse(&["place:postcode"], &[]));
    let hits = w.search(&Query { q: "9490 Vaduz".into(), limit: 5, typos: true, filter: Some(flt), ..Default::default() });
    assert_eq!(hits.len(), 1);
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
    assert_eq!(j["features"][0]["properties"]["name"], "9490");
    assert_eq!(j["features"][0]["properties"]["city"], "Vaduz");

    let (nl_hits, nl_asked) = w.search_traced(&Query { q: "1012 AB".into(), limit: 5, typos: true, ..Default::default() });
    assert!(nl_asked.iter().any(|&i| w.shards[i].meta.cc == "nl"));
    let jnl: serde_json::Value = serde_json::from_str(&w.photon_json(&nl_hits, "en")).unwrap();
    assert_eq!(jnl["features"][0]["properties"]["name"], "1012 AB");
    assert_eq!(jnl["features"][0]["properties"]["city"], "Amsterdam");

    let (gb_hits, gb_asked) = w.search_traced(&Query { q: "SW1A 1AA".into(), limit: 5, typos: true, ..Default::default() });
    assert!(gb_asked.iter().any(|&i| w.shards[i].meta.cc == "gb"));
    let jgb: serde_json::Value = serde_json::from_str(&w.photon_json(&gb_hits, "en")).unwrap();
    assert_eq!(jgb["features"][0]["properties"]["name"], "SW1A 1AA");
    assert_eq!(jgb["features"][0]["properties"]["city"], "London");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn landmarks_translated_names_and_exact_names_beat_replicas_and_category_hits() {
    // issue #29: (1) world.idx POIs route to their country and score translated full names on par with local names,
    // (2) typos on alternate names keep coverage ("Lisbn" -> Lisbon), and
    // (3) exact full names ("Central Park", "Temple Bar", "Baker Street") beat category/bus-stop coincidences.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-world-routing", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let eiffel_fr = tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "man_made".into(),
        value: "tower".into(),
        names: vec!["Tour Eiffel".into(), "Eiffel Tower".into()],
        name_en: "Eiffel Tower".into(),
        city: "Paris".into(),
        cc: "fr".into(),
        lon: 2.2945,
        lat: 48.8584,
        importance: 0.72,
        osm_type: b'W',
        osm_id: 5013364,
        atype: "house".into(),
        ..Default::default()
    };
    let eiffel_us = tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "tourism".into(),
        value: "attraction".into(),
        names: vec!["Eiffel Tower".into()],
        city: "Paris".into(),
        cc: "us".into(),
        lon: -95.524,
        lat: 33.639,
        importance: 0.15,
        osm_type: b'N',
        osm_id: 999,
        atype: "house".into(),
        ..Default::default()
    };
    let lisboa = tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "city".into(),
        names: vec!["Lisboa".into(), "Lisbon".into()],
        name_en: "Lisbon".into(),
        cc: "pt".into(),
        lon: -9.139,
        lat: 38.722,
        importance: 0.78,
        osm_type: b'R',
        osm_id: 5400890,
        atype: "city".into(),
        ..Default::default()
    };
    let lison = tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "village".into(),
        names: vec!["Lison".into()],
        cc: "fr".into(),
        lon: -1.038,
        lat: 49.241,
        importance: 0.25,
        osm_type: b'R',
        osm_id: 1111,
        atype: "city".into(),
        ..Default::default()
    };
    let temple_bar = tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "quarter".into(),
        names: vec!["Temple Bar".into()],
        city: "Dublin".into(),
        cc: "ie".into(),
        lon: -6.264,
        lat: 53.345,
        importance: 0.45,
        atype: "locality".into(),
        ..Default::default()
    };
    let fr_bar = tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "bar".into(),
        names: vec!["Bar des Negociants".into()],
        city: "Beaurepaire".into(),
        district: "Le Temple".into(),
        cc: "fr".into(),
        lon: 5.05,
        lat: 45.34,
        importance: 0.1,
        atype: "house".into(),
        ..Default::default()
    };
    let baker_st = tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "trunk".into(),
        names: vec!["Baker Street".into()],
        city: "London".into(),
        cc: "gb".into(),
        lon: -0.157,
        lat: 51.522,
        importance: 0.4,
        atype: "street".into(),
        ..Default::default()
    };
    let bus_stop = tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "highway".into(),
        value: "bus_stop".into(),
        names: vec!["Stanford Road".into()],
        street: "Baker Street".into(),
        locality: "Baker Street".into(),
        city: "Orsett".into(),
        cc: "gb".into(),
        lon: 0.356,
        lat: 51.500,
        importance: 0.05,
        atype: "house".into(),
        ..Default::default()
    };

    // world, fr, us, pt, ie, gb
    {
        let mut b = Builder::new("world", 0);
        for p in [&eiffel_fr, &lisboa, &lison, &temple_bar] {
            b.add(p);
        }
        b.finish(&dir.join("world.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("fr", text::country_langs("fr"));
        b.add(&eiffel_fr);
        b.add(&lison);
        b.add(&fr_bar);
        b.finish(&dir.join("fr.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("us", text::country_langs("us"));
        b.add(&eiffel_us);
        b.finish(&dir.join("us.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("pt", text::country_langs("pt"));
        b.add(&lisboa);
        b.finish(&dir.join("pt.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("ie", text::country_langs("ie"));
        b.add(&temple_bar);
        b.finish(&dir.join("ie.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("gb", text::country_langs("gb"));
        b.add(&baker_st);
        b.add(&bus_stop);
        b.finish(&dir.join("gb.idx"), "test").unwrap();
    }

    let w = World::open(&dir).unwrap();
    let top_cc_name = |q: &str| -> (String, String) {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "en")).unwrap();
        let p = &j["features"][0]["properties"];
        (p["countrycode"].as_str().unwrap_or("").to_string(), p["name"].as_str().unwrap_or("").to_string())
    };
    assert_eq!(top_cc_name("Eiffel Tower"), ("FR".into(), "Eiffel Tower".into()));
    assert_eq!(top_cc_name("Eiffel Tower Paris"), ("FR".into(), "Eiffel Tower".into()));
    assert_eq!(top_cc_name("Lisbn"), ("PT".into(), "Lisbon".into()));
    assert_eq!(top_cc_name("Temple Bar"), ("IE".into(), "Temple Bar".into()));
    assert_eq!(top_cc_name("Baker Street"), ("GB".into(), "Baker Street".into()));

    let _ = std::fs::remove_dir_all(&dir);
}

/// A world hit whose country shard was not asked still gets the country copy's street and house number.
#[test]
fn world_shard_hit_takes_country_copy_from_unasked_shard() {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-world-unasked", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let keleti = tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "railway".into(),
        value: "station".into(),
        names: vec!["Keleti pályaudvar".into()],
        street: "Kerepesi út".into(),
        housenumber: "2-4".into(),
        postcode: "1087".into(),
        city: "Budapest".into(),
        cc: "hu".into(),
        lon: 19.0838,
        lat: 47.5003,
        importance: 0.5,
        osm_type: b'R',
        osm_id: 9906133,
        atype: "house".into(),
        ..Default::default()
    };
    let wien = tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "city".into(),
        names: vec!["Wien".into()],
        cc: "at".into(),
        lon: 16.3725,
        lat: 48.2083,
        importance: 0.8,
        osm_type: b'R',
        osm_id: 109166,
        atype: "city".into(),
        ..Default::default()
    };
    {
        // as `build --world` does
        let mut b = Builder::new("world", 0);
        for p in [&keleti, &wien] {
            let mut q = p.clone();
            q.street.clear();
            q.housenumber.clear();
            b.add(&q);
        }
        b.finish(&dir.join("world.idx"), "test").unwrap();
    }
    for (cc, p) in [("hu", &keleti), ("at", &wien)] {
        let mut b = Builder::new(cc, text::country_langs(cc));
        b.add(p);
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    }
    let w = World::open(&dir).unwrap();
    // one word from a zoomed-in Vienna: only world and at are asked
    let q = Query { q: "Keleti".into(), limit: 1, typos: true, lon: Some(16.37), lat: Some(48.21), zoom: Some(14.0), ..Default::default() };
    let (hits, asked) = w.search_traced(&q);
    assert!(asked.iter().all(|&i| w.shards[i].meta.cc != "hu"), "hu must not be asked");
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "en")).unwrap();
    let p = &j["features"][0]["properties"];
    assert_eq!(p["osm_id"], 9906133);
    assert_eq!(p["street"], "Kerepesi út", "{p}");
    assert_eq!(p["housenumber"], "2-4", "{p}");

    let _ = std::fs::remove_dir_all(&dir);
}

fn describe(ev: dump::Event) -> String {
    match ev {
        dump::Event::Header(d) => format!("header {d}"),
        dump::Event::Countries(c) => format!("countries {c:?}"),
        dump::Event::Place(p) => format!("{p:?}"),
    }
}

#[test]
fn reads_a_dump_of_many_zstd_frames_like_a_stream() {
    let mut want = Vec::new();
    dump::read(DUMP.as_bytes(), 1, |ev| want.push(describe(ev))).unwrap();
    // frames far smaller than a line, as pzstd writes them (each after a skippable frame), so lines cross many
    for size in [7, 64, 1000, DUMP.len()] {
        let mut z = Vec::new();
        for part in DUMP.as_bytes().chunks(size) {
            z.extend_from_slice(&0x184D_2A50u32.to_le_bytes());
            z.extend_from_slice(&4u32.to_le_bytes());
            z.extend_from_slice(&0u32.to_le_bytes());
            z.extend(zstd::bulk::compress(part, 3).unwrap());
        }
        assert!(dump::is_multi_frame(&z));
        for threads in [1, 3] {
            let mut got = Vec::new();
            let (lines, bad) = dump::read_frames(&z, threads, |evs| evs, |evs| got.extend(evs.into_iter().map(describe))).unwrap();
            assert_eq!((lines, bad), (DUMP.lines().count() as u64, 0), "frames of {size} bytes, {threads} threads");
            assert_eq!(got, want, "frames of {size} bytes, {threads} threads");
        }
    }
}

/// A pzstd-style file: each frame after a skippable frame.
fn frames_of(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut z = Vec::new();
    for part in parts {
        z.extend_from_slice(&0x184D_2A50u32.to_le_bytes());
        z.extend_from_slice(&4u32.to_le_bytes());
        z.extend_from_slice(&0u32.to_le_bytes());
        z.extend(zstd::bulk::compress(part, 3).unwrap());
    }
    z
}

#[test]
fn a_frame_that_expands_too_far_is_an_error_not_a_whole_allocation() {
    // 65 MB of one byte compress to a few kilobytes
    let z = frames_of(&[DUMP.as_bytes().to_vec(), vec![b'x'; 65 << 20]]);
    assert!(z.len() < 1 << 20);
    for threads in [1, 3] {
        let err = dump::read_frames(&z, threads, |evs| evs, |_| {}).unwrap_err();
        assert!(err.to_string().contains("more than 64 MB"), "{err}");
    }
}

#[test]
fn a_line_without_end_across_frames_is_an_error() {
    let parts: Vec<Vec<u8>> = (0..70).map(|_| vec![b'x'; 1 << 20]).collect();
    let err = dump::read_frames(&frames_of(&parts), 3, |evs| evs, |_| {}).unwrap_err();
    assert!(err.to_string().contains("longer than 64 MB"), "{err}");
}

#[test]
fn a_failed_frame_ends_the_build_even_with_one_reading_thread() {
    // the bad frame first, then enough frames to fill the queue behind it
    let mut parts = vec![vec![b'x'; 65 << 20]];
    parts.extend((0..40).map(|_| DUMP.as_bytes().to_vec()));
    let z = frames_of(&parts);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(dump::read_frames(&z, 1, |evs| evs, |_| {}).map(|_| ()));
    });
    let res = rx.recv_timeout(std::time::Duration::from_secs(60)).expect("the build hung");
    assert!(res.unwrap_err().to_string().contains("more than 64 MB"));
}

/// Numbering on the reading threads (`number_batch`, then `add_local`) builds the same shard, byte for byte, as
/// adding the places one at a time, wherever the batches are cut.
#[test]
fn numbering_in_batches_builds_the_same_shard_as_adding_places() {
    use tachyon::build::{number_batch, Kind, Place, RegisterStreet};
    let mut places: Vec<Place> = Vec::new();
    dump::read(DUMP.as_bytes(), 1, |ev| {
        if let dump::Event::Place(p) = ev {
            if p.cc == "at" {
                places.push(p);
            }
        }
    })
    .unwrap();
    // translated town names to vote on (one dissenting), a street that is not a highway (numbered by the builder,
    // not in the batch) and a house on it
    for (i, p) in places.iter_mut().enumerate() {
        if p.city == "Wien" {
            p.adm_langs.push((0, 0, if i == 3 { "Viena".into() } else { "Vienna".into() }));
        }
    }
    let at = |p: &mut Place| {
        p.cc = "at".into();
        p.city = "Wien".into();
        p.state = "Wien".into();
        p.district = "Leopoldstadt".into();
        p.postcode = "1020".into();
        (p.lon, p.lat) = (16.3910, 48.2190);
    };
    let mut platform = Place {
        kind: Kind::Street,
        key: "railway".into(),
        value: "platform".into(),
        names: vec!["Bahnsteig 1".into()],
        ..Default::default()
    };
    at(&mut platform);
    let mut house = Place {
        kind: Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Bahnsteig 1".into(),
        housenumber: "2".into(),
        ..Default::default()
    };
    at(&mut house);
    places.insert(4, platform);
    places.insert(6, house);
    let register = || RegisterStreet {
        names: vec!["Mariahilfer Straße".into()],
        postcode: "1060".into(),
        city: "Wien".into(),
        district: "Mariahilf".into(),
        cc: "at".into(),
        numbers: vec![("120".into(), 16.3401, 48.1961), ("1".into(), 16.3500, 48.2000)],
    };
    let langs = text::country_langs("at");
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-batches", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let shard = |name: &str, fill: &dyn Fn(&mut Builder)| -> Vec<u8> {
        let mut b = Builder::new("at", langs);
        b.add_register_street(register());
        fill(&mut b);
        let file = dir.join(format!("{name}.idx"));
        b.finish(&file, "test").unwrap();
        std::fs::read(&file).unwrap()
    };
    let one_by_one = shard("one", &|b| places.iter().for_each(|p| b.add(p)));
    for size in [1, 2, 3, 7, places.len()] {
        let batched = shard(&format!("batch{size}"), &|b| {
            for chunk in places.chunks(size) {
                b.add_local(&mut number_batch(langs, chunk.to_vec()));
            }
        });
        assert!(batched == one_by_one, "batches of {size} build another shard");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--dump` on a named pipe is read as a stream (it cannot be mapped), zstd included.
#[cfg(unix)]
#[test]
fn builds_from_a_named_pipe_like_from_a_file() {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-fifo", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let z = zstd::encode_all(DUMP.as_bytes(), 3).unwrap();
    let file = dir.join("dump.jsonl.zst");
    std::fs::write(&file, &z).unwrap();
    let fifo = dir.join("dump.fifo");
    assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
    let writer = {
        let fifo = fifo.clone();
        std::thread::spawn(move || std::fs::write(fifo, z).unwrap())
    };
    let build = |input: &std::path::Path, out: &str| {
        let st = std::process::Command::new(env!("CARGO_BIN_EXE_tachyon"))
            .args(["build", "--dump"])
            .arg(input)
            .args(["--out"])
            .arg(dir.join(out))
            .args(["--threads", "2", "--stamp", "2026-01-01"])
            .output()
            .unwrap();
        assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stderr));
        std::fs::read(dir.join(out).join("at.idx")).unwrap()
    };
    let from_pipe = build(&fifo, "pipe");
    writer.join().unwrap();
    assert!(from_pipe == build(&file, "file"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dedup_keeps_nearby_street_and_locality_with_same_name() {
    // issue #30: a street ("Len", highway=residential) and a locality ("Len", place=locality) 152 m apart
    // are distinct feature kinds and must both remain in unfiltered results while same-kind duplicates collapse.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-dedup-kind", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("ch", text::country_langs("ch"));
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Len".into()],
        city: "Arosa".into(),
        cc: "ch".into(),
        lon: 9.72093,
        lat: 46.82396,
        importance: 0.1,
        osm_type: b'W',
        osm_id: 1001,
        atype: "street".into(),
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "locality".into(),
        names: vec!["Len".into()],
        city: "Arosa".into(),
        cc: "ch".into(),
        lon: 9.72271,
        lat: 46.82333,
        importance: 0.08,
        osm_type: b'N',
        osm_id: 7471421788,
        atype: "locality".into(),
        ..Default::default()
    });
    // Same-kind duplicate within 400 m (second station platform) must still collapse
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "railway".into(),
        value: "station".into(),
        names: vec!["Len".into()],
        city: "Arosa".into(),
        cc: "ch".into(),
        lon: 9.72100,
        lat: 46.82400,
        importance: 0.12,
        osm_type: b'N',
        osm_id: 2001,
        atype: "house".into(),
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "railway".into(),
        value: "platform".into(),
        names: vec!["Len".into()],
        city: "Arosa".into(),
        cc: "ch".into(),
        lon: 9.72105,
        lat: 46.82402,
        importance: 0.05,
        osm_type: b'N',
        osm_id: 2002,
        atype: "house".into(),
        ..Default::default()
    });
    b.finish(&dir.join("ch.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let hits = w.search(&Query { q: "Len".into(), limit: 10, typos: true, ..Default::default() });
    let j: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
    let feats = j["features"].as_array().unwrap();
    let ids: Vec<u64> = feats.iter().filter_map(|f| f["properties"]["osm_id"].as_u64()).collect();
    assert!(ids.contains(&1001), "street must be present: {ids:?}");
    assert!(ids.contains(&7471421788), "locality must not be suppressed by street: {ids:?}");
    assert!(ids.contains(&2001), "station POI must be present: {ids:?}");
    assert!(!ids.contains(&2002), "same-kind nearby platform duplicate must still collapse: {ids:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn adm_words_compaction_preserves_search_and_determinism() {
    // Build a shard with many distinct adm tuples sharing a state name ("Testland") whose AdmMem bytes
    // stay under/over pruning, verifying deterministic byte-reproducible output and intact city/state search.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-adm-compact", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let build_one = |out: &std::path::Path| {
        let mut b = Builder::new("de", text::country_langs("de"));
        for i in 0..40u32 {
            let city = format!("Stadt{i:02}");
            b.add(&tachyon::build::Place {
                kind: tachyon::build::Kind::Street,
                key: "highway".into(),
                value: "residential".into(),
                names: vec![format!("Musterstraße {i}")],
                city,
                state: "Testland".into(),
                cc: "de".into(),
                lon: 10.0 + i as f64 * 0.01,
                lat: 50.0 + i as f64 * 0.01,
                importance: 0.2,
                osm_type: b'W',
                osm_id: 50_000 + i as u64,
                ..Default::default()
            });
        }
        b.finish(out, "test").unwrap();
    };
    let p1 = dir.join("de1.idx");
    let p2 = dir.join("de2.idx");
    build_one(&p1);
    build_one(&p2);
    assert_eq!(std::fs::read(&p1).unwrap(), std::fs::read(&p2).unwrap(), "compacted AdmWords build must be byte-identical");

    let s = tachyon::format::Shard::open(&p1).unwrap();
    let hits = tachyon::search::search(&s, 0, &Query { q: "Musterstraße 12 Testland".into(), limit: 5, typos: true, ..Default::default() });
    assert!(!hits.is_empty(), "query combining street and state must match after AdmWords compaction");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn street_kind_equivalence_and_no_foreign_street_houses() {
    // Issues #34 and #35:
    // - "Mela-Köhler-Gasse 5, 1220 Wien" must rank "Mela-Köhler-Straße" first (street-kind swap), not
    //   hand out house 5 from "Mela-Spira-Gasse" or "Köhlergasse".
    // - "Wildgartenweg 7, Wien" must rank "Wildgartenallee 7" first and never hand out house 7 from
    //   "Hainbuchenweg" (which only shares locality "Wildgarten" in adm and generic suffix "weg").
    // - An unknown street ("Mela-Unbekannt-Gasse 5, 1220 Wien") must not hand out houses of other streets.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-street-kind", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::country_langs("at"));
    // Issue #34 streets in 1220 Wien
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "living_street".into(),
        names: vec!["Mela-Köhler-Straße".into()],
        postcode: "1220".into(),
        city: "Wien".into(),
        district: "Donaustadt".into(),
        cc: "at".into(),
        lon: 16.50951,
        lat: 48.22783,
        importance: 0.1,
        osm_type: b'W',
        osm_id: 285181108,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Mela-Spira-Gasse".into()],
        postcode: "1220".into(),
        city: "Wien".into(),
        district: "Donaustadt".into(),
        cc: "at".into(),
        lon: 16.51000,
        lat: 48.22800,
        importance: 0.1,
        osm_type: b'W',
        osm_id: 285181109,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Mela-Spira-Gasse".into(),
        housenumber: "5".into(),
        postcode: "1220".into(),
        city: "Wien".into(),
        district: "Donaustadt".into(),
        cc: "at".into(),
        lon: 16.51001,
        lat: 48.22801,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Köhlergasse".into()],
        postcode: "1180".into(),
        city: "Wien".into(),
        district: "Währing".into(),
        cc: "at".into(),
        lon: 16.33314,
        lat: 48.22911,
        importance: 0.1,
        osm_type: b'W',
        osm_id: 285181110,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Köhlergasse".into(),
        housenumber: "5".into(),
        postcode: "1180".into(),
        city: "Wien".into(),
        district: "Währing".into(),
        cc: "at".into(),
        lon: 16.33315,
        lat: 48.22912,
        ..Default::default()
    });
    // Issue #35 streets in 1120 Wien, locality "Wildgarten"
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "service".into(),
        names: vec!["Wildgartenallee".into()],
        postcode: "1120".into(),
        city: "Wien".into(),
        district: "Meidling".into(),
        locality: "Wildgarten".into(),
        cc: "at".into(),
        lon: 16.2980,
        lat: 48.1580,
        importance: 0.1,
        osm_type: b'W',
        osm_id: 3001,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Wildgartenallee".into(),
        housenumber: "7".into(),
        postcode: "1120".into(),
        city: "Wien".into(),
        district: "Meidling".into(),
        locality: "Wildgarten".into(),
        cc: "at".into(),
        lon: 16.2981,
        lat: 48.1581,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "service".into(),
        names: vec!["Hainbuchenweg".into()],
        postcode: "1120".into(),
        city: "Wien".into(),
        district: "Meidling".into(),
        locality: "Wildgarten".into(),
        cc: "at".into(),
        lon: 16.29755,
        lat: 48.15777,
        importance: 0.1,
        osm_type: b'W',
        osm_id: 3002,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Hainbuchenweg".into(),
        housenumber: "7".into(),
        postcode: "1120".into(),
        city: "Wien".into(),
        district: "Meidling".into(),
        locality: "Wildgarten".into(),
        cc: "at".into(),
        lon: 16.29756,
        lat: 48.15778,
        ..Default::default()
    });
    b.finish(&dir.join("at.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    // #34: Mela-Köhler-Gasse 5, 1220 Wien -> Mela-Köhler-Straße first, no fake houses
    let hits = w.search(&Query {
        q: "Mela-Köhler-Gasse 5, 1220 Wien".into(),
        lon: Some(16.40),
        lat: Some(48.19),
        limit: 5,
        typos: true,
        ..Default::default()
    });
    assert!(!hits.is_empty());
    let s = &w.shards[0];
    assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some("Mela-Köhler-Straße"));
    assert_eq!(hits[0].num, tachyon::format::NONE);
    assert!(hits.iter().all(|h| h.num == tachyon::format::NONE), "unrelated streets must not hand out house 5");

    // #35: Wildgartenweg 7, Wien -> Wildgartenallee 7 first, Hainbuchenweg must not hand out house 7
    let hits = w.search(&Query {
        q: "Wildgartenweg 7, Wien".into(),
        lon: Some(16.2986),
        lat: Some(48.1582),
        limit: 5,
        typos: true,
        ..Default::default()
    });
    assert!(!hits.is_empty());
    assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some("Wildgartenallee"));
    assert_ne!(hits[0].num, tachyon::format::NONE);
    assert!(
        !hits.iter().any(|h| s.str(s.ent(h.ent).name).as_deref() == Some("Hainbuchenweg") && h.num != tachyon::format::NONE),
        "Hainbuchenweg must not hand out house 7 for Wildgartenweg 7"
    );

    // #35: unknown street name must never return houses of other streets
    let hits = w.search(&Query {
        q: "Mela-Unbekannt-Gasse 5, 1220 Wien".into(),
        lon: Some(16.40),
        lat: Some(48.19),
        limit: 5,
        typos: true,
        ..Default::default()
    });
    assert!(hits.iter().all(|h| h.num == tachyon::format::NONE), "unknown street must not return type=house hits");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nl_postcode_in_full_address_matches_exact_house() {
    // Issue #36: "Croeselaan 18 3521 CB Utrecht Nederland" must parse "3521 CB" as a Dutch postcode,
    // not a stray text word "cb", matching Croeselaan 18 (3521 CB) ahead of prominent POIs in other
    // Utrecht postcode districts (Domkerk, 3512 JC).
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-nl-pc", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("nl", text::country_langs("nl"));
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "place_of_worship".into(),
        names: vec!["Domkerk".into(), "Dom Church Utrecht".into()],
        postcode: "3512 JC".into(),
        city: "Utrecht".into(),
        district: "Binnenstad".into(),
        state: "Utrecht".into(),
        cc: "nl".into(),
        lon: 5.12245,
        lat: 52.09086,
        importance: 0.75,
        osm_type: b'W',
        osm_id: 1159618262,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "tertiary".into(),
        names: vec!["Croeselaan".into()],
        postcode: "3521 BL".into(),
        city: "Utrecht".into(),
        district: "Binnenstad".into(),
        state: "Utrecht".into(),
        cc: "nl".into(),
        lon: 5.10797,
        lat: 52.08537,
        importance: 0.1,
        osm_type: b'W',
        osm_id: 1019660128,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Croeselaan".into(),
        housenumber: "18".into(),
        postcode: "3521 CB".into(),
        city: "Utrecht".into(),
        district: "Binnenstad".into(),
        state: "Utrecht".into(),
        cc: "nl".into(),
        lon: 5.10893,
        lat: 52.08591,
        ..Default::default()
    });
    b.finish(&dir.join("nl.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let hits = w.search(&Query { q: "Croeselaan 18 3521 CB Utrecht Nederland".into(), limit: 1, typos: true, ..Default::default() });
    assert_eq!(hits.len(), 1);
    let s = &w.shards[0];
    let e = s.ent(hits[0].ent);
    assert_eq!(s.str(e.name).as_deref(), Some("Croeselaan"));
    assert_ne!(hits[0].num, tachyon::format::NONE);
    assert_eq!(s.str(e.postcode).as_deref(), Some("3521 CB"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn guess_without_world_shard_ranks_admin_and_native_shards_over_larger_shards() {
    // Issue #37: in a multi-country deployment without world.idx, World::guess() previously picked the
    // 6 largest shards by entry count, silently dropping smaller country shards (like hu.idx) when >6
    // larger shards happened to contain incidental street/POI matches for the query words.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-guess-rank", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Create 7 "large" foreign shards that each have more entries than `hu` and happen to contain
    // incidental tokens ("bartok", "bela", "ut", "budapest", "liszt", "ferenc", "ter") in street/POI names.
    for (idx, cc) in ["de", "fr", "it", "es", "pl", "gb", "ro"].iter().enumerate() {
        let mut b = Builder::new(cc, text::country_langs(cc));
        for k in 0..30u32 {
            b.add(&tachyon::build::Place {
                kind: tachyon::build::Kind::Street,
                key: "highway".into(),
                value: "residential".into(),
                names: vec![format!("Filler Street {idx}-{k}")],
                city: format!("City{idx}"),
                cc: (*cc).into(),
                lon: 2.0 + idx as f64,
                lat: 48.0 + k as f64 * 0.001,
                importance: 0.1,
                osm_type: b'W',
                osm_id: 1000 + idx as u64 * 100 + k as u64,
                ..Default::default()
            });
        }
        // Incidental mentions of all query words (not as admin city!)
        for (j, name) in ["Bela Bartok Weg", "Ut Strasse", "Budapester Strasse", "Liszt Ferenc Ter Park"].iter().enumerate() {
            b.add(&tachyon::build::Place {
                kind: tachyon::build::Kind::Street,
                key: "highway".into(),
                value: "residential".into(),
                names: vec![(*name).into()],
                city: format!("City{idx}"),
                cc: (*cc).into(),
                lon: 2.0 + idx as f64,
                lat: 48.5 + j as f64 * 0.001,
                importance: 0.1,
                osm_type: b'W',
                osm_id: 9000 + idx as u64 * 10 + j as u64,
                ..Default::default()
            });
        }
        // Give `ro` a house 10 on "Bela Bartok Weg" to test cross-shard without_words scoring too
        if *cc == "ro" {
            b.add(&tachyon::build::Place {
                kind: tachyon::build::Kind::House,
                key: "place".into(),
                value: "house".into(),
                street: "Bela Bartok Weg".into(),
                housenumber: "10".into(),
                city: format!("City{idx}"),
                cc: "ro".into(),
                lon: 2.0 + idx as f64,
                lat: 48.5001,
                ..Default::default()
            });
        }
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    }

    // Create smaller `hu` shard with actual Budapest admin entries and Hungarian streets
    let mut hu = Builder::new("hu", text::country_langs("hu"));
    for k in 0..10u32 {
        hu.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec![format!("Bartók Béla út {k}")],
            city: "Budapest".into(),
            cc: "hu".into(),
            lon: 19.04 + k as f64 * 0.001,
            lat: 47.48,
            importance: 0.2,
            osm_type: b'W',
            osm_id: 50000 + k as u64,
            ..Default::default()
        });
    }
    hu.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "service".into(),
        names: vec!["Bartók Béla út".into()],
        postcode: "1111".into(),
        city: "Budapest".into(),
        cc: "hu".into(),
        lon: 19.0402,
        lat: 47.479,
        importance: 0.3,
        osm_type: b'W',
        osm_id: 894166780,
        ..Default::default()
    });
    hu.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Bartók Béla út".into(),
        housenumber: "10".into(),
        postcode: "1111".into(),
        city: "Budapest".into(),
        cc: "hu".into(),
        lon: 19.0403,
        lat: 47.4791,
        ..Default::default()
    });
    for k in 0..6u32 {
        hu.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "footway".into(),
            names: vec!["Liszt Ferenc tér".into()],
            postcode: format!("10{k}1"),
            city: if k == 0 { "Budapest".into() } else { format!("Town{k}") },
            cc: "hu".into(),
            lon: 19.064 + k as f64 * 0.2,
            lat: 47.503,
            importance: if k == 0 { 0.3 } else { 0.1 },
            osm_type: b'W',
            osm_id: 310661611 + k as u64,
            ..Default::default()
        });
    }
    hu.finish(&dir.join("hu.idx"), "test").unwrap();

    // Open WITHOUT world.idx
    let w = World::open(&dir).unwrap();
    for (q, want_name) in [
        ("Bartók Béla út, Budapest", "Bartók Béla út"),
        ("Bartok Bela ut, Budapest", "Bartók Béla út"),
        ("Bartók Béla út 10, Budapest", "Bartók Béla út"),
        ("Liszt Ferenc tér, Budapest", "Liszt Ferenc tér"),
        ("Liszt Ferenc tér", "Liszt Ferenc tér"),
    ] {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "{q}: expected results without world.idx");
        let s = &w.shards[hits[0].shard as usize];
        assert_eq!(s.meta.cc, "hu", "{q}: expected hu shard first, got {}", s.meta.cc);
        assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some(want_name), "{q}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn positionless_street_without_city_and_exact_landmark_beat_kind_town() {
    // Issue #38:
    // 1. "Mariahilfer Strasse" without a city or map position must not return empty when `world.idx`
    //    contains unrelated places carrying "strasse" (e.g. xx/my/om/fr/it).
    // 2. "Central Park" must rank exact full-name "Central Park" ahead of a `kind_town` park that
    //    only matches "Central" via its admin area (e.g. "Yamashita Park" in "Central" ward).
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-issue38", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // World shard with incidental "strasse" POIs in unrelated countries and Central Park in US
    let mut world = Builder::new("world", 0);
    for (idx, cc) in ["fr", "it", "my", "om", "xx"].iter().enumerate() {
        world.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Poi,
            key: "tourism".into(),
            value: "attraction".into(),
            names: vec![format!("Place Strasse {idx}")],
            city: format!("Town{idx}"),
            cc: (*cc).into(),
            lon: 2.0 + idx as f64,
            lat: 45.0,
            importance: 0.4,
            osm_type: b'N',
            osm_id: 100 + idx as u64,
            ..Default::default()
        });
    }
    world.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "leisure".into(),
        value: "park".into(),
        names: vec!["Central Park".into()],
        city: "New York".into(),
        state: "New York".into(),
        cc: "us".into(),
        lon: -73.9654,
        lat: 40.7829,
        importance: 0.55,
        osm_type: b'W',
        osm_id: 427818536,
        ..Default::default()
    });
    world.finish(&dir.join("world.idx"), "test").unwrap();

    // Austrian shard holding Mariahilfer Straße
    let mut at = Builder::new("at", text::country_langs("at"));
    at.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "pedestrian".into(),
        names: vec!["Mariahilfer Straße".into()],
        postcode: "1070".into(),
        city: "Wien".into(),
        district: "Neubau".into(),
        cc: "at".into(),
        lon: 16.349,
        lat: 48.198,
        importance: 0.3,
        osm_type: b'W',
        osm_id: 10001,
        ..Default::default()
    });
    at.finish(&dir.join("at.idx"), "test").unwrap();

    // Unrelated foreign shards matching world.idx's "strasse" POIs
    for (idx, cc) in ["fr", "it"].iter().enumerate() {
        let mut f = Builder::new(cc, text::country_langs(cc));
        f.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Poi,
            key: "tourism".into(),
            value: "attraction".into(),
            names: vec![format!("Place Strasse {idx}")],
            city: format!("Town{idx}"),
            cc: (*cc).into(),
            lon: 2.0 + idx as f64,
            lat: 45.0,
            importance: 0.4,
            osm_type: b'N',
            osm_id: 100 + idx as u64,
            ..Default::default()
        });
        f.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    }

    // US shard with Central Park + JP shard with a higher-importance park in "Central" ward
    let mut us = Builder::new("us", text::country_langs("us"));
    us.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "leisure".into(),
        value: "park".into(),
        names: vec!["Central Park".into()],
        city: "New York".into(),
        state: "New York".into(),
        cc: "us".into(),
        lon: -73.9654,
        lat: 40.7829,
        importance: 0.55,
        osm_type: b'W',
        osm_id: 427818536,
        ..Default::default()
    });
    us.finish(&dir.join("us.idx"), "test").unwrap();

    let mut jp = Builder::new("jp", text::country_langs("jp"));
    jp.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "leisure".into(),
        value: "park".into(),
        names: vec!["Yamashita Park".into()],
        city: "Yokohama".into(),
        district: "Central".into(),
        cc: "jp".into(),
        lon: 139.650,
        lat: 35.443,
        importance: 0.65,
        osm_type: b'W',
        osm_id: 999001,
        ..Default::default()
    });
    jp.finish(&dir.join("jp.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    // 1. Mariahilfer Strasse without city or position must find Mariahilfer Straße in AT
    for q in ["Mariahilfer Strasse", "Mariahilfer Straße"] {
        let hits = w.search(&Query { q: q.into(), limit: 6, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "{q}: must not return empty");
        let s = &w.shards[hits[0].shard as usize];
        assert_eq!(s.meta.cc, "at", "{q}: expected at shard");
        assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some("Mariahilfer Straße"));
    }

    // 2. Central Park must outrank Yamashita Park (which only matches "Central" via district)
    let hits = w.search(&Query { q: "Central Park".into(), limit: 6, typos: true, ..Default::default() });
    assert!(!hits.is_empty());
    let s = &w.shards[hits[0].shard as usize];
    let e = s.ent(hits[0].ent);
    assert_eq!(s.str(e.name).as_deref(), Some("Central Park"));
    assert_eq!(s.str(s.adm(e.adm).cc).as_deref(), Some("us"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn german_place_prepositions_spa_prefixes_and_overspecific_cities() {
    // Real-world German address normalization:
    // 1. Abbreviated place prepositions ("Limburg a d Lahn", "Bad Homburg v d Hoehe", "Wörth a d Isar")
    //    match both full ("Limburg an der Lahn") and abbreviated ("Wörth a.d.Isar") OSM city names
    //    without letting POIs carrying "a. d." literally outrank the actual street.
    // 2. Municipal spa/resort prefixes ("Kurort Oybin", "Ostseebad Boltenhagen") do not cause the city
    //    node to outrank a matching street inside that town, while querying the town alone still works.
    // 3. Overspecific city suffixes ("Wesel am Rhein") still find the street in "Wesel", while
    //    town-first street names starting with "Am" ("Wien, Am Graben") keep "Am" intact.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-de-place-qual", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut b = Builder::new("de", text::country_langs("de"));
    // 1a. Limburg an der Lahn: real street vs POI carrying "a. d." literally
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "secondary".into(),
        names: vec!["Mainzer Straße".into()],
        postcode: "65550".into(),
        city: "Limburg an der Lahn".into(),
        cc: "de".into(),
        lon: 8.062,
        lat: 50.383,
        importance: 0.15,
        osm_type: b'W',
        osm_id: 1001,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "courthouse".into(),
        names: vec!["Amtsgericht Limburg a. d. Lahn".into()],
        street: "Walderdorffstraße".into(),
        postcode: "65549".into(),
        city: "Limburg an der Lahn".into(),
        cc: "de".into(),
        lon: 8.063,
        lat: 50.388,
        importance: 0.35,
        osm_type: b'W',
        osm_id: 1002,
        ..Default::default()
    });
    // 1b. Wörth a.d.Isar (OSM city itself uses "a.d.")
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Landshuter Straße".into()],
        postcode: "84109".into(),
        city: "Wörth a.d.Isar".into(),
        cc: "de".into(),
        lon: 12.337,
        lat: 48.623,
        importance: 0.15,
        osm_type: b'W',
        osm_id: 1003,
        ..Default::default()
    });
    // 2. Kurort Oybin: city node with alt_name "Kurort Oybin" vs street in "Oybin"
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "village".into(),
        names: vec!["Oybin".into(), "Kurort Oybin".into()],
        postcode: "02797".into(),
        cc: "de".into(),
        lon: 14.742,
        lat: 50.842,
        importance: 0.45,
        osm_type: b'N',
        osm_id: 1004,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "living_street".into(),
        names: vec!["Hauptstraße".into()],
        postcode: "02797".into(),
        city: "Oybin".into(),
        cc: "de".into(),
        lon: 14.743,
        lat: 50.843,
        importance: 0.12,
        osm_type: b'W',
        osm_id: 1005,
        ..Default::default()
    });
    // 3. Wesel am Rhein: street in "Wesel" vs bus stop "Am Schwan" in "Wesel"
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "primary".into(),
        names: vec!["Brüner Landstraße".into()],
        postcode: "46485".into(),
        city: "Wesel".into(),
        cc: "de".into(),
        lon: 6.645,
        lat: 51.671,
        importance: 0.15,
        osm_type: b'W',
        osm_id: 1006,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "highway".into(),
        value: "bus_stop".into(),
        names: vec!["Am Schwan".into()],
        postcode: "46485".into(),
        city: "Wesel".into(),
        cc: "de".into(),
        lon: 6.646,
        lat: 51.672,
        importance: 0.25,
        osm_type: b'N',
        osm_id: 1007,
        ..Default::default()
    });
    // Town-first street starting with "Am" must stay intact
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Am Graben".into()],
        postcode: "46485".into(),
        city: "Wesel".into(),
        cc: "de".into(),
        lon: 6.647,
        lat: 51.673,
        importance: 0.15,
        osm_type: b'W',
        osm_id: 1008,
        ..Default::default()
    });
    b.finish(&dir.join("de.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let s = &w.shards[0];
    for (q, want) in [
        ("Mainzerstr., 65550 Limburg a d Lahn", "Mainzer Straße"),
        ("Landshuterstr., 84109 Woerth a d Isar", "Landshuter Straße"),
        ("Hauptstr., 02797 Kurort Oybin", "Hauptstraße"),
        ("Kurort Oybin", "Oybin"),
        ("Bruener Landstr., 46485 Wesel am Rhein", "Brüner Landstraße"),
        ("Wesel, Am Graben", "Am Graben"),
    ] {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "{q}: expected hits");
        assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some(want), "{q}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exact_street_beats_nearby_one_edit_typo_neighbour() {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-exact-street-vs-typo", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", text::DE);
    // Exact residential street in one part of a city, carrying house #2 only (no #20)
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Kellerweg".into()],
        postcode: "1210".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: 16.40,
        lat: 48.27,
        importance: 0.10,
        osm_type: b'W',
        osm_id: 2001,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Kellerweg".into(),
        housenumber: "2".into(),
        postcode: "1210".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: 16.40,
        lat: 48.27,
        osm_type: b'N',
        osm_id: 2002,
        ..Default::default()
    });
    // Higher-importance 1-edit neighbour street in another part of the city carrying #2 and #20
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "secondary".into(),
        names: vec!["Kallerweg".into()],
        postcode: "1110".into(),
        city: "Wien".into(),
        cc: "at".into(),
        lon: 16.415,
        lat: 48.175,
        importance: 0.25,
        osm_type: b'W',
        osm_id: 2003,
        ..Default::default()
    });
    for (i, nr) in ["2", "20"].into_iter().enumerate() {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "Kallerweg".into(),
            housenumber: nr.into(),
            postcode: "1110".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: 16.415,
            lat: 48.175,
            osm_type: b'N',
            osm_id: 2004 + i as u64,
            ..Default::default()
        });
    }
    b.finish(&dir.join("at.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let s = &w.shards[0];

    // Missing house number on exact street: exact street must beat 1-edit neighbour carrying that number
    let hits =
        w.search(&Query { q: "Kellerweg 20".into(), lon: Some(16.37), lat: Some(48.21), limit: 3, typos: true, ..Default::default() });
    assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some("Kellerweg"), "Kellerweg 20 from city centre");

    // Exact street + existing number must beat closer higher-importance 1-edit neighbour
    let hits =
        w.search(&Query { q: "Kellerweg 2".into(), lon: Some(16.415), lat: Some(48.175), limit: 3, typos: true, ..Default::default() });
    let e0 = s.ent(hits[0].ent);
    assert_eq!(s.str(e0.name).as_deref(), Some("Kellerweg"), "Kellerweg 2 near Kallerweg");
    assert_eq!(s.num(&e0, hits[0].num).map(|n| n.0).as_deref(), Some("2"));

    // Bare exact street must beat closer higher-importance 1-edit neighbour
    let hits =
        w.search(&Query { q: "Kellerweg".into(), lon: Some(16.415), lat: Some(48.175), limit: 3, typos: true, ..Default::default() });
    assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some("Kellerweg"), "Kellerweg near Kallerweg");

    // Genuine typo with no exact match must still resolve to the matching street and house number
    let hits =
        w.search(&Query { q: "Kalerweg 20".into(), lon: Some(16.37), lat: Some(48.21), limit: 3, typos: true, ..Default::default() });
    let e0 = s.ent(hits[0].ent);
    assert_eq!(s.str(e0.name).as_deref(), Some("Kallerweg"), "genuine typo Kalerweg 20");
    assert_eq!(s.num(&e0, hits[0].num).map(|n| n.0).as_deref(), Some("20"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn world_shard_landmark_prefers_country_shard_address() {
    // Issue #39: `world.idx` strips street and housenumber from landmarks to stay compact, while the
    // country shard carries the full address. When both shards return the same landmark, `World::merge`
    // must pick (or upgrade to) the country shard's copy even at `limit=1`.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-world-landmark-addr", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut bw = Builder::new("world", 0);
    // world.idx copy: street and housenumber stripped (matches `main.rs` `--world`)
    bw.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "historic".into(),
        value: "building".into(),
        names: vec!["Keleti pályaudvar".into()],
        postcode: "1087".into(),
        city: "Budapest".into(),
        cc: "hu".into(),
        lon: 19.08394,
        lat: 47.50048,
        importance: 0.60,
        osm_type: b'R',
        osm_id: 9906133,
        ..Default::default()
    });
    // Slightly higher importance in world.idx to also exercise in-place upgrade when world.idx sorts ahead
    bw.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "man_made".into(),
        value: "tower".into(),
        names: vec!["Tour Eiffel".into()],
        postcode: "75007".into(),
        city: "Paris".into(),
        cc: "fr".into(),
        lon: 2.2945,
        lat: 48.85826,
        importance: 0.72,
        osm_type: b'W',
        osm_id: 5013364,
        ..Default::default()
    });
    // Landmark whose country shard is not installed must still come from world.idx
    bw.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "tourism".into(),
        value: "attraction".into(),
        names: vec!["Colosseo".into()],
        postcode: "00184".into(),
        city: "Roma".into(),
        cc: "it".into(),
        lon: 12.4922,
        lat: 41.8902,
        importance: 0.70,
        osm_type: b'W',
        osm_id: 5013365,
        ..Default::default()
    });
    bw.finish(&dir.join("world.idx"), "test").unwrap();

    let mut bhu = Builder::new("hu", 0);
    bhu.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "historic".into(),
        value: "building".into(),
        names: vec!["Keleti pályaudvar".into()],
        street: "Kerepesi út".into(),
        housenumber: "2-4".into(),
        postcode: "1087".into(),
        city: "Budapest".into(),
        cc: "hu".into(),
        lon: 19.08394,
        lat: 47.50048,
        importance: 0.60,
        osm_type: b'R',
        osm_id: 9906133,
        ..Default::default()
    });
    bhu.finish(&dir.join("hu.idx"), "test").unwrap();

    let mut bfr = Builder::new("fr", text::FR);
    bfr.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "man_made".into(),
        value: "tower".into(),
        names: vec!["Tour Eiffel".into()],
        street: "Avenue Anatole France".into(),
        housenumber: "5".into(),
        postcode: "75007".into(),
        city: "Paris".into(),
        cc: "fr".into(),
        lon: 2.2945,
        lat: 48.85826,
        importance: 0.70,
        osm_type: b'W',
        osm_id: 5013364,
        ..Default::default()
    });
    bfr.finish(&dir.join("fr.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();

    // Exact-score tie at limit=1: country shard copy with street and housenumber must win
    let hits = w.search(&Query { q: "Keleti pályaudvar".into(), limit: 1, typos: true, ..Default::default() });
    assert_eq!(hits.len(), 1);
    let json: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    let props = &json["features"][0]["properties"];
    assert_eq!(props["street"], "Kerepesi út");
    assert_eq!(props["housenumber"], "2-4");

    // world.idx slightly outscoring country shard at limit=1: must upgrade in place to country shard copy
    let hits = w.search(&Query { q: "Tour Eiffel".into(), limit: 1, typos: true, ..Default::default() });
    assert_eq!(hits.len(), 1);
    let json: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    let props = &json["features"][0]["properties"];
    assert_eq!(props["street"], "Avenue Anatole France");
    assert_eq!(props["housenumber"], "5");

    // Missing country shard (`it.idx` absent): world.idx landmark still returned
    let hits = w.search(&Query { q: "Colosseo".into(), limit: 1, typos: true, ..Default::default() });
    assert_eq!(hits.len(), 1);
    let json: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    assert_eq!(json["features"][0]["properties"]["name"], "Colosseo");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn numeric_postcode_disambiguation_leading_zero_rescue_and_comma_swap_guard() {
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-pc-and-swap", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("de", text::DE);

    // 1. Same street name in two districts of Berlin: higher-importance 10963 vs explicit 13593
    for (pc, district, imp, id, lon, lat) in
        [("10963", "Kreuzberg", 0.35, 3001, 13.385, 52.502), ("13593", "Wilhelmstadt", 0.10, 3002, 13.195, 52.521)]
    {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "secondary".into(),
            names: vec!["Wilhelmstraße".into()],
            postcode: pc.into(),
            city: "Berlin".into(),
            district: district.into(),
            cc: "de".into(),
            lon,
            lat,
            importance: imp,
            osm_type: b'W',
            osm_id: id,
            ..Default::default()
        });
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "Wilhelmstraße".into(),
            housenumber: "36".into(),
            postcode: pc.into(),
            city: "Berlin".into(),
            district: district.into(),
            cc: "de".into(),
            lon,
            lat,
            osm_type: b'N',
            osm_id: id + 100,
            ..Default::default()
        });
    }

    // 2. Excel-truncated leading-zero eastern German postcode ("7980" -> "07980 Berga" vs "79736 Rickenbach")
    for (pc, city, id, lon, lat) in [("07980", "Berga", 3003, 12.178, 50.762), ("79736", "Rickenbach", 3004, 7.978, 47.618)] {
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Hauptstraße".into()],
            postcode: pc.into(),
            city: city.into(),
            cc: "de".into(),
            lon,
            lat,
            importance: 0.15,
            osm_type: b'W',
            osm_id: id,
            ..Default::default()
        });
        b.add(&tachyon::build::Place {
            kind: tachyon::build::Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "Hauptstraße".into(),
            housenumber: "2".into(),
            postcode: pc.into(),
            city: city.into(),
            cc: "de".into(),
            lon,
            lat,
            osm_type: b'N',
            osm_id: id + 100,
            ..Default::default()
        });
    }

    // 3. Street/city swap across comma: "Erlangenstr. 16, 90765 Fuerth" must NOT pick "Fürther Straße, 91058 Erlangen"
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "tertiary".into(),
        names: vec!["Fürther Straße".into()],
        postcode: "91058".into(),
        city: "Erlangen".into(),
        cc: "de".into(),
        lon: 11.005,
        lat: 49.575,
        importance: 0.30,
        osm_type: b'W',
        osm_id: 3005,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Fürther Straße".into(),
        housenumber: "16".into(),
        postcode: "91058".into(),
        city: "Erlangen".into(),
        cc: "de".into(),
        lon: 11.005,
        lat: 49.575,
        osm_type: b'N',
        osm_id: 3105,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "primary".into(),
        names: vec!["Erlanger Straße".into()],
        postcode: "90765".into(),
        city: "Fürth".into(),
        cc: "de".into(),
        lon: 10.990,
        lat: 49.490,
        importance: 0.25,
        osm_type: b'W',
        osm_id: 3006,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Erlanger Straße".into(),
        housenumber: "16".into(),
        postcode: "90765".into(),
        city: "Fürth".into(),
        cc: "de".into(),
        lon: 10.990,
        lat: 49.490,
        osm_type: b'N',
        osm_id: 3106,
        ..Default::default()
    });
    // Town-first query whose town ends in a topographic suffix ("-berg"): must NOT trigger swapped_street
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Street,
        key: "highway".into(),
        value: "residential".into(),
        names: vec!["Dorfanger".into()],
        postcode: "3664".into(),
        city: "Steinberg".into(),
        cc: "de".into(),
        lon: 15.168,
        lat: 48.383,
        importance: 0.20,
        osm_type: b'W',
        osm_id: 3007,
        ..Default::default()
    });
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::House,
        key: "place".into(),
        value: "house".into(),
        street: "Dorfanger".into(),
        housenumber: "14".into(),
        postcode: "3664".into(),
        city: "Steinberg".into(),
        cc: "de".into(),
        lon: 15.168,
        lat: 48.383,
        osm_type: b'N',
        osm_id: 3107,
        ..Default::default()
    });
    b.finish(&dir.join("de.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let s = &w.shards[0];

    let hits = w.search(&Query { q: "Wilhelmstr. 36, 13593 Berlin".into(), limit: 2, typos: true, ..Default::default() });
    assert_eq!(s.str(s.ent(hits[0].ent).postcode).as_deref(), Some("13593"));

    let hits = w.search(&Query { q: "Hauptstr. 2, 7980 Berga".into(), limit: 2, typos: true, ..Default::default() });
    assert_eq!(s.str(s.ent(hits[0].ent).postcode).as_deref(), Some("07980"));

    let hits = w.search(&Query { q: "Erlangenstr. 16, 90765 Fuerth".into(), limit: 2, typos: true, ..Default::default() });
    let e0 = s.ent(hits[0].ent);
    assert_eq!(s.str(e0.name).as_deref(), Some("Erlanger Straße"));
    assert_eq!(s.str(e0.postcode).as_deref(), Some("90765"));

    let hits = w.search(&Query { q: "Steinberg, Dorfanger 14".into(), limit: 2, typos: true, ..Default::default() });
    assert_eq!(s.str(s.ent(hits[0].ent).name).as_deref(), Some("Dorfanger"));
    assert_ne!(hits[0].num, u32::MAX);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bilingual_slash_places_and_country_abbreviation_qualifiers() {
    let dir = std::env::temp_dir().join(format!("tachyon-bilingual-cc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Bilingual slash place ("Donostia / San Sebastián", name:en = "San Sebastián") beats smaller single-name namesake (#38)
    let mut b_es = Builder::new("es", tachyon::text::ES);
    b_es.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "city".into(),
        names: vec!["Donostia / San Sebastián".into()],
        name_en: "San Sebastián".into(),
        cc: "es".into(),
        lon: -1.981,
        lat: 43.318,
        importance: 0.72,
        osm_type: b'R',
        osm_id: 4001,
        ..Default::default()
    });
    b_es.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "suburb".into(),
        names: vec!["San Sebastián".into()],
        cc: "es".into(),
        lon: -16.254,
        lat: 28.463,
        importance: 0.25,
        osm_type: b'N',
        osm_id: 4002,
        ..Default::default()
    });
    b_es.finish(&dir.join("es.idx"), "test").unwrap();

    // 2. Country qualifier ("Cambridge, UK") routes to gb.idx and returns Cambridge city rather than "HSBC UK" (#38)
    let mut b_gb = Builder::new("gb", tachyon::text::EN);
    b_gb.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "city".into(),
        names: vec!["Cambridge".into()],
        cc: "gb".into(),
        lon: 0.121,
        lat: 52.205,
        importance: 0.70,
        osm_type: b'R',
        osm_id: 4010,
        ..Default::default()
    });
    b_gb.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Poi,
        key: "amenity".into(),
        value: "bank".into(),
        names: vec!["HSBC UK".into()],
        city: "Cambridge".into(),
        cc: "gb".into(),
        lon: 0.122,
        lat: 52.206,
        importance: 0.15,
        osm_type: b'N',
        osm_id: 4011,
        ..Default::default()
    });
    b_gb.finish(&dir.join("gb.idx"), "test").unwrap();

    let mut b_us = Builder::new("us", tachyon::text::EN);
    b_us.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "city".into(),
        names: vec!["Cambridge".into()],
        cc: "us".into(),
        lon: -71.109,
        lat: 42.373,
        importance: 0.75,
        osm_type: b'R',
        osm_id: 4020,
        ..Default::default()
    });
    b_us.finish(&dir.join("us.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();

    let hits = w.search(&Query { q: "San Sebastian".into(), limit: 2, typos: true, ..Default::default() });
    let s0 = &w.shards[hits[0].shard as usize];
    assert_eq!(s0.ent(hits[0].ent).osm_id, 4001);

    let (hits, asked) = w.search_traced(&Query { q: "Cambridge, UK".into(), limit: 2, typos: true, ..Default::default() });
    let s0 = &w.shards[hits[0].shard as usize];
    assert_eq!(s0.meta.cc, "gb");
    assert_eq!(s0.ent(hits[0].ent).osm_id, 4010);
    assert_eq!(asked.len(), 1);

    let (hits, _) = w.search_traced(&Query { q: "Cambridge, USA".into(), limit: 2, typos: true, ..Default::default() });
    let s0 = &w.shards[hits[0].shard as usize];
    assert_eq!(s0.meta.cc, "us");
    assert_eq!(s0.ent(hits[0].ent).osm_id, 4020);

    // Without a comma, "HSBC UK" still resolves to the business itself
    let hits = w.search(&Query { q: "HSBC UK".into(), limit: 2, typos: true, ..Default::default() });
    let s0 = &w.shards[hits[0].shard as usize];
    assert_eq!(s0.ent(hits[0].ent).osm_id, 4011);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_name_langs_extra_names_and_debug_explain() {
    let dir = std::env::temp_dir().join(format!("tachyon-langs-extra-debug-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dump_path = dir.join("dump.jsonl");
    let extra_path = dir.join("extra.tsv");
    let out_dir = dir.join("shards");

    let dump = concat!(
        r#"{"type":"NominatimDumpFile","content":{"data_timestamp":"2026-12-11"}}"#,
        "\n",
        r#"{"type":"CountryInfo","content":[{"country_code":"es","name":{"name":"España","name:en":"Spain","name:es":"España"}},{"country_code":"fi","name":{"name":"Suomi","name:en":"Finland","name:sv":"Finland"}}]}"#,
        "\n",
        r#"{"type":"Place","content":[{"object_type":"R","object_id":340850,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.6,"name":{"name":"Girona","name:es":"Gerona","name:en":"Girona"},"address":{"state":"Catalunya"},"country_code":"es","centroid":[2.8214,41.9794]}]}"#,
        "\n",
        r#"{"type":"Place","content":[{"object_type":"R","object_id":34914,"osm_key":"place","osm_value":"city","address_type":"city","importance":0.8,"name":{"name":"Helsinki","name:sv":"Helsingfors","name:en":"Helsinki"},"address":{"state":"Uusimaa"},"country_code":"fi","centroid":[24.9384,60.1699]}]}"#,
        "\n",
        r#"{"type":"Place","content":[{"object_type":"W","object_id":555,"osm_key":"highway","osm_value":"residential","address_type":"street","importance":0.3,"name":{"name":"Carrer Major"},"address":{"city":"Girona","state":"Catalunya"},"postcode":"17001","country_code":"es","centroid":[2.825,41.985]}]}"#,
        "\n",
        r#"{"type":"Place","content":[{"object_type":"N","object_id":556,"osm_key":"place","osm_value":"house","address_type":"house","housenumber":"12","address":{"street":"Carrer Major","city":"Girona","state":"Catalunya"},"postcode":"17001","country_code":"es","centroid":[2.8251,41.9851]}]}"#,
        "\n",
    );
    std::fs::write(&dump_path, dump).unwrap();
    std::fs::write(
        &extra_path,
        "# osm_type\tosm_id\tfield\tvalue\nrelation\t340850\talt_name\tGerunda\nrelation\t99999999\talt_name\tNonexistent\n",
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_tachyon");
    let status = std::process::Command::new(bin)
        .args([
            "build",
            "--dump",
            dump_path.to_str().unwrap(),
            "--out",
            out_dir.to_str().unwrap(),
            "--name-langs",
            "ES, sv",
            "--extra-names",
            extra_path.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let w = World::open(&out_dir).unwrap();

    // #41: --name-langs es,sv indexes Gerona and Helsingfors
    let q_gerona = Query { q: "Gerona".into(), limit: 2, typos: true, ..Default::default() };
    let hits = w.search(&q_gerona);
    assert_eq!(w.shards[hits[0].shard as usize].ent(hits[0].ent).osm_id, 340850);

    let hits_hel = w.search(&Query { q: "Helsingfors".into(), limit: 2, typos: true, ..Default::default() });
    assert_eq!(w.shards[hits_hel[0].shard as usize].ent(hits_hel[0].ent).osm_id, 34914);

    // #42: --extra-names injects Gerunda on relation 340850
    let q_extra = Query { q: "Gerunda".into(), limit: 2, typos: true, ..Default::default() };
    let hits_extra = w.search(&q_extra);
    assert_eq!(w.shards[hits_extra[0].shard as usize].ent(hits_extra[0].ent).osm_id, 340850);

    // #43: normal photon_json has no `debug` property; photon_json_debug adds structured match breakdown
    let normal_v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "en")).unwrap();
    assert!(normal_v["features"][0]["properties"].get("debug").is_none());

    let dbg_v: serde_json::Value = serde_json::from_str(&w.photon_json_debug(&hits, "en", &q_gerona)).unwrap();
    let dbg = &dbg_v["features"][0]["properties"]["debug"];
    assert_eq!(dbg["shard"], "es");
    assert_eq!(dbg["match"], "exact");
    assert_eq!(dbg["max_edit_distance"], 0);
    assert_eq!(dbg["words"][0]["field"], "alt");
    assert_eq!(dbg["words"][0]["match"], "exact");

    // #43: typo query reports edit_distance = 1 and match = "typo"
    let q_typo = Query { q: "Helsinkx".into(), limit: 2, typos: true, ..Default::default() };
    let hits_typo = w.search(&q_typo);
    assert!(!hits_typo.is_empty());
    let dbg_t: serde_json::Value = serde_json::from_str(&w.photon_json_debug(&hits_typo, "en", &q_typo)).unwrap();
    assert_eq!(dbg_t["features"][0]["properties"]["debug"]["match"], "typo");
    assert_eq!(dbg_t["features"][0]["properties"]["debug"]["max_edit_distance"], 1);
    assert_eq!(dbg_t["features"][0]["properties"]["debug"]["words"][0]["field"], "name");
    assert_eq!(dbg_t["features"][0]["properties"]["debug"]["words"][0]["edit_distance"], 1);

    // #43: full address reports postcode_match and housenumber_match
    let q_addr = Query { q: "Carrer Major 12, 17001 Girona".into(), limit: 2, typos: true, ..Default::default() };
    let hits_addr = w.search(&q_addr);
    let dbg_a: serde_json::Value = serde_json::from_str(&w.photon_json_debug(&hits_addr, "en", &q_addr)).unwrap();
    assert_eq!(dbg_a["features"][0]["properties"]["debug"]["postcode_match"], "exact");
    assert_eq!(dbg_a["features"][0]["properties"]["debug"]["housenumber_match"], "exact");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn http_server_hardening_rejects_smuggling_oversized_and_malformed_requests() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("tachyon-http-sec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", tachyon::text::DE);
    b.add(&tachyon::build::Place {
        kind: tachyon::build::Kind::Place,
        key: "place".into(),
        value: "city".into(),
        names: vec!["Wien".into()],
        name_en: "Vienna".into(),
        cc: "at".into(),
        lon: 16.3725,
        lat: 48.2083,
        importance: 0.8,
        osm_type: b'R',
        osm_id: 109166,
        ..Default::default()
    });
    b.finish(&dir.join("at.idx"), "test").unwrap();

    // Pick a free ephemeral loopback port
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let bin = env!("CARGO_BIN_EXE_tachyon");
    let mut child = std::process::Command::new(bin)
        .args([
            "serve",
            "--data",
            dir.to_str().unwrap(),
            "--listen",
            &format!("127.0.0.1:{port}"),
            "--workers",
            "2",
            "--no-warm",
            "--answer-cache-mb",
            "2",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();

    let send_raw = |payload: &[u8]| -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.set_write_timeout(Some(Duration::from_secs(2))).unwrap();
        s.write_all(payload).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    };

    // Wait for server readiness
    let mut ready = false;
    for _ in 0..100 {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) {
            let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
            if s.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").is_ok() {
                let mut buf = String::new();
                let _ = s.read_to_string(&mut buf);
                if buf.starts_with("HTTP/1.1 200") {
                    ready = true;
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(ready, "tachyon serve did not become ready");

    // 1. Transfer-Encoding smuggling rejected with 501 + connection closed
    let r = send_raw(b"GET /api?q=Wien HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 501"), "expected 501, got: {r}");

    // 2. Non-zero Content-Length forces Connection: close (smuggled 2nd request never served)
    let r = send_raw(b"GET /api?q=Wien HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\nConnection: keep-alive\r\n\r\nhelloGET /health HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 200"), "expected 200, got: {r}");
    assert!(r.contains("Connection: close"), "expected Connection: close, got: {r}");
    assert_eq!(r.matches("HTTP/1.1 ").count(), 1, "smuggled second request must not be answered");

    // 3. Malformed request lines rejected with 400
    assert!(send_raw(b"GET /api?q=Wien HTTP/1.1 EXTRA\r\nHost: localhost\r\n\r\n").starts_with("HTTP/1.1 400"));
    assert!(send_raw(b"GET /api?q=Wien HTTP/9.9\r\nHost: localhost\r\n\r\n").starts_with("HTTP/1.1 400"));
    assert!(send_raw(b"GET http://evil.example/api?q=Wien HTTP/1.1\r\nHost: localhost\r\n\r\n").starts_with("HTTP/1.1 400"));

    // 4. Disallowed HTTP methods return 405 with Allow header
    let r = send_raw(b"POST /api?q=Wien HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 405"), "expected 405, got: {r}");
    assert!(r.contains("Allow: GET, HEAD"), "expected Allow header, got: {r}");

    // 5. Oversized request line -> 414; oversized header -> 431
    let big_uri = format!("GET /api?q={} HTTP/1.1\r\nHost: localhost\r\n\r\n", "a".repeat(17_000));
    assert!(send_raw(big_uri.as_bytes()).starts_with("HTTP/1.1 414"));
    let big_hdr = format!("GET /api?q=Wien HTTP/1.1\r\nHost: localhost\r\nX-Pad: {}\r\n\r\n", "b".repeat(17_000));
    assert!(send_raw(big_hdr.as_bytes()).starts_with("HTTP/1.1 431"));

    // 6. Malformed percent-encoding and NUL bytes never panic
    let r = send_raw(b"GET /api?q=Wien%ZZ%E0%A4%A%00 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 200") || r.starts_with("HTTP/1.1 400"), "unexpected response: {r}");

    // 7. Answer cache isolation for &debug=1
    fn body_of(raw: &str) -> &str {
        raw.split_once("\r\n\r\n").unwrap().1
    }
    let r_norm1 = send_raw(b"GET /api?q=Wien&limit=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    let v_norm1: serde_json::Value = serde_json::from_str(body_of(&r_norm1)).unwrap();
    assert!(v_norm1["features"][0]["properties"].get("debug").is_none());

    let r_dbg = send_raw(b"GET /api?q=Wien&limit=1&debug=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    let v_dbg: serde_json::Value = serde_json::from_str(body_of(&r_dbg)).unwrap();
    assert_eq!(v_dbg["features"][0]["properties"]["debug"]["match"], "exact");

    let r_norm2 = send_raw(b"GET /api?q=Wien&limit=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    let v_norm2: serde_json::Value = serde_json::from_str(body_of(&r_norm2)).unwrap();
    assert!(v_norm2["features"][0]["properties"].get("debug").is_none());

    // 8. /status, /status/, /health, /metrics, and --version report the running Tachyon version (#78)
    for path in ["/status", "/status/"] {
        let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        let r_status = send_raw(req.as_bytes());
        assert!(r_status.starts_with("HTTP/1.1 200"), "expected 200 for {path}, got: {r_status}");
        let v_status: serde_json::Value = serde_json::from_str(body_of(&r_status)).unwrap();
        assert_eq!(v_status["status"], "Ok");
        assert!(v_status["import_date"].is_string());
        assert_eq!(v_status["version"], env!("CARGO_PKG_VERSION"));
    }

    let r_health = send_raw(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    assert!(r_health.starts_with("HTTP/1.1 200"));
    let v_health: serde_json::Value = serde_json::from_str(body_of(&r_health)).unwrap();
    assert_eq!(v_health["version"], env!("CARGO_PKG_VERSION"));

    let r_metrics = send_raw(b"GET /metrics HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    assert!(r_metrics.starts_with("HTTP/1.1 200"));
    let expected_metric = format!("tachyon_build_info{{version=\"{}\"}} 1", env!("CARGO_PKG_VERSION"));
    assert!(body_of(&r_metrics).contains(&expected_metric), "missing build info metric in /metrics");

    for flag in ["--version", "-V", "version"] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_tachyon")).arg(flag).output().unwrap();
        assert!(out.status.success(), "{flag} exited with {:?}", out.status);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(stdout.trim(), format!("tachyon {}", env!("CARGO_PKG_VERSION")));
    }

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn v4_multi_block_roundtrip_matches_v3_across_hot_block_boundaries() {
    use tachyon::format::{Ent, HOT_BLOCK};
    let dir = std::env::temp_dir().join(format!("tachyon-v4-multiblock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let build_shard = |fmt: u8, name: &str| {
        let mut b = Builder::new("at", text::DE);
        b.format = fmt;
        // 40 entries (> 2 * HOT_BLOCK = 32) spanning two full hot blocks and a partial tail block,
        // mixing places, streets (with extents + house numbers), and POIs with and without postcodes.
        for i in 0..40u32 {
            let has_pc = i % 2 == 0;
            let pc = if has_pc { format!("10{:02}", 10 + (i % 90)) } else { String::new() };
            let lon = 16.30 + (i as f64) * 0.002;
            let lat = 48.18 + (i as f64) * 0.001;
            match i % 3 {
                0 => b.add(&tachyon::build::Place {
                    kind: tachyon::build::Kind::Place,
                    key: "place".into(),
                    value: if i == 0 { "city" } else { "suburb" }.into(),
                    names: vec![format!("Ortsteil{i}")],
                    postcode: pc,
                    city: "Wien".into(),
                    cc: "at".into(),
                    lon,
                    lat,
                    bbox: Some([lon - 0.01, lat + 0.01, lon + 0.01, lat - 0.01]),
                    importance: 0.7 - (i as f32) * 0.01,
                    osm_type: b'R',
                    osm_id: 10_000 + i as u64,
                    ..Default::default()
                }),
                1 => {
                    let sname = format!("Blockstraße{i}");
                    b.add(&tachyon::build::Place {
                        kind: tachyon::build::Kind::Street,
                        key: "highway".into(),
                        value: "residential".into(),
                        names: vec![sname.clone()],
                        postcode: pc.clone(),
                        city: "Wien".into(),
                        cc: "at".into(),
                        lon,
                        lat,
                        bbox: Some([lon - 0.003, lat + 0.002, lon + 0.003, lat - 0.002]),
                        importance: 0.3,
                        osm_type: b'W',
                        osm_id: 20_000 + i as u64,
                        ..Default::default()
                    });
                    if i % 6 == 1 {
                        b.add(&tachyon::build::Place {
                            kind: tachyon::build::Kind::House,
                            key: "place".into(),
                            value: "house".into(),
                            street: sname,
                            housenumber: format!("{}", i + 1),
                            postcode: pc,
                            city: "Wien".into(),
                            cc: "at".into(),
                            lon: lon + 0.0005,
                            lat: lat + 0.0005,
                            osm_type: b'N',
                            osm_id: 30_000 + i as u64,
                            ..Default::default()
                        });
                    }
                }
                _ => b.add(&tachyon::build::Place {
                    kind: tachyon::build::Kind::Poi,
                    key: "amenity".into(),
                    value: "cafe".into(),
                    names: vec![format!("CafeBlock{i}")],
                    postcode: pc,
                    street: if has_pc { format!("Blockstraße{}", i - 1) } else { String::new() },
                    housenumber: if has_pc { format!("{i}") } else { String::new() },
                    city: "Wien".into(),
                    cc: "at".into(),
                    lon,
                    lat,
                    importance: 0.2,
                    osm_type: b'N',
                    osm_id: 40_000 + i as u64,
                    ..Default::default()
                }),
            }
        }
        let p = dir.join(name);
        b.finish(&p, "test").unwrap();
        tachyon::format::Shard::open(&p).unwrap()
    };

    let s3 = build_shard(3, "v3.idx");
    let s4 = build_shard(4, "v4.idx");
    assert!(!s3.v4 && s4.v4);
    assert!(s4.n_ents as usize > 2 * HOT_BLOCK, "must span at least 3 hot blocks (got {})", s4.n_ents);
    assert_eq!(s3.n_ents, s4.n_ents);

    let hot_view = s4.hot_view().unwrap();
    let (mut t3, mut t4) = ([0u32; 96], [0u32; 96]);
    let mut c3 = (usize::MAX, 0usize, 0usize);
    let cold_fields = |e: &Ent| (e.name, e.name_en, e.postcode, e.street, e.hnr, e.osm_type, e.osm_id, e.ext, e.num_off, e.nnum);
    let hot_fields = |e: &Ent| (e.kind, e.joined, e.class, e.adm, e.x, e.y, e.imp, e.rank, e.has_pc, [e.nw, e.nn, e.nx, e.nc]);
    for id in 0..s4.n_ents {
        let (e3, e4) = (s3.ent(id), s4.ent(id));
        assert_eq!(hot_fields(&e3), hot_fields(&e4), "hot mismatch on entry {id}");
        assert_eq!(cold_fields(&e3), cold_fields(&e4), "cold mismatch on entry {id}");
        assert_eq!(s3.ent_name(id), s4.ent_name(id), "ent_name mismatch on entry {id}");
        let ((h3, n3), (h4, n4)) = (s3.ent_tokens(id, &mut t3, &mut c3), hot_view.ent_hot(id, Some(&mut t4)));
        assert_eq!(t3[..n3], t4[..n4], "tokens mismatch on entry {id}");
        assert_eq!(hot_fields(&h3), hot_fields(&h4), "hot_view mismatch on entry {id}");
        if h3.kind == 1 {
            assert_eq!(h3.ext, hot_view.street_ext(&h4), "street_ext mismatch on entry {id}");
        }
    }

    // Search equivalence across postcode, house-number, street-extent, and text queries
    let d3 = dir.join("w3");
    let d4 = dir.join("w4");
    std::fs::create_dir_all(&d3).unwrap();
    std::fs::create_dir_all(&d4).unwrap();
    std::fs::copy(dir.join("v3.idx"), d3.join("at.idx")).unwrap();
    std::fs::copy(dir.join("v4.idx"), d4.join("at.idx")).unwrap();
    let (w3, w4) = (World::open(&d3).unwrap(), World::open(&d4).unwrap());
    for q in ["Blockstraße1 2 Wien", "Blockstraße19 20 Wien", "1020 Ortsteil10", "Ortsteil39", "CafeBlock38 38"] {
        let p = Query { q: q.into(), lon: Some(16.35), lat: Some(48.20), limit: 5, typos: true, ..Default::default() };
        assert_eq!(w3.photon_json(&w3.search(&p), "en"), w4.photon_json(&w4.search(&p), "en"), "query {q}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A town of 70 streets for the tests of the v4 layout: most with lines (several blocks of `GEOM_BLOCK`, with
/// gaps), a quarter each without houses, with houses that all have OSM ids, with houses that have none, and
/// with both; places and objects in between so the streets do not have consecutive numbers.
fn compact_shard(dir: &std::path::Path, fmt: u8) -> std::path::PathBuf {
    use tachyon::build::{Kind, Place};
    let mut b = Builder::new("at", text::DE);
    b.format = fmt;
    let pt = |x: f64, y: f64| ((x * 1e5).round() as i32, (y * 1e5).round() as i32);
    for i in 0..70u32 {
        let (lon, lat) = (16.30 + (i % 10) as f64 * 0.004, 48.18 + (i / 10) as f64 * 0.003);
        let sname = format!("Kompaktgasse{i}");
        let mut lines = Vec::new();
        if i % 5 != 4 {
            lines.push(vec![pt(lon - 0.001, lat), pt(lon, lat + 0.0001), pt(lon + 0.001, lat)]);
            if i % 3 == 0 {
                lines.push(vec![pt(lon, lat), pt(lon, lat + 0.0008)]);
            }
        }
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec![sname.clone()],
            postcode: "1100".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon,
            lat,
            importance: 0.3 - i as f32 * 0.001,
            osm_type: b'W',
            osm_id: 20_000 + i as u64,
            lines,
            ..Default::default()
        });
        // (house, OSM type or 0 for a house without an OSM id)
        let houses: &[(u32, u8)] = match i % 4 {
            0 => &[],
            1 => &[(1, b'N'), (2, b'W'), (3, b'N'), (5, b'R')],
            2 => &[(4, 0), (6, 0)],
            _ => &[(7, b'W'), (8, 0), (9, b'N')],
        };
        for &(h, t) in houses {
            b.add(&Place {
                kind: Kind::House,
                key: "place".into(),
                value: "house".into(),
                street: sname.clone(),
                housenumber: format!("{h}"),
                postcode: "1100".into(),
                city: "Wien".into(),
                cc: "at".into(),
                lon: lon + h as f64 * 0.0001,
                lat: lat + 0.0002,
                osm_type: t,
                // (ids that rise and fall along a street: the deltas have both signs)
                osm_id: if t == 0 { 0 } else { 5_000_000 + ((i * 37 + h * 1013) % 900) as u64 * 1000 },
                ..Default::default()
            });
        }
        if i % 3 == 0 {
            b.add(&Place {
                kind: if i % 2 == 0 { Kind::Place } else { Kind::Poi },
                key: if i % 2 == 0 { "place" } else { "amenity" }.into(),
                value: if i % 2 == 0 { "suburb" } else { "cafe" }.into(),
                names: vec![format!("Kompaktort{i}")],
                city: "Wien".into(),
                cc: "at".into(),
                lon: lon + 0.0005,
                lat: lat - 0.0005,
                importance: 0.5 - i as f32 * 0.002,
                osm_type: b'N',
                osm_id: 40_000 + i as u64,
                ..Default::default()
            });
        }
    }
    let p = dir.join(format!("v{fmt}.idx"));
    b.finish(&p, "test").unwrap();
    p
}

/// Where a section is in a shard file: its entry in the directory, its offset and its length.
fn section_of(f: &[u8], sec: tachyon::format::Sec) -> (usize, usize, usize) {
    let word = |at: usize| u64::from_le_bytes(f[at..at + 8].try_into().unwrap()) as usize;
    let at = (0..word(8)).map(|k| 16 + 24 * k).find(|&at| word(at) == sec as usize).unwrap();
    (at, word(at + 8), word(at + 16))
}

#[test]
fn v4_house_osm_ids_and_street_lines_match_v3() {
    use tachyon::format::{Sec, Shard, GEOM_BLOCK, HOT_BLOCK, NONE_OFF};
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-v4-compact", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (p3, p4) = (compact_shard(&dir, 3), compact_shard(&dir, 4));
    let (s3, s4) = (Shard::open(&p3).unwrap(), Shard::open(&p4).unwrap());
    assert!(!s3.v4 && s4.v4);
    assert_eq!((s3.meta.rev, s4.meta.rev), (0, tachyon::format::V4_REV));
    assert_eq!(s3.n_ents, s4.n_ents);
    assert!(s4.n_ents as usize > 4 * HOT_BLOCK);

    let lines_of = |s: &Shard, id: u32| {
        let (e, mut pts, mut lines) = (s.ent(id), Vec::new(), Vec::new());
        let has = s.geom(id, e.x, e.y, &mut pts, |l| lines.push(l.to_vec()));
        (has, lines)
    };
    let (mut with_lines, mut with_osm, mut without_osm, mut ids, mut no_ids) = (0, 0, 0, 0, 0);
    let mut cur = (usize::MAX, 0, 0);
    for id in 0..s4.n_ents {
        let (e3, e4) = (s3.ent(id), s4.ent(id));
        assert_eq!((e3.kind, e3.name, e3.num_off, e3.nnum), (e4.kind, e4.name, e4.num_off, e4.nnum), "entry {id}");
        // street lines
        let (l3, l4) = (lines_of(&s3, id), lines_of(&s4, id));
        assert_eq!(l3, l4, "lines of entry {id}");
        with_lines += usize::from(l4.0);
        assert!(l4.0 || l4.1.is_empty());
        // house OSM ids: by the entry's number, by the entry, and by an entry with only its hot row
        let hot = s4.ent_cursor(id, &mut cur);
        let mut any = false;
        for k in 0..e4.nnum {
            let want = s3.num_osm(id, k);
            assert_eq!(want, s4.num_osm(id, k), "house {k} of entry {id}");
            assert_eq!(want, s4.num_osm_ent(&e4, k), "house {k} of entry {id}");
            assert_eq!(want, s4.num_osm_ent(&hot, k), "house {k} of entry {id} (hot row)");
            assert_eq!(want, s3.num_osm_ent(&e3, k), "house {k} of entry {id} (v3)");
            any |= want.is_some();
            ids += usize::from(want.is_some());
            no_ids += usize::from(want.is_none());
        }
        // (past a street's last house, and of what has no houses: nothing)
        for k in [e4.nnum, e4.nnum + 1, u32::MAX] {
            assert_eq!(s4.num_osm(id, k), None);
            assert_eq!(s4.num_osm_ent(&e4, k), None);
        }
        assert_eq!(e4.num_osm_off != NONE_OFF, any, "entry {id}");
        assert_eq!(e3.num_osm_off, NONE_OFF);
        if e4.nnum > 0 {
            with_osm += usize::from(any);
            without_osm += usize::from(!any);
        }
    }
    assert_eq!(s4.num_osm(s4.n_ents, 0), None);
    assert_eq!(s4.num_osm(u32::MAX, 0), None);
    assert!(with_lines > 3 * GEOM_BLOCK, "{with_lines} streets with lines");
    assert!(with_osm >= 30 && without_osm >= 15 && ids >= 90 && no_ids >= 45, "{with_osm} {without_osm} {ids} {no_ids}");

    // what v4 leaves out: the table of house OSM ids, and all but one geom offset a block
    let size = |s: &Shard, sec: Sec| s.section_sizes().iter().find(|&&(id, _)| id == sec as u32).unwrap().1;
    assert_eq!(size(&s3, Sec::NumOsmOff), 8 * with_osm);
    assert_eq!(size(&s4, Sec::NumOsmOff), 0);
    assert_eq!(size(&s3, Sec::NumOsmData), size(&s4, Sec::NumOsmData));
    assert_eq!(size(&s3, Sec::GeomOff), 8 * with_lines);
    assert_eq!(size(&s4, Sec::GeomOff), 8 * with_lines.div_ceil(GEOM_BLOCK));
    assert_eq!(size(&s3, Sec::NumData), size(&s4, Sec::NumData));

    // the same answers, byte for byte: forward with house numbers, reverse on streets and houses
    let (d3, d4) = (dir.join("w3"), dir.join("w4"));
    for (d, p) in [(&d3, &p3), (&d4, &p4)] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::copy(p, d.join("at.idx")).unwrap();
    }
    let (w3, w4) = (World::open(&d3).unwrap(), World::open(&d4).unwrap());
    let mut house_ids = 0;
    for i in 0..70u32 {
        for h in [1, 4, 7, 8, 9] {
            let q = format!("Kompaktgasse{i} {h} Wien");
            let p = Query { q: q.clone(), lon: Some(16.32), lat: Some(48.19), limit: 5, typos: true, ..Default::default() };
            let (j3, j4) = (w3.photon_json(&w3.search(&p), "en"), w4.photon_json(&w4.search(&p), "en"));
            assert_eq!(j3, j4, "query {q}");
            assert_eq!(w3.photon_json_tree(&w3.search(&p), "en"), w4.photon_json_tree(&w4.search(&p), "en"), "query {q}");
            house_ids += usize::from(j4.contains("\"housenumber\"") && j4.contains("\"osm_id\":5"));
        }
        let (lon, lat) = (16.30 + (i % 10) as f64 * 0.004, 48.18 + (i / 10) as f64 * 0.003);
        for (dx, dy) in [(0.0, 0.0), (0.0007, 0.00005), (0.0003, 0.0002), (-0.0009, 0.0004)] {
            let (h3, h4) = (w3.reverse(lon + dx, lat + dy, 5, 0.5), w4.reverse(lon + dx, lat + dy, 5, 0.5));
            assert!(!h4.is_empty());
            assert_eq!(w3.photon_json(&h3, ""), w4.photon_json(&h4, ""), "reverse at street {i} + ({dx}, {dy})");
        }
    }
    assert!(house_ids >= 40, "{house_ids} answers with a house's OSM id");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A v4 shard damaged on disk in what this layout added: the tables checked on opening are refused, what is
/// only read later (a block of street lines, the house offsets of a cold block, cut sections) reads as nothing.
#[test]
fn a_damaged_v4_layout_is_refused_or_read_as_nothing() {
    use tachyon::format::{Sec, Shard};
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-v4-compact-damaged", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let good = std::fs::read(compact_shard(&dir, 4)).unwrap();
    let n_ents = Shard::open(&dir.join("v4.idx")).unwrap().n_ents;
    let open = |name: &str, f: &[u8]| {
        let d = dir.join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("at.idx"), f).unwrap();
        (Shard::open(&d.join("at.idx")), d)
    };
    let refused = |name: &str, f: &[u8], why: &str| match open(name, f).0 {
        Ok(_) => panic!("{name}: opened"),
        Err(e) => assert!(e.contains(why), "{name}: {e}"),
    };
    let put_word = |f: &mut [u8], at: usize, v: u64| f[at..at + 8].copy_from_slice(&v.to_le_bytes());
    let word = |f: &[u8], at: usize| u64::from_le_bytes(f[at..at + 8].try_into().unwrap());
    // reads everything this layout added, and answers questions
    let read_all = |name: &str, f: &[u8]| {
        let (s, d) = open(name, f);
        let s = s.unwrap_or_else(|e| panic!("{name}: {e}"));
        let (mut lines, mut ids, mut pts) = (0, 0, Vec::new());
        for id in 0..s.n_ents {
            let e = s.ent(id);
            s.geom(id, e.x, e.y, &mut pts, |_| lines += 1);
            s.nums(&e, |_, _| true);
            for k in 0..e.nnum.min(8) {
                ids += usize::from(s.num_osm(id, k).is_some());
                s.num_osm_ent(&e, k);
            }
        }
        let w = World::open(&d).unwrap();
        for i in 0..70u32 {
            let (lon, lat) = (16.30 + (i % 10) as f64 * 0.004, 48.18 + (i / 10) as f64 * 0.003);
            w.photon_json(&w.reverse(lon, lat, 5, 0.5), "");
        }
        (lines, ids)
    };
    let (all_lines, all_ids) = read_all("good", &good);
    assert!(all_lines > 56 && all_ids > 90);

    // a v4 shard of the layout before (no revision in its meta, or another one)
    let (_, meta, meta_len) = section_of(&good, Sec::Meta);
    let at = meta + good[meta..meta + meta_len].windows(8).position(|w| w == b"\"rev\":2}").expect("rev in meta");
    let mut f = good.clone();
    f[at + 6] = b'0';
    refused("rev-0", &f, "layout revision 0");
    f[at + 6] = b'3';
    refused("rev-3", &f, "layout revision 3");
    // revision 1 widths are bytes: a revision 2 shard read as one is refused (its bit widths are over four)
    f[at + 6] = b'1';
    refused("rev-1", &f, "widths out of range");

    // the block index of the street lines
    let (geom_off_dir, geom_off, geom_off_len) = section_of(&good, Sec::GeomOff);
    let (geom_dir, geom, geom_len) = section_of(&good, Sec::GeomData);
    assert!(geom_off_len >= 24);
    let mut f = good.clone();
    let (a, b) = (word(&f, geom_off), word(&f, geom_off + 8));
    put_word(&mut f, geom_off, b);
    put_word(&mut f, geom_off + 8, a);
    refused("geom-order", &f, "GeomOff blocks out of order");
    let mut f = good.clone();
    put_word(&mut f, geom_off + 8, b & !0xffff_ffff | (geom_len as u64 + 1));
    refused("geom-bounds", &f, "GeomOff offset out of bounds");
    let mut f = good.clone();
    put_word(&mut f, geom_off_dir + 16, geom_off_len as u64 - 4);
    refused("geom-cut-table", &f, "not aligned");
    let mut f = good.clone();
    put_word(&mut f, geom_dir + 16, geom_len as u64 / 2);
    refused("geom-cut-data", &f, "GeomOff offset out of bounds");

    // the head of the first block of street lines: a length past the section, then bytes of every kind
    let mut f = good.clone();
    f[geom..geom + 5].copy_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x7f]);
    let (lines, ids) = read_all("geom-head-long", &f);
    assert!(lines < all_lines && lines > 0 && ids == all_ids, "{lines} of {all_lines}");
    for fill in [0x00u8, 0x01, 0x7f, 0x80, 0xff] {
        let mut f = good.clone();
        f[geom..geom + 64.min(geom_len)].fill(fill);
        read_all(&format!("geom-fill-{fill:02x}"), &f);
        // (and the last block, to the section's end)
        let last = (word(&good, geom_off + geom_off_len - 8) & 0xffff_ffff) as usize;
        let mut f = good.clone();
        f[geom + last..geom + geom_len].fill(fill);
        read_all(&format!("geom-tail-{fill:02x}"), &f);
    }

    // house OSM ids and house numbers cut short: the offsets of the cold records point past the end
    let (osm_dir, _, osm_len) = section_of(&good, Sec::NumOsmData);
    for keep in [0, 1, osm_len / 2] {
        let mut f = good.clone();
        put_word(&mut f, osm_dir + 16, keep as u64);
        let (lines, ids) = read_all(&format!("osm-cut-{keep}"), &f);
        assert!(lines == all_lines && ids < all_ids && (keep < 2) == (ids == 0), "{ids} of {all_ids} with {keep} bytes");
    }
    let (num_dir, _, num_len) = section_of(&good, Sec::NumData);
    for keep in [0, 1, num_len / 2] {
        let mut f = good.clone();
        put_word(&mut f, num_dir + 16, keep as u64);
        read_all(&format!("num-cut-{keep}"), &f);
    }

    // the cold records, with the house offsets at the head of a block: read without a panic
    let (_, cold, cold_len) = section_of(&good, Sec::EntCold);
    for fill in [0x00u8, 0x01, 0x7f, 0x80, 0xff] {
        let mut f = good.clone();
        f[cold..cold + cold_len].fill(fill);
        let (s, _) = open(&format!("cold-fill-{fill:02x}"), &f);
        let s = s.unwrap();
        for id in 0..n_ents {
            let e = s.ent(id);
            s.nums(&e, |_, _| true);
            for k in 0..e.nnum.min(8) {
                s.num_osm(id, k);
                s.num_osm_ent(&e, k);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mobile_and_address_profiles_shrink_shard_and_preserve_core_search_and_reverse() {
    use tachyon::build::{BuildOptions, Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-mobile-profile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let feed = |b: &mut Builder| {
        b.add(&Place {
            kind: Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec!["Wien".into()],
            name_en: "Vienna".into(),
            cc: "at".into(),
            lon: 16.3725,
            lat: 48.2083,
            importance: 0.85,
            osm_type: b'R',
            osm_id: 109166,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Neubaugasse".into()],
            postcode: "1070".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: 16.3490,
            lat: 48.2015,
            lines: vec![vec![(1634900, 4820100), (1634905, 4820150), (1634910, 4820200), (1634920, 4820300)]],
            importance: 0.3,
            osm_type: b'W',
            osm_id: 5001,
            ..Default::default()
        });
        // Relevant mobile POI (pharmacy) with a house number
        b.add(&Place {
            kind: Kind::Poi,
            key: "amenity".into(),
            value: "pharmacy".into(),
            names: vec!["Lindwurm Apotheke".into()],
            street: "Neubaugasse".into(),
            housenumber: "12".into(),
            postcode: "1070".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: 16.3491,
            lat: 48.2016,
            importance: 0.05,
            osm_type: b'N',
            osm_id: 6001,
            ..Default::default()
        });
        // Minor non-navigation POI (bench) carrying a house number: dropped as POI in mobile/address,
        // but its house number 14 MUST still survive on Neubaugasse!
        b.add(&Place {
            kind: Kind::Poi,
            key: "amenity".into(),
            value: "bench".into(),
            names: vec!["Parkbank Nord".into()],
            street: "Neubaugasse".into(),
            housenumber: "14".into(),
            postcode: "1070".into(),
            city: "Wien".into(),
            cc: "at".into(),
            lon: 16.3492,
            lat: 48.2017,
            importance: 0.01,
            osm_type: b'N',
            osm_id: 6002,
            ..Default::default()
        });
    };

    for fmt in [3u8, 4u8] {
        for (sub, opts) in [("full", BuildOptions::full()), ("mobile", BuildOptions::mobile()), ("address", BuildOptions::address())] {
            let d = dir.join(format!("v{fmt}-{sub}"));
            std::fs::create_dir_all(&d).unwrap();
            let mut b = Builder::new("at", text::DE);
            b.format = fmt;
            b.options = opts;
            feed(&mut b);
            b.finish(&d.join("at.idx"), "test").unwrap();
        }

        let sz = |sub: &str| std::fs::metadata(dir.join(format!("v{fmt}-{sub}")).join("at.idx")).unwrap().len();
        assert!(sz("mobile") < sz("full"), "v{fmt}: mobile ({}) must be smaller than full ({})", sz("mobile"), sz("full"));
        assert!(sz("address") <= sz("mobile"), "v{fmt}: address ({}) must be <= mobile ({})", sz("address"), sz("mobile"));

        // Mobile profile: pharmacy kept, bench dropped, house 14 from bench still found, typo search works without DictPairs, reverse works!
        let wm = World::open(&dir.join(format!("v{fmt}-mobile"))).unwrap();
        let p_pharm =
            Query { q: "Lindwurm Apotheke".into(), lon: Some(16.35), lat: Some(48.20), limit: 3, typos: true, ..Default::default() };
        assert!(!wm.search(&p_pharm).is_empty(), "v{fmt}: mobile profile must keep pharmacy POI");

        let p_bench = Query { q: "Parkbank Nord".into(), lon: Some(16.35), lat: Some(48.20), limit: 3, typos: true, ..Default::default() };
        assert!(wm.search(&p_bench).is_empty(), "v{fmt}: mobile profile must drop minor bench POI");

        let p_hnr =
            Query { q: "Neubaugase 14 Wien".into(), lon: Some(16.35), lat: Some(48.20), limit: 3, typos: true, ..Default::default() };
        let hnr_hits = wm.search(&p_hnr);
        assert!(!hnr_hits.is_empty(), "v{fmt}: typo search without DictPairs must still find Neubaugasse 14");
        let hnr_json = wm.photon_json(&hnr_hits, "de");
        assert!(hnr_json.contains("\"housenumber\":\"14\""), "v{fmt}: house 14 from filtered POI must survive: {hnr_json}");

        let rev = wm.reverse(16.3491, 48.2020, 3, 0.5);
        assert!(!rev.is_empty(), "v{fmt}: mobile profile reverse must work");

        // Address profile: drops all POIs including pharmacy, still finds Neubaugasse 12 and 14!
        let wa = World::open(&dir.join(format!("v{fmt}-address"))).unwrap();
        assert!(wa.search(&p_pharm).is_empty(), "v{fmt}: address profile must drop POIs");
        let hnr12 = wa.search(&Query { q: "Neubaugasse 12 Wien".into(), limit: 3, typos: true, ..Default::default() });
        assert!(wa.photon_json(&hnr12, "de").contains("\"housenumber\":\"12\""));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multilingual_street_abbreviations_legacy_shards_and_custom_synonyms() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-i45-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Simulate existing prebuilt shards built with `langs = 0` for PL, CZ, RU, KZ, UA:
    //    effective_langs() must activate expand-to-full-OSM abbreviations with zero shard rebuild (#45).
    {
        let mut b = Builder::new("pl", 0);
        b.add(&Place {
            kind: Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec!["Kraków".into()],
            cc: "pl".into(),
            lon: 19.9449,
            lat: 50.0647,
            importance: 0.85,
            osm_type: b'R',
            osm_id: 1,
            ..Default::default()
        });
        // Indexed with full "ulica"
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "pedestrian".into(),
            names: vec!["ulica Floriańska".into()],
            city: "Kraków".into(),
            cc: "pl".into(),
            lon: 19.9410,
            lat: 50.0640,
            importance: 0.35,
            osm_type: b'W',
            osm_id: 2,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "ulica Floriańska".into(),
            housenumber: "1".into(),
            city: "Kraków".into(),
            cc: "pl".into(),
            lon: 19.9411,
            lat: 50.0641,
            osm_type: b'N',
            osm_id: 3,
            ..Default::default()
        });
        // Indexed WITHOUT "ulica" (common in Polish/Czech OSM)
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Grodzka".into()],
            city: "Kraków".into(),
            cc: "pl".into(),
            lon: 19.9380,
            lat: 50.0590,
            importance: 0.35,
            osm_type: b'W',
            osm_id: 4,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "Grodzka".into(),
            housenumber: "10".into(),
            city: "Kraków".into(),
            cc: "pl".into(),
            lon: 19.9381,
            lat: 50.0591,
            osm_type: b'N',
            osm_id: 5,
            ..Default::default()
        });
        b.finish(&dir.join("pl.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("cz", 0);
        b.add(&Place {
            kind: Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec!["Praha".into()],
            cc: "cz".into(),
            lon: 14.4378,
            lat: 50.0755,
            importance: 0.85,
            osm_type: b'R',
            osm_id: 10,
            ..Default::default()
        });
        // Indexed WITHOUT "ulice" (exact Czech OSM convention: "Na Příkopě")
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "pedestrian".into(),
            names: vec!["Na Příkopě".into()],
            city: "Praha".into(),
            cc: "cz".into(),
            lon: 14.4260,
            lat: 50.0850,
            importance: 0.4,
            osm_type: b'W',
            osm_id: 11,
            ..Default::default()
        });
        b.finish(&dir.join("cz.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("ru", 0);
        b.add(&Place {
            kind: Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec!["Москва".into()],
            cc: "ru".into(),
            lon: 37.6173,
            lat: 55.7558,
            importance: 0.9,
            osm_type: b'R',
            osm_id: 20,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Садовая улица".into()],
            city: "Москва".into(),
            cc: "ru".into(),
            lon: 37.6200,
            lat: 55.7700,
            importance: 0.35,
            osm_type: b'W',
            osm_id: 21,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "Садовая улица".into(),
            housenumber: "5".into(),
            city: "Москва".into(),
            cc: "ru".into(),
            lon: 37.6201,
            lat: 55.7701,
            osm_type: b'N',
            osm_id: 22,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "residential".into(),
            names: vec!["Озёрный переулок".into()],
            city: "Москва".into(),
            cc: "ru".into(),
            lon: 37.6300,
            lat: 55.7600,
            importance: 0.30,
            osm_type: b'W',
            osm_id: 23,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "primary".into(),
            names: vec!["Ленинский проспект".into()],
            city: "Москва".into(),
            cc: "ru".into(),
            lon: 37.5800,
            lat: 55.7000,
            importance: 0.45,
            osm_type: b'W',
            osm_id: 24,
            ..Default::default()
        });
        b.finish(&dir.join("ru.idx"), "test").unwrap();
    }
    {
        let mut b = Builder::new("kz", 0);
        b.add(&Place {
            kind: Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec!["Алматы".into()],
            cc: "kz".into(),
            lon: 76.8897,
            lat: 43.2389,
            importance: 0.85,
            osm_type: b'R',
            osm_id: 30,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "primary".into(),
            names: vec!["Абай көшесі".into()],
            city: "Алматы".into(),
            cc: "kz".into(),
            lon: 76.9200,
            lat: 43.2400,
            importance: 0.4,
            osm_type: b'W',
            osm_id: 31,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "Абай көшесі".into(),
            housenumber: "15".into(),
            city: "Алматы".into(),
            cc: "kz".into(),
            lon: 76.9201,
            lat: 43.2401,
            osm_type: b'N',
            osm_id: 32,
            ..Default::default()
        });
        b.finish(&dir.join("kz.idx"), "test").unwrap();
    }

    // 2. Additional world languages on legacy `langs = 0` shards: Hungarian, Greek, Indonesian, Arabic, Hebrew, Lithuanian, Turkish
    for (cc, city, street, hnr, lon, lat) in [
        ("hu", "Budapest", "Andrássy út", "12", 19.0630, 47.5060),
        ("hu", "Budapest", "Váci utca", "20", 19.0520, 47.4930),
        ("gr", "Αθήνα", "Λεωφόρος Κηφισίας", "44", 23.7700, 38.0000),
        ("id", "Jakarta", "Jalan Sudirman", "10", 106.8220, -6.2088),
        ("eg", "القاهرة", "شارع التحرير", "7", 31.2357, 30.0444),
        ("il", "תל אביב", "רחוב דיזנגוף", "50", 34.7740, 32.0780),
        ("lt", "Vilnius", "Vilniaus gatvė", "8", 25.2797, 54.6872),
        ("tr", "İstanbul", "İstiklal Caddesi", "99", 28.9784, 41.0335),
    ] {
        // group both HU streets into one shard
        if cc == "hu" && street == "Váci utca" {
            continue;
        }
        let mut b = Builder::new(cc, 0);
        b.add(&Place {
            kind: Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec![city.into()],
            cc: cc.into(),
            lon,
            lat,
            importance: 0.85,
            osm_type: b'R',
            osm_id: 100,
            ..Default::default()
        });
        let streets: Vec<(&str, &str)> = if cc == "hu" { vec![("Andrássy út", "12"), ("Váci utca", "20")] } else { vec![(street, hnr)] };
        for (idx, (st, hn)) in streets.into_iter().enumerate() {
            b.add(&Place {
                kind: Kind::Street,
                key: "highway".into(),
                value: "primary".into(),
                names: vec![st.into()],
                city: city.into(),
                cc: cc.into(),
                lon: lon + idx as f64 * 0.002,
                lat,
                importance: 0.4,
                osm_type: b'W',
                osm_id: 200 + idx as u64,
                ..Default::default()
            });
            b.add(&Place {
                kind: Kind::House,
                key: "place".into(),
                value: "house".into(),
                street: st.into(),
                housenumber: hn.into(),
                city: city.into(),
                cc: cc.into(),
                lon: lon + idx as f64 * 0.002 + 0.0001,
                lat: lat + 0.0001,
                osm_type: b'N',
                osm_id: 300 + idx as u64,
                ..Default::default()
            });
        }
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    }

    // 3. Custom build-time `--street-synonyms` TSV (e.g. Georgian custom shorthand "k." -> "kucha")
    let syn_path = dir.join("synonyms.tsv");
    std::fs::write(&syn_path, "# custom synonyms\nge\tquch.\tqucha\n").unwrap();
    let syn_map = text::load_synonyms(&syn_path).unwrap();
    {
        let mut b = Builder::new("ge", text::country_langs("ge"));
        b.synonyms = text::synonyms_for_cc(&syn_map, "ge");
        b.add(&Place {
            kind: Kind::Place,
            key: "place".into(),
            value: "city".into(),
            names: vec!["Tbilisi".into()],
            cc: "ge".into(),
            lon: 44.8271,
            lat: 41.7151,
            importance: 0.85,
            osm_type: b'R',
            osm_id: 40,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::Street,
            key: "highway".into(),
            value: "primary".into(),
            names: vec!["Rustaveli Qucha".into()],
            city: "Tbilisi".into(),
            cc: "ge".into(),
            lon: 44.8000,
            lat: 41.7000,
            importance: 0.4,
            osm_type: b'W',
            osm_id: 41,
            ..Default::default()
        });
        b.add(&Place {
            kind: Kind::House,
            key: "place".into(),
            value: "house".into(),
            street: "Rustaveli Qucha".into(),
            housenumber: "22".into(),
            city: "Tbilisi".into(),
            cc: "ge".into(),
            lon: 44.8001,
            lat: 41.7001,
            osm_type: b'N',
            osm_id: 42,
            ..Default::default()
        });
        b.finish(&dir.join("ge.idx"), "test").unwrap();
    }

    let w = World::open(&dir).unwrap();
    let check = |q: &str, want_name: &str, want_hnr: Option<&str>| {
        let hits = w.search(&Query { q: q.into(), limit: 5, typos: true, ..Default::default() });
        let json = w.photon_json(&hits, "");
        assert!(!hits.is_empty(), "query {q:?} returned no hits");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let props = &v["features"][0]["properties"];
        let got_name = props["street"].as_str().or_else(|| props["name"].as_str()).unwrap_or("");
        assert_eq!(got_name, want_name, "query {q:?} -> {json}");
        if let Some(hnr) = want_hnr {
            assert_eq!(props["housenumber"].as_str(), Some(hnr), "query {q:?} -> {json}");
        }
    };

    check("Kraków, ul. Floriańska 1", "ulica Floriańska", Some("1"));
    check("Kraków, ul. Grodzka 10", "Grodzka", Some("10"));
    check("Praha, ul. Na Příkopě", "Na Příkopě", None);
    check("Москва, ул. Садовая, 5", "Садовая улица", Some("5"));
    check("Озёрный пер.", "Озёрный переулок", None);
    check("Москва, пр-т Ленинский", "Ленинский проспект", None);
    check("Алматы, Абай көш., 15", "Абай көшесі", Some("15"));
    check("Budapest, Váci u. 20", "Váci utca", Some("20"));
    check("Αθήνα, Λεωφ. Κηφισίας 44", "Λεωφόρος Κηφισίας", Some("44"));
    check("Jakarta, Jl. Sudirman 10", "Jalan Sudirman", Some("10"));
    check("القاهرة، ش. التحرير 7", "شارع التحرير", Some("7"));
    check("תל אביב, רח' דיזנגוף 50", "רחוב דיזנגוף", Some("50"));
    check("Vilnius, Vilniaus g. 8", "Vilniaus gatvė", Some("8"));
    check("İstanbul, İstiklal Cad. 99", "İstiklal Caddesi", Some("99"));
    check("Tbilisi, Rustaveli quch. 22", "Rustaveli Qucha", Some("22"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn international_postcodes_routing_and_scoring() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-intl-pc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let build_one = |cc: &str, city: &str, street: &str, pc: &str, hn: &str, lon: f64, lat: f64| {
        let mut b = Builder::new(cc, tachyon::text::country_langs(cc));
        b.add(&Place {
            osm_type: b'N',
            osm_id: 1,
            kind: Kind::Place,
            names: vec![city.into()],
            lon,
            lat,
            importance: 0.7,
            key: "place".into(),
            value: "city".into(),
            cc: cc.into(),
            ..Default::default()
        });
        b.add(&Place {
            osm_type: b'W',
            osm_id: 2,
            kind: Kind::Street,
            names: vec![street.into()],
            city: city.into(),
            postcode: pc.into(),
            lon,
            lat,
            importance: 0.3,
            key: "highway".into(),
            value: "residential".into(),
            cc: cc.into(),
            ..Default::default()
        });
        b.add(&Place {
            osm_type: b'N',
            osm_id: 3,
            kind: Kind::House,
            street: street.into(),
            housenumber: hn.into(),
            city: city.into(),
            postcode: pc.into(),
            lon: lon + 0.0005,
            lat: lat + 0.0005,
            key: "place".into(),
            value: "house".into(),
            cc: cc.into(),
            ..Default::default()
        });
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    };

    build_one("ca", "Ottawa", "Sussex Drive", "K1A 0A2", "24", -75.694, 45.444);
    build_one("ie", "Dublin", "Grafton Street", "D02 X285", "15", -6.259, 53.342);
    build_one("br", "São Paulo", "Avenida Paulista", "01310-100", "1000", -46.656, -23.561);
    build_one("pt", "Lisboa", "Rua Augusta", "1100-053", "10", -9.137, 38.711);
    build_one("pl", "Kraków", "ulica Floriańska", "31-019", "1", 19.941, 50.064);
    build_one("cz", "Praha", "Václavské náměstí", "110 00", "12", 14.427, 50.081);
    build_one("se", "Stockholm", "Sveavägen", "111 22", "50", 18.062, 59.339);

    let w = World::open(&dir).unwrap();
    let check = |q: &str, want_cc: &str, want_street: &str, want_hnr: &str| {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "no hits for {q:?}");
        let json = w.photon_json(&hits, "");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let p = &v["features"][0]["properties"];
        assert_eq!(p["countrycode"].as_str(), Some(want_cc), "query {q:?} -> {json}");
        assert_eq!(p["street"].as_str(), Some(want_street), "query {q:?} -> {json}");
        assert_eq!(p["housenumber"].as_str(), Some(want_hnr), "query {q:?} -> {json}");
    };

    // Positionless routing + full address with international postcodes (including without city name!)
    check("24 Sussex Dr, K1A 0A2", "CA", "Sussex Drive", "24");
    check("15 Grafton Street, D02 X285", "IE", "Grafton Street", "15");
    check("Av. Paulista 1000, 01310-100", "BR", "Avenida Paulista", "1000");
    check("Rua Augusta 10, 1100-053", "PT", "Rua Augusta", "10");
    check("ul. Floriańska 1, 31-019 Kraków", "PL", "ulica Floriańska", "1");
    check("Václavské náměstí 12, 110 00 Praha", "CZ", "Václavské náměstí", "12");
    check("Sveavägen 50, 111 22 Stockholm", "SE", "Sveavägen", "50");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn house_number_interpolation_end_to_end() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-house-interp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", tachyon::text::country_langs("at"));
    b.add(&Place {
        osm_type: b'N',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Wien".into()],
        lon: 16.37,
        lat: 48.20,
        importance: 0.8,
        key: "place".into(),
        value: "city".into(),
        cc: "at".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'W',
        osm_id: 2,
        kind: Kind::Street,
        names: vec!["Musterstraße".into()],
        city: "Wien".into(),
        postcode: "1010".into(),
        lon: 16.3700,
        lat: 48.2000,
        importance: 0.3,
        key: "highway".into(),
        value: "residential".into(),
        cc: "at".into(),
        ..Default::default()
    });
    // Odd side: 45 at (16.3700, 48.2000) and 49 at (16.3740, 48.2000)
    // Even side: 46 at (16.3710, 48.2010) and 48 at (16.3730, 48.2010)
    for (oid, hn, lon, lat) in
        [(10, "45", 16.3700, 48.2000), (11, "46", 16.3710, 48.2010), (12, "48", 16.3730, 48.2010), (13, "49", 16.3740, 48.2000)]
    {
        b.add(&Place {
            osm_type: b'N',
            osm_id: oid,
            kind: Kind::House,
            street: "Musterstraße".into(),
            housenumber: hn.into(),
            city: "Wien".into(),
            postcode: "1010".into(),
            lon,
            lat,
            key: "place".into(),
            value: "house".into(),
            cc: "at".into(),
            ..Default::default()
        });
    }
    b.finish(&dir.join("at.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();

    // 1. Default (interpolate=false): missing 47 falls back to the street with no interpolated flag
    let hits_off = w.search(&Query { q: "Musterstraße 47 Wien".into(), limit: 3, typos: true, ..Default::default() });
    let json_off = w.photon_json(&hits_off, "");
    let v_off: serde_json::Value = serde_json::from_str(&json_off).unwrap();
    assert_eq!(v_off["features"][0]["properties"]["type"].as_str(), Some("street"));
    assert!(v_off["features"][0]["properties"].get("interpolated").is_none());

    // 2. Opt-in (interpolate=true): missing odd 47 interpolates strictly between odd 45 and 49 -> (16.3720, 48.2000)!
    let hits_on = w.search(&Query { q: "Musterstraße 47 Wien".into(), limit: 3, typos: true, interpolate: true, ..Default::default() });
    let json_on = w.photon_json(&hits_on, "");
    let json_tree = w.photon_json_tree(&hits_on, "");
    assert_eq!(json_on, json_tree, "photon_json and photon_json_tree must stay byte-identical");
    let v_on: serde_json::Value = serde_json::from_str(&json_on).unwrap();
    let p = &v_on["features"][0]["properties"];
    let coords = v_on["features"][0]["geometry"]["coordinates"].as_array().unwrap();
    assert_eq!(p["type"].as_str(), Some("house"));
    assert_eq!(p["street"].as_str(), Some("Musterstraße"));
    assert_eq!(p["housenumber"].as_str(), Some("47"));
    assert_eq!(p["interpolated"].as_bool(), Some(true));
    assert!((coords[0].as_f64().unwrap() - 16.3720).abs() < 1e-5, "coords={coords:?}");
    assert!((coords[1].as_f64().unwrap() - 48.2000).abs() < 1e-5, "coords={coords:?}");

    // 2b. Same with the house number as the last token ("city, street, number", #72): the opt-in means the
    // query is complete, so the trailing number is not treated as still being typed
    let hits_tail = w.search(&Query { q: "Wien, Musterstraße 47".into(), limit: 3, typos: true, interpolate: true, ..Default::default() });
    let v_tail: serde_json::Value = serde_json::from_str(&w.photon_json(&hits_tail, "")).unwrap();
    let p = &v_tail["features"][0]["properties"];
    let coords = v_tail["features"][0]["geometry"]["coordinates"].as_array().unwrap();
    assert_eq!(p["housenumber"].as_str(), Some("47"));
    assert_eq!(p["interpolated"].as_bool(), Some(true));
    assert!((coords[0].as_f64().unwrap() - 16.3720).abs() < 1e-5, "coords={coords:?}");
    assert!((coords[1].as_f64().unwrap() - 48.2000).abs() < 1e-5, "coords={coords:?}");

    // 3. Exact house 45 still wins with NO interpolated flag even when interpolate=true
    let hits_exact = w.search(&Query { q: "Musterstraße 45 Wien".into(), limit: 3, typos: true, interpolate: true, ..Default::default() });
    let v_exact: serde_json::Value = serde_json::from_str(&w.photon_json(&hits_exact, "")).unwrap();
    assert_eq!(v_exact["features"][0]["properties"]["housenumber"].as_str(), Some("45"));
    assert!(v_exact["features"][0]["properties"].get("interpolated").is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multilingual_poi_categories_end_to_end() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-multi-poi-cat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let add_poi = |cc: &str, city: &str, name: &str, key: &str, val: &str, lon: f64, lat: f64| {
        let mut b = Builder::new(cc, tachyon::text::country_langs(cc));
        b.add(&Place {
            osm_type: b'N',
            osm_id: 1,
            kind: Kind::Place,
            names: vec![city.into()],
            lon,
            lat,
            importance: 0.7,
            key: "place".into(),
            value: "city".into(),
            cc: cc.into(),
            ..Default::default()
        });
        b.add(&Place {
            osm_type: b'N',
            osm_id: 2,
            kind: Kind::Poi,
            names: vec![name.into()],
            city: city.into(),
            lon: lon + 0.001,
            lat: lat + 0.001,
            importance: 0.4,
            key: key.into(),
            value: val.into(),
            cc: cc.into(),
            ..Default::default()
        });
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    };
    add_poi("fr", "Paris", "Du Pain et des Idées", "shop", "bakery", 2.35, 48.86);
    add_poi("pl", "Kraków", "Pod Złotym Tygrysem", "amenity", "pharmacy", 19.94, 50.06);
    add_poi("tr", "İstanbul", "Boğaziçi Şifa", "amenity", "pharmacy", 28.98, 41.01);

    let w = World::open(&dir).unwrap();
    for (q, lon, lat, want) in [
        ("boulangerie", 2.35, 48.86, "Du Pain et des Idées"),
        ("apteka", 19.94, 50.06, "Pod Złotym Tygrysem"),
        ("eczane", 28.98, 41.01, "Boğaziçi Şifa"),
    ] {
        let hits = w.search(&Query { q: q.into(), lon: Some(lon), lat: Some(lat), limit: 3, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "no hits for {q:?}");
        let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
        assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some(want), "query {q:?} -> {v}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch_cli_and_http_end_to_end() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;
    use tachyon::build::{Kind, Place};

    let dir = std::env::temp_dir().join(format!("tachyon-batch-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("at", tachyon::text::country_langs("at"));
    b.add(&Place {
        osm_type: b'N',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Wien".into()],
        lon: 16.37,
        lat: 48.20,
        importance: 0.8,
        key: "place".into(),
        value: "city".into(),
        cc: "at".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'W',
        osm_id: 2,
        kind: Kind::Street,
        names: vec!["Ringstraße".into()],
        city: "Wien".into(),
        postcode: "1010".into(),
        lon: 16.372,
        lat: 48.202,
        importance: 0.3,
        key: "highway".into(),
        value: "primary".into(),
        cc: "at".into(),
        ..Default::default()
    });
    for (oid, hn, lon) in [(10, "10", 16.371), (11, "14", 16.375)] {
        b.add(&Place {
            osm_type: b'N',
            osm_id: oid,
            kind: Kind::House,
            street: "Ringstraße".into(),
            housenumber: hn.into(),
            city: "Wien".into(),
            postcode: "1010".into(),
            lon,
            lat: 48.202,
            key: "place".into(),
            value: "house".into(),
            cc: "at".into(),
            ..Default::default()
        });
    }
    b.finish(&dir.join("at.idx"), "test").unwrap();

    // 1. CLI batch engine (forward with interpolation + reverse)
    let w = World::open(&dir).unwrap();
    let csv_in = "id,q\n1,\"Ringstraße 10, Wien\"\n2,\"Ringstraße 12, Wien\"\n3,nonexistentzzzzz\n";
    let mut csv_out = Vec::new();
    let st = tachyon::batch::run_io(
        &w,
        csv_in.as_bytes(),
        &mut csv_out,
        &tachyon::batch::BatchOpts { threads: 2, interpolate: true, ..Default::default() },
    )
    .unwrap();
    assert_eq!(st.rows, 3);
    assert_eq!(st.matched, 2);
    assert_eq!(st.interpolated, 1);
    let out_str = String::from_utf8(csv_out).unwrap();
    let lines: Vec<&str> = out_str.lines().collect();
    assert_eq!(lines.len(), 4, "csv:\n{out_str}");
    assert!(lines[0].ends_with(",tachyon_score,tachyon_interpolated"));
    assert!(lines[1].contains(",10,Ringstraße,1010,Wien,AT,house,"));
    assert!(lines[2].contains(",12,Ringstraße,1010,Wien,AT,house,") && lines[2].ends_with(",true"));
    assert!(lines[3].starts_with("3,nonexistentzzzzz,"));

    let rev_in = "id\tlon\tlat\n1\t16.371\t48.202\n";
    let mut rev_out = Vec::new();
    let st_rev = tachyon::batch::run_io(
        &w,
        rev_in.as_bytes(),
        &mut rev_out,
        &tachyon::batch::BatchOpts { reverse: true, threads: 1, ..Default::default() },
    )
    .unwrap();
    assert_eq!(st_rev.matched, 1);
    assert!(String::from_utf8(rev_out).unwrap().contains("Ringstraße"));

    // 2. HTTP POST /batch + DoS/method security guards
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let bin = env!("CARGO_BIN_EXE_tachyon");
    let mut child = std::process::Command::new(bin)
        .args(["serve", "--data", dir.to_str().unwrap(), "--listen", &format!("127.0.0.1:{port}"), "--workers", "2", "--no-warm"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();

    let send_raw = |payload: &[u8]| -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.set_write_timeout(Some(Duration::from_secs(2))).unwrap();
        s.write_all(payload).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    };

    for _ in 0..100 {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) {
            let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
            if s.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").is_ok() {
                let mut buf = String::new();
                let _ = s.read_to_string(&mut buf);
                if buf.starts_with("HTTP/1.1 200") {
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    // Valid POST /batch with forward exact, forward interpolated, and reverse
    let body = r#"[{"q":"Ringstraße 10 Wien"},{"q":"Ringstraße 12 Wien","interpolate":true},{"reverse":true,"lon":16.371,"lat":48.202}]"#;
    let req = format!(
        "POST /batch HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let resp = send_raw(req.as_bytes());
    assert!(resp.starts_with("HTTP/1.1 200 OK"), "resp={resp}");
    let json_body = resp.split_once("\r\n\r\n").unwrap().1;
    let arr: serde_json::Value = serde_json::from_str(json_body).unwrap();
    assert_eq!(arr.as_array().unwrap().len(), 3);
    assert_eq!(arr[0]["features"][0]["properties"]["housenumber"].as_str(), Some("10"));
    assert_eq!(arr[1]["features"][0]["properties"]["housenumber"].as_str(), Some("12"));
    assert_eq!(arr[1]["features"][0]["properties"]["interpolated"].as_bool(), Some(true));
    assert_eq!(arr[2]["features"][0]["properties"]["street"].as_str(), Some("Ringstraße"));

    // Security checks: POST /api -> 405, missing Content-Length -> 411, >64KB -> 413, >100 items -> 400
    let r405 = send_raw(b"POST /api?q=Wien HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
    assert!(r405.starts_with("HTTP/1.1 405"), "r405={r405}");
    let r411 = send_raw(b"POST /batch HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    assert!(r411.starts_with("HTTP/1.1 411"), "r411={r411}");
    let r413 = send_raw(b"POST /batch HTTP/1.1\r\nHost: localhost\r\nContent-Length: 70000\r\nConnection: close\r\n\r\n");
    assert!(r413.starts_with("HTTP/1.1 413"), "r413={r413}");
    let many = format!("[{}]", vec![r#"{"q":"Wien"}"#; 101].join(","));
    let req400 = format!("POST /batch HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", many.len(), many);
    let r400 = send_raw(req400.as_bytes());
    assert!(r400.starts_with("HTTP/1.1 400"), "r400={r400}");

    // GET /api?interpolate=1 also works over HTTP
    let r_interp =
        send_raw(b"GET /api?q=Ringstra%C3%9Fe%2012%20Wien&interpolate=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    assert!(r_interp.starts_with("HTTP/1.1 200 OK") && r_interp.contains("\"interpolated\":true"), "r_interp={r_interp}");

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn global_official_address_registers_end_to_end() {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;
    use tachyon::build::{Kind, Place};

    let dir = std::env::temp_dir().join(format!("tachyon-global-regs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let reg_dir = dir.join("registers");
    let shard_dir = dir.join("shards");
    std::fs::create_dir_all(&reg_dir).unwrap();
    std::fs::create_dir_all(&shard_dir).unwrap();

    // 1. France BAN (.csv.gz, semicolon, rep="bis")
    {
        let mut gz = GzEncoder::new(std::fs::File::create(reg_dir.join("fr.csv.gz")).unwrap(), Compression::fast());
        writeln!(gz, "id;id_fantoir;numero;rep;nom_voie;code_postal;code_insee;nom_commune;lon;lat").unwrap();
        writeln!(gz, "75101_8235_00010_bis;75101_8235;10;bis;Rue de Rivoli;75001;75101;Paris;2.3522;48.8566").unwrap();
        gz.finish().unwrap();
    }

    // 2. Switzerland swisstopo (semicolon, LV95 EPSG:2056, ZIP_LABEL, ADR_STATUS filter)
    std::fs::write(
        reg_dir.join("ch_2056.csv"),
        "ADR_EGAID;STN_LABEL;ADR_NUMBER;ZIP_LABEL;COM_NAME;ADR_STATUS;ADR_EASTING;ADR_NORTHING\n\
         1;Bahnhofstrasse;10;8001 Zürich;Zürich;real;2683063.0;1247113.0\n\
         2;Bahnhofstrasse;999;8001 Zürich;Zürich;planned;2683099.0;1247199.0\n",
    )
    .unwrap();

    // 3. Netherlands Kadaster BAG (RD New EPSG:28992)
    std::fs::write(
        reg_dir.join("nl.csv"),
        "openbareruimtenaam,huisnummer,huisletter,huisnummertoevoeging,postcode,woonplaatsnaam,x,y\n\
         Damrak,12,a,,1012 LG,Amsterdam,121313.0,487360.0\n",
    )
    .unwrap();

    // 4. Germany state Hauskoordinaten (8-digit UTM33N)
    std::fs::write(
        reg_dir.join("de.csv"),
        "strassenname;hnr;adz;plz;ort;ostwert;nordwert\n\
         Unter den Linden;77;;10117;Berlin;33389922.0;5819696.0\n",
    )
    .unwrap();

    // 5. USA USDOT NAD (component street columns)
    std::fs::write(
        reg_dir.join("us.csv"),
        "Add_Number,St_PreDir,St_Name,St_PosTyp,Post_Comm,Post_Code,Longitude,Latitude\n\
         350,N,State,St,Chicago,60654,-87.6281,41.8885\n",
    )
    .unwrap();

    // 6. New Zealand LINZ (WKT POINT geometry)
    std::fs::write(
        reg_dir.join("nz.csv"),
        "full_address_number,full_road_name,suburb_locality,town_city,geometry_wkt\n\
         25,Lambton Quay,Pipitea,Wellington,\"POINT (174.7762 -41.2865)\"\n",
    )
    .unwrap();

    // 7. Overture Maps Addresses (.ndjson.zst, multi-country CA + AU)
    {
        let mut enc = zstd::stream::write::Encoder::new(std::fs::File::create(reg_dir.join("overture.ndjson.zst")).unwrap(), 1).unwrap();
        enc.write_all(
            br#"{"type":"Feature","geometry":{"type":"Point","coordinates":[-75.694,45.444]},"properties":{"country":"CA","street":"Sussex Drive","number":"24","postcode":"K1M 1M4","address_levels":["ON","Ottawa"],"sources":[{"dataset":"StatCan NAR"}]}}
{"type":"Feature","geometry":{"type":"Point","coordinates":[151.2153,-33.8568]},"properties":{"country":"AU","street":"Bennelong Point","number":"2","postcode":"2000","address_levels":["NSW","Sydney"],"sources":[{"dataset":"Geoscape G-NAF"}]}}
"#,
        )
        .unwrap();
        enc.finish().unwrap();
    }

    // Verify scan_dir discovers every file and matches per-country cleanly
    let specs = tachyon::register::scan_dir(&reg_dir).unwrap();
    assert_eq!(specs.len(), 7, "specs={specs:?}");

    let build_cc = |cc: &str, city: &str, lon: f64, lat: f64| {
        let mut b = Builder::new(cc, tachyon::text::country_langs(cc));
        for spec in &specs {
            if spec.matches_cc(cc) {
                let info = tachyon::register::read_into(&spec.path, cc, &mut b).unwrap();
                if info.numbers > 0 {
                    b.sources.push(info.source_label);
                }
            }
        }
        b.finish_registers();
        b.add(&Place {
            osm_type: b'N',
            osm_id: 1,
            kind: Kind::Place,
            names: vec![city.into()],
            lon,
            lat,
            importance: 0.8,
            key: "place".into(),
            value: "city".into(),
            cc: cc.into(),
            ..Default::default()
        });
        b.finish(&shard_dir.join(format!("{cc}.idx")), "test").unwrap();
    };

    build_cc("fr", "Paris", 2.3522, 48.8566);
    build_cc("ch", "Zürich", 8.5389, 47.3697);
    build_cc("nl", "Amsterdam", 4.8926, 52.3731);
    build_cc("de", "Berlin", 13.3777, 52.5163);
    build_cc("us", "Chicago", -87.6281, 41.8885);
    build_cc("nz", "Wellington", 174.7762, -41.2865);
    build_cc("ca", "Ottawa", -75.694, 45.444);
    build_cc("au", "Sydney", 151.2153, -33.8568);

    let w = World::open(&shard_dir).unwrap();
    let check = |q: &str, want_cc: &str, want_hnr: &str, want_lon: f64, want_lat: f64| {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "no hits for {q:?}");
        let json = w.photon_json(&hits, "");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let p = &v["features"][0]["properties"];
        let c = v["features"][0]["geometry"]["coordinates"].as_array().unwrap();
        assert_eq!(p["countrycode"].as_str(), Some(want_cc), "query {q:?} -> {json}");
        assert_eq!(p["housenumber"].as_str(), Some(want_hnr), "query {q:?} -> {json}");
        assert!((c[0].as_f64().unwrap() - want_lon).abs() < 0.01, "lon mismatch for {q:?}: {c:?}");
        assert!((c[1].as_f64().unwrap() - want_lat).abs() < 0.01, "lat mismatch for {q:?}: {c:?}");
    };

    check("10 bis Rue de Rivoli, 75001 Paris", "FR", "10 bis", 2.3522, 48.8566);
    check("Bahnhofstrasse 10, 8001 Zürich", "CH", "10", 8.5389, 47.3697);
    check("Damrak 12a, 1012 LG Amsterdam", "NL", "12a", 4.8926, 52.3731);
    check("Unter den Linden 77, 10117 Berlin", "DE", "77", 13.3777, 52.5163);
    check("350 N State St, Chicago 60654", "US", "350", -87.6281, 41.8885);
    check("25 Lambton Quay, Wellington", "NZ", "25", 174.7762, -41.2865);
    check("24 Sussex Dr, Ottawa K1M 1M4", "CA", "24", -75.694, 45.444);
    check("2 Bennelong Point, Sydney 2000", "AU", "2", 151.2153, -33.8568);

    // Verify planned swisstopo address 999 was skipped
    let planned = w.search(&Query { q: "Bahnhofstrasse 999, 8001 Zürich".into(), limit: 1, typos: true, ..Default::default() });
    let v_pl: serde_json::Value = serde_json::from_str(&w.photon_json(&planned, "")).unwrap();
    assert_ne!(v_pl["features"][0]["properties"]["housenumber"].as_str(), Some("999"));

    // Verify official source attribution was persisted into shard Meta.sources
    let ch_shard = w.shards.iter().find(|s| s.meta.cc == "ch").unwrap();
    assert!(ch_shard.meta.sources.iter().any(|s| s.contains("swisstopo")), "sources={:?}", ch_shard.meta.sources);
    let ca_shard = w.shards.iter().find(|s| s.meta.cc == "ca").unwrap();
    assert!(ca_shard.meta.sources.iter().any(|s| s.contains("StatCan NAR")), "sources={:?}", ca_shard.meta.sources);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn name_langs_and_promoted_extra_names_get_primary_ranking_weight() {
    // Regression test for #46:
    // A major city whose `--name-langs ru` translation matches the query ("Варшава" -> Warszawa) must receive
    // primary-class ranking weight so importance decides over a tiny rural hamlet whose primary local `name`
    // equals "Варшава", and `&lang=ru` / `&debug=1` must resolve localized display name + `name:ru` field.
    // Likewise, 4-column `--extra-names` with `name:<xx>` or `primary` promotes injected translations,
    // while `alt_name` stays second-class.
    let dir = std::env::temp_dir().join(format!("tachyon-issue46-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let dump_path = dir.join("dump.jsonl");
    let extra_path = dir.join("extra.tsv");
    let shard_dir = dir.join("shards");

    let dump_lines = concat!(
        r#"{"type":"CountryInfo","content":{"pl":{"name":"Polska","name:ru":"Польша"},"ru":{"name":"Россия","name:ru":"Россия"},"es":{"name":"España"}}}"#,
        "\n",
        // Major Polish capital: local name Warszawa, name:ru = Варшава, high importance
        r#"{"type":"Place","content":{"object_type":"R","object_id":336074,"osm_key":"place","osm_value":"city","country_code":"pl","importance":0.78,"centroid":[21.0122,52.2297],"name":{"name":"Warszawa","name:en":"Warsaw","name:ru":"Варшава"}}}"#,
        "\n",
        // Small rural Russian hamlet whose primary `name` is literally "Варшава", low importance
        r#"{"type":"Place","content":{"object_type":"N","object_id":999001,"osm_key":"place","osm_value":"hamlet","country_code":"ru","importance":0.22,"centroid":[60.5000,53.1000],"name":{"name":"Варшава"}}}"#,
        "\n",
        // Spanish city Girona without name:es in dump (promoted via --extra-names `name:es`) vs tiny namesake hamlet "Gerona"
        r#"{"type":"Place","content":{"object_type":"R","object_id":340850,"osm_key":"place","osm_value":"city","country_code":"es","importance":0.68,"centroid":[2.8214,41.9794],"name":{"name":"Girona"}}}"#,
        "\n",
        r#"{"type":"Place","content":{"object_type":"N","object_id":999002,"osm_key":"place","osm_value":"hamlet","country_code":"es","importance":0.20,"centroid":[-4.5000,40.1000],"name":{"name":"Gerona"}}}"#,
        "\n"
    );
    std::fs::write(&dump_path, dump_lines).unwrap();
    std::fs::write(&extra_path, "osm_type\tosm_id\tfield\tvalue\nrelation\t340850\tname:es\tGerona\n").unwrap();

    let bin = env!("CARGO_BIN_EXE_tachyon");
    let st = std::process::Command::new(bin)
        .args([
            "build",
            "--dump",
            dump_path.to_str().unwrap(),
            "--out",
            shard_dir.to_str().unwrap(),
            "--world",
            "--name-langs",
            "ru,es",
            "--extra-names",
            extra_path.to_str().unwrap(),
            "--threads",
            "2",
        ])
        .status()
        .unwrap();
    assert!(st.success(), "tachyon build failed");

    let w = World::open(&shard_dir).unwrap();

    // 1. "Варшава": Warsaw (PL, imp 0.78 via name:ru) must beat rural hamlet Варшава (RU, imp 0.22)
    let q_ru = Query { q: "Варшава".into(), limit: 5, typos: true, ..Default::default() };
    let hits_ru = w.search(&q_ru);
    assert!(hits_ru.len() >= 2, "expected both Warsaw and hamlet, got {}", hits_ru.len());
    let json_ru = w.photon_json_debug(&hits_ru, "ru", &q_ru);
    let v_ru: serde_json::Value = serde_json::from_str(&json_ru).unwrap();
    assert_eq!(v_ru["features"][0]["properties"]["countrycode"].as_str(), Some("PL"), "Warsaw must rank #1: {json_ru}");
    assert_eq!(v_ru["features"][0]["properties"]["name"].as_str(), Some("Варшава"), "lang=ru must return localized name: {json_ru}");
    let mf = v_ru["features"][0]["properties"]["debug"]["matched_fields"].as_array().unwrap();
    assert!(mf.iter().any(|x| x.as_str() == Some("name:ru")), "debug must report name:ru: {json_ru}");
    assert_eq!(v_ru["features"][1]["properties"]["countrycode"].as_str(), Some("RU"));

    // 2. "Gerona": Girona (ES, imp 0.68 promoted via --extra-names `name:es`) must beat hamlet Gerona (imp 0.20)
    let q_es = Query { q: "Gerona".into(), limit: 5, typos: true, ..Default::default() };
    let hits_es = w.search(&q_es);
    assert!(hits_es.len() >= 2, "expected both Girona and hamlet, got {}", hits_es.len());
    let json_es = w.photon_json_debug(&hits_es, "es", &q_es);
    let v_es: serde_json::Value = serde_json::from_str(&json_es).unwrap();
    assert_eq!(v_es["features"][0]["properties"]["osm_id"].as_u64(), Some(340850), "Girona must rank #1: {json_es}");
    assert_eq!(v_es["features"][0]["properties"]["name"].as_str(), Some("Gerona"), "lang=es must return promoted name: {json_es}");
    let mf_es = v_es["features"][0]["properties"]["debug"]["matched_fields"].as_array().unwrap();
    assert!(mf_es.iter().any(|x| x.as_str() == Some("name:es")), "debug must report name:es: {json_es}");

    // 3. Verify photon_json and photon_json_tree stay byte-identical with custom lang=ru
    assert_eq!(w.photon_json(&hits_ru, "ru"), w.photon_json_tree(&hits_ru, "ru"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn trailing_prefix_not_hijacked_by_short_street_abbreviations() {
    use tachyon::build::{Kind, Place};
    // Regression test for #49:
    // Typing `<postcode> Ch` in Switzerland (DE|FR|IT) must match `Chur`, `Cham`, `Château-d'Oex` via live
    // prefix autocomplete instead of destructively rewriting `ch` -> `chemin` and returning only `Chemin ...`
    // streets. Non-last abbreviations (`Ch du Bisse`), explicit trailing periods (`7000 Ch.`), non-prefix
    // abbreviations (`Berlin Hbf`), and multi-word street kinds (`Mariahilfer Str`) must keep working.
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-issue49", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Swiss shard (DE | FR | IT): Chur (7000), Cham (6330), Château-d'Oex (1660), plus competing Chemin streets
    let mut ch = Builder::new("ch", text::country_langs("ch"));
    ch.add(&Place {
        osm_type: b'N',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Chur".into()],
        postcode: "7000".into(),
        lon: 9.5329,
        lat: 46.8499,
        importance: 0.65,
        key: "place".into(),
        value: "town".into(),
        cc: "ch".into(),
        ..Default::default()
    });
    ch.add(&Place {
        osm_type: b'N',
        osm_id: 2,
        kind: Kind::Place,
        names: vec!["Cham".into()],
        postcode: "6330".into(),
        lon: 8.4636,
        lat: 47.1821,
        importance: 0.55,
        key: "place".into(),
        value: "town".into(),
        cc: "ch".into(),
        ..Default::default()
    });
    ch.add(&Place {
        osm_type: b'N',
        osm_id: 3,
        kind: Kind::Place,
        names: vec!["Château-d'Oex".into()],
        postcode: "1660".into(),
        lon: 7.1361,
        lat: 46.4733,
        importance: 0.48,
        key: "place".into(),
        value: "village".into(),
        cc: "ch".into(),
        ..Default::default()
    });
    ch.add(&Place {
        osm_type: b'W',
        osm_id: 4,
        kind: Kind::Street,
        names: vec!["Chemin du Bisse".into()],
        city: "Nendaz".into(),
        postcode: "1997".into(),
        lon: 7.304,
        lat: 46.188,
        importance: 0.35,
        key: "highway".into(),
        value: "path".into(),
        cc: "ch".into(),
        ..Default::default()
    });
    ch.finish(&dir.join("ch.idx"), "test").unwrap();

    // German shard: Dresden (01067), Stuttgart (70173), Sankt Pölten-style Sankt town (3100), Berlin Hauptbahnhof, Mariahilfer Straße
    let mut de = Builder::new("de", text::country_langs("de"));
    de.add(&Place {
        osm_type: b'N',
        osm_id: 10,
        kind: Kind::Place,
        names: vec!["Dresden".into()],
        postcode: "01067".into(),
        lon: 13.7373,
        lat: 51.0504,
        importance: 0.75,
        key: "place".into(),
        value: "city".into(),
        cc: "de".into(),
        ..Default::default()
    });
    de.add(&Place {
        osm_type: b'N',
        osm_id: 11,
        kind: Kind::Place,
        names: vec!["Stuttgart".into()],
        postcode: "70173".into(),
        lon: 9.1829,
        lat: 48.7758,
        importance: 0.76,
        key: "place".into(),
        value: "city".into(),
        cc: "de".into(),
        ..Default::default()
    });
    de.add(&Place {
        osm_type: b'N',
        osm_id: 12,
        kind: Kind::Place,
        names: vec!["Sankt Augustin".into()],
        postcode: "53757".into(),
        lon: 7.186,
        lat: 50.77,
        importance: 0.55,
        key: "place".into(),
        value: "town".into(),
        cc: "de".into(),
        ..Default::default()
    });
    de.add(&Place {
        osm_type: b'N',
        osm_id: 13,
        kind: Kind::Poi,
        names: vec!["Berlin Hauptbahnhof".into()],
        city: "Berlin".into(),
        postcode: "10557".into(),
        lon: 13.3695,
        lat: 52.5251,
        importance: 0.65,
        key: "railway".into(),
        value: "station".into(),
        cc: "de".into(),
        ..Default::default()
    });
    de.add(&Place {
        osm_type: b'W',
        osm_id: 14,
        kind: Kind::Street,
        names: vec!["Doktorstraße".into()],
        city: "München".into(),
        postcode: "80331".into(),
        lon: 11.576,
        lat: 48.137,
        importance: 0.30,
        key: "highway".into(),
        value: "residential".into(),
        cc: "de".into(),
        ..Default::default()
    });
    de.add(&Place {
        osm_type: b'W',
        osm_id: 15,
        kind: Kind::Street,
        names: vec!["Mariahilfer Straße".into()],
        city: "Berlin".into(),
        postcode: "10115".into(),
        lon: 13.38,
        lat: 52.53,
        importance: 0.40,
        key: "highway".into(),
        value: "tertiary".into(),
        cc: "de".into(),
        ..Default::default()
    });
    de.finish(&dir.join("de.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let top_name = |q: &str| -> String {
        let hits = w.search(&Query { q: q.into(), limit: 5, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "expected hits for {q:?}");
        let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
        v["features"][0]["properties"]["name"].as_str().unwrap_or("").to_string()
    };

    // Issue #49 Swiss postcode + `Ch` prefixes
    assert_eq!(top_name("7000 Ch"), "Chur");
    assert_eq!(top_name("6330 Ch"), "Cham");
    assert_eq!(top_name("1660 Ch"), "Château-d'Oex");

    // Non-last abbreviation and explicit dot still expand `ch` -> `chemin`
    assert_eq!(top_name("Ch du Bisse"), "Chemin du Bisse");
    assert_eq!(top_name("7000 Ch."), "Chemin du Bisse");

    // German postcode + short abbreviation prefixes (`Dr` -> Dresden, `St` -> Stuttgart AND Sankt Augustin)
    assert_eq!(top_name("01067 Dr"), "Dresden");
    assert_eq!(top_name("70173 St"), "Stuttgart");
    assert_eq!(top_name("53757 St"), "Sankt Augustin");

    // Non-prefix abbreviation (`Hbf` -> Hauptbahnhof) and multi-word street kind (`Mariahilfer Str`) still work
    assert_eq!(top_name("Berlin Hbf"), "Berlin Hauptbahnhof");
    assert_eq!(top_name("Mariahilfer Str"), "Mariahilfer Straße");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn poi_landmark_importance_long_prefix_and_accessory_replacement() {
    use tachyon::build::{landmark_importance, Kind, Place};
    use tachyon::category;
    use tachyon::world::Filter;

    // 1. Unit assertions for landmark_importance and category::tier
    assert_eq!(landmark_importance(0, false), 0.0);
    assert_eq!(landmark_importance(2, false), 0.0);
    assert!((landmark_importance(0, true) - 0.11).abs() < 1e-6);
    assert!((landmark_importance(3, false) - 0.21).abs() < 1e-6);
    assert!((landmark_importance(10, true) - 0.30).abs() < 1e-6);
    assert!(landmark_importance(50, true) < 0.38, "must stay below world-shard cut-off");
    assert_eq!(category::tier("tourism", "museum"), 1);
    assert_eq!(category::tier("historic", "castle"), 1);
    assert_eq!(category::tier("historic", "boundary_stone"), 0);
    assert_eq!(category::tier("highway", "bus_stop"), -1);
    assert_eq!(category::tier("amenity", "parking"), -1);
    assert_eq!(category::tier("tourism", "information"), -1);

    // 2. End-to-end shard test: accessory penalty, 400m same-name replacement, tag-filter exemption, long prefix
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-pr51", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut b = Builder::new("at", text::country_langs("at"));
    // Same-name bus stop (accessory) with artificially slightly higher importance right next to the real palace
    b.add(&Place {
        osm_type: b'N',
        osm_id: 1001,
        kind: Kind::Poi,
        names: vec!["Schloss Schönbrunn".into()],
        city: "Wien".into(),
        postcode: "1130".into(),
        lon: 16.3122,
        lat: 48.1858,
        importance: 0.45,
        key: "highway".into(),
        value: "bus_stop".into(),
        cc: "at".into(),
        ..Default::default()
    });
    // Real palace 100m away with slightly lower importance (within REPRESENT=0.5)
    b.add(&Place {
        osm_type: b'W',
        osm_id: 1002,
        kind: Kind::Poi,
        names: vec!["Schloss Schönbrunn".into()],
        city: "Wien".into(),
        postcode: "1130".into(),
        lon: 16.3120,
        lat: 48.1848,
        importance: 0.35,
        key: "historic".into(),
        value: "castle".into(),
        cc: "at".into(),
        ..Default::default()
    });
    // Long-word landmark vs short exact namesake for long-prefix scoring (>= 10 typed chars)
    b.add(&Place {
        osm_type: b'W',
        osm_id: 2001,
        kind: Kind::Poi,
        names: vec!["Kunsthistorisches Museum".into()],
        city: "Wien".into(),
        postcode: "1010".into(),
        lon: 16.3618,
        lat: 48.2038,
        importance: 0.55,
        key: "tourism".into(),
        value: "museum".into(),
        cc: "at".into(),
        ..Default::default()
    });
    b.finish(&dir.join("at.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();

    // Searching "Schloss Schönbrunn" must return the castle (osm_id 1002), not the bus_stop (1001), deduplicated to 1
    let hits = w.search(&Query { q: "Schloss Schönbrunn".into(), limit: 5, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
    let feats = v["features"].as_array().unwrap();
    assert_eq!(feats.len(), 1, "same-name accessory within 400m must collapse to landmark: {v}");
    assert_eq!(feats[0]["properties"]["osm_id"].as_u64(), Some(1002), "expected castle over bus_stop: {v}");
    assert_eq!(feats[0]["properties"]["osm_value"].as_str(), Some("castle"));

    // Explicit osm_tag=highway:bus_stop filter must still return the bus stop cleanly
    let bus_hits = w.search(&Query {
        q: "Schloss Schönbrunn".into(),
        limit: 5,
        typos: true,
        filter: Some(Filter::parse(&["highway:bus_stop"], &[]).into()),
        ..Default::default()
    });
    let vb: serde_json::Value = serde_json::from_str(&w.photon_json(&bus_hits, "de")).unwrap();
    assert_eq!(vb["features"][0]["properties"]["osm_id"].as_u64(), Some(1001), "tag filter must return bus_stop: {vb}");

    // Long prefix (>= 10 chars) must score strongly and return the landmark
    let pfx_hits = w.search(&Query { q: "Kunsthistoris".into(), limit: 3, typos: true, ..Default::default() });
    assert!(!pfx_hits.is_empty());
    let vp: serde_json::Value = serde_json::from_str(&w.photon_json(&pfx_hits, "de")).unwrap();
    assert_eq!(vp["features"][0]["properties"]["osm_id"].as_u64(), Some(2001));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cjk_prefecture_address_not_overwritten_by_without_words() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon_cjk_pref_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut b = Builder::new("jp", 0);
    b.add(&Place {
        osm_type: b'W',
        osm_id: 5001,
        kind: Kind::Street,
        names: vec!["岩村田".into()],
        city: "佐久市".into(),
        state: "長野県".into(),
        postcode: "385-0022".into(),
        lon: 138.476,
        lat: 36.273,
        importance: 0.10,
        key: "highway".into(),
        value: "residential".into(),
        cc: "jp".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 5002,
        kind: Kind::House,
        street: "岩村田".into(),
        housenumber: "2208-6".into(),
        city: "佐久市".into(),
        state: "長野県".into(),
        postcode: "385-0022".into(),
        lon: 138.476,
        lat: 36.273,
        key: "place".into(),
        value: "house".into(),
        cc: "jp".into(),
        ..Default::default()
    });
    // POI whose name contains the cross-boundary prefecture+city bigram ("県佐"): previously matched by
    // `without_words` and discarded the exact street + house number hit from `run()`.
    b.add(&Place {
        osm_type: b'N',
        osm_id: 5003,
        kind: Kind::Poi,
        names: vec!["長野県佐久児童相談所".into()],
        street: "岩村田".into(),
        city: "佐久市".into(),
        state: "長野県".into(),
        postcode: "385-0022".into(),
        lon: 138.477,
        lat: 36.274,
        importance: 0.0,
        key: "office".into(),
        value: "government".into(),
        cc: "jp".into(),
        ..Default::default()
    });
    b.finish(&dir.join("jp.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let hits = w.search(&Query { q: "長野県佐久市岩村田2208-6".into(), limit: 5, typos: true, ..Default::default() });
    assert!(!hits.is_empty());
    let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    let p0 = &v["features"][0]["properties"];
    assert_eq!(p0["street"].as_str(), Some("岩村田"), "expected street house match first: {v}");
    assert_eq!(p0["housenumber"].as_str(), Some("2208-6"), "expected exact house number: {v}");
    assert_eq!(p0["osm_id"].as_u64(), Some(5002), "expected house osm_id: {v}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn french_postal_abbr_and_adjacent_subpostcode_house_ranking() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon_issue59_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // FR shard: "all du merisier 88 93600 aulnay sous bois france" must resolve to "Allée du Merisier 88"
    let mut b_fr = Builder::new("fr", text::country_langs("fr"));
    b_fr.add(&Place {
        osm_type: b'W',
        osm_id: 6001,
        kind: Kind::Street,
        names: vec!["Allée du Merisier".into()],
        city: "Aulnay-sous-Bois".into(),
        postcode: "93600".into(),
        lon: 2.495,
        lat: 48.951,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b_fr.add(&Place {
        osm_type: b'N',
        osm_id: 6002,
        kind: Kind::House,
        street: "Allée du Merisier".into(),
        housenumber: "88".into(),
        city: "Aulnay-sous-Bois".into(),
        postcode: "93600".into(),
        lon: 2.495,
        lat: 48.951,
        key: "place".into(),
        value: "house".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b_fr.finish(&dir.join("fr.idx"), "test").unwrap();

    // Bilingual CA shard (EN | FR): literal English "All Saints" must still match cleanly
    let mut b_ca = Builder::new("ca", text::country_langs("ca"));
    b_ca.add(&Place {
        osm_type: b'N',
        osm_id: 6101,
        kind: Kind::Poi,
        names: vec!["All Saints Church".into()],
        city: "Ottawa".into(),
        postcode: "K1N 7Y6".into(),
        lon: -75.68,
        lat: 45.43,
        importance: 0.25,
        key: "amenity".into(),
        value: "place_of_worship".into(),
        cc: "ca".into(),
        ..Default::default()
    });
    b_ca.finish(&dir.join("ca.idx"), "test").unwrap();

    // BE shard: street crossing sub-postcode line (4802 Heusy vs 4800 Verviers, Heusy) + non-adjacent guard (9940 vs 9032)
    let mut b_be = Builder::new("be", text::country_langs("be"));
    b_be.add(&Place {
        osm_type: b'W',
        osm_id: 6201,
        kind: Kind::Street,
        names: vec!["Avenue des Tilleuls".into()],
        city: "Heusy".into(),
        district: "Heusy".into(),
        county: "Verviers".into(),
        postcode: "4802".into(),
        lon: 5.861,
        lat: 50.578,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        cc: "be".into(),
        ..Default::default()
    });
    b_be.add(&Place {
        osm_type: b'N',
        osm_id: 6202,
        kind: Kind::House,
        street: "Avenue des Tilleuls".into(),
        housenumber: "18".into(),
        city: "Heusy".into(),
        district: "Heusy".into(),
        county: "Verviers".into(),
        postcode: "4802".into(),
        lon: 5.861,
        lat: 50.578,
        key: "place".into(),
        value: "house".into(),
        cc: "be".into(),
        ..Default::default()
    });
    b_be.add(&Place {
        osm_type: b'W',
        osm_id: 6203,
        kind: Kind::Street,
        names: vec!["Avenue des Tilleuls".into()],
        city: "Verviers".into(),
        district: "Heusy".into(),
        county: "Verviers".into(),
        postcode: "4800".into(),
        lon: 5.862,
        lat: 50.578,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        cc: "be".into(),
        ..Default::default()
    });
    b_be.add(&Place {
        osm_type: b'N',
        osm_id: 6204,
        kind: Kind::House,
        street: "Avenue des Tilleuls".into(),
        housenumber: "22".into(),
        city: "Verviers".into(),
        district: "Heusy".into(),
        county: "Verviers".into(),
        postcode: "4800".into(),
        lon: 5.862,
        lat: 50.578,
        key: "place".into(),
        value: "house".into(),
        cc: "be".into(),
        ..Default::default()
    });
    // Non-adjacent postcode guard: unmapped house 48 in 9940 Evergem must NOT jump to 9032 Gent
    b_be.add(&Place {
        osm_type: b'W',
        osm_id: 6301,
        kind: Kind::Street,
        names: vec!["Spoorwegstraat".into()],
        city: "Evergem".into(),
        postcode: "9940".into(),
        lon: 3.706,
        lat: 51.107,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        cc: "be".into(),
        ..Default::default()
    });
    b_be.add(&Place {
        osm_type: b'N',
        osm_id: 6302,
        kind: Kind::House,
        street: "Spoorwegstraat".into(),
        housenumber: "46".into(),
        city: "Evergem".into(),
        postcode: "9940".into(),
        lon: 3.706,
        lat: 51.107,
        key: "place".into(),
        value: "house".into(),
        cc: "be".into(),
        ..Default::default()
    });
    b_be.add(&Place {
        osm_type: b'W',
        osm_id: 6303,
        kind: Kind::Street,
        names: vec!["Spoorwegstraat".into()],
        city: "Gent".into(),
        postcode: "9032".into(),
        lon: 3.71,
        lat: 51.09,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        cc: "be".into(),
        ..Default::default()
    });
    b_be.add(&Place {
        osm_type: b'N',
        osm_id: 6304,
        kind: Kind::House,
        street: "Spoorwegstraat".into(),
        housenumber: "48".into(),
        city: "Gent".into(),
        postcode: "9032".into(),
        lon: 3.71,
        lat: 51.09,
        key: "place".into(),
        value: "house".into(),
        cc: "be".into(),
        ..Default::default()
    });
    b_be.finish(&dir.join("be.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();

    // Case 2: French "all" abbreviation expands to "allee" without rebuilding
    let hits = w.search(&Query { q: "all du merisier 88 93600 aulnay sous bois".into(), limit: 5, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "fr")).unwrap();
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Allée du Merisier"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("88"), "{v}");

    // Bilingual CA shard: literal "All Saints Church" stays intact
    let hits_ca = w.search(&Query { q: "All Saints Church Ottawa".into(), limit: 3, typos: true, ..Default::default() });
    let v_ca: serde_json::Value = serde_json::from_str(&w.photon_json(&hits_ca, "en")).unwrap();
    assert_eq!(v_ca["features"][0]["properties"]["name"].as_str(), Some("All Saints Church"), "{v_ca}");

    // Case 3: both query orders resolve to house 22 across the 4802/4800 sub-postcode boundary inside Verviers
    for q in ["avenue des tilleuls 22 4802 verviers", "4802 verviers avenue des tilleuls 22"] {
        let h = w.search(&Query { q: q.into(), limit: 5, typos: true, ..Default::default() });
        let vb: serde_json::Value = serde_json::from_str(&w.photon_json(&h, "fr")).unwrap();
        assert_eq!(vb["features"][0]["properties"]["street"].as_str(), Some("Avenue des Tilleuls"), "{q}: {vb}");
        assert_eq!(vb["features"][0]["properties"]["housenumber"].as_str(), Some("22"), "{q}: {vb}");
    }

    // Exact postcode + house still wins cleanly
    let h18 = w.search(&Query { q: "avenue des tilleuls 18 4802 heusy".into(), limit: 5, typos: true, ..Default::default() });
    let v18: serde_json::Value = serde_json::from_str(&w.photon_json(&h18, "fr")).unwrap();
    assert_eq!(v18["features"][0]["properties"]["housenumber"].as_str(), Some("18"), "{v18}");
    assert_eq!(v18["features"][0]["properties"]["postcode"].as_str(), Some("4802"), "{v18}");

    // Case 1 guard: unmapped house 48 in 9940 Evergem stays on 9940 street, never jumps to 9032 Gent
    let h48 = w.search(&Query { q: "spoorwegstraat 48 9940".into(), limit: 5, typos: true, ..Default::default() });
    let v48: serde_json::Value = serde_json::from_str(&w.photon_json(&h48, "nl")).unwrap();
    assert_eq!(v48["features"][0]["properties"]["postcode"].as_str(), Some("9940"), "{v48}");
    assert_eq!(v48["features"][0]["properties"]["city"].as_str(), Some("Evergem"), "{v48}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn french_afnor_abbreviations_and_street_number_matching_house_number() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-test-{}-issue60", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut b = Builder::new("fr", text::FR);
    let cases = [
        (7101, "Rue Saint-Dominique", "145", "75007", "Paris", 2.303, 48.859),
        (7102, "Chemin de la Bruyère", "77", "37340", "Ambillou", 0.448, 47.448),
        (7103, "Hameau du Pont Blanc", "19", "59520", "Marquette-lez-Lille", 3.066, 50.675),
        (7104, "Lotissement les Sources", "14", "84350", "Courthézon", 4.884, 44.088),
        (7105, "Passage de l'Imprimerie", "67", "34070", "Montpellier", 3.872, 43.599),
        (7106, "Avenue du 3 Septembre", "3", "06320", "Cap-d'Ail", 7.405, 43.721),
    ];
    for (id, street, hn, pc, city, lon, lat) in cases {
        b.add(&Place {
            osm_type: b'W',
            osm_id: id,
            kind: Kind::Street,
            names: vec![street.into()],
            city: city.into(),
            postcode: pc.into(),
            lon,
            lat,
            importance: 0.1,
            key: "highway".into(),
            value: "residential".into(),
            cc: "fr".into(),
            ..Default::default()
        });
        b.add(&Place {
            osm_type: b'N',
            osm_id: id + 1000,
            kind: Kind::House,
            street: street.into(),
            housenumber: hn.into(),
            city: city.into(),
            postcode: pc.into(),
            lon,
            lat,
            key: "place".into(),
            value: "house".into(),
            cc: "fr".into(),
            ..Default::default()
        });
    }
    b.finish(&dir.join("fr.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    for (q, want_street, want_hn) in [
        ("r saint dominique 145 75007 paris", "Rue Saint-Dominique", "145"),
        ("che de la bruyere 77 37340 ambillou", "Chemin de la Bruyère", "77"),
        ("ham du pont blanc 19 59520 marquette lez lille", "Hameau du Pont Blanc", "19"),
        ("lot les sources 14 84350 courthezon", "Lotissement les Sources", "14"),
        ("pas de l'imprimerie 67 34070 montpellier", "Passage de l'Imprimerie", "67"),
        ("av du 3 septembre 3 06320 cap d ail", "Avenue du 3 Septembre", "3"),
    ] {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "fr")).unwrap();
        assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some(want_street), "{q}: {v}");
        assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some(want_hn), "{q}: {v}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn register_without_postcode_inherits_and_splits_osm_postcodes() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-reg-no-pc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let build_once = |out_name: &str| {
        let mut b = Builder::new("de", tachyon::text::DE);
        // 1. Register street without postcode + OSM houses carrying 69117 (Hauptstraße, Heidelberg)
        b.add_register_street(tachyon::build::RegisterStreet {
            names: vec!["Hauptstraße".into()],
            postcode: String::new(),
            city: "Heidelberg".into(),
            district: String::new(),
            cc: "de".into(),
            numbers: vec![("1".into(), 8.6941, 49.4106), ("2".into(), 8.6943, 49.4107)],
        });
        // 2. Long register street without postcode spanning 69120 (majority) and 69121 (minority)
        b.add_register_street(tachyon::build::RegisterStreet {
            names: vec!["Berliner Straße".into()],
            postcode: String::new(),
            city: "Heidelberg".into(),
            district: String::new(),
            cc: "de".into(),
            numbers: vec![("10".into(), 8.6860, 49.4150), ("12".into(), 8.6861, 49.4155), ("90".into(), 8.6870, 49.4230)],
        });
        // 3. Register street without postcode matched only by an OSM street way (0 OSM houses)
        b.add_register_street(tachyon::build::RegisterStreet {
            names: vec!["Königstraße".into()],
            postcode: String::new(),
            city: "Stuttgart".into(),
            district: String::new(),
            cc: "de".into(),
            numbers: vec![("10".into(), 9.1770, 48.7775)],
        });
        // 4. Pure register street without postcode, 0 OSM street way and 0 OSM houses, near a 50667 POI in Köln
        b.add_register_street(tachyon::build::RegisterStreet {
            names: vec!["Schildergasse".into()],
            postcode: String::new(),
            city: "Köln".into(),
            district: String::new(),
            cc: "de".into(),
            numbers: vec![("10".into(), 6.9530, 50.9365)],
        });
        // 5. Control: register street WITH its own postcode ("10117") must keep it untouched
        b.add_register_street(tachyon::build::RegisterStreet {
            names: vec!["Friedrichstraße".into()],
            postcode: "10117".into(),
            city: "Berlin".into(),
            district: String::new(),
            cc: "de".into(),
            numbers: vec![("5".into(), 13.3888, 52.5170)],
        });
        b.finish_registers();

        // OSM houses for Hauptstraße (69117)
        for (id, hn, lon, lat) in [(101, "1", 8.6941, 49.4106), (102, "3", 8.6945, 49.4108)] {
            b.add(&Place {
                osm_type: b'N',
                osm_id: id,
                kind: Kind::House,
                street: "Hauptstraße".into(),
                housenumber: hn.into(),
                city: "Heidelberg".into(),
                postcode: "69117".into(),
                lon,
                lat,
                key: "place".into(),
                value: "house".into(),
                cc: "de".into(),
                ..Default::default()
            });
        }
        // OSM houses for Berliner Straße: two in 69120, one in 69121
        for (id, hn, pc, lon, lat) in
            [(201, "10", "69120", 8.6860, 49.4150), (202, "12", "69120", 8.6861, 49.4155), (203, "90", "69121", 8.6870, 49.4230)]
        {
            b.add(&Place {
                osm_type: b'N',
                osm_id: id,
                kind: Kind::House,
                street: "Berliner Straße".into(),
                housenumber: hn.into(),
                city: "Heidelberg".into(),
                postcode: pc.into(),
                lon,
                lat,
                key: "place".into(),
                value: "house".into(),
                cc: "de".into(),
                ..Default::default()
            });
        }
        // OSM street way for Königstraße (70173), no OSM houses
        b.add(&Place {
            osm_type: b'W',
            osm_id: 301,
            kind: Kind::Street,
            names: vec!["Königstraße".into()],
            city: "Stuttgart".into(),
            postcode: "70173".into(),
            lon: 9.1770,
            lat: 48.7775,
            importance: 0.3,
            key: "highway".into(),
            value: "pedestrian".into(),
            cc: "de".into(),
            ..Default::default()
        });
        // Nearby OSM POI in Köln carrying 50667 (no OSM street or house for Schildergasse)
        b.add(&Place {
            osm_type: b'N',
            osm_id: 401,
            kind: Kind::Poi,
            names: vec!["Kaufhaus Köln".into()],
            city: "Köln".into(),
            postcode: "50667".into(),
            lon: 6.9532,
            lat: 50.9366,
            importance: 0.2,
            key: "shop".into(),
            value: "department_store".into(),
            cc: "de".into(),
            ..Default::default()
        });
        // Control: OSM house with a conflicting postcode on a register street that already has "10117"
        b.add(&Place {
            osm_type: b'N',
            osm_id: 501,
            kind: Kind::House,
            street: "Friedrichstraße".into(),
            housenumber: "5".into(),
            city: "Berlin".into(),
            postcode: "10115".into(),
            lon: 13.3888,
            lat: 52.5170,
            key: "place".into(),
            value: "house".into(),
            cc: "de".into(),
            ..Default::default()
        });
        let p = dir.join(out_name);
        b.finish(&p, "test").unwrap();
        p
    };

    let p1 = build_once("de1.idx");
    let p2 = build_once("de2.idx");
    assert_eq!(std::fs::read(&p1).unwrap(), std::fs::read(&p2).unwrap(), "build must remain byte-reproducible");

    let w = World::open(&p1).unwrap();
    let check_pc = |q: &str, want_pc: &str, want_hn: &str| {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        assert!(!hits.is_empty(), "no hits for {q:?}");
        let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "de")).unwrap();
        let props = &v["features"][0]["properties"];
        assert_eq!(props["postcode"].as_str(), Some(want_pc), "{q}: {v}");
        assert_eq!(props["housenumber"].as_str(), Some(want_hn), "{q}: {v}");
    };

    check_pc("Hauptstraße 1 Heidelberg", "69117", "1");
    check_pc("Hauptstraße 2 Heidelberg", "69117", "2");
    check_pc("Berliner Straße 10 Heidelberg", "69120", "10");
    check_pc("Berliner Straße 90 Heidelberg", "69121", "90");
    check_pc("Königstraße 10 Stuttgart", "70173", "10");
    check_pc("Schildergasse 10 Köln", "50667", "10");
    // Register with explicit postcode stays untouched
    check_pc("Friedrichstraße 5 Berlin", "10117", "5");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn us_numbered_ordinal_streets_and_match_level() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-us-ordinal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("us", tachyon::text::EN);

    let mut add_street_house = |id: u64, street: &str, hn: &str, city: &str, dist: &str, state: &str, pc: &str, lon: f64, lat: f64| {
        b.add(&Place {
            osm_type: b'W',
            osm_id: id,
            kind: Kind::Street,
            names: vec![street.into()],
            city: city.into(),
            district: dist.into(),
            state: state.into(),
            postcode: pc.into(),
            lon,
            lat,
            importance: 0.3,
            key: "highway".into(),
            value: "residential".into(),
            cc: "us".into(),
            ..Default::default()
        });
        b.add(&Place {
            osm_type: b'N',
            osm_id: id + 10_000,
            kind: Kind::House,
            street: street.into(),
            housenumber: hn.into(),
            city: city.into(),
            district: dist.into(),
            state: state.into(),
            postcode: pc.into(),
            lon,
            lat,
            key: "place".into(),
            value: "house".into(),
            cc: "us".into(),
            ..Default::default()
        });
    };

    add_street_house(1, "52nd Street", "746", "New York", "Brooklyn", "NY", "11220", -74.0060, 40.6405);
    add_street_house(2, "55th Street", "150", "New York", "Brooklyn", "NY", "11220", -74.0100, 40.6430);
    add_street_house(3, "West 42nd Street", "120", "New York", "Manhattan", "NY", "10036", -73.9840, 40.7550);
    add_street_house(4, "East 42nd Street", "120", "New York", "Manhattan", "NY", "10017", -73.9760, 40.7515);
    add_street_house(5, "30th Road", "14-33", "New York", "Queens", "NY", "11102", -73.9300, 40.7700);
    add_street_house(6, "14th Street Northwest", "1350", "Washington", "Downtown", "DC", "20005", -77.0320, 38.9080);
    add_street_house(7, "North 3rd Street", "500", "Phoenix", "Central City", "AZ", "85004", -112.0695, 33.4535);
    add_street_house(8, "Saint Marks Avenue", "746", "New York", "Brooklyn", "NY", "11217", -73.9740, 40.6760);

    // Distractor POI on 55th Street with a different housenumber (150) to verify match.level
    b.add(&Place {
        osm_type: b'N',
        osm_id: 90_001,
        kind: Kind::Poi,
        names: vec!["Brooklyn Deli".into()],
        street: "55th Street".into(),
        housenumber: "150".into(),
        city: "New York".into(),
        district: "Brooklyn".into(),
        state: "NY".into(),
        postcode: "11220".into(),
        lon: -74.0100,
        lat: 40.6430,
        importance: 0.4,
        key: "shop".into(),
        value: "deli".into(),
        cc: "us".into(),
        ..Default::default()
    });

    let p = dir.join("us.idx");
    b.finish(&p, "test").unwrap();
    let w = World::open(&p).unwrap();

    let check_house = |q: &str, want_street: &str, want_hn: &str| {
        let query = Query { q: q.into(), limit: 3, typos: true, ..Default::default() };
        let hits = w.search(&query);
        assert!(!hits.is_empty(), "no hits for {q:?}");
        let v: serde_json::Value = serde_json::from_str(&w.photon_json_match(&hits, "en", &query, true)).unwrap();
        let props = &v["features"][0]["properties"];
        assert_eq!(props["street"].as_str(), Some(want_street), "{q}: {v}");
        assert_eq!(props["housenumber"].as_str(), Some(want_hn), "{q}: {v}");
        assert_eq!(props["match"]["level"].as_str(), Some("house"), "{q}: {v}");
        assert_eq!(props["debug"]["housenumber_match"].as_str(), Some("exact"), "{q}: {v}");
    };

    check_house("746 52nd St, Brooklyn, NY 11220", "52nd Street", "746");
    check_house("746 52 St, Brooklyn, NY 11220", "52nd Street", "746");
    check_house("52nd St 746, 11220 Brooklyn", "52nd Street", "746");
    check_house("52 St 746, 11220 Brooklyn", "52nd Street", "746");
    check_house("120 W 42nd St, New York", "West 42nd Street", "120");
    check_house("120 West 42 Street, New York", "West 42nd Street", "120");
    check_house("W 42nd St 120, New York", "West 42nd Street", "120");
    check_house("14-33 30th Rd, Queens, NY 11102", "30th Road", "14-33");
    check_house("1350 14th St NW, Washington, DC 20005", "14th Street Northwest", "1350");
    check_house("500 N 3rd St, Phoenix, AZ", "North 3rd Street", "500");
    check_house("746 St Marks Ave, Brooklyn", "Saint Marks Avenue", "746");

    // A POI whose stored housenumber does not match the query must not claim match.level = "house"
    let q_miss = Query { q: "999 Brooklyn Deli, 11220".into(), limit: 1, typos: true, ..Default::default() };
    let hits_miss = w.search(&q_miss);
    let v_miss: serde_json::Value = serde_json::from_str(&w.photon_json_match(&hits_miss, "en", &q_miss, true)).unwrap();
    assert_eq!(v_miss["features"][0]["properties"]["name"].as_str(), Some("Brooklyn Deli"));
    assert_eq!(v_miss["features"][0]["properties"]["match"]["level"].as_str(), Some("poi"), "{v_miss}");
    assert_eq!(v_miss["features"][0]["properties"]["debug"]["housenumber_match"].as_str(), Some("missing"), "{v_miss}");

    // Matching the POI's own housenumber still reports match.level = "house"
    let q_hit = Query { q: "150 Brooklyn Deli, 11220".into(), limit: 1, typos: true, ..Default::default() };
    let hits_hit = w.search(&q_hit);
    let v_hit: serde_json::Value = serde_json::from_str(&w.photon_json_match(&hits_hit, "en", &q_hit, true)).unwrap();
    assert_eq!(v_hit["features"][0]["properties"]["name"].as_str(), Some("Brooklyn Deli"));
    assert_eq!(v_hit["features"][0]["properties"]["match"]["level"].as_str(), Some("house"), "{v_hit}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn neighbouring_postcode_exact_house_beats_higher_importance_houseless_segment() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-neighbour-zip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new("us", tachyon::text::EN);

    // High-importance Broadway segment in 10003 (closer to City Hall, does NOT have house 872)
    b.add(&Place {
        osm_type: b'W',
        osm_id: 1,
        kind: Kind::Street,
        names: vec!["Broadway".into()],
        city: "New York".into(),
        district: "Manhattan".into(),
        state: "NY".into(),
        postcode: "10003".into(),
        lon: -73.9910,
        lat: 40.7336,
        importance: 0.60,
        key: "highway".into(),
        value: "primary".into(),
        cc: "us".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 101,
        kind: Kind::House,
        street: "Broadway".into(),
        housenumber: "750".into(),
        city: "New York".into(),
        district: "Manhattan".into(),
        state: "NY".into(),
        postcode: "10003".into(),
        lon: -73.9910,
        lat: 40.7336,
        key: "place".into(),
        value: "house".into(),
        cc: "us".into(),
        ..Default::default()
    });

    // Lower-importance adjacent Broadway segment in 10010 (carries exact house 872)
    b.add(&Place {
        osm_type: b'W',
        osm_id: 2,
        kind: Kind::Street,
        names: vec!["Broadway".into()],
        city: "New York".into(),
        district: "Manhattan".into(),
        state: "NY".into(),
        postcode: "10010".into(),
        lon: -73.9900,
        lat: 40.7376,
        importance: 0.09,
        key: "highway".into(),
        value: "primary".into(),
        cc: "us".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 102,
        kind: Kind::House,
        street: "Broadway".into(),
        housenumber: "872".into(),
        city: "New York".into(),
        district: "Manhattan".into(),
        state: "NY".into(),
        postcode: "10010".into(),
        lon: -73.9900,
        lat: 40.7376,
        key: "place".into(),
        value: "house".into(),
        cc: "us".into(),
        ..Default::default()
    });

    // Control: both segments carry house 500 -> exact postcode 10003 must still win over 10010
    for (id, pc, lat) in [(201u64, "10003", 40.7336), (202u64, "10010", 40.7376)] {
        b.add(&Place {
            osm_type: b'N',
            osm_id: id,
            kind: Kind::House,
            street: "Broadway".into(),
            housenumber: "500".into(),
            city: "New York".into(),
            district: "Manhattan".into(),
            state: "NY".into(),
            postcode: pc.into(),
            lon: -73.9905,
            lat,
            key: "place".into(),
            value: "house".into(),
            cc: "us".into(),
            ..Default::default()
        });
    }

    let p = dir.join("us.idx");
    b.finish(&p, "test").unwrap();
    let w = World::open(&p).unwrap();

    // 1. Neighbouring ZIP + exact house beats higher-importance houseless segment in exact ZIP
    let q1 = Query {
        q: "872 Broadway, New York, NY 10003".into(),
        lon: Some(-74.0060),
        lat: Some(40.7128),
        zoom: Some(11.0),
        limit: 3,
        typos: true,
        ..Default::default()
    };
    let h1 = w.search(&q1);
    let v1: serde_json::Value = serde_json::from_str(&w.photon_json_match(&h1, "en", &q1, true)).unwrap();
    assert_eq!(v1["features"][0]["properties"]["street"].as_str(), Some("Broadway"), "{v1}");
    assert_eq!(v1["features"][0]["properties"]["housenumber"].as_str(), Some("872"), "{v1}");
    assert_eq!(v1["features"][0]["properties"]["match"]["level"].as_str(), Some("house"), "{v1}");

    // 2. Without postcode, exact house still beats closer higher-importance houseless segment
    let q2 = Query {
        q: "872 Broadway, New York".into(),
        lon: Some(-74.0060),
        lat: Some(40.7128),
        zoom: Some(11.0),
        limit: 3,
        typos: true,
        ..Default::default()
    };
    let h2 = w.search(&q2);
    let v2: serde_json::Value = serde_json::from_str(&w.photon_json_match(&h2, "en", &q2, true)).unwrap();
    assert_eq!(v2["features"][0]["properties"]["housenumber"].as_str(), Some("872"), "{v2}");

    // 3. When both segments have house 500, exact postcode 10010 still beats 10003 even though 10003 is closer & higher imp
    let q3 = Query {
        q: "500 Broadway, New York, NY 10010".into(),
        lon: Some(-74.0060),
        lat: Some(40.7128),
        zoom: Some(11.0),
        limit: 3,
        typos: true,
        ..Default::default()
    };
    let h3 = w.search(&q3);
    let v3: serde_json::Value = serde_json::from_str(&w.photon_json_match(&h3, "en", &q3, true)).unwrap();
    assert_eq!(v3["features"][0]["properties"]["housenumber"].as_str(), Some("500"), "{v3}");
    assert_eq!(v3["features"][0]["properties"]["postcode"].as_str(), Some("10010"), "{v3}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swedish_abbr_postort_rescue_ru_prefixes_and_au_unit_slash() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-addrbench-fixes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Sweden: Götabergsgatan, Sorterargatan (postort Vällingby != municipality Stockholm), Råskog hamlet
    let mut b_se = Builder::new("se", tachyon::text::SV);
    b_se.add(&Place {
        osm_type: b'W',
        osm_id: 1,
        kind: Kind::Street,
        names: vec!["Götabergsgatan".into()],
        city: "Göteborg".into(),
        postcode: "411 34".into(),
        lon: 11.970,
        lat: 57.700,
        importance: 0.3,
        key: "highway".into(),
        value: "residential".into(),
        cc: "se".into(),
        ..Default::default()
    });
    b_se.add(&Place {
        osm_type: b'N',
        osm_id: 11,
        kind: Kind::House,
        street: "Götabergsgatan".into(),
        housenumber: "2".into(),
        city: "Göteborg".into(),
        postcode: "411 34".into(),
        lon: 11.970,
        lat: 57.700,
        key: "place".into(),
        value: "house".into(),
        cc: "se".into(),
        ..Default::default()
    });
    b_se.add(&Place {
        osm_type: b'W',
        osm_id: 2,
        kind: Kind::Street,
        names: vec!["Sorterargatan".into()],
        city: "Stockholm".into(),
        district: "Vinsta".into(),
        postcode: "162 50".into(),
        lon: 17.865,
        lat: 59.373,
        importance: 0.2,
        key: "highway".into(),
        value: "unclassified".into(),
        cc: "se".into(),
        ..Default::default()
    });
    b_se.add(&Place {
        osm_type: b'N',
        osm_id: 3,
        kind: Kind::Place,
        names: vec!["Råskog".into()],
        city: "Nässjö kommun".into(),
        postcode: "575 91".into(),
        lon: 14.950,
        lat: 57.650,
        importance: 0.1,
        key: "place".into(),
        value: "hamlet".into(),
        cc: "se".into(),
        ..Default::default()
    });
    let p_se = dir.join("se.idx");
    b_se.finish(&p_se, "test").unwrap();
    let w_se = World::open(&p_se).unwrap();

    let h = w_se.search(&Query { q: "Götabergsg. 2, Göteborg, 411 34".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w_se.photon_json(&h, "sv")).unwrap();
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Götabergsgatan"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("2"), "{v}");

    let h = w_se.search(&Query { q: "Götabergsgatan 2, SE-411 34 Göteborg".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w_se.photon_json(&h, "sv")).unwrap();
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("2"), "{v}");

    let h = w_se.search(&Query { q: "Sorterargatan 11, Vallingby, 16250".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w_se.photon_json(&h, "sv")).unwrap();
    assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some("Sorterargatan"), "{v}");

    let h = w_se.search(&Query { q: "Råskog, EKSJÖ, 575 91".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w_se.photon_json(&h, "sv")).unwrap();
    assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some("Råskog"), "{v}");

    // 2. Australia: unit/housenumber ("3/246 Swanston St" matches house 246, not range 1-7),
    // state abbreviation matching against full OSM state names ("VIC" -> "Victoria", "NSW" -> "New South Wales"),
    // and unmapped house numbers falling back to the street instead of a higher-importance POI with a different house number.
    let mut b_au = Builder::new("au", tachyon::text::EN);
    b_au.add(&Place {
        osm_type: b'W',
        osm_id: 1,
        kind: Kind::Street,
        names: vec!["Swanston Street".into()],
        city: "Melbourne".into(),
        state: "Victoria".into(),
        postcode: "3000".into(),
        lon: 144.965,
        lat: -37.813,
        importance: 0.4,
        key: "highway".into(),
        value: "unclassified".into(),
        cc: "au".into(),
        ..Default::default()
    });
    for (id, hn, lat) in [(11u64, "1-7", -37.818), (12, "246", -37.812)] {
        b_au.add(&Place {
            osm_type: b'N',
            osm_id: id,
            kind: Kind::House,
            street: "Swanston Street".into(),
            housenumber: hn.into(),
            city: "Melbourne".into(),
            state: "Victoria".into(),
            postcode: "3000".into(),
            lon: 144.965,
            lat,
            key: "place".into(),
            value: "house".into(),
            cc: "au".into(),
            ..Default::default()
        });
    }
    b_au.add(&Place {
        osm_type: b'W',
        osm_id: 2,
        kind: Kind::Street,
        names: vec!["George Street".into()],
        city: "Sydney".into(),
        state: "New South Wales".into(),
        postcode: "2000".into(),
        lon: 151.207,
        lat: -33.870,
        importance: 0.1,
        key: "highway".into(),
        value: "pedestrian".into(),
        cc: "au".into(),
        ..Default::default()
    });
    b_au.add(&Place {
        osm_type: b'N',
        osm_id: 20,
        kind: Kind::Poi,
        names: vec!["Hilton Sydney".into()],
        street: "George Street".into(),
        housenumber: "488".into(),
        city: "Sydney".into(),
        state: "NSW".into(),
        postcode: "2000".into(),
        lon: 151.207,
        lat: -33.871,
        importance: 0.7,
        key: "tourism".into(),
        value: "hotel".into(),
        cc: "au".into(),
        ..Default::default()
    });
    let p_au = dir.join("au.idx");
    b_au.finish(&p_au, "test").unwrap();
    let w_au = World::open(&p_au).unwrap();
    let h = w_au.search(&Query { q: "3/246 Swanston St, Melbourne, VIC 3000".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w_au.photon_json(&h, "en")).unwrap();
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Swanston Street"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("246"), "{v}");

    // Unmapped house number 45 must fall back to George Street (type=street), not Hilton Sydney at 488
    let h = w_au.search(&Query { q: "12/45 George St, Sydney, NSW 2000".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w_au.photon_json(&h, "en")).unwrap();
    assert_eq!(v["features"][0]["properties"]["type"].as_str(), Some("street"), "{v}");
    assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some("George Street"), "{v}");

    // Exact house number 488 still resolves to house 488 on George Street
    let h = w_au.search(&Query { q: "488 George St, Sydney, NSW 2000".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w_au.photon_json(&h, "en")).unwrap();
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("George Street"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("488"), "{v}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn messy_corporate_comma_segment_fallback() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-messy-segs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut b_de = Builder::new("de", tachyon::text::DE);
    b_de.add(&Place {
        osm_type: b'R',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Bergkamen".into()],
        postcode: "59192".into(),
        lon: 7.640,
        lat: 51.621,
        importance: 0.5,
        key: "place".into(),
        value: "town".into(),
        cc: "de".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'W',
        osm_id: 2,
        kind: Kind::Street,
        names: vec!["Am Alten Sägewerk".into()],
        city: "Bergkamen".into(),
        postcode: "59192".into(),
        lon: 7.641,
        lat: 51.622,
        importance: 0.2,
        key: "highway".into(),
        value: "residential".into(),
        cc: "de".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'N',
        osm_id: 3,
        kind: Kind::House,
        street: "Am Alten Sägewerk".into(),
        housenumber: "48".into(),
        city: "Bergkamen".into(),
        postcode: "59192".into(),
        lon: 7.641,
        lat: 51.622,
        key: "place".into(),
        value: "house".into(),
        cc: "de".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'W',
        osm_id: 4,
        kind: Kind::Street,
        names: vec!["Hopfenstraße".into()],
        city: "Geisenfeld".into(),
        postcode: "85290".into(),
        lon: 11.613,
        lat: 48.684,
        importance: 0.2,
        key: "highway".into(),
        value: "residential".into(),
        cc: "de".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'N',
        osm_id: 5,
        kind: Kind::House,
        street: "Hopfenstraße".into(),
        housenumber: "22".into(),
        city: "Geisenfeld".into(),
        postcode: "85290".into(),
        lon: 11.613,
        lat: 48.684,
        key: "place".into(),
        value: "house".into(),
        cc: "de".into(),
        ..Default::default()
    });
    let p_de = dir.join("de.idx");
    b_de.finish(&p_de, "test").unwrap();
    let w_de = World::open(&p_de).unwrap();

    // Leading 5-word association clause exceeds MAX_LEFT_OUT=3 -> segment fallback resolves exact house
    let h = w_de.search(&Query {
        q: "Kameradschaftsnothilfe Haus Aden e.V., Am Alten Sägewerk 48, Bergkamen, 59192".into(),
        limit: 1,
        typos: true,
        ..Default::default()
    });
    let v: serde_json::Value = serde_json::from_str(&w_de.photon_json(&h, "de")).unwrap();
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Am Alten Sägewerk"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("48"), "{v}");

    // Middle 5-word z.Hd. attention clause -> segment fallback resolves exact house
    let h = w_de.search(&Query {
        q: "Hopfenstraße 22, z.Hd. Herrn Wolfgang Schlierf, Geisenfeld, 85290".into(),
        limit: 1,
        typos: true,
        ..Default::default()
    });
    let v: serde_json::Value = serde_json::from_str(&w_de.photon_json(&h, "de")).unwrap();
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Hopfenstraße"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("22"), "{v}");

    // Safety guard: nonexistent street must NOT fall back to the bare town Bergkamen
    let h = w_de.search(&Query { q: "Nonexistent Fake Road 99, Bergkamen, 59192".into(), limit: 1, typos: true, ..Default::default() });
    assert!(h.is_empty(), "must not degrade nonexistent street to city hit: {h:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn french_street_deletion_typos_and_connectors() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-fr-typos-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut b = Builder::new("fr", tachyon::text::FR);
    // 1. Place du Capitole vs Place du Parlement in district "Capitole" (Toulouse)
    for (id, name, imp) in [(1u64, "Place du Capitole", 0.3), (2, "Place du Parlement", 0.5)] {
        b.add(&Place {
            osm_type: b'W',
            osm_id: id,
            kind: Kind::Street,
            names: vec![name.into()],
            city: "Toulouse".into(),
            district: "Capitole".into(),
            postcode: "31000".into(),
            lon: 1.444,
            lat: 43.604,
            importance: imp,
            key: "highway".into(),
            value: "pedestrian".into(),
            cc: "fr".into(),
            ..Default::default()
        });
        b.add(&Place {
            osm_type: b'N',
            osm_id: id + 100,
            kind: Kind::House,
            street: name.into(),
            housenumber: "1".into(),
            city: "Toulouse".into(),
            district: "Capitole".into(),
            postcode: "31000".into(),
            lon: 1.444,
            lat: 43.604,
            key: "place".into(),
            value: "house".into(),
            cc: "fr".into(),
            ..Default::default()
        });
    }
    // 2. Rue de la République (Marseille) vs Rue de Marseille (Paris) + POI with "Republic"
    b.add(&Place {
        osm_type: b'W',
        osm_id: 3,
        kind: Kind::Street,
        names: vec!["Rue de la République".into()],
        city: "Marseille".into(),
        postcode: "13001".into(),
        lon: 5.374,
        lat: 43.297,
        importance: 0.4,
        key: "highway".into(),
        value: "primary".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 103,
        kind: Kind::House,
        street: "Rue de la République".into(),
        housenumber: "12".into(),
        city: "Marseille".into(),
        postcode: "13001".into(),
        lon: 5.374,
        lat: 43.297,
        key: "place".into(),
        value: "house".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'W',
        osm_id: 4,
        kind: Kind::Street,
        names: vec!["Rue de Marseille".into()],
        city: "Paris".into(),
        district: "La Villette".into(),
        postcode: "75010".into(),
        lon: 2.362,
        lat: 48.871,
        importance: 0.4,
        key: "highway".into(),
        value: "residential".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 104,
        kind: Kind::House,
        street: "Rue de Marseille".into(),
        housenumber: "12".into(),
        city: "Paris".into(),
        district: "La Villette".into(),
        postcode: "75010".into(),
        lon: 2.362,
        lat: 48.871,
        key: "place".into(),
        value: "house".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 105,
        kind: Kind::Poi,
        names: vec!["Republic Cafe".into()],
        city: "Paris".into(),
        postcode: "75011".into(),
        lon: 2.364,
        lat: 48.867,
        importance: 0.5,
        key: "amenity".into(),
        value: "cafe".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    // 3. Place Bellecour (Lyon) vs Lyon Part-Dieu POI
    b.add(&Place {
        osm_type: b'W',
        osm_id: 5,
        kind: Kind::Street,
        names: vec!["Place Bellecour".into()],
        city: "Lyon".into(),
        postcode: "69002".into(),
        lon: 4.832,
        lat: 45.758,
        importance: 0.5,
        key: "highway".into(),
        value: "pedestrian".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 106,
        kind: Kind::House,
        street: "Place Bellecour".into(),
        housenumber: "20".into(),
        city: "Lyon".into(),
        postcode: "69002".into(),
        lon: 4.832,
        lat: 45.758,
        key: "place".into(),
        value: "house".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 107,
        kind: Kind::Poi,
        names: vec!["Lyon Part-Dieu".into()],
        street: "Place Charles Béraudier".into(),
        city: "Lyon".into(),
        postcode: "69003".into(),
        lon: 4.859,
        lat: 45.760,
        importance: 0.7,
        key: "railway".into(),
        value: "station".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    // 4. Boulevard Jean Jaurès (Nice) vs POI "Jean Jaurès" + stray "Boulvard" typo elsewhere
    b.add(&Place {
        osm_type: b'W',
        osm_id: 6,
        kind: Kind::Street,
        names: vec!["Boulevard Jean Jaurès".into()],
        city: "Nice".into(),
        postcode: "06000".into(),
        lon: 7.274,
        lat: 43.699,
        importance: 0.4,
        key: "highway".into(),
        value: "primary".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 108,
        kind: Kind::House,
        street: "Boulevard Jean Jaurès".into(),
        housenumber: "16".into(),
        city: "Nice".into(),
        postcode: "06000".into(),
        lon: 7.274,
        lat: 43.699,
        key: "place".into(),
        value: "house".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 109,
        kind: Kind::Poi,
        names: vec!["Jean Jaurès".into()],
        city: "Nice".into(),
        postcode: "06000".into(),
        lon: 7.275,
        lat: 43.700,
        importance: 0.6,
        key: "amenity".into(),
        value: "bus_station".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'W',
        osm_id: 7,
        kind: Kind::Street,
        names: vec!["Boulvard Autre".into()],
        city: "Vannes".into(),
        postcode: "56000".into(),
        lon: -2.757,
        lat: 47.658,
        importance: 0.1,
        key: "highway".into(),
        value: "residential".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    // 5. Rue Sainte-Catherine (Bordeaux) vs Carine Tarin Céramique
    b.add(&Place {
        osm_type: b'W',
        osm_id: 8,
        kind: Kind::Street,
        names: vec!["Rue Sainte-Catherine".into()],
        city: "Bordeaux".into(),
        postcode: "33000".into(),
        lon: -0.573,
        lat: 44.838,
        importance: 0.5,
        key: "highway".into(),
        value: "pedestrian".into(),
        cc: "fr".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 110,
        kind: Kind::Poi,
        names: vec!["Carine Tarin Céramique".into()],
        street: "Rue Autre".into(),
        housenumber: "28".into(),
        city: "Bordeaux".into(),
        postcode: "33000".into(),
        lon: -0.575,
        lat: 44.840,
        importance: 0.3,
        key: "shop".into(),
        value: "craft".into(),
        cc: "fr".into(),
        ..Default::default()
    });

    let p = dir.join("fr.idx");
    b.finish(&p, "test").unwrap();
    let w = World::open(&p).unwrap();

    for (q, want_street, want_hnr) in [
        ("1 place du capitol toulouse", "Place du Capitole", Some("1")),
        ("12 rue de la republic marseille", "Rue de la République", Some("12")),
        ("12 rue de la republic marseile", "Rue de la République", Some("12")),
        ("20 place belcour lyon", "Place Bellecour", Some("20")),
        ("16 boulvard jean jaurès nice", "Boulevard Jean Jaurès", Some("16")),
        ("rue sainte catrine bordeaux", "Rue Sainte-Catherine", None),
    ] {
        let h = w.search(&Query { q: q.into(), limit: 1, typos: true, ..Default::default() });
        let v: serde_json::Value = serde_json::from_str(&w.photon_json(&h, "fr")).unwrap();
        let props = &v["features"][0]["properties"];
        let got_st = props["street"].as_str().or_else(|| props["name"].as_str());
        assert_eq!(got_st, Some(want_street), "query={q:?} resp={v}");
        assert_eq!(props["housenumber"].as_str(), want_hnr, "query={q:?} resp={v}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn leading_housenumber_street_type_autocomplete_keeps_hits_and_preserves_us_numbered_streets() {
    use tachyon::build::{Kind, Place};
    let dir = std::env::temp_dir().join(format!("tachyon-issue80-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Swiss shard (non-EN, DE|FR|IT): typing "100 avenu" -> "100 avenue" -> "100 avenue a" -> "100 avenue alpha"
    //    must keep returning the house across every keystroke, including boulevard, place, av, pl, and chemin (#80).
    let mut b_ch = Builder::new("ch", text::country_langs("ch"));
    for (id, street, lat) in
        [(1, "Avenue Alpha", 46.520), (2, "Boulevard Beta", 46.522), (3, "Place Gamma", 46.524), (4, "Chemin Delta", 46.526)]
    {
        b_ch.add(&Place {
            osm_type: b'N',
            osm_id: id,
            kind: Kind::House,
            street: street.into(),
            housenumber: "100".into(),
            city: "Lausanne".into(),
            postcode: "1000".into(),
            lon: 6.63,
            lat,
            key: "place".into(),
            value: "house".into(),
            cc: "ch".into(),
            ..Default::default()
        });
    }
    let ch_path = dir.join("ch.idx");
    b_ch.finish(&ch_path, "test").unwrap();
    let w_ch = World::open(&ch_path).unwrap();

    for (q, want_street) in [
        ("100 avenu", "Avenue Alpha"),
        ("100 avenue", "Avenue Alpha"),
        ("100 av", "Avenue Alpha"),
        ("100 avenue a", "Avenue Alpha"),
        ("100 avenue alpha", "Avenue Alpha"),
        ("avenue 100", "Avenue Alpha"),
        ("100 boulevard", "Boulevard Beta"),
        ("100 place", "Place Gamma"),
        ("100 pl", "Place Gamma"),
        ("100 chemin", "Chemin Delta"),
    ] {
        let qobj = Query { q: q.into(), limit: 5, typos: true, ..Default::default() };
        let h = w_ch.search(&qobj);
        let v: serde_json::Value = serde_json::from_str(&w_ch.photon_json_match(&h, "fr", &qobj, true)).unwrap();
        let feats = v["features"].as_array().unwrap();
        assert!(!feats.is_empty(), "empty results for query={q:?}");
        let props = &feats[0]["properties"];
        assert_eq!(props["street"].as_str(), Some(want_street), "query={q:?} resp={v}");
        assert_eq!(props["housenumber"].as_str(), Some("100"), "query={q:?} resp={v}");
        assert_eq!(props["match"]["level"].as_str(), Some("house"), "query={q:?} resp={v}");
        assert_ne!(props["debug"]["match"].as_str(), Some("partial"), "query={q:?} resp={v}");
    }

    // 2. English shard (US): "52 st" still resolves to "52nd Street", while "100 avenue" falls back to
    //    "100 Avenue Alpha" when no "100th Avenue" street exists.
    let mut b_us = Builder::new("us", text::country_langs("us"));
    b_us.add(&Place {
        osm_type: b'W',
        osm_id: 10,
        kind: Kind::Street,
        names: vec!["52nd Street".into()],
        city: "Brooklyn".into(),
        state: "New York".into(),
        postcode: "11220".into(),
        lon: -74.01,
        lat: 40.64,
        importance: 0.4,
        key: "highway".into(),
        value: "residential".into(),
        cc: "us".into(),
        ..Default::default()
    });
    b_us.add(&Place {
        osm_type: b'N',
        osm_id: 11,
        kind: Kind::House,
        street: "Avenue Alpha".into(),
        housenumber: "100".into(),
        city: "Brooklyn".into(),
        state: "New York".into(),
        postcode: "11220".into(),
        lon: -74.00,
        lat: 40.65,
        key: "place".into(),
        value: "house".into(),
        cc: "us".into(),
        ..Default::default()
    });
    let us_path = dir.join("us.idx");
    b_us.finish(&us_path, "test").unwrap();
    let w_us = World::open(&us_path).unwrap();

    let h_52 = w_us.search(&Query { q: "52 st".into(), limit: 1, typos: true, ..Default::default() });
    let v_52: serde_json::Value = serde_json::from_str(&w_us.photon_json(&h_52, "en")).unwrap();
    assert_eq!(v_52["features"][0]["properties"]["name"].as_str(), Some("52nd Street"), "resp={v_52}");

    let h_100 = w_us.search(&Query { q: "100 avenue".into(), limit: 1, typos: true, ..Default::default() });
    let v_100: serde_json::Value = serde_json::from_str(&w_us.photon_json(&h_100, "en")).unwrap();
    assert_eq!(v_100["features"][0]["properties"]["street"].as_str(), Some("Avenue Alpha"), "resp={v_100}");
    assert_eq!(v_100["features"][0]["properties"]["housenumber"].as_str(), Some("100"), "resp={v_100}");

    let _ = std::fs::remove_dir_all(&dir);
}
