#!/usr/bin/env python3
"""Draw a set of benchmark questions for one country from a Photon JSON dump, with a seed.

  python3 -I bench/make_queries.py --dump photon-dump-germany.jsonl.zst --cc de --seed 8 --n 110 > bench/queries/de-drawn-8.json
  zstd -dc photon-dump-germany.jsonl.zst | python3 -I bench/make_queries.py --cc de --seed 8 --n 110 > ...   (one pass, see below)

Several countries and seeds in one pass over a dump (one set per seed, each question with its country):

  python3 -I bench/make_queries.py --dump planet.jsonl.zst --grep --cc us,fr,it --seed 8 --n 10 --out-dir bench/queries

Every question comes from an object in the data both engines index, so the set measures whether an engine finds
what it has, typed the way people type. It does not measure coverage. The questions are drawn at random, never
chosen: nobody picks what an engine is good at. The seed and the dump's date are written into the set.

Groups (`g`) and their subgroups (`sub`):

- `address`: street and house number with the town, in the country's order (number first where people write it
  so; in Japan the native block form, `大口町上小口一丁目3-54`, without spaces), drawn in one of several forms:
  as written, without the comma, in lower case, the town first, with the postcode, the district in place of the
  town (`sub`: the form).
- `street` (with its town, no position), `street on map` (the name with the map near it), `object`, `object on
  map`, `place`, `half typed`.
- `typo`: one typo in a name of six letters or more, of one kind each (`sub`): a neighbouring key, a missing
  letter, a doubled letter, a swapped pair, a wrong first letter. `ß` is never touched. In Japanese a missing
  character or a wrong kana; kanji are never swapped.
- `without accents` (`sub`: `marks`; in Japan also `halfwidth`, katakana typed half-width, and `fullwidth`, Latin
  letters and digits typed full-width).
- `kind on map`: a word for a kind of object from Nominatim's special phrases (`kinds/kinds.json`, not from
  Ortolan's tables), with the map on one; any object of that kind within 5 km of the centre counts.
- `kind in town`: the same word and a town (`Apotheke Mödling`); any object of that kind in that town counts.
- `route number`: a road whose name carries its number (`A23`, `B1`, `国道266号`), with its town.
- `other language`: a town asked by its name in another language (`name:de`, `name:en`, `name:fr`, `name:it`,
  `name:es`) where that name differs from the local one.
- `latin letters`: a name in a non-Latin script asked in Latin letters (`name:en`, `-Latn`).

Ambiguity: with `--dump` the dump is read twice. The first pass draws, the second collects every other object
that the same question text describes (the same street in the same town, the same name in the same town, the same
address, the same place name in the same state); any of them counts (`alts`). A name that appears three times or
more in the sample of objects is a chain and is dropped from `object` and `latin letters`: no engine can tell
which one is meant. Read from stdin, a set has no `alts`.
"""
import argparse, json, os, random, re, subprocess, sys, unicodedata

NUMBER_FIRST = {"us", "gb", "ca", "au", "nz", "ie", "fr", "lu", "in", "za"}
COMMA_NUMBER = {"it", "es", "pt", "br", "mx", "ar", "cl", "co"}
POI_KEYS = {"amenity", "shop", "tourism", "leisure", "historic"}
KIND_LANG = {"at": "de", "de": "de", "ch": "de", "li": "de", "gb": "en", "us": "en", "ie": "en", "au": "en", "nz": "en", "za": "en",
             "in": "en", "ca": "en", "fr": "fr", "be": "fr", "lu": "fr", "it": "it", "es": "es", "mx": "es", "ar": "es", "nl": "nl",
             "pl": "pl", "se": "sv", "pt": "pt", "br": "pt", "cz": "cs", "jp": "ja"}
OTHER_LANGS = ("de", "en", "fr", "it", "es")
FORMS = ("written", "no comma", "lower case", "town first", "postcode", "district")
TYPOS = ("key", "drop", "double", "swap", "first")
HERE = os.path.dirname(os.path.abspath(__file__))

# neighbouring keys of a QWERTY/QWERTZ keyboard (y and z are neighbours of the keys around both places)
NEIGH = {"q": "wa", "w": "qeas", "e": "wrsd", "r": "etdf", "t": "ryfg", "y": "tughz", "u": "yihj", "i": "uojk", "o": "ipkl",
         "p": "ol", "a": "qwszy", "s": "awedxz", "d": "serfcx", "f": "drtgvc", "g": "ftyhbv", "h": "gyujnb", "j": "huikmn",
         "k": "jiolm", "l": "kop", "z": "asxty", "x": "zsdc", "c": "xdfv", "v": "cfgb", "b": "vghn", "n": "bhjm", "m": "njk"}

