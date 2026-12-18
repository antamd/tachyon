//! Multi-country address regression suite + Nominatim `/search`, structured `/api`,
//! opt-in `?match=1`, postcode-guided candidate lookup, and rural commune-in-same-postcode rescue tests.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tachyon::build::{Builder, Kind, Place};
use tachyon::search::Query;
use tachyon::text;
use tachyon::world::World;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tachyon-mc-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[allow(clippy::too_many_arguments)]
fn add_street_and_house(
    b: &mut Builder,
    cc: &str,
    id: u64,
    names: Vec<&str>,
    hn: &str,
    pc: &str,
    city: &str,
    lon: f64,
    lat: f64,
    imp: f32,
) {
    let primary = names[0].to_string();
    b.add(&Place {
        osm_type: b'W',
        osm_id: id,
        kind: Kind::Street,
        names: names.into_iter().map(str::to_string).collect(),
        city: city.into(),
        postcode: pc.into(),
        lon,
        lat,
        importance: imp,
        key: "highway".into(),
        value: "residential".into(),
        cc: cc.into(),
        ..Default::default()
    });
    if !hn.is_empty() {
        b.add(&Place {
            osm_type: b'N',
            osm_id: id + 100_000,
            kind: Kind::House,
            street: primary,
            housenumber: hn.into(),
            city: city.into(),
            postcode: pc.into(),
            lon,
            lat,
            key: "place".into(),
            value: "house".into(),
            cc: cc.into(),
            ..Default::default()
        });
    }
}

#[test]
fn postcode_index_and_rural_commune_rescue_multi_country() {
    let dir = temp_dir("pc-rescue");

    // France: 600 higher-importance "Grande Rue" decoys in other postcodes + target village 63460 Combronde,
    // plus shared-postcode rural commune cases (59300 Valenciennes vs Aulnoy-lez-Valenciennes) and AFNOR/range/bis.
    let mut b_fr = Builder::new("fr", text::FR);
    for i in 0..600u64 {
        add_street_and_house(
            &mut b_fr,
            "fr",
            1000 + i,
            vec!["Grande Rue"],
            "18",
            &format!("{:05}", 10000 + i),
            &format!("Ville{i}"),
            2.0 + (i as f64) * 0.001,
            47.0,
            0.35,
        );
    }
    // Target village with lower importance (would be crowded out without `\x1f63460` postcode index)
    add_street_and_house(&mut b_fr, "fr", 2001, vec!["Grande Rue"], "", "63460", "Artonne", 3.144, 46.00, 0.08);
    add_street_and_house(&mut b_fr, "fr", 2002, vec!["Grande Rue"], "18", "63460", "Combronde", 3.09, 45.98, 0.05);

    // Rural commune mismatch under identical 5-digit postcode 59300
    add_street_and_house(&mut b_fr, "fr", 2003, vec!["Rue du Pont d'Aulnoy"], "", "59300", "Aulnoy-lez-Valenciennes", 3.53, 50.33, 0.12);
    add_street_and_house(&mut b_fr, "fr", 2004, vec!["Rue Honhon"], "20", "59300", "Valenciennes", 3.52, 50.36, 0.08);

    // Non-matching postcode guard: wrong postcode must never be rescued
    add_street_and_house(&mut b_fr, "fr", 2005, vec!["Rue Honhon"], "20", "75001", "Paris", 2.34, 48.86, 0.30);

    // French bis / range / AFNOR
    add_street_and_house(&mut b_fr, "fr", 2006, vec!["Rue du Château d'Eau"], "31-33", "75010", "Paris", 2.357, 48.871, 0.15);
    add_street_and_house(
        &mut b_fr,
        "fr",
        2007,
        vec!["Avenue du Général Leclerc"],
        "100 bis",
        "06700",
        "Saint-Laurent-du-Var",
        7.19,
        43.67,
        0.12,
    );
    b_fr.finish(&dir.join("fr.idx"), "test").unwrap();

    // Belgium: bilingual Brussels street
    let mut b_be = Builder::new("be", text::country_langs("be"));
    add_street_and_house(
        &mut b_be,
        "be",
        3001,
        vec!["Bergense Steenweg", "Chaussée de Mons"],
        "475",
        "1070",
        "Anderlecht",
        4.316,
        50.836,
        0.15,
    );
    b_be.finish(&dir.join("be.idx"), "test").unwrap();

    // Netherlands: 4-digit + 2-letter postcode
    let mut b_nl = Builder::new("nl", text::NL);
    add_street_and_house(&mut b_nl, "nl", 4001, vec!["Damrak"], "1", "1012 LG", "Amsterdam", 4.893, 52.374, 0.20);
    b_nl.finish(&dir.join("nl.idx"), "test").unwrap();

    // UK: full alphanumeric postcode
    let mut b_gb = Builder::new("gb", text::EN);
    add_street_and_house(&mut b_gb, "gb", 5001, vec!["Downing Street"], "10", "SW1A 2AA", "London", -0.1276, 51.5034, 0.25);
    b_gb.finish(&dir.join("gb.idx"), "test").unwrap();

    // US: directional + ZIP
    let mut b_us = Builder::new("us", text::EN);
    add_street_and_house(&mut b_us, "us", 6001, vec!["Northwest Glisan Street"], "350", "97209", "Portland", -122.674, 45.526, 0.15);
    b_us.finish(&dir.join("us.idx"), "test").unwrap();

    // Spain: abbreviations (C/, Avda., Pza.)
    let mut b_es = Builder::new("es", text::ES);
    add_street_and_house(&mut b_es, "es", 7001, vec!["Calle de Alcalá"], "42", "28014", "Madrid", -3.696, 40.418, 0.25);
    b_es.finish(&dir.join("es.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();

    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "")).unwrap()
    };

    // 1. Common street disambiguated by postcode index + rural commune rescue
    let v = ask("grande rue 18 63460 artonne");
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Grande Rue"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("18"), "{v}");
    assert_eq!(v["features"][0]["properties"]["postcode"].as_str(), Some("63460"), "{v}");
    assert_eq!(v["features"][0]["properties"]["city"].as_str(), Some("Combronde"), "{v}");

    // 2. Shared 5-digit postcode rural commune rescue beats houseless street in neighbouring commune
    let v = ask("rue honhon 20 59300 aulnoy lez valenciennes");
    assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Rue Honhon"), "{v}");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("20"), "{v}");
    assert_eq!(v["features"][0]["properties"]["postcode"].as_str(), Some("59300"), "{v}");
    assert_eq!(v["features"][0]["properties"]["city"].as_str(), Some("Valenciennes"), "{v}");

    // 3. Exact city + postcode still wins cleanly over rescue
    let v = ask("rue honhon 20 75001 paris");
    assert_eq!(v["features"][0]["properties"]["postcode"].as_str(), Some("75001"), "{v}");

    // 4. French range + AFNOR `r`
    let v = ask("r du chateau d'eau 31-33 75010 paris");
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("31-33"), "{v}");

    // 5. Belgium trilingual Brussels (both FR and NL names)
    for q in ["Chaussée de Mons 475 1070 Anderlecht", "Bergense Steenweg 475 1070 Anderlecht"] {
        let v = ask(q);
        assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("475"), "{q}: {v}");
        assert_eq!(v["features"][0]["properties"]["postcode"].as_str(), Some("1070"), "{q}: {v}");
    }

    // 6. NL, GB, US, ES addresses
    assert_eq!(ask("Damrak 1 1012 LG Amsterdam")["features"][0]["properties"]["housenumber"].as_str(), Some("1"));
    assert_eq!(ask("10 Downing Street SW1A 2AA London")["features"][0]["properties"]["housenumber"].as_str(), Some("10"));
    assert_eq!(ask("350 NW Glisan St 97209 Portland")["features"][0]["properties"]["housenumber"].as_str(), Some("350"));
    assert_eq!(ask("cl de alcala 42 28014 madrid")["features"][0]["properties"]["housenumber"].as_str(), Some("42"));

    let _ = std::fs::remove_dir_all(&dir);
}

fn http_get(port: u16, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").unwrap();
    let mut raw = String::new();
    s.read_to_string(&mut raw).unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    let status: u16 = head.lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, body.to_string())
}