KANA = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをん"
HALF = {}
for full, half in zip("アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲンァィゥェォャュョッー",
                      "ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜｦﾝｧｨｩｪｫｬｭｮｯｰ"):
    HALF[full] = half


def plain(text, german):
    """The name as typed on a keyboard without its accents: ä as ae in German, é as e, ß as ss."""
    if german:
        for a, b in (("ä", "ae"), ("ö", "oe"), ("ü", "ue"), ("Ä", "Ae"), ("Ö", "Oe"), ("Ü", "Ue")):
            text = text.replace(a, b)
    text = text.replace("ß", "ss")
    return "".join(c for c in unicodedata.normalize("NFD", text) if unicodedata.category(c) != "Mn")


def halfwidth(text):
    """Katakana as half-width forms, voiced marks as their own character."""
    out = []
    for c in unicodedata.normalize("NFD", text):
        if c == "゙":
            out.append("ﾞ")
        elif c == "゚":
            out.append("ﾟ")
        else:
            out.append(HALF.get(c, c))
    return "".join(out)


def fullwidth(text):
    return "".join(chr(ord(c) + 0xFEE0) if c.isascii() and c.isalnum() else c for c in text)


def latin(s):
    return all(ord(c) < 0x250 or not c.isalpha() for c in s)


def cjk(s):
    return any(0x3040 <= ord(c) <= 0x30FF or 0x4E00 <= ord(c) <= 0x9FFF for c in s)


def fold(t):
    return " ".join("".join(c for c in unicodedata.normalize("NFD", str(t).lower()) if unicodedata.category(c) != "Mn").split())


def typo(rng, text, kind):
    """One typo of the given kind in a word of six letters or more; None when the name has no such word."""
    words = text.split(" ")
    if cjk(text):
        # Japanese: a missing character, or a kana replaced by another; kanji are never swapped
        idx = [i for i, c in enumerate(text) if not c.isspace()]
        if len(idx) < 4:
            return None
        if kind in ("drop", "double", "swap", "first"):
            k = rng.choice(idx[1:])
            out = text[:k] + text[k + 1:]
        else:
            ks = [i for i in idx if text[i] in KANA or unicodedata.normalize("NFKC", text[i]) in KANA
                  or (0x30A1 <= ord(text[i]) <= 0x30F6)]
            if not ks:
                return None
            k = rng.choice(ks)
            c = text[k]
            base = chr(ord(c) - 0x60) if 0x30A1 <= ord(c) <= 0x30F6 else c
            if base not in KANA:
                return None
            j = KANA.index(base)
            new = KANA[(j + rng.choice((-1, 1))) % len(KANA)]
            if c != base:
                new = chr(ord(new) + 0x60)
            out = text[:k] + new + text[k + 1:]
        return out if out != text else None
    idx = [i for i, w in enumerate(words) if len(w) >= 6 and w.isalpha()]
    if not idx:
        return None
    i = rng.choice(idx)
    w = list(words[i])
    k = rng.randrange(1, len(w) - 1)
    if "ß" in (w[k], w[k - 1], w[min(len(w) - 1, k + 1)]):
        return None
    if kind == "swap":
        if w[k] == w[k + 1]:
            return None
        w[k], w[k + 1] = w[k + 1], w[k]
    elif kind == "drop":
        del w[k]
    elif kind == "double":
        w.insert(k, w[k])
    elif kind in ("key", "first"):
        k = 0 if kind == "first" else k
        c = w[k].lower()
        if c not in NEIGH or not NEIGH[c]:
            return None
        n = rng.choice(NEIGH[c])
        w[k] = n.upper() if w[k].isupper() else n
    words[i] = "".join(w)
    out = " ".join(words)
    return out if out != text else None


ROUTE = re.compile(r"^(?:[A-Z]{1,3}[- ]?\d{1,4}[a-z]?|国道\d+号|県道\d+号.*|US[- ]\d+|I[- ]\d+|SS\s?\d+|SP\s?\d+|E\s?\d+|[A-Z]{1,2}\d{1,4}\s.*)$")


def address_q(rng, x, cc):
    """The address in the country's order, in one of several forms; (question, form)."""
    st, hn, city = x["street"], x["hn"], x["city"]
    if cc == "jp":
        area = x["area"]
        form = rng.choice(("written", "with prefecture", "fullwidth", "ban go"))
        if form == "with prefecture":
            return f"{x['state']}{x.get('county', '')}{city}{area}{st}-{hn}", form
        if form == "fullwidth":
            return fullwidth(f"{city}{area}{st}-{hn}"), form
        if form == "ban go":
            return f"{city}{area}{st}番{hn}号", form
        return f"{city}{area}{st}-{hn}", form
    if cc in NUMBER_FIRST:
        base, first = f"{hn} {st}", f"{hn} {st}"
    elif cc in COMMA_NUMBER:
        base, first = f"{st}, {hn}", f"{st} {hn}"
    else:
        base, first = f"{st} {hn}", f"{st} {hn}"
    forms = [f for f in FORMS if (f != "postcode" or x.get("postcode")) and (f != "district" or x.get("district"))]
    form = rng.choice(forms)
    if form == "no comma":
        return f"{first} {city}", form
    if form == "lower case":
        return f"{base}, {city}".lower(), form
    if form == "town first":
        return f"{city}, {first}", form
    if form == "postcode":
        return f"{base}, {x['postcode']} {city}", form
    if form == "district":
        return f"{base}, {x['district']}", form
    return f"{base}, {city}", form