#[test]
fn nominatim_search_reverse_structured_api_match_metadata_and_validation() {
    let dir = temp_dir("http-nom");

    let mut b_at = Builder::new("at", text::DE);
    b_at.add(&Place {
        osm_type: b'N',
        osm_id: 101,
        kind: Kind::Place,
        names: vec!["Wien".into()],
        name_en: "Vienna".into(),
        cc: "at".into(),
        lon: 16.3738,
        lat: 48.2082,
        importance: 0.80,
        key: "place".into(),
        value: "city".into(),
        atype: "city".into(),
        ..Default::default()
    });
    add_street_and_house(&mut b_at, "at", 102, vec!["Stephansplatz"], "1", "1010", "Wien", 16.373, 48.2085, 0.30);
    b_at.finish(&dir.join("at.idx"), "test").unwrap();

    let mut b_fr = Builder::new("fr", text::FR);
    add_street_and_house(&mut b_fr, "fr", 202, vec!["Rue Saint-Dominique"], "145", "75007", "Paris", 2.303, 48.859, 0.30);
    b_fr.finish(&dir.join("fr.idx"), "test").unwrap();

    // Pick a free ephemeral port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let bin = env!("CARGO_BIN_EXE_tachyon");
    let mut child = Command::new(bin)
        .args(["serve", "--data", dir.to_str().unwrap(), "--listen", &format!("127.0.0.1:{port}"), "--workers", "2"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let result = std::panic::catch_unwind(|| {
        // 1. Default /api omits `match`; `?match=1` includes compact match quality object
        let (st, body) = http_get(port, "/api?q=Stephansplatz%201%201010%20Wien&limit=1");
        assert_eq!(st, 200, "{body}");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(v["features"][0]["properties"].get("match").is_none(), "{v}");

        let (st, body) = http_get(port, "/api?q=Stephansplatz%201%201010%20Wien&limit=1&match=1");
        assert_eq!(st, 200, "{body}");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["features"][0]["properties"]["match"]["level"], "house", "{v}");
        assert_eq!(v["features"][0]["properties"]["match"]["exact_postcode"], true, "{v}");
        assert_eq!(v["features"][0]["properties"]["match"]["interpolated"], false, "{v}");

        // 2. Structured parameters directly on /api (without q) + multi-country countrycodes filter
        let (st, body) =
            http_get(port, "/api?street=Rue%20Saint-Dominique&housenumber=145&postalcode=75007&city=Paris&countrycodes=at,fr&match=1");
        assert_eq!(st, 200, "{body}");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["features"][0]["properties"]["housenumber"], "145", "{v}");
        assert_eq!(v["features"][0]["properties"]["countrycode"], "FR", "{v}");
        assert_eq!(v["features"][0]["properties"]["match"]["exact_postcode"], true, "{v}");

        // 3. Country filter excludes non-matching shards
        let (st, body) = http_get(port, "/api?q=Stephansplatz%201&countrycodes=fr");
        assert_eq!(st, 200, "{body}");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["features"].as_array().unwrap().len(), 0, "{v}");

        // 4. Nominatim /search (default jsonv2 array with addressdetails)
        let (st, body) = http_get(port, "/search?q=Stephansplatz%201%201010%20Wien&accept-language=en-US,en;q=0.9");
        assert_eq!(st, 200, "{body}");
        let arr: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(arr.is_array() && !arr.as_array().unwrap().is_empty(), "{arr}");
        let first = &arr[0];
        assert!(first["lat"].is_string() && first["lon"].is_string(), "{first}");
        assert_eq!(first["addresstype"], "house", "{first}");
        assert_eq!(first["address"]["house_number"], "1", "{first}");
        assert_eq!(first["address"]["road"], "Stephansplatz", "{first}");
        assert_eq!(first["address"]["postcode"], "1010", "{first}");
        assert_eq!(first["address"]["country_code"], "at", "{first}");

        // 5. Nominatim /search with addressdetails=0 omits address object; format=geojson returns FeatureCollection
        let (st, body) = http_get(port, "/search?street=Stephansplatz%201&postalcode=1010&city=Wien&addressdetails=0");
        assert_eq!(st, 200, "{body}");
        let arr: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(arr[0].get("address").is_none(), "{arr}");

        let (st, body) = http_get(port, "/search?q=Stephansplatz%201&format=geojson");
        assert_eq!(st, 200, "{body}");
        let fc: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(fc["type"], "FeatureCollection", "{fc}");

        // 6. Nominatim /search viewbox + bounded=1
        let (st, body) = http_get(port, "/search?q=Stephansplatz&viewbox=2.0,49.0,3.0,48.0&bounded=1");
        assert_eq!(st, 200, "{body}");
        let arr: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(arr.as_array().unwrap().len(), 0, "{arr}");

        // 7. Nominatim /reverse?format=jsonv2 (hit -> single object; miss -> Unable to geocode)
        let (st, body) = http_get(port, "/reverse?format=jsonv2&lat=48.2085&lon=16.373");
        assert_eq!(st, 200, "{body}");
        let obj: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(obj.is_object(), "{obj}");
        assert_eq!(obj["address"]["road"], "Stephansplatz", "{obj}");

        let (st, body) = http_get(port, "/reverse?format=jsonv2&lat=0.0&lon=0.0");
        assert_eq!(st, 200, "{body}");
        let obj: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(obj["error"], "Unable to geocode", "{obj}");

        // 8. Input validation / security checks (invalid format, bad countrycodes, malformed viewbox, out-of-range coords)
        assert_eq!(http_get(port, "/search?q=Wien&format=xml").0, 400);
        assert_eq!(http_get(port, "/search?q=Wien&countrycodes=at;drop").0, 400);
        assert_eq!(http_get(port, "/search?q=Wien&countrycodes=aa,bb,cc,dd,ee,ff,gg,hh,ii,jj,kk,ll,mm,nn,oo,pp,qq").0, 400);
        assert_eq!(http_get(port, "/search?q=Wien&viewbox=1,2,3").0, 400);
        assert_eq!(http_get(port, "/search?q=Wien&viewbox=999,0,1000,1").0, 400);
        assert_eq!(http_get(port, "/reverse?format=jsonv2&lat=99&lon=16").0, 400);
        assert_eq!(http_get(port, "/reverse?format=xml&lat=48&lon=16").0, 400);
    });

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = result {
        std::panic::resume_unwind(e);
    }
}