def draw(pools, rng, cc, n, kinds):
    """The questions of one country from its pools, in the order the pools were filled."""
    out = []
    pick = lambda pool: rng.sample(pool, min(n, len(pool)))
    nearby = lambda pt: [round(pt[0] + rng.uniform(-0.02, 0.02), 4), round(pt[1] + rng.uniform(-0.015, 0.015), 4)]
    # chains: a name three times or more in the sample
    count = {}
    for x in pools["poi"]:
        count[fold(x["name"])] = count.get(fold(x["name"]), 0) + 1
    chain = lambda name: count.get(fold(name), 0) >= 3
    for x in pick(pools["address"]):
        q, form = address_q(rng, x, cc)
        nums = [x["hn"]] + ([f"{x['street']}-{x['hn']}"] if cc == "jp" else [])
        out.append({"g": "address", "sub": form, "q": q, "near": x["pt"] + [0.3], "number": nums,
                    "key": ["address", fold(x["street"]), fold(x["hn"]), fold(x["city"])]})
    streets = pick(pools["street"]) + pick(pools["street"])
    for x in streets[:n]:
        out.append({"g": "street", "q": f"{x['name']}, {x['city']}", "near": x["pt"] + [5], "want": [x["name"]],
                    "key": ["street", fold(x["name"]), fold(x["city"])]})
    for x in streets[n:]:
        out.append({"g": "street on map", "q": x["name"], "at": nearby(x["pt"]), "near": x["pt"] + [5], "want": [x["name"]],
                    "key": ["street", fold(x["name"]), fold(x["city"])]})
    pois = [x for x in pools["poi"] if not chain(x["name"])]
    both = rng.sample(pois, min(n, len(pois))) + rng.sample(pois, min(n, len(pois)))
    for x in both[:n]:
        out.append({"g": "object", "q": f"{x['name']} {x['city']}", "near": x["pt"] + [0.5], "key": ["poi", fold(x["name"]), fold(x["city"])]})
    for x in both[n:]:
        out.append({"g": "object on map", "q": x["name"], "at": nearby(x["pt"]), "near": x["pt"] + [0.5], "key": ["poi", fold(x["name"]), fold(x["city"])]})
    for x in pick(pools["place"]):
        q = x["name"] if x["value"] != "village" or not x["state"] else f"{x['name']}, {x['state']}"
        out.append({"g": "place", "q": q, "near": x["pt"] + [15], "want": [x["name"]],
                    "key": ["place", fold(x["name"]), fold(x["state"]) if x["value"] == "village" else ""]})
    for x in pick(pools["street"]) + pick(pools["poi"]):
        k = len(x["name"])
        cut = max(4, int(k * rng.uniform(0.55, 0.8)))
        if cut < k:
            out.append({"g": "half typed", "q": x["name"][:cut].rstrip(), "at": nearby(x["pt"]), "near": x["pt"] + [5]})
    made = 0
    for x in pick(pools["street"]) + pick(pools["poi"]) + pick(pools["street"]) + pick(pools["poi"]):
        if made >= 2 * n:
            break
        kind = TYPOS[made % len(TYPOS)]
        t = typo(rng, x["name"], kind)
        if t:
            sub = kind if not cjk(x["name"]) else ("kana" if kind == "key" else "drop")
            out.append({"g": "typo", "sub": sub, "q": f"{t} {x['city']}", "near": x["pt"] + [5]})
            made += 1
    german = KIND_LANG.get(cc) == "de"
    bare = [x for x in pools["street"] + pools["poi"] if plain(x["name"], german) != x["name"]]
    for x in pick(bare):
        out.append({"g": "without accents", "sub": "marks", "q": f"{plain(x['name'], german)} {plain(x['city'], german)}", "near": x["pt"] + [5]})
    if cc == "jp":
        kata = [x for x in pools["street"] + pools["poi"] if halfwidth(x["name"]) != x["name"]]
        for x in rng.sample(kata, min(n // 2, len(kata))):
            out.append({"g": "without accents", "sub": "halfwidth", "q": f"{halfwidth(x['name'])} {x['city']}", "near": x["pt"] + [5]})
        wide = [x for x in pools["street"] + pools["poi"] if fullwidth(x["name"]) != x["name"]]
        for x in rng.sample(wide, min(n // 2, len(wide))):
            out.append({"g": "without accents", "sub": "fullwidth", "q": f"{fullwidth(x['name'])} {x['city']}", "near": x["pt"] + [5]})
    if kinds:
        for x in pick(pools["kind"]):
            at = nearby(x["pt"])
            # (any object of that kind within five kilometres of the centre of the map counts)
            out.append({"g": "kind on map", "q": x["word"], "at": at, "near": at + [5], "kind": [x["value"]]})
        for x in pick([k for k in pools["kind"] if k["city"]]):
            out.append({"g": "kind in town", "q": f"{x['word']} {x['city']}", "kind": [x["value"]], "want": [x["city"]]})
    for x in pick(pools["route"]):
        out.append({"g": "route number", "q": f"{x['name']}, {x['city']}", "near": x["pt"] + [5], "want": [x["name"]],
                    "key": ["street", fold(x["name"]), fold(x["city"])]})
    for x in pick(pools["other"]):
        out.append({"g": "other language", "sub": x["lang"], "q": x["q"], "near": x["pt"] + [15], "local": x["local"]})
    tr = [x for x in pools["translit"] if not chain(x["local"])]
    for x in rng.sample(tr, min(n, len(tr))):
        out.append({"g": "latin letters", "q": x["q"], "near": x["near"], "local": x["local"]})
    return out


def kind_words(cc, kinds):
    """word for each kind value in the country's language; a word that names two kinds is left out."""
    lang = KIND_LANG.get(cc)
    if not kinds or lang not in kinds["words"]:
        return {}
    got = kinds["words"][lang]
    by_word = {}
    for kv, w in got.items():
        by_word.setdefault(w.lower(), []).append(kv)
    return {kv.split("=")[1]: w for kv, w in got.items() if len(by_word[w.lower()]) == 1}


def fill(pools, content, cc, kinds):
    """Puts the places of one line of the dump into the pools of their country."""
    for p in content if isinstance(content, list) else [content]:
        if p.get("country_code") not in cc or not p.get("centroid"):
            continue
        c = p["country_code"]
        pool = pools[c]
        ad = p.get("address", {})
        names = p.get("name", {})
        name, city = names.get("name", ""), ad.get("city", "")
        if not isinstance(city, str) or "\t" in name:
            continue
        pt = [round(p["centroid"][0], 6), round(p["centroid"][1], 6)]
        key, value, kind = p.get("osm_key"), p.get("osm_value"), p.get("address_type")
        street, hn = ad.get("street"), p.get("housenumber")
        if hn and isinstance(street, str) and city and len(hn) <= 8:
            district = ad.get("district") or ad.get("suburb") or ad.get("city_district")
            x = {"street": street, "hn": hn, "city": city, "pt": pt, "postcode": p.get("postcode", "") if isinstance(p.get("postcode"), str) else "",
                 "district": district if isinstance(district, str) and district != city else ""}
            if c == "jp":
                # the native block form needs the area the block lies in
                area = ad.get("neighbourhood") or ad.get("quarter")
                if street.isdigit() and isinstance(area, str) and not area.isdigit() and not re.fullmatch(r"[0-9０-９一二三四五六七八九十]+丁目", area):
                    x.update(area=area, state=ad.get("state", ""), county=ad.get("county", "") if isinstance(ad.get("county"), str) else "")
                    pool["address"].append(x)
            else:
                pool["address"].append(x)
        k = kinds[c]
        if value in k and key in ("amenity", "shop", "tourism", "leisure"):
            pool["kind"].append({"word": k[value], "value": value, "pt": pt, "city": city})
        # (a name of four letters or more; in Chinese and Japanese two characters are a name)
        if not name or len(name) < (2 if cjk(name) else 4):
            continue
        if key == "highway" and kind == "street" and city:
            if ROUTE.match(name):
                pool["route"].append({"name": name, "city": city, "pt": pt})
            else:
                pool["street"].append({"name": name, "city": city, "pt": pt})
        elif key in POI_KEYS and city and len(name) >= (3 if cjk(name) else 6):
            pool["poi"].append({"name": name, "city": city, "pt": pt})
        elif key == "place" and value in ("city", "town", "village"):
            pool["place"].append({"name": name, "value": value, "state": ad.get("state", ""), "pt": pt})
            if value in ("city", "town"):
                for lang in OTHER_LANGS:
                    alt = names.get(f"name:{lang}")
                    if alt and latin(alt) and fold(alt) != fold(name) and len(alt) >= 4:
                        pool["other"].append({"q": alt, "lang": lang, "pt": pt, "local": name})
                        break
        if not latin(name):
            alt = names.get("name:en") or next((v for k2, v in names.items() if k2.endswith("-Latn") or k2.endswith("_rm")), None)
            if alt and latin(alt) and len(alt) >= 4 and (key == "place" or key in POI_KEYS or key == "railway"):
                pool["translit"].append({"q": alt, "near": pt + [15 if key == "place" else 1.0], "at": None, "local": name})


def lines(a):
    """The dump's lines: from stdin, or from the file (zstd-compressed or not), filtered by country with grep."""
    if not a.dump:
        yield from sys.stdin
        return
    zstd_proc = None
    src_file = None
    grep_proc = None
    try:
        if a.dump.endswith(".zst"):
            zstd_proc = subprocess.Popen(
                ["zstd", "-dc", "--", a.dump],
                stdout=subprocess.PIPE,
                **({} if a.grep else {"text": True, "encoding": "utf-8", "errors": "replace"}),
            )
            if not a.grep:
                yield from zstd_proc.stdout
                return
            grep_stdin = zstd_proc.stdout
        else:
            if not a.grep:
                with open(a.dump, "r", encoding="utf-8", errors="replace") as f:
                    yield from f
                return
            src_file = open(a.dump, "rb")
            grep_stdin = src_file

        ccs = [re.sub(r"([.^$*+?{}\[\]\\|()])", r"\\\1", c.strip()) for c in a.cc.split(",") if c.strip()]
        pat = f'"country_code":"({"|".join(ccs)})"|NominatimDumpFile'
        env = os.environ.copy()
        env["LC_ALL"] = "C"
        grep_proc = subprocess.Popen(
            ["grep", "-E", "--", pat],
            stdin=grep_stdin,
            stdout=subprocess.PIPE,
            env=env,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        if zstd_proc is not None and zstd_proc.stdout is not None:
            zstd_proc.stdout.close()
        if src_file is not None:
            src_file.close()
            src_file = None
        yield from grep_proc.stdout
    finally:
        if grep_proc is not None:
            if grep_proc.stdout is not None:
                grep_proc.stdout.close()
            grep_proc.wait()
        if zstd_proc is not None:
            if zstd_proc.stdout is not None:
                zstd_proc.stdout.close()
            zstd_proc.wait()
        if src_file is not None:
            src_file.close()

NAME_RE = re.compile(r'"name":\{"name":"((?:[^"\\]|\\.)*)"')
HN_RE = re.compile(r'"housenumber":"((?:[^"\\]|\\.)*)"')


def alternatives(a, runs):
    """Second pass: every object the same question text describes, by the drawn questions' keys."""
    want = {}
    names, hns = set(), set()
    for _, _, sets in runs:
        for q in sets:
            if "key" in q:
                want.setdefault(tuple(q["key"][:1] + [q.get("cc")] + q["key"][1:]), []).append(q)
                if q["key"][0] == "address":
                    hns.add(q["key"][2])
                else:
                    names.add(q["key"][1])
    for line in lines(a):
        if '"Place"' not in line[:20]:
            continue
        m = NAME_RE.search(line)
        h = HN_RE.search(line)
        try:
            hit = (m and fold(json.loads('"' + m.group(1) + '"')) in names) or (h and fold(h.group(1)) in hns)
        except ValueError:
            hit = True
        if not hit:
            continue
        try:
            content = json.loads(line)["content"]
        except ValueError:
            continue
        for p in content if isinstance(content, list) else [content]:
            if not p.get("centroid"):
                continue
            c = p.get("country_code")
            ad = p.get("address", {})
            name = fold(p.get("name", {}).get("name", ""))
            city = fold(ad.get("city", "")) if isinstance(ad.get("city"), str) else ""
            pt = [round(p["centroid"][0], 6), round(p["centroid"][1], 6)]
            keys = []
            if p.get("housenumber") and isinstance(ad.get("street"), str):
                keys.append(("address", c, fold(ad["street"]), fold(p["housenumber"]), city))
            if name:
                keys += [("street", c, name, city), ("poi", c, name, city), ("place", c, name, ""), ("place", c, name, fold(ad.get("state", "")))]
            for k in keys:
                for q in want.get(k, []):
                    if pt != q["near"][:2] and pt not in q.setdefault("alts", []):
                        q["alts"].append(pt)
    for _, _, sets in runs:
        for q in sets:
            if len(q.get("alts", [])) > 50:
                q["alts"] = q["alts"][:50]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cc", required=True, help="a country, or several separated by commas (with --out-dir)")
    ap.add_argument("--seed", default="1", help="a seed, or several separated by commas (with --out-dir)")
    ap.add_argument("--n", type=int, default=100)
    ap.add_argument("--keep", type=float, default=0.02, help="share of the dump's lines looked at")
    ap.add_argument("--name", default="mixed", help="with --out-dir: the sets are <name>-drawn-<seed>.json")
    ap.add_argument("--out-dir", help="one pass, several countries and seeds: one set per seed, every question with its country")
    ap.add_argument("--dump", help="the dump (.jsonl or .jsonl.zst): read twice, the second time for ambiguous questions")
    ap.add_argument("--grep", action="store_true", help="keep only the countries' lines with grep before Python reads them")
    ap.add_argument("--kinds", default=os.path.join(HERE, "kinds", "kinds.json"))
    a = ap.parse_args()
    ccs = a.cc.split(",")
    seeds = [int(s) for s in a.seed.split(",")]
    many = len(ccs) > 1 or len(seeds) > 1
    if many and not a.out_dir:
        sys.exit("several countries or seeds need --out-dir")
    kinds_all = json.load(open(a.kinds)) if os.path.exists(a.kinds) else None
    kinds = {cc: kind_words(cc, kinds_all) for cc in ccs}
    # one random stream per seed: which lines it looks at, then which questions it draws
    pools_of = lambda: {cc: {k: [] for k in ("address", "street", "poi", "place", "translit", "kind", "route", "other")} for cc in ccs}
    runs = [(seed, random.Random(seed), pools_of()) for seed in seeds]
    wanted = set(ccs)
    date = ""
    for line in lines(a):
        if '"NominatimDumpFile"' in line[:60]:
            date = json.loads(line)["content"].get("data_timestamp", "")[:10]
            continue
        looked = [r for r in runs if not r[1].random() > a.keep]
        if not looked or '"Place"' not in line[:20]:
            continue
        try:
            content = json.loads(line)["content"]
        except ValueError:
            continue
        for _, _, pools in looked:
            fill(pools, content, wanted, kinds)
    drawn = []
    for seed, rng, pools in runs:
        out = []
        for cc in ccs:
            got = draw(pools[cc], rng, cc, a.n, kinds[cc])
            for q in got:
                q["cc"] = cc
            out.extend(got)
        drawn.append((seed, rng, out))
    if a.dump:
        alternatives(a, drawn)
    for seed, _, out in drawn:
        for q in out:
            q.pop("key", None)
            if not many:
                q.pop("cc", None)
        name = f"{a.name}-drawn-{seed}" if many else f"{ccs[0]}-drawn-{seed}"
        body = {"name": name, "country": ",".join(ccs), "seed": seed, "data": date, "generator": 2,
                "about": "Drawn at random by bench/make_queries.py from OpenStreetMap as Photon's JSON dump exports it. Kind words: "
                         "Nominatim's special phrases (OpenStreetMap wiki, CC BY-SA 2.0).",
                "licence": "ODbL (derived from OpenStreetMap, © OpenStreetMap contributors)", "queries": out}
        if many:
            with open(f"{a.out_dir}/{name}.json", "w") as f:
                json.dump(body, f, ensure_ascii=False, indent=1)
        else:
            json.dump(body, sys.stdout, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