#[test]
fn postcode_plus_town_and_abbreviated_town_ranks_postcode_first() {
    let dir = temp_dir("issue61");

    // Germany shard: Berlin city centre + 13599 postcode + BMW POI in 13599,
    // plus Neustadt in Holstein (23730) + pier "W" vs 67434 Neustadt an der Weinstrasse.
    let mut b_de = Builder::new("de", text::DE);
    b_de.countries.insert("de".into(), [("name".into(), "Deutschland".into()), ("en".into(), "Germany".into())].into_iter().collect());
    b_de.add(&Place {
        osm_type: b'R',
        osm_id: 62422,
        kind: Kind::Place,
        names: vec!["Berlin".into()],
        cc: "de".into(),
        lon: 13.395,
        lat: 52.517,
        importance: 0.85,
        key: "place".into(),
        value: "city".into(),
        atype: "city".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'R',
        osm_id: 135990,
        kind: Kind::Poi,
        names: vec!["13599".into()],
        city: "Berlin".into(),
        cc: "de".into(),
        lon: 13.236,
        lat: 52.548,
        importance: 0.12,
        key: "place".into(),
        value: "postcode".into(),
        atype: "other".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'N',
        osm_id: 135991,
        kind: Kind::Poi,
        names: vec!["BMW Werk Berlin".into()],
        postcode: "13599".into(),
        city: "Berlin".into(),
        cc: "de".into(),
        lon: 13.230,
        lat: 52.540,
        importance: 0.25,
        key: "man_made".into(),
        value: "works".into(),
        atype: "house".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'N',
        osm_id: 237300,
        kind: Kind::Place,
        names: vec!["Neustadt in Holstein".into()],
        postcode: "23730".into(),
        cc: "de".into(),
        lon: 10.819,
        lat: 54.103,
        importance: 0.45,
        key: "place".into(),
        value: "town".into(),
        atype: "city".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'W',
        osm_id: 237301,
        kind: Kind::Poi,
        names: vec!["W".into()],
        postcode: "23730".into(),
        city: "Neustadt in Holstein".into(),
        cc: "de".into(),
        lon: 10.819,
        lat: 54.103,
        importance: 0.05,
        key: "man_made".into(),
        value: "pier".into(),
        atype: "house".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'R',
        osm_id: 674340,
        kind: Kind::Poi,
        names: vec!["67434".into()],
        city: "Neustadt an der Weinstraße".into(),
        cc: "de".into(),
        lon: 8.091,
        lat: 49.337,
        importance: 0.12,
        key: "place".into(),
        value: "postcode".into(),
        atype: "other".into(),
        ..Default::default()
    });
    b_de.finish(&dir.join("de.idx"), "test").unwrap();

    // US shard with namesake town "Berlin"
    let mut b_us = Builder::new("us", text::EN);
    b_us.add(&Place {
        osm_type: b'N',
        osm_id: 90001,
        kind: Kind::Place,
        names: vec!["Berlin".into()],
        cc: "us".into(),
        lon: -71.185,
        lat: 44.468,
        importance: 0.45,
        key: "place".into(),
        value: "town".into(),
        atype: "city".into(),
        ..Default::default()
    });
    b_us.finish(&dir.join("us.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 5, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "de")).unwrap()
    };

    // 1. "<postcode> <town>" ranks place=postcode #1 above high-importance city centre & US namesake
    for q in ["13599 Berlin", "13599 Berlin, Deutschland"] {
        let v = ask(q);
        assert_eq!(v["features"][0]["properties"]["osm_value"].as_str(), Some("postcode"), "{q}: {v}");
        assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some("13599"), "{q}: {v}");
    }

    // 2. Abbreviated town name with 1-letter initials ("A. D. W") ranks 67434 postcode #1 above pier "W" & wrong Neustadt
    for q in ["67434 NEUSTADT A. D. W, Deutschland", "67434 NEUSTADT A. D. W."] {
        let v = ask(q);
        assert_eq!(v["features"][0]["properties"]["osm_value"].as_str(), Some("postcode"), "{q}: {v}");
        assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some("67434"), "{q}: {v}");
    }

    // 3. Guard: adding a POI word ("BMW") still returns the POI #1, never hijacked by place=postcode
    let v = ask("13599 Berlin BMW");
    assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some("BMW Werk Berlin"), "{v}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn postcode_plus_town_prefix_ranks_town_ahead_of_station() {
    // Issue #62: after rebuilding shards with `\x1f<pc>` postcode postings, `<postcode> <town-prefix>`
    // (e.g. "6330 Ch", "6330 Cha", "7000 Ch", "7000 Chu") must still rank the matching `place=town`
    // (which carries no `postcode` field of its own in OSM) ahead of same-named stations and POIs
    // inside that postcode, while completed `<postcode> <town>` still ranks `place=postcode` #1 (#61)
    // and explicit station/street queries still prefer the station/street.
    let dir = temp_dir("issue62_pc_town_prefix");
    let mut b_ch = Builder::new("ch", text::DE);
    b_ch.add(&Place {
        osm_type: b'N',
        osm_id: 633001,
        kind: Kind::Place,
        names: vec!["Cham".into()],
        state: "Zug".into(),
        cc: "ch".into(),
        lon: 8.463,
        lat: 47.182,
        importance: 0.42,
        key: "place".into(),
        value: "town".into(),
        atype: "city".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'N',
        osm_id: 633002,
        kind: Kind::Poi,
        names: vec!["Cham".into()],
        postcode: "6330".into(),
        city: "Cham".into(),
        district: "Schluecht".into(),
        state: "Zug".into(),
        cc: "ch".into(),
        lon: 8.460,
        lat: 47.177,
        importance: 0.48,
        key: "railway".into(),
        value: "station".into(),
        atype: "house".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'N',
        osm_id: 633003,
        kind: Kind::Poi,
        names: vec!["Cham (See)".into()],
        postcode: "6330".into(),
        city: "Cham".into(),
        state: "Zug".into(),
        cc: "ch".into(),
        lon: 8.461,
        lat: 47.175,
        importance: 0.25,
        key: "amenity".into(),
        value: "ferry_terminal".into(),
        atype: "house".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'W',
        osm_id: 633004,
        kind: Kind::Street,
        names: vec!["Bahnhofstrasse".into()],
        postcode: "6330".into(),
        city: "Cham".into(),
        state: "Zug".into(),
        cc: "ch".into(),
        lon: 8.462,
        lat: 47.179,
        importance: 0.20,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'R',
        osm_id: 633005,
        kind: Kind::Poi,
        names: vec!["6330".into()],
        city: "Cham".into(),
        state: "Zug".into(),
        cc: "ch".into(),
        lon: 8.463,
        lat: 47.182,
        importance: 0.12,
        key: "place".into(),
        value: "postcode".into(),
        atype: "other".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'N',
        osm_id: 700001,
        kind: Kind::Place,
        names: vec!["Chur".into()],
        state: "Graubünden".into(),
        cc: "ch".into(),
        lon: 9.532,
        lat: 46.850,
        importance: 0.50,
        key: "place".into(),
        value: "town".into(),
        atype: "city".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'N',
        osm_id: 700002,
        kind: Kind::Poi,
        names: vec!["Chur".into()],
        postcode: "7000".into(),
        city: "Chur".into(),
        state: "Graubünden".into(),
        cc: "ch".into(),
        lon: 9.528,
        lat: 46.853,
        importance: 0.52,
        key: "railway".into(),
        value: "station".into(),
        atype: "house".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'R',
        osm_id: 700003,
        kind: Kind::Poi,
        names: vec!["7000".into()],
        city: "Chur".into(),
        state: "Graubünden".into(),
        cc: "ch".into(),
        lon: 9.532,
        lat: 46.850,
        importance: 0.12,
        key: "place".into(),
        value: "postcode".into(),
        atype: "other".into(),
        ..Default::default()
    });
    b_ch.finish(&dir.join("ch.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 10, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "de")).unwrap()
    };

    for (q, town) in [("6330 Ch", "Cham"), ("6330 Cha", "Cham"), ("7000 Ch", "Chur"), ("7000 Chu", "Chur")] {
        let v = ask(q);
        assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some(town), "{q}: {v}");
        assert_eq!(v["features"][0]["properties"]["osm_value"].as_str(), Some("town"), "{q}: {v}");
    }

    for (q, pc, town) in [("6330 Cham", "6330", "Cham"), ("7000 Chur", "7000", "Chur")] {
        let v = ask(q);
        assert_eq!(v["features"][0]["properties"]["osm_value"].as_str(), Some("postcode"), "{q}: {v}");
        assert_eq!(v["features"][0]["properties"]["name"].as_str(), Some(pc), "{q}: {v}");
        assert_eq!(v["features"][1]["properties"]["osm_value"].as_str(), Some("town"), "{q}: {v}");
        assert_eq!(v["features"][1]["properties"]["name"].as_str(), Some(town), "{q}: {v}");
    }

    let v_stn = ask("7000 Chur Bahnhof");
    assert_eq!(v_stn["features"][0]["properties"]["osm_value"].as_str(), Some("station"), "{v_stn}");
    let v_str = ask("6330 Bahnhofstrasse");
    assert_eq!(v_str["features"][0]["properties"]["name"].as_str(), Some("Bahnhofstrasse"), "{v_str}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn issue63_country_postcode_prefix_admin_qual_district_and_cross_border_routing() {
    let dir = temp_dir("issue63_extra_tokens");

    // 1. LT & LV shards (country-prefixed postcodes LT-19201, LV-3120 + trailing "mstl.")
    let mut b_lt = Builder::new("lt", text::LT);
    b_lt.add(&Place {
        osm_type: b'W',
        osm_id: 192011,
        kind: Kind::Street,
        names: vec!["Vilniaus g.".into()],
        postcode: "19201".into(),
        city: "Gelvonai".into(),
        cc: "lt".into(),
        lon: 24.694,
        lat: 55.064,
        importance: 0.2,
        key: "highway".into(),
        value: "secondary".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_lt.add(&Place {
        osm_type: b'N',
        osm_id: 192012,
        kind: Kind::House,
        street: "Vilniaus g.".into(),
        housenumber: "7".into(),
        postcode: "19201".into(),
        city: "Gelvonai".into(),
        cc: "lt".into(),
        lon: 24.694,
        lat: 55.064,
        ..Default::default()
    });
    b_lt.add(&Place {
        osm_type: b'R',
        osm_id: 192013,
        kind: Kind::Poi,
        names: vec!["19201".into()],
        city: "Gelvonai".into(),
        cc: "lt".into(),
        lon: 24.694,
        lat: 55.064,
        importance: 0.12,
        key: "place".into(),
        value: "postcode".into(),
        atype: "other".into(),
        ..Default::default()
    });
    b_lt.finish(&dir.join("lt.idx"), "test").unwrap();

    let mut b_lv = Builder::new("lv", text::LV);
    b_lv.add(&Place {
        osm_type: b'W',
        osm_id: 31201,
        kind: Kind::Street,
        names: vec!["Pils iela".into()],
        postcode: "LV-3120".into(),
        city: "Kandava".into(),
        cc: "lv".into(),
        lon: 22.776,
        lat: 57.039,
        importance: 0.2,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_lv.add(&Place {
        osm_type: b'N',
        osm_id: 31202,
        kind: Kind::House,
        street: "Pils iela".into(),
        housenumber: "5B".into(),
        postcode: "LV-3120".into(),
        city: "Kandava".into(),
        cc: "lv".into(),
        lon: 22.776,
        lat: 57.039,
        ..Default::default()
    });
    b_lv.finish(&dir.join("lv.idx"), "test").unwrap();

    // 2. EE & DE shards (trailing "linn" and ", Stadt" qualifiers)
    let mut b_ee = Builder::new("ee", text::ET);
    for (id, city, dist, pc, lon, imp) in
        [(44106, "Kunda", "Kunda linn", "44106", 26.526, 0.25), (44308, "Rakvere", "", "44308", 26.355, 0.22)]
    {
        b_ee.add(&Place {
            osm_type: b'W',
            osm_id: id * 10,
            kind: Kind::Street,
            names: vec!["Lembitu".into()],
            postcode: pc.into(),
            city: city.into(),
            district: dist.into(),
            cc: "ee".into(),
            lon,
            lat: 59.346,
            importance: imp,
            key: "highway".into(),
            value: "residential".into(),
            atype: "street".into(),
            ..Default::default()
        });
        b_ee.add(&Place {
            osm_type: b'N',
            osm_id: id * 10 + 1,
            kind: Kind::House,
            street: "Lembitu".into(),
            housenumber: "2".into(),
            postcode: pc.into(),
            city: city.into(),
            district: dist.into(),
            cc: "ee".into(),
            lon,
            lat: 59.346,
            ..Default::default()
        });
    }
    b_ee.finish(&dir.join("ee.idx"), "test").unwrap();

    let mut b_de = Builder::new("de", text::DE);
    for (id, city, dist, pc, lon, imp) in
        [(38518, "Gifhorn", "Gifhorn, Stadt", "38518", 10.546, 0.30), (38170, "Schöppenstedt", "", "38170", 10.777, 0.22)]
    {
        b_de.add(&Place {
            osm_type: b'W',
            osm_id: id * 10,
            kind: Kind::Street,
            names: vec!["Steinweg".into()],
            postcode: pc.into(),
            city: city.into(),
            district: dist.into(),
            cc: "de".into(),
            lon,
            lat: 52.143,
            importance: imp,
            key: "highway".into(),
            value: "residential".into(),
            atype: "street".into(),
            ..Default::default()
        });
        b_de.add(&Place {
            osm_type: b'N',
            osm_id: id * 10 + 1,
            kind: Kind::House,
            street: "Steinweg".into(),
            housenumber: "16".into(),
            postcode: pc.into(),
            city: city.into(),
            district: dist.into(),
            cc: "de".into(),
            lon,
            lat: 52.143,
            ..Default::default()
        });
    }
    b_de.finish(&dir.join("de.idx"), "test").unwrap();

    // 3. HU shard (district number before street: XIII, 13 Klapka utca 4 & III, 03 Monostori ut 29)
    let mut b_hu = Builder::new("hu", text::HU);
    b_hu.add(&Place {
        osm_type: b'W',
        osm_id: 11340,
        kind: Kind::Street,
        names: vec!["Klapka utca".into()],
        postcode: "1134".into(),
        city: "Budapest".into(),
        cc: "hu".into(),
        lon: 19.067,
        lat: 47.528,
        importance: 0.25,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    for (id, hn) in [(11341, "4"), (11342, "13")] {
        b_hu.add(&Place {
            osm_type: b'N',
            osm_id: id,
            kind: Kind::House,
            street: "Klapka utca".into(),
            housenumber: hn.into(),
            postcode: "1134".into(),
            city: "Budapest".into(),
            cc: "hu".into(),
            lon: 19.067,
            lat: 47.528,
            ..Default::default()
        });
    }
    b_hu.add(&Place {
        osm_type: b'W',
        osm_id: 10310,
        kind: Kind::Street,
        names: vec!["Monostori út".into()],
        postcode: "1031".into(),
        city: "Budapest".into(),
        cc: "hu".into(),
        lon: 19.048,
        lat: 47.571,
        importance: 0.25,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    for (id, hn) in [(10311, "3"), (10312, "29")] {
        b_hu.add(&Place {
            osm_type: b'N',
            osm_id: id,
            kind: Kind::House,
            street: "Monostori út".into(),
            housenumber: hn.into(),
            postcode: "1031".into(),
            city: "Budapest".into(),
            cc: "hu".into(),
            lon: 19.048,
            lat: 47.571,
            ..Default::default()
        });
    }
    b_hu.finish(&dir.join("hu.idx"), "test").unwrap();

    // 4. World + FR + LU shards (cross-border routing: "Rue de Rome 16, 8224 Mamer")
    let mut b_world = Builder::new("world", 0);
    b_world.add(&Place {
        osm_type: b'N',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Rome".into()],
        cc: "it".into(),
        lon: 12.496,
        lat: 41.902,
        importance: 0.90,
        key: "place".into(),
        value: "city".into(),
        atype: "city".into(),
        ..Default::default()
    });
    b_world.add(&Place {
        osm_type: b'N',
        osm_id: 2,
        kind: Kind::Place,
        names: vec!["Paris".into()],
        cc: "fr".into(),
        lon: 2.352,
        lat: 48.856,
        importance: 0.95,
        key: "place".into(),
        value: "city".into(),
        atype: "city".into(),
        ..Default::default()
    });
    b_world.finish(&dir.join("world.idx"), "test").unwrap();

    let mut b_fr = Builder::new("fr", text::FR);
    b_fr.add(&Place {
        osm_type: b'W',
        osm_id: 722601,
        kind: Kind::Street,
        names: vec!["Rue de Mamers".into()],
        postcode: "72260".into(),
        city: "Marolles-les-Braults".into(),
        cc: "fr".into(),
        lon: 0.314,
        lat: 48.252,
        importance: 0.30,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_fr.add(&Place {
        osm_type: b'N',
        osm_id: 722602,
        kind: Kind::House,
        street: "Rue de Mamers".into(),
        housenumber: "16".into(),
        postcode: "72260".into(),
        city: "Marolles-les-Braults".into(),
        cc: "fr".into(),
        lon: 0.314,
        lat: 48.252,
        ..Default::default()
    });
    b_fr.add(&Place {
        osm_type: b'W',
        osm_id: 130011,
        kind: Kind::Street,
        names: vec!["Rue de Rome".into()],
        postcode: "13001".into(),
        city: "Marseille".into(),
        cc: "fr".into(),
        lon: 5.377,
        lat: 43.293,
        importance: 0.35,
        key: "highway".into(),
        value: "pedestrian".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_fr.finish(&dir.join("fr.idx"), "test").unwrap();

    let mut b_lu = Builder::new("lu", text::FR | text::DE);
    b_lu.add(&Place {
        osm_type: b'W',
        osm_id: 82241,
        kind: Kind::Street,
        names: vec!["Rue de Rome".into()],
        postcode: "8224".into(),
        city: "Mamer".into(),
        cc: "lu".into(),
        lon: 6.023,
        lat: 49.627,
        importance: 0.20,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_lu.add(&Place {
        osm_type: b'N',
        osm_id: 82242,
        kind: Kind::House,
        street: "Rue de Rome".into(),
        housenumber: "16".into(),
        postcode: "8224".into(),
        city: "Mamer".into(),
        cc: "lu".into(),
        lon: 6.023,
        lat: 49.627,
        ..Default::default()
    });
    b_lu.finish(&dir.join("lu.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "en")).unwrap()
    };

    // Case 1: LT- / LV- country prefixes on postcodes (full address and standalone postcode)
    let v_lt = ask("Vilniaus g. 7, LT-19201 Gelvonų mstl.");
    assert_eq!(v_lt["features"][0]["properties"]["housenumber"].as_str(), Some("7"), "{v_lt}");
    assert_eq!(v_lt["features"][0]["properties"]["city"].as_str(), Some("Gelvonai"), "{v_lt}");
    let v_lt_pc = ask("LT-19201");
    assert_eq!(v_lt_pc["features"][0]["properties"]["name"].as_str(), Some("19201"), "{v_lt_pc}");
    assert_eq!(v_lt_pc["features"][0]["properties"]["osm_value"].as_str(), Some("postcode"), "{v_lt_pc}");

    let v_lv = ask("Pils iela 5B, LV-3120 Kandava");
    assert_eq!(v_lv["features"][0]["properties"]["housenumber"].as_str(), Some("5B"), "{v_lv}");
    assert_eq!(v_lv["features"][0]["properties"]["city"].as_str(), Some("Kandava"), "{v_lv}");

    // Case 2: Trailing admin-type words ("linn", ", Stadt")
    let v_ee = ask("Lembitu tänav 2, Rakvere linn");
    assert_eq!(v_ee["features"][0]["properties"]["city"].as_str(), Some("Rakvere"), "{v_ee}");
    assert_eq!(v_ee["features"][0]["properties"]["housenumber"].as_str(), Some("2"), "{v_ee}");

    let v_de = ask("Steinweg 16, Schöppenstedt, Stadt");
    assert_eq!(v_de["features"][0]["properties"]["city"].as_str(), Some("Schöppenstedt"), "{v_de}");
    assert_eq!(v_de["features"][0]["properties"]["housenumber"].as_str(), Some("16"), "{v_de}");

    // Case 3: District number before street (HU)
    let v_hu1 = ask("XIII, 13 Klapka utca 4, 1134 Budapest");
    assert_eq!(v_hu1["features"][0]["properties"]["housenumber"].as_str(), Some("4"), "{v_hu1}");
    let v_hu2 = ask("III, 03 Monostori út 29, 1031 Budapest");
    assert_eq!(v_hu2["features"][0]["properties"]["housenumber"].as_str(), Some("29"), "{v_hu2}");

    // Case 4: Cross-border postcode + exact town routes to LU ahead of FR
    let v_lu = ask("Rue de Rome 16, 8224 Mamer");
    assert_eq!(v_lu["features"][0]["properties"]["countrycode"].as_str(), Some("LU"), "{v_lu}");
    assert_eq!(v_lu["features"][0]["properties"]["city"].as_str(), Some("Mamer"), "{v_lu}");
    assert_eq!(v_lu["features"][0]["properties"]["housenumber"].as_str(), Some("16"), "{v_lu}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn czech_evidence_numbers_match_a_bare_number() {
    let dir = temp_dir("cz-ev");
    let mut b = Builder::new("cz", text::CS);
    add_street_and_house(&mut b, "cz", 8001, vec!["Na Ohradě"], "7", "251 67", "Pyšely", 14.6878, 49.8708, 0.2);
    for (i, hn) in ["ev.7", "9/2", "ev.9", "ev.148", "200", "1480"].into_iter().enumerate() {
        b.add(&Place {
            osm_type: b'N',
            osm_id: 8100 + i as u64,
            kind: Kind::House,
            street: "Na Ohradě".into(),
            housenumber: hn.into(),
            city: "Pyšely".into(),
            postcode: "251 67".into(),
            lon: 14.688 + i as f64 * 0.0001,
            lat: 49.8709,
            key: "place".into(),
            value: "house".into(),
            cc: "cz".into(),
            ..Default::default()
        });
    }
    b.finish(&dir.join("cz.idx"), "test").unwrap();
    let w = World::open(&dir).unwrap();
    let number = |q: &str| -> Option<String> {
        let hits = w.search(&Query { q: q.into(), limit: 1, typos: true, ..Default::default() });
        let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
        v["features"][0]["properties"]["housenumber"].as_str().map(str::to_string)
    };

    // an evidence number (číslo evidenční) answers to its bare digits, written last or before the town
    assert_eq!(number("Na Ohradě 148, 25167 Pyšely").as_deref(), Some("ev.148"));
    assert_eq!(number("Na Ohradě 148").as_deref(), Some("ev.148"));
    assert_eq!(number("Na Ohradě ev.148, 25167 Pyšely").as_deref(), Some("ev.148"));
    // a house with that number wins over the evidence number
    assert_eq!(number("Na Ohradě 7, 25167 Pyšely").as_deref(), Some("7"));
    assert_eq!(number("Na Ohradě 9, 25167 Pyšely").as_deref(), Some("9/2"));
    // written out, the evidence number is meant even next to a house with the same digits
    assert_eq!(number("Na Ohradě ev.7, 25167 Pyšely").as_deref(), Some("ev.7"));
    assert_eq!(number("Na Ohradě ev. 7, 25167 Pyšely").as_deref(), Some("ev.7"));
}

#[test]
fn czech_evidence_number_ranks_below_a_house_on_the_queried_street() {
    let dir = temp_dir("cz-ev-rank");
    let mut b = Builder::new("cz", text::CS);
    // "Olomoucká 127/6" in the town, and "ev.127" among the street-less addresses of the queried town part
    add_street_and_house(&mut b, "cz", 8201, vec!["Olomoucká"], "127/6", "751 24", "Přerov II-Předmostí", 17.434, 49.467, 0.1);
    add_street_and_house(&mut b, "cz", 8301, vec!["Přerov II-Předmostí"], "ev.127", "751 24", "Přerov II-Předmostí", 17.425, 49.478, 0.3);
    b.finish(&dir.join("cz.idx"), "test").unwrap();
    let w = World::open(&dir).unwrap();
    let hits = w.search(&Query { q: "Olomoucká 127, 75124 Přerov II-Předmostí".into(), limit: 1, typos: true, ..Default::default() });
    let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
    assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("127/6"), "{v}");
}

#[test]
fn slovak_orientation_numbers_find_the_house() {
    let open = |cc: &str, langs: u64| {
        let dir = temp_dir(&format!("{cc}-orient"));
        let mut b = Builder::new(cc, langs);
        add_street_and_house(&mut b, cc, 9001, vec!["Hálova"], "1081/10", "851 01", "Bratislava", 17.11, 48.12, 0.2);
        for (i, hn) in ["1081/8", "3/7", "7", "12/5", "900/12", "44/9A"].into_iter().enumerate() {
            b.add(&Place {
                osm_type: b'N',
                osm_id: 9100 + i as u64,
                kind: Kind::House,
                street: "Hálova".into(),
                housenumber: hn.into(),
                city: "Bratislava".into(),
                postcode: "851 01".into(),
                lon: 17.11 + i as f64 * 0.0001,
                lat: 48.1201,
                key: "place".into(),
                value: "house".into(),
                cc: cc.into(),
                ..Default::default()
            });
        }
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
        World::open(&dir).unwrap()
    };
    let (sk, at) = (open("sk", text::SK), open("at", text::DE));
    let number = |w: &World, q: &str| -> Option<String> {
        let hits = w.search(&Query { q: q.into(), limit: 1, typos: true, ..Default::default() });
        let v: serde_json::Value = serde_json::from_str(&w.photon_json(&hits, "")).unwrap();
        v["features"][0]["properties"]["housenumber"].as_str().map(str::to_string)
    };

    // the orientation number alone, as people write the address
    assert_eq!(number(&sk, "Hálova 10, Bratislava").as_deref(), Some("1081/10"));
    assert_eq!(number(&sk, "Hálova 10, 851 01 Bratislava").as_deref(), Some("1081/10"));
    assert_eq!(number(&sk, "Hálova 9a, Bratislava").as_deref(), Some("44/9A"));
    // both numbers, and the conscription number alone
    assert_eq!(number(&sk, "Hálova 1081/10, Bratislava").as_deref(), Some("1081/10"));
    assert_eq!(number(&sk, "Hálova 900, Bratislava").as_deref(), Some("900/12"));
    // a house that is just "7" wins over "3/7"; the orientation number wins over the conscription number
    assert_eq!(number(&sk, "Hálova 7, Bratislava").as_deref(), Some("7"));
    assert_eq!(number(&sk, "Hálova 12, Bratislava").as_deref(), Some("900/12"));
    // elsewhere the part after the slash is a flat or a stair, not the house
    assert_eq!(number(&at, "Hálova 10, Bratislava"), None);
    assert_eq!(number(&at, "Hálova 12, Bratislava").as_deref(), Some("12/5"));
}

#[test]
fn issue64_relaxed_routing_same_region_house_and_ordinal_streets() {
    let dir = temp_dir("issue64_lt_cases");

    // Create 18 dummy country shards (> REGIONAL_CAP = 16) so relaxed Bloom+postcode routing is exercised
    for idx in 0..18u8 {
        let cc = format!("z{}", (b'a' + idx) as char);
        let mut b = Builder::new(&cc, 0);
        b.add(&Place {
            osm_type: b'N',
            osm_id: 900_000 + idx as u64,
            kind: Kind::Place,
            names: vec![format!("DummyTown{idx}")],
            cc: cc.clone(),
            lon: 1.0 + idx as f64 * 0.1,
            lat: 45.0,
            importance: 0.2,
            key: "place".into(),
            value: "town".into(),
            atype: "city".into(),
            ..Default::default()
        });
        b.finish(&dir.join(format!("{cc}.idx")), "test").unwrap();
    }

    let mut b_lt = Builder::new("lt", text::LT);
    // Case 1: Inflected town without LT- ("Braškių g. 22, 54476 Pabiržio k." -> Pabiržis)
    b_lt.add(&Place {
        osm_type: b'W',
        osm_id: 544761,
        kind: Kind::Street,
        names: vec!["Braškių g.".into()],
        postcode: "54476".into(),
        city: "Pabiržis".into(),
        cc: "lt".into(),
        lon: 24.084,
        lat: 54.994,
        importance: 0.2,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_lt.add(&Place {
        osm_type: b'N',
        osm_id: 544762,
        kind: Kind::House,
        street: "Braškių g.".into(),
        housenumber: "22".into(),
        postcode: "54476".into(),
        city: "Pabiržis".into(),
        cc: "lt".into(),
        lon: 24.084,
        lat: 54.994,
        ..Default::default()
    });
    // Case 2: Same-city/same-region exact house vs houseless street ("Keramikų g. 13, LT-10255 Vilniaus m.")
    b_lt.add(&Place {
        osm_type: b'W',
        osm_id: 102551,
        kind: Kind::Street,
        names: vec!["Keramikų g.".into()],
        postcode: "10255".into(),
        city: "Vilnius".into(),
        state: "Vilniaus apskritis".into(),
        cc: "lt".into(),
        lon: 25.351,
        lat: 54.728,
        importance: 0.2,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_lt.add(&Place {
        osm_type: b'N',
        osm_id: 102552,
        kind: Kind::House,
        street: "Keramikų g.".into(),
        housenumber: "99".into(),
        postcode: "10255".into(),
        city: "Vilnius".into(),
        state: "Vilniaus apskritis".into(),
        cc: "lt".into(),
        lon: 25.351,
        lat: 54.728,
        ..Default::default()
    });
    b_lt.add(&Place {
        osm_type: b'W',
        osm_id: 102321,
        kind: Kind::Street,
        names: vec!["Keramikų g.".into()],
        postcode: "10232".into(),
        city: "Vilnius".into(),
        state: "Vilniaus apskritis".into(),
        cc: "lt".into(),
        lon: 25.349,
        lat: 54.726,
        importance: 0.2,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_lt.add(&Place {
        osm_type: b'N',
        osm_id: 102322,
        kind: Kind::House,
        street: "Keramikų g.".into(),
        housenumber: "13".into(),
        postcode: "10232".into(),
        city: "Vilnius".into(),
        state: "Vilniaus apskritis".into(),
        cc: "lt".into(),
        lon: 25.349,
        lat: 54.726,
        ..Default::default()
    });
    // Case 3: Numbered / ordinal streets ("3-ioji g. 5" and "3-oji g. 16")
    for (id, name, hn_list, pc, city, state) in [
        (102471, "Kairėnės Sodų g.", &["3"][..], "10247", "Vilnius", "Vilniaus apskritis"),
        (102472, "Kairėnės Sodų 3-ioji g.", &["3", "5"][..], "10247", "Vilnius", "Vilniaus apskritis"),
        (792001, "Vyturio Sodų 8-oji g.", &["16"][..], "79200", "Šiauliai", "Šiaulių apskritis"),
        (792002, "Vyturio Sodų 3-oji g.", &["3", "16"][..], "79200", "Šiauliai", "Šiaulių apskritis"),
    ] {
        b_lt.add(&Place {
            osm_type: b'W',
            osm_id: id * 10,
            kind: Kind::Street,
            names: vec![name.into()],
            postcode: pc.into(),
            city: city.into(),
            state: state.into(),
            cc: "lt".into(),
            lon: 25.38,
            lat: 54.73,
            importance: 0.2,
            key: "highway".into(),
            value: "residential".into(),
            atype: "street".into(),
            ..Default::default()
        });
        for (j, hn) in hn_list.iter().enumerate() {
            b_lt.add(&Place {
                osm_type: b'N',
                osm_id: id * 10 + 1 + j as u64,
                kind: Kind::House,
                street: name.into(),
                housenumber: (*hn).into(),
                postcode: pc.into(),
                city: city.into(),
                state: state.into(),
                cc: "lt".into(),
                lon: 25.38,
                lat: 54.73,
                ..Default::default()
            });
        }
    }
    b_lt.finish(&dir.join("lt.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "en")).unwrap()
    };

    // Case 1: Without LT- prefix, relaxed Bloom+postcode routing still finds LT and matches inflected town
    let v1 = ask("Braškių g. 22, 54476 Pabiržio k.");
    assert_eq!(v1["features"][0]["properties"]["housenumber"].as_str(), Some("22"), "{v1}");
    assert_eq!(v1["features"][0]["properties"]["city"].as_str(), Some("Pabiržis"), "{v1}");

    // Case 2: Exact house 13 in same city & postal region (10232) beats houseless street in 10255
    let v2 = ask("Keramikų g. 13, LT-10255 Vilniaus m.");
    assert_eq!(v2["features"][0]["properties"]["housenumber"].as_str(), Some("13"), "{v2}");
    assert_eq!(v2["features"][0]["properties"]["postcode"].as_str(), Some("10232"), "{v2}");

    // Case 3: Ordinal streets keep their ordinal number in street matching and pick the real house number
    let v3a = ask("Kairėnės Sodų 3-ioji g. 5, LT-10247 Vilniaus m.");
    assert_eq!(v3a["features"][0]["properties"]["street"].as_str(), Some("Kairėnės Sodų 3-ioji g."), "{v3a}");
    assert_eq!(v3a["features"][0]["properties"]["housenumber"].as_str(), Some("5"), "{v3a}");

    let v3b = ask("Vyturio Sodų 3-oji g. 16, LT-79200 Šiaulių m.");
    assert_eq!(v3b["features"][0]["properties"]["street"].as_str(), Some("Vyturio Sodų 3-oji g."), "{v3b}");
    assert_eq!(v3b["features"][0]["properties"]["housenumber"].as_str(), Some("16"), "{v3b}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn issue66_slovak_orientation_numbers_and_audit_ranking_invariants() {
    let dir = temp_dir("issue66_and_audit");

    // 1. Slovak shard with conscription/orientation house numbers ("1081/10", "10645/100" alongside "100A")
    let mut b_sk = Builder::new("sk", text::SK);
    b_sk.add(&Place {
        osm_type: b'W',
        osm_id: 66001,
        kind: Kind::Street,
        names: vec!["Hálova".into()],
        postcode: "851 01".into(),
        city: "Bratislava".into(),
        cc: "sk".into(),
        lon: 17.107,
        lat: 48.126,
        importance: 0.25,
        key: "highway".into(),
        value: "residential".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_sk.add(&Place {
        osm_type: b'N',
        osm_id: 66002,
        kind: Kind::House,
        street: "Hálova".into(),
        housenumber: "1081/10".into(),
        postcode: "851 01".into(),
        city: "Bratislava".into(),
        cc: "sk".into(),
        lon: 17.1072,
        lat: 48.1261,
        ..Default::default()
    });
    b_sk.add(&Place {
        osm_type: b'W',
        osm_id: 66003,
        kind: Kind::Street,
        names: vec!["Vajnorská".into()],
        postcode: "831 04".into(),
        city: "Bratislava".into(),
        cc: "sk".into(),
        lon: 17.145,
        lat: 48.172,
        importance: 0.30,
        key: "highway".into(),
        value: "primary".into(),
        atype: "street".into(),
        ..Default::default()
    });
    for (oid, hn, lon) in [(66004, "100A", 17.1451), (66005, "10645/100", 17.1460)] {
        b_sk.add(&Place {
            osm_type: b'N',
            osm_id: oid,
            kind: Kind::House,
            street: "Vajnorská".into(),
            housenumber: hn.into(),
            postcode: "831 04".into(),
            city: "Bratislava".into(),
            cc: "sk".into(),
            lon,
            lat: 48.172,
            ..Default::default()
        });
    }
    b_sk.finish(&dir.join("sk.idx"), "test").unwrap();

    // 2. UK shard: exact postcode SW1A 1AA MUST strictly outscore outward-only SW1A 2BB (audit P0 #1)
    let mut b_gb = Builder::new("gb", text::EN);
    for (oid, pc, lon) in [(77001, "SW1A 1AA", -0.1419), (77002, "SW1A 2BB", -0.1275)] {
        b_gb.add(&Place {
            osm_type: b'W',
            osm_id: oid,
            kind: Kind::Street,
            names: vec!["King Street".into()],
            postcode: pc.into(),
            city: "London".into(),
            cc: "gb".into(),
            lon,
            lat: 51.501,
            importance: 0.25,
            key: "highway".into(),
            value: "residential".into(),
            atype: "street".into(),
            ..Default::default()
        });
        b_gb.add(&Place {
            osm_type: b'N',
            osm_id: oid + 100,
            kind: Kind::House,
            street: "King Street".into(),
            housenumber: "10".into(),
            postcode: pc.into(),
            city: "London".into(),
            cc: "gb".into(),
            lon,
            lat: 51.501,
            ..Default::default()
        });
    }
    b_gb.finish(&dir.join("gb.idx"), "test").unwrap();

    // 3. Polish shard: standalone hyphenated country-prefixed postcode PL-00-001 (audit P1 #3)
    let mut b_pl = Builder::new("pl", text::PL);
    b_pl.add(&Place {
        osm_type: b'R',
        osm_id: 88001,
        kind: Kind::Poi,
        names: vec!["00-001".into()],
        city: "Warszawa".into(),
        cc: "pl".into(),
        lon: 21.012,
        lat: 52.230,
        importance: 0.20,
        key: "place".into(),
        value: "postcode".into(),
        atype: "other".into(),
        ..Default::default()
    });
    b_pl.finish(&dir.join("pl.idx"), "test").unwrap();

    // 4. Belgian bilingual shard (NL|FR): "Place Flagey" indexed as "pl", queried as "Pl. Flagey" (audit P1 #9)
    let mut b_be = Builder::new("be", text::NL | text::FR);
    b_be.add(&Place {
        osm_type: b'W',
        osm_id: 99001,
        kind: Kind::Street,
        names: vec!["Place Flagey".into()],
        postcode: "1050".into(),
        city: "Bruxelles".into(),
        cc: "be".into(),
        lon: 4.372,
        lat: 48.827,
        importance: 0.30,
        key: "highway".into(),
        value: "pedestrian".into(),
        atype: "street".into(),
        ..Default::default()
    });
    b_be.finish(&dir.join("be.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 5, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "en")).unwrap()
    };

    // Issue #66: orientation number after slash matches, beating partial prefix 100A
    let sk1 = ask("Hálova 10, Bratislava");
    assert_eq!(sk1["features"][0]["properties"]["housenumber"].as_str(), Some("1081/10"), "{sk1}");
    let sk2 = ask("Vajnorská 100 Bratislava");
    assert_eq!(sk2["features"][0]["properties"]["housenumber"].as_str(), Some("10645/100"), "{sk2}");
    let sk3 = ask("Vajnorská 100A Bratislava");
    assert_eq!(sk3["features"][0]["properties"]["housenumber"].as_str(), Some("100A"), "{sk3}");

    // Audit P0 #1: exact UK postcode strictly beats wrong same-outward postcode
    let gb1 = ask("10 King Street, SW1A 1AA London");
    assert_eq!(gb1["features"][0]["properties"]["postcode"].as_str(), Some("SW1A 1AA"), "{gb1}");
    let gb2 = ask("10 King Street, SW1A 2BB London");
    assert_eq!(gb2["features"][0]["properties"]["postcode"].as_str(), Some("SW1A 2BB"), "{gb2}");

    // Audit P1 #2: punctuation-only query returns empty without fan-out
    let empty_q = ask("---");
    assert_eq!(empty_q["features"].as_array().unwrap().len(), 0);

    // Audit P1 #3: standalone hyphenated country-prefixed postcode PL-00-001
    let pl1 = ask("PL-00-001");
    assert_eq!(pl1["features"][0]["properties"]["name"].as_str(), Some("00-001"), "{pl1}");

    // Audit P1 #9: bilingual BE "Pl. Flagey" matches "Place Flagey"
    let be1 = ask("Pl. Flagey, Bruxelles");
    assert_eq!(be1["features"][0]["properties"]["name"].as_str(), Some("Place Flagey"), "{be1}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn issue69_full_address_with_country_and_neighbour_postcode_beats_bare_city() {
    let dir = temp_dir("issue69_pc_town_guard");

    let mut b = Builder::new("de", text::DE);
    b.countries.insert("de".into(), [("default".into(), "Deutschland".into())].into_iter().collect());
    b.add(&Place {
        osm_type: b'R',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Dresden".into()],
        state: "Sachsen".into(),
        cc: "de".into(),
        lon: 13.7373,
        lat: 51.0504,
        importance: 0.85,
        key: "place".into(),
        value: "city".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'W',
        osm_id: 2,
        kind: Kind::Street,
        names: vec!["Theaterplatz".into()],
        postcode: "01067".into(),
        city: "Dresden".into(),
        district: "Innere Altstadt".into(),
        state: "Sachsen".into(),
        cc: "de".into(),
        lon: 13.7362,
        lat: 51.0540,
        importance: 0.25,
        key: "highway".into(),
        value: "pedestrian".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'R',
        osm_id: 3,
        kind: Kind::Place,
        names: vec!["Hannover".into()],
        state: "Niedersachsen".into(),
        cc: "de".into(),
        lon: 9.7386,
        lat: 52.3745,
        importance: 0.85,
        key: "place".into(),
        value: "city".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'R',
        osm_id: 4,
        kind: Kind::Poi,
        names: vec!["30521".into()],
        city: "Hannover".into(),
        state: "Niedersachsen".into(),
        cc: "de".into(),
        lon: 9.8050,
        lat: 52.3230,
        importance: 0.35,
        key: "place".into(),
        value: "postcode".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'W',
        osm_id: 5,
        kind: Kind::Street,
        names: vec!["Hermesallee".into()],
        postcode: "30519".into(),
        city: "Hannover".into(),
        state: "Niedersachsen".into(),
        cc: "de".into(),
        lon: 9.8010,
        lat: 52.3250,
        importance: 0.25,
        key: "highway".into(),
        value: "secondary".into(),
        ..Default::default()
    });
    // 55411 Bingen am Rhein: a stray station in Weiler bei Bingen carries postcode 55411; querying
    // "55411 Bingen am Rhein, Deutschland" must not rank Weiler bei Bingen #1 via `town_matches_pc`.
    b.add(&Place {
        osm_type: b'R',
        osm_id: 6,
        kind: Kind::Place,
        names: vec!["Weiler bei Bingen".into()],
        state: "Rheinland-Pfalz".into(),
        cc: "de".into(),
        lon: 7.8680,
        lat: 49.9580,
        importance: 0.55,
        key: "place".into(),
        value: "village".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 7,
        kind: Kind::Poi,
        names: vec!["Bingen Vorbahnhof".into()],
        postcode: "55411".into(),
        city: "Weiler bei Bingen".into(),
        state: "Rheinland-Pfalz".into(),
        cc: "de".into(),
        lon: 7.8800,
        lat: 49.9650,
        importance: 0.20,
        key: "railway".into(),
        value: "service_station".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'R',
        osm_id: 8,
        kind: Kind::Place,
        names: vec!["Bingen am Rhein".into()],
        state: "Rheinland-Pfalz".into(),
        cc: "de".into(),
        lon: 7.8950,
        lat: 49.9660,
        importance: 0.50,
        key: "place".into(),
        value: "town".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'W',
        osm_id: 9,
        kind: Kind::Street,
        names: vec!["Rheinkai".into()],
        postcode: "55411".into(),
        city: "Bingen am Rhein".into(),
        state: "Rheinland-Pfalz".into(),
        cc: "de".into(),
        lon: 7.8960,
        lat: 49.9680,
        importance: 0.20,
        key: "highway".into(),
        value: "residential".into(),
        ..Default::default()
    });
    // Also verify #62 `<postcode> <town-prefix>` still works on v0.2.4+ shards
    b.add(&Place {
        osm_type: b'R',
        osm_id: 10,
        kind: Kind::Place,
        names: vec!["Cham".into()],
        state: "Bayern".into(),
        cc: "de".into(),
        lon: 12.6630,
        lat: 49.2180,
        importance: 0.55,
        key: "place".into(),
        value: "town".into(),
        ..Default::default()
    });
    b.add(&Place {
        osm_type: b'N',
        osm_id: 11,
        kind: Kind::Poi,
        names: vec!["Cham Bahnhof".into()],
        postcode: "93413".into(),
        city: "Cham".into(),
        state: "Bayern".into(),
        cc: "de".into(),
        lon: 12.6650,
        lat: 49.2190,
        importance: 0.35,
        key: "railway".into(),
        value: "station".into(),
        ..Default::default()
    });
    b.finish(&dir.join("de.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "")).unwrap()
    };

    // 1. Full address ending in country must return the exact street, not the bare city
    let v1 = ask("Theaterplatz, 01067 Dresden, Deutschland");
    assert_eq!(v1["features"][0]["properties"]["name"].as_str(), Some("Theaterplatz"), "{v1}");

    // 2. Neighbouring postcode in same city must still return the street, not the bare city
    let v2 = ask("Hermesallee, 30521 Hannover, Deutschland");
    assert_eq!(v2["features"][0]["properties"]["name"].as_str(), Some("Hermesallee"), "{v2}");

    // 3. `<postcode> <town>, <country>` must return Bingen am Rhein, never Weiler bei Bingen
    let v3 = ask("55411 Bingen am Rhein, Deutschland");
    assert_eq!(v3["features"][0]["properties"]["name"].as_str(), Some("Bingen am Rhein"), "{v3}");

    // 4. #62 `<postcode> <town-prefix>` guard: Cham still outranks Cham Bahnhof
    let v4 = ask("93413 Ch");
    assert_eq!(v4["features"][0]["properties"]["name"].as_str(), Some("Cham"), "{v4}");

    // 5. Exact full street + exact postcode + matching town beats a higher-importance station that missed
    // the street name when a metro prefix ("München-Garching") is not in the suburb's admin hierarchy.
    let dir2 = temp_dir("exact_pc_street_metro_suburb");
    let mut b2 = Builder::new("de", text::DE);
    b2.add(&Place {
        osm_type: b'W',
        osm_id: 201,
        kind: Kind::Street,
        names: vec!["Lindenweg".into()],
        postcode: "85748".into(),
        city: "Garching".into(),
        state: "Bayern".into(),
        cc: "de".into(),
        lon: 11.6510,
        lat: 48.2490,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        ..Default::default()
    });
    b2.add(&Place {
        osm_type: b'N',
        osm_id: 202,
        kind: Kind::Poi,
        names: vec!["Garching (bei München)".into()],
        postcode: "85748".into(),
        city: "Garching".into(),
        state: "Bayern".into(),
        cc: "de".into(),
        lon: 11.6520,
        lat: 48.2500,
        importance: 0.40,
        key: "railway".into(),
        value: "station".into(),
        ..Default::default()
    });
    b2.finish(&dir2.join("de.idx"), "test").unwrap();
    let w2 = World::open(&dir2).unwrap();
    let hits2 = w2.search(&Query { q: "Lindenweg, 85748 München-Garching".into(), limit: 3, typos: true, ..Default::default() });
    let v5: serde_json::Value = serde_json::from_str(&w2.photon_json(&hits2, "")).unwrap();
    assert_eq!(v5["features"][0]["properties"]["name"].as_str(), Some("Lindenweg"), "{v5}");
    let hits3 = w2.search(&Query { q: "Lindenweg 99, 85748 München-Garching".into(), limit: 3, typos: true, ..Default::default() });
    let v6: serde_json::Value = serde_json::from_str(&w2.photon_json(&hits3, "")).unwrap();
    assert_eq!(v6["features"][0]["properties"]["name"].as_str(), Some("Lindenweg"), "{v6}");
    let _ = std::fs::remove_dir_all(&dir2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn named_ignores_house_numbers_and_single_letters() {
    let dir = temp_dir("named_ignores_nums_and_single_letters");

    // world.idx has places containing "1", "2", and single-letter alt "b" in unrelated countries (CZ, SK).
    let mut bw = Builder::new("world", 0);
    bw.add(&Place {
        osm_type: b'R',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Praha 1".into()],
        city: "Praha".into(),
        cc: "cz".into(),
        lon: 14.421,
        lat: 50.087,
        importance: 0.60,
        key: "place".into(),
        value: "borough".into(),
        ..Default::default()
    });
    bw.add(&Place {
        osm_type: b'R',
        osm_id: 2,
        kind: Kind::Place,
        names: vec!["Banská Bystrica".into(), "b".into()],
        cc: "sk".into(),
        lon: 19.146,
        lat: 48.736,
        importance: 0.62,
        key: "place".into(),
        value: "town".into(),
        ..Default::default()
    });
    bw.finish(&dir.join("world.idx"), "test").unwrap();

    // cz.idx has a street whose historical alt_name matches "Wienerstraße" with house number 1.
    let mut b_cz = Builder::new("cz", text::CS);
    b_cz.add(&Place {
        osm_type: b'W',
        osm_id: 10,
        kind: Kind::Street,
        names: vec!["Pražská".into(), "Wienerstraße".into()],
        postcode: "46601".into(),
        city: "Jablonec nad Nisou".into(),
        cc: "cz".into(),
        lon: 15.168,
        lat: 50.721,
        importance: 0.06,
        key: "highway".into(),
        value: "secondary".into(),
        ..Default::default()
    });
    b_cz.add(&Place {
        osm_type: b'N',
        osm_id: 11,
        kind: Kind::House,
        street: "Pražská".into(),
        housenumber: "1".into(),
        postcode: "46601".into(),
        city: "Jablonec nad Nisou".into(),
        cc: "cz".into(),
        lon: 15.1681,
        lat: 50.7211,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    b_cz.finish(&dir.join("cz.idx"), "test").unwrap();

    // sk.idx has a street with historical alt_name "Wienerstraße" and house number 1b.
    let mut b_sk = Builder::new("sk", text::SK);
    b_sk.add(&Place {
        osm_type: b'W',
        osm_id: 20,
        kind: Kind::Street,
        names: vec!["Hlavná".into(), "Wienerstraße".into()],
        postcode: "97401".into(),
        city: "Banská Bystrica".into(),
        cc: "sk".into(),
        lon: 19.146,
        lat: 48.736,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        ..Default::default()
    });
    b_sk.add(&Place {
        osm_type: b'N',
        osm_id: 21,
        kind: Kind::House,
        street: "Hlavná".into(),
        housenumber: "1b".into(),
        postcode: "97401".into(),
        city: "Banská Bystrica".into(),
        cc: "sk".into(),
        lon: 19.1461,
        lat: 48.7361,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    b_sk.finish(&dir.join("sk.idx"), "test").unwrap();

    // at.idx has the real primary-named Wienerstraße 1 and 1b.
    let mut b_at = Builder::new("at", text::DE);
    b_at.add(&Place {
        osm_type: b'W',
        osm_id: 30,
        kind: Kind::Street,
        names: vec!["Wienerstraße".into()],
        postcode: "2352".into(),
        city: "Gumpoldskirchen".into(),
        cc: "at".into(),
        lon: 16.277,
        lat: 48.044,
        importance: 0.10,
        key: "highway".into(),
        value: "tertiary".into(),
        ..Default::default()
    });
    b_at.add(&Place {
        osm_type: b'N',
        osm_id: 31,
        kind: Kind::House,
        street: "Wienerstraße".into(),
        housenumber: "1".into(),
        postcode: "2352".into(),
        city: "Gumpoldskirchen".into(),
        cc: "at".into(),
        lon: 16.2771,
        lat: 48.0441,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    b_at.add(&Place {
        osm_type: b'N',
        osm_id: 32,
        kind: Kind::House,
        street: "Wienerstraße".into(),
        housenumber: "1b".into(),
        postcode: "2352".into(),
        city: "Gumpoldskirchen".into(),
        cc: "at".into(),
        lon: 16.2772,
        lat: 48.0442,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    b_at.finish(&dir.join("at.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "")).unwrap()
    };

    // Must not be hijacked to CZ via "1" matching "Praha 1" in world.idx
    let v1 = ask("wienerstraße 1");
    assert_eq!(v1["features"][0]["properties"]["countrycode"].as_str(), Some("AT"), "{v1}");
    assert_eq!(v1["features"][0]["properties"]["street"].as_str(), Some("Wienerstraße"), "{v1}");

    // Must not be hijacked to SK via "b" matching "Banská Bystrica" alt "b" in world.idx
    let v2 = ask("wienerstraße 1 b");
    assert_eq!(v2["features"][0]["properties"]["countrycode"].as_str(), Some("AT"), "{v2}");
    assert_eq!(v2["features"][0]["properties"]["street"].as_str(), Some("Wienerstraße"), "{v2}");

    // Explicit city still routes to CZ cleanly
    let v3 = ask("Pražská 1, Praha 1");
    let (_, asked) = w.search_traced(&Query { q: "Pražská 1, Praha 1".into(), limit: 3, typos: true, ..Default::default() });
    let cz_idx = w.shards.iter().position(|s| s.meta.cc == "cz").unwrap();
    assert!(asked.contains(&cz_idx), "expected cz shard to be routed via Praha: {v3}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cityless_street_with_number_not_starved_by_hamlet_or_top40_pois() {
    let dir = temp_dir("cityless_street_hamlet_and_top40_pois");

    // 1. world.idx has a tiny low-importance neighbourhood "Marktplatz" in CH (imp 0.08) so `named()`
    // only picks CH. DE has a much stronger "Marktplatz 1" that must still be reached via `guess()`.
    let mut bw = Builder::new("world", 0);
    bw.add(&Place {
        osm_type: b'N',
        osm_id: 1,
        kind: Kind::Place,
        names: vec!["Marktplatz".into()],
        city: "Fürstenau".into(),
        cc: "ch".into(),
        lon: 9.446,
        lat: 46.721,
        importance: 0.08,
        key: "place".into(),
        value: "neighbourhood".into(),
        ..Default::default()
    });
    bw.finish(&dir.join("world.idx"), "test").unwrap();

    let mut b_ch = Builder::new("ch", text::DE);
    b_ch.add(&Place {
        osm_type: b'W',
        osm_id: 10,
        kind: Kind::Street,
        names: vec!["Marktplatz".into()],
        postcode: "3945".into(),
        city: "Gampel".into(),
        cc: "ch".into(),
        lon: 7.742,
        lat: 46.311,
        importance: 0.07,
        key: "highway".into(),
        value: "residential".into(),
        ..Default::default()
    });
    b_ch.add(&Place {
        osm_type: b'N',
        osm_id: 11,
        kind: Kind::House,
        street: "Marktplatz".into(),
        housenumber: "1".into(),
        postcode: "3945".into(),
        city: "Gampel".into(),
        cc: "ch".into(),
        lon: 7.7421,
        lat: 46.3111,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    b_ch.finish(&dir.join("ch.idx"), "test").unwrap();

    // 2. DE shard has both Marktplatz 1 (high importance) AND 50 high-importance station POIs on
    // "Bahnhofstraße" crowding out the actual numbered "Bahnhofstraße" street past posting #40.
    let mut b_de = Builder::new("de", text::DE);
    b_de.add(&Place {
        osm_type: b'W',
        osm_id: 20,
        kind: Kind::Street,
        names: vec!["Marktplatz".into()],
        postcode: "40213".into(),
        city: "Düsseldorf".into(),
        cc: "de".into(),
        lon: 6.773,
        lat: 51.225,
        importance: 0.28,
        key: "highway".into(),
        value: "pedestrian".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'N',
        osm_id: 21,
        kind: Kind::House,
        street: "Marktplatz".into(),
        housenumber: "1".into(),
        postcode: "40213".into(),
        city: "Düsseldorf".into(),
        cc: "de".into(),
        lon: 6.7731,
        lat: 51.2251,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    for k in 0..55u64 {
        b_de.add(&Place {
            osm_type: b'N',
            osm_id: 100 + k,
            kind: Kind::Poi,
            names: vec![format!("Station {k}")],
            street: "Bahnhofstraße".into(),
            postcode: "10115".into(),
            city: format!("Ort {k}"),
            cc: "de".into(),
            lon: 10.0 + (k as f64) * 0.01,
            lat: 51.0,
            importance: 0.50,
            key: "railway".into(),
            value: "station".into(),
            ..Default::default()
        });
    }
    b_de.add(&Place {
        osm_type: b'W',
        osm_id: 200,
        kind: Kind::Street,
        names: vec!["Bahnhofstraße".into()],
        postcode: "30159".into(),
        city: "Hannover".into(),
        cc: "de".into(),
        lon: 9.740,
        lat: 52.375,
        importance: 0.25,
        key: "highway".into(),
        value: "pedestrian".into(),
        ..Default::default()
    });
    b_de.add(&Place {
        osm_type: b'N',
        osm_id: 201,
        kind: Kind::House,
        street: "Bahnhofstraße".into(),
        housenumber: "10".into(),
        postcode: "30159".into(),
        city: "Hannover".into(),
        cc: "de".into(),
        lon: 9.7401,
        lat: 52.3751,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    b_de.finish(&dir.join("de.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "")).unwrap()
    };

    // Tiny CH neighbourhood in world.idx must not prevent DE Marktplatz 1 from being queried and winning
    let m = ask("marktplatz 1");
    assert_eq!(m["features"][0]["properties"]["countrycode"].as_str(), Some("DE"), "{m}");
    assert_eq!(m["features"][0]["properties"]["city"].as_str(), Some("Düsseldorf"), "{m}");

    // Top-55 railway stations on Bahnhofstraße must not crowd out the actual numbered street
    let b10 = ask("bahnhofstraße 10");
    assert_eq!(b10["features"][0]["properties"]["street"].as_str(), Some("Bahnhofstraße"), "{b10}");
    assert_eq!(b10["features"][0]["properties"]["housenumber"].as_str(), Some("10"), "{b10}");

    // Bare "bahnhofstraße" also finds the actual street, not only POIs sitting on it
    let bare = ask("bahnhofstraße");
    assert_eq!(bare["features"][0]["properties"]["name"].as_str(), Some("Bahnhofstraße"), "{bare}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn issue70_latvian_block_suffix_and_danish_street_abbreviations() {
    let dir = temp_dir("issue70_lv_dk");

    // 1. Latvian korpuss house numbers ("11 k-56", "8 k-34" vs "8 k-3") must not be hijacked by "Circle K"
    // or a shorter block number.
    let mut b_lv = Builder::new("lv", text::LV);
    b_lv.add(&Place {
        osm_type: b'W',
        osm_id: 1,
        kind: Kind::Street,
        names: vec!["Valmieras iela".into()],
        postcode: "LV-4729".into(),
        city: "Smiltene".into(),
        cc: "lv".into(),
        lon: 25.903,
        lat: 57.424,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        ..Default::default()
    });
    b_lv.add(&Place {
        osm_type: b'N',
        osm_id: 2,
        kind: Kind::House,
        street: "Valmieras iela".into(),
        housenumber: "11 k-56".into(),
        postcode: "LV-4729".into(),
        city: "Smiltene".into(),
        cc: "lv".into(),
        lon: 25.9031,
        lat: 57.4241,
        key: "place".into(),
        value: "house".into(),
        ..Default::default()
    });
    b_lv.add(&Place {
        osm_type: b'N',
        osm_id: 3,
        kind: Kind::Poi,
        names: vec!["Circle K".into()],
        street: "Dārza iela".into(),
        housenumber: "36".into(),
        postcode: "LV-4729".into(),
        city: "Smiltene".into(),
        cc: "lv".into(),
        lon: 25.915,
        lat: 57.420,
        importance: 0.05,
        key: "shop".into(),
        value: "convenience".into(),
        ..Default::default()
    });
    b_lv.add(&Place {
        osm_type: b'W',
        osm_id: 4,
        kind: Kind::Street,
        names: vec!["Gardenes iela".into()],
        postcode: "LV-1002".into(),
        city: "Rīga".into(),
        cc: "lv".into(),
        lon: 24.075,
        lat: 56.938,
        importance: 0.06,
        key: "highway".into(),
        value: "residential".into(),
        ..Default::default()
    });
    for (oid, hnr, lon) in [(5, "8 k-3", 24.074), (6, "8 k-34", 24.076)] {
        b_lv.add(&Place {
            osm_type: b'N',
            osm_id: oid,
            kind: Kind::House,
            street: "Gardenes iela".into(),
            housenumber: hnr.into(),
            postcode: "LV-1002".into(),
            city: "Rīga".into(),
            cc: "lv".into(),
            lon,
            lat: 56.938,
            key: "place".into(),
            value: "house".into(),
            ..Default::default()
        });
    }
    b_lv.finish(&dir.join("lv.idx"), "test").unwrap();

    // 2. Danish street prefix abbreviations ("Gl.", "Hf.", "Sct.", "Dr.", "Chr.") expand at query time
    // without rebuilding existing shards.
    let mut b_dk = Builder::new("dk", text::DA);
    for (oid, name, hnr, pc, city, lon, lat) in [
        (10, "Gammel Skivevej", "2A", "8800", "Viborg", 9.402, 56.453),
        (11, "Skivevej", "2A", "8800", "Viborg", 9.380, 56.470),
        (12, "Haveforeningen Sano", "94", "2770", "Kastrup", 12.631, 55.631),
        (13, "Hf. Vestgrænsen", "94", "2770", "Kastrup", 12.590, 55.620),
        (14, "Gammel Rådhusvej", "19", "2750", "Ballerup", 12.362, 55.731),
        (15, "Gl Østerhøjvej", "19", "2750", "Ballerup", 12.340, 55.740),
        (16, "Sankt Hans Gade", "5", "2200", "København", 12.561, 55.691),
        (17, "Dronningens Tværgade", "7", "1302", "København", 12.585, 55.684),
        (18, "Doktor Holsts Vej", "12", "8230", "Åbyhøj", 10.155, 56.161),
    ] {
        b_dk.add(&Place {
            osm_type: b'W',
            osm_id: oid,
            kind: Kind::Street,
            names: vec![name.into()],
            postcode: pc.into(),
            city: city.into(),
            cc: "dk".into(),
            lon,
            lat,
            importance: 0.06,
            key: "highway".into(),
            value: "residential".into(),
            ..Default::default()
        });
        b_dk.add(&Place {
            osm_type: b'N',
            osm_id: oid + 100,
            kind: Kind::House,
            street: name.into(),
            housenumber: hnr.into(),
            postcode: pc.into(),
            city: city.into(),
            cc: "dk".into(),
            lon: lon + 0.0001,
            lat,
            key: "place".into(),
            value: "house".into(),
            ..Default::default()
        });
    }
    b_dk.finish(&dir.join("dk.idx"), "test").unwrap();

    let w = World::open(&dir).unwrap();
    let ask = |q: &str| -> serde_json::Value {
        let hits = w.search(&Query { q: q.into(), limit: 3, typos: true, ..Default::default() });
        serde_json::from_str(&w.photon_json(&hits, "")).unwrap()
    };

    // Gap 1: LV block suffixes across spellings
    for q in
        ["Valmieras iela 11 k-56, LV-4729 Smiltene", "LV-4729 Smiltene, Valmieras iela 11 k-56", "Valmieras iela 11 k 56, LV-4729 Smiltene"]
    {
        let v = ask(q);
        assert_eq!(v["features"][0]["properties"]["street"].as_str(), Some("Valmieras iela"), "{q} -> {v}");
        assert_eq!(v["features"][0]["properties"]["housenumber"].as_str(), Some("11 k-56"), "{q} -> {v}");
    }
    let g34 = ask("Gardenes iela 8 k-34, LV-1002 Rīga");
    assert_eq!(g34["features"][0]["properties"]["housenumber"].as_str(), Some("8 k-34"), "{g34}");
    let g3 = ask("Gardenes iela 8 k-3, LV-1002 Rīga");
    assert_eq!(g3["features"][0]["properties"]["housenumber"].as_str(), Some("8 k-3"), "{g3}");

    // Ensure 4-digit country-prefixed postcodes after a house number are never eaten as block suffixes
    let parsed_at = text::parse_for("Hauptstraße 12 A-1010 Wien", text::PostcodeMode::Default);
    assert_eq!(parsed_at.nums, vec![("12".into(), 2), ("1010".into(), 4)]);

    // Gap 2: DK street prefix abbreviations
    let d1 = ask("Gl. Skivevej 2A, 8800 Viborg");
    assert_eq!(d1["features"][0]["properties"]["street"].as_str(), Some("Gammel Skivevej"), "{d1}");
    assert_eq!(d1["features"][0]["properties"]["housenumber"].as_str(), Some("2A"), "{d1}");

    let d2 = ask("Hf. Sano 94, 2770 Kastrup");
    assert_eq!(d2["features"][0]["properties"]["street"].as_str(), Some("Haveforeningen Sano"), "{d2}");
    assert_eq!(d2["features"][0]["properties"]["housenumber"].as_str(), Some("94"), "{d2}");

    let d3 = ask("Gl Rådhusvej 19, 2750 Ballerup");
    assert_eq!(d3["features"][0]["properties"]["street"].as_str(), Some("Gammel Rådhusvej"), "{d3}");

    let d4 = ask("Sct. Hans Gade 5, 2200 København");
    assert_eq!(d4["features"][0]["properties"]["street"].as_str(), Some("Sankt Hans Gade"), "{d4}");

    let d5 = ask("Dr. Tværgade 7, 1302 København");
    assert_eq!(d5["features"][0]["properties"]["street"].as_str(), Some("Dronningens Tværgade"), "{d5}");

    let d6 = ask("Dr. Holsts Vej 12, 8230 Åbyhøj");
    assert_eq!(d6["features"][0]["properties"]["street"].as_str(), Some("Doktor Holsts Vej"), "{d6}");

    // Literal abbreviated OSM streets still match cleanly too
    let d7 = ask("Hf. Vestgrænsen 94, 2770 Kastrup");
    assert_eq!(d7["features"][0]["properties"]["street"].as_str(), Some("Hf. Vestgrænsen"), "{d7}");
    let d8 = ask("Gl Østerhøjvej 19, 2750 Ballerup");
    assert_eq!(d8["features"][0]["properties"]["street"].as_str(), Some("Gl Østerhøjvej"), "{d8}");

    let _ = std::fs::remove_dir_all(&dir);
}
