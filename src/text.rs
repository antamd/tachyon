//! How names and typed text become comparable words.
//!
//! Every name and every query goes through the same steps: lower case, accents off, a few letters written out
//! (ß as ss, æ as ae), anything that is not a letter or a digit becomes a space. Scripts without spaces between
//! words (Chinese, Japanese, Thai, Khmer, Lao, Burmese) are cut into overlapping pairs of characters. On top of
//! that a shard can turn on rules of the languages spoken in its country: abbreviations ("Str." is "Straße",
//! "Street" is "St"), umlauts written out ("oe" as "ö"), and compound street names split before their last part.
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

pub const DE: u64 = 1 << 0;
pub const EN: u64 = 1 << 1;
pub const FR: u64 = 1 << 2;
pub const NL: u64 = 1 << 3;
pub const ES: u64 = 1 << 4;
pub const PT: u64 = 1 << 5;
pub const IT: u64 = 1 << 6;
pub const PL: u64 = 1 << 7;
pub const CS: u64 = 1 << 8;
pub const SK: u64 = 1 << 9;
pub const RU: u64 = 1 << 10;
pub const UK: u64 = 1 << 11;
pub const KK: u64 = 1 << 12;
pub const TR: u64 = 1 << 13;
pub const BG: u64 = 1 << 14;
pub const YU: u64 = 1 << 15;
pub const RO: u64 = 1 << 16;
pub const HU: u64 = 1 << 17;
pub const EL: u64 = 1 << 18;
pub const SV: u64 = 1 << 19;
pub const NO: u64 = 1 << 20;
pub const DA: u64 = 1 << 21;
pub const FI: u64 = 1 << 22;
pub const LT: u64 = 1 << 23;
pub const LV: u64 = 1 << 24;
pub const ET: u64 = 1 << 25;
pub const ID: u64 = 1 << 26;
pub const VI: u64 = 1 << 27;
pub const AR: u64 = 1 << 28;
pub const HE: u64 = 1 << 29;
pub const UZ: u64 = 1 << 30;
pub const AZ: u64 = 1 << 31;
pub const IS: u64 = 1 << 32;
pub const SQ: u64 = 1 << 33;
pub const KA: u64 = 1 << 34;
pub const HY: u64 = 1 << 35;
pub const FA: u64 = 1 << 36;
pub const TH: u64 = 1 << 37;
pub const KO: u64 = 1 << 38;
pub const TL: u64 = 1 << 39;

/// Languages whose built-in rules strictly expand abbreviations to full OSM words (never shortening or
/// altering full words), so they can safely be activated at query time on existing shards built with `langs = 0`.
pub const EXPAND_ONLY_LANGS: u64 = PL
    | CS
    | SK
    | RU
    | UK
    | KK
    | TR
    | BG
    | YU
    | RO
    | HU
    | EL
    | SV
    | NO
    | DA
    | FI
    | LT
    | LV
    | ET
    | ID
    | VI
    | AR
    | HE
    | UZ
    | AZ
    | IS
    | SQ
    | KA
    | HY
    | FA
    | TH
    | KO
    | TL;

/// All built-in language flags combined.
pub const ALL_LANGS: u64 = DE | EN | FR | NL | ES | PT | IT | EXPAND_ONLY_LANGS;

/// The language rules a country's shard turns on.
pub fn country_langs(cc: &str) -> u64 {
    match cc {
        "de" | "at" | "li" => DE,
        "ch" => DE | FR | IT,
        "lu" => DE | FR,
        "be" => NL | FR,
        "nl" | "sr" => NL,
        "fr" | "mc" | "sn" | "ci" | "ml" | "bf" | "ne" | "tg" | "bj" | "cm" | "ga" | "cg" | "cd" | "mg" | "ht" => FR,
        "gb" | "ie" | "us" | "au" | "nz" | "za" | "in" | "sg" | "ng" | "gh" | "ke" | "jm" | "im" | "gg" | "je" => EN,
        "ph" => EN | TL,
        "ca" => EN | FR,
        "es" | "mx" | "ar" | "cl" | "co" | "pe" | "ve" | "ec" | "bo" | "py" | "uy" | "cr" | "pa" | "gt" | "hn" | "ni" | "sv" | "do"
        | "cu" => ES,
        "pt" | "br" | "ao" | "mz" => PT,
        "it" | "sm" | "va" => IT,
        "pl" => PL,
        "cz" => CS,
        "sk" => SK,
        "ru" | "by" | "kg" | "tj" => RU,
        "ua" => UK,
        "kz" => KK | RU,
        "tr" => TR,
        "bg" => BG,
        "rs" | "hr" | "ba" | "me" | "si" | "mk" => YU,
        "ro" | "md" => RO,
        "hu" => HU,
        "gr" => EL,
        "cy" => EL | TR,
        "se" => SV,
        "no" => NO,
        "dk" | "fo" | "gl" => DA,
        "fi" => FI | SV,
        "lt" => LT,
        "lv" => LV,
        "ee" => ET,
        "id" | "my" | "bn" => ID,
        "vn" => VI,
        "sa" | "ae" | "eg" | "ma" | "dz" | "tn" | "jo" | "lb" | "iq" | "kw" | "qa" | "bh" | "om" | "ye" | "sy" | "ly" | "ps" | "sd" => AR,
        "il" => HE | AR,
        "uz" => UZ | RU,
        "az" => AZ,
        "is" => IS,
        "al" | "xk" => SQ,
        "ge" => KA,
        "am" => HY,
        "ir" | "af" => FA,
        "th" => TH,
        "kr" => KO,
        _ => 0,
    }
}

pub fn is_ngram_script(c: char) -> bool {
    matches!(c as u32,
        0x0E00..=0x0EFF      // Thai, Lao
        | 0x1000..=0x109F    // Burmese
        | 0x1780..=0x17FF    // Khmer
        | 0x3040..=0x30FF    // Hiragana, Katakana
        | 0xFF66..=0xFF9F    // Half-width Katakana
        | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F // Han
    )
}

/// Half-width katakana (U+FF66..=U+FF9D) mapped to hiragana (U+FF70 is the long-vowel bar, dropped).
const HALFWIDTH_KANA: [char; 56] = [
    'を', 'ぁ', 'ぃ', 'ぅ', 'ぇ', 'ぉ', 'ゃ', 'ゅ', 'ょ', 'っ', 'ー', 'あ', 'い', 'う', 'え', 'お', 'か', 'き', 'く', 'け', 'こ', 'さ',
    'し', 'す', 'せ', 'そ', 'た', 'ち', 'つ', 'て', 'と', 'な', 'に', 'ぬ', 'ね', 'の', 'は', 'ひ', 'ふ', 'へ', 'ほ', 'ま', 'み', 'む',
    'め', 'も', 'や', 'ゆ', 'よ', 'ら', 'り', 'る', 'れ', 'ろ', 'わ', 'ん',
];

/// Lower case, accents off, anything but letters and digits a space, single spaces.
pub fn fold(t: &str) -> String {
    if t.is_ascii() {
        let mut out = String::with_capacity(t.len());
        let mut prev_space = true;
        for b in t.bytes() {
            if b.is_ascii_alphanumeric() {
                out.push(b.to_ascii_lowercase() as char);
                prev_space = false;
            } else if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        }
        if out.ends_with(' ') {
            out.pop();
        }
        return out;
    }
    let mut out = String::with_capacity(t.len());
    let put = |c: char, out: &mut String| match c {
        'ß' => out.push_str("ss"),
        'æ' => out.push_str("ae"),
        'œ' => out.push_str("oe"),
        'þ' => out.push_str("th"),
        'ø' => out.push('o'),
        'ł' => out.push('l'),
        'đ' | 'ð' => out.push('d'),
        'ı' => out.push('i'),
        'ħ' => out.push('h'),
        'ŧ' => out.push('t'),
        // Arabic and Persian letters written several ways
        'ى' | 'ی' => out.push('ي'),
        'ة' => out.push('ه'),
        'ک' => out.push('ك'),
        'ـ' => {}
        // Greek final sigma
        'ς' => out.push('σ'),
        c if c.is_alphanumeric() => out.push(c),
        // marks that belong to the letter in Indic and South-East Asian scripts (exclude Unicode variation selectors)
        c if c as u32 >= 0x900 && !matches!(c as u32, 0xFE00..=0xFE0F | 0xE0100..=0xE01EF) && is_combining_mark(c) => out.push(c),
        _ => {
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ')
            }
        }
    };
    for c in t.chars().flat_map(char::to_lowercase) {
        // Japanese as typed on any keyboard: full-width letters and digits as plain ones, full- and half-width
        // katakana as hiragana, voiced marks and the long-vowel bar dropped (が as か, タワー and ﾀﾜｰ as たわ)
        if matches!(c as u32, 0xFF9E | 0xFF9F) {
            continue;
        }
        let c = match c as u32 {
            0xFF01..=0xFF5E => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            0x3000 | 0xFF65 => ' ',
            0x30A1..=0x30F6 => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            0xFF66..=0xFF9D => HALFWIDTH_KANA[(c as u32 - 0xFF66) as usize],
            _ => c,
        };
        if c == 'ー' || c == '〒' {
            continue;
        }
        if matches!(c as u32, 0x3041..=0x3096) {
            if let Some(base) = std::iter::once(c).nfd().next() {
                put(base, &mut out);
            }
            continue;
        }
        let c = if c.is_ascii_uppercase() { c.to_ascii_lowercase() } else { c };
        if c.is_ascii() {
            put(c, &mut out);
        } else if (c as u32) < 0x900 {
            // Latin, Greek, Cyrillic, Hebrew, Arabic: decomposed, the accents and vowel points dropped
            for d in std::iter::once(c).nfd() {
                if !is_combining_mark(d) {
                    put(d, &mut out);
                }
            }
        } else {
            put(c, &mut out);
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

// (written, canonical): both sides of a search are rewritten the same way
const ABBR_DE: &[(&str, &str)] = &[
    ("str", "strasse"),
    ("st", "sankt"),
    ("hbf", "hauptbahnhof"),
    ("bhf", "bahnhof"),
    ("pl", "platz"),
    ("dr", "doktor"),
    ("prof", "professor"),
];
const ABBR_EN: &[(&str, &str)] = &[
    ("street", "st"),
    ("saint", "st"),
    ("road", "rd"),
    ("avenue", "ave"),
    ("av", "ave"),
    ("boulevard", "blvd"),
    ("drive", "dr"),
    ("doctor", "dr"),
    ("lane", "ln"),
    ("court", "ct"),
    ("square", "sq"),
    ("highway", "hwy"),
    ("place", "pl"),
    ("mount", "mt"),
    ("station", "stn"),
];
/// English cardinal and intercardinal directional aliases (`n` <-> `north`, `nw` <-> `northwest`, etc.).
/// Expanded at query time rather than folded at index time so existing shards work without rebuilding,
/// `'s` possessives stay separate from `south`, and literal letter streets (`Avenue N`, `E Street`) keep
/// exact priority over `North`/`East`.
pub const DIR_EN: &[(&str, &str)] = &[
    ("n", "north"),
    ("s", "south"),
    ("e", "east"),
    ("w", "west"),
    ("ne", "northeast"),
    ("nw", "northwest"),
    ("se", "southeast"),
    ("sw", "southwest"),
];

pub fn directional_alt(w: &str, langs: u64) -> Option<&'static str> {
    directional_alts(w, langs).first().copied()
}

pub fn directional_alts(w: &str, langs: u64) -> &'static [&'static str] {
    if langs == 0 || w.len() > 14 {
        return &[];
    }
    if langs & EN != 0 && w.len() <= 9 {
        match w {
            "n" => return &["north"],
            "north" => return &["n"],
            "s" => return &["south"],
            "south" => return &["s"],
            "e" => return &["east"],
            "east" => return &["e"],
            "w" => return &["west"],
            "west" => return &["w"],
            "ne" => return &["northeast"],
            "northeast" => return &["ne"],
            "nw" => return &["northwest"],
            "northwest" => return &["nw"],
            "se" => return &["southeast"],
            "southeast" => return &["se"],
            "sw" => return &["southwest"],
            "southwest" => return &["sw"],
            _ => {}
        }
    }
    // Countries where OSM itself mixes abbreviated ("Jl.", "g.") and full ("Jalan", "gatvė") street types:
    // expand bidirectionally at query time so both forms match on existing shards without rebuilding.
    if langs & ID != 0 {
        match w {
            "jl" | "jln" => return &["jalan"],
            "jalan" => return &["jl"],
            "gg" => return &["gang"],
            "gang" => return &["gg"],
            "lrg" => return &["lorong"],
            "lorong" => return &["lrg"],
            _ => {}
        }
    }
    if langs & LT != 0 {
        match w {
            "g" => return &["gatve"],
            "gatve" => return &["g"],
            "pr" => return &["prospektas"],
            "prospektas" => return &["pr"],
            "al" => return &["aleja"],
            "aleja" => return &["al"],
            "pl" => return &["plentas"],
            "plentas" => return &["pl"],
            _ => {}
        }
    }
    // Danish street-name prefix abbreviations (DAWA / OSM / Dansk Sprognævn): expand bidirectionally at
    // query time alongside the literal token so existing shards work without rebuilding (#70).
    if langs & DA != 0 {
        let alts: &'static [&'static str] = match w {
            "gl" | "gml" => &["gammel", "gamle"],
            "gammel" | "gamle" => &["gl"],
            "hf" => &["haveforeningen", "haveforening"],
            "haveforeningen" | "haveforening" => &["hf"],
            "sct" | "skt" => &["sankt"],
            "sankt" => &["skt", "sct"],
            "chr" => &["christian", "christians"],
            "christian" | "christians" => &["chr"],
            "dr" => &["doktor", "dronning", "dronningens"],
            "doktor" | "dronning" | "dronningens" => &["dr"],
            "nr" => &["norre"],
            "norre" => &["nr"],
            "sdr" => &["sonder", "sondre"],
            "sonder" | "sondre" => &["sdr"],
            "kgs" => &["kongens"],
            "kongens" => &["kgs"],
            "ll" => &["lille"],
            "lille" => &["ll"],
            "st" => &["store", "sankt"],
            "store" => &["st"],
            "bgm" | "borgm" => &["borgmester"],
            "borgmester" => &["borgm"],
            "prof" => &["professor"],
            "professor" => &["prof"],
            "kgl" => &["kongelig", "kongelige"],
            "kongelig" | "kongelige" => &["kgl"],
            "kapt" => &["kaptajn"],
            "kaptajn" => &["kapt"],
            "fr" => &["frederik", "frederiks"],
            _ => &[],
        };
        if !alts.is_empty() {
            return alts;
        }
    }
    // French postal/AFNOR NF Z 10-011 street abbreviations that can also appear as ordinary words (e.g.
    // English "all"/"pass"/"lot"/"car" on bilingual CA shards or English-named POIs in FR/BE): expand at
    // query time alongside the literal token so existing shards work without rebuilding and literal words stay intact.
    if langs & FR != 0 && w.len() <= 4 {
        let alts: &'static [&'static str] = match w {
            "r" => &["rue"],
            "che" => &["chemin"],
            "all" => &["allee"],
            "sq" => &["square"],
            "res" => &["residence"],
            "pas" | "pass" => &["passage"],
            "crs" => &["cours"],
            "prom" => &["promenade"],
            "esp" => &["esplanade"],
            "rle" => &["ruelle"],
            "sen" | "sent" => &["sentier"],
            "lot" => &["lotissement"],
            "ham" => &["hameau"],
            "mte" => &["montee"],
            "tra" => &["traverse"],
            "qua" | "quar" => &["quartier"],
            "dom" => &["domaine"],
            "ven" => &["venelle"],
            "fbg" => &["faubourg"],
            "vla" => &["villa"],
            "vge" => &["village"],
            "car" => &["carrefour"],
            _ => &[],
        };
        if !alts.is_empty() {
            return alts;
        }
    }
    // Multilingual shards (CH, LU, BE, CA) where two enabled language tables canonicalize the same abbreviation
    // in opposite directions (e.g. FR "place"->"pl" vs NL "pl"->"plein" / DE "pl"->"platz", EN "boulevard"->"blvd"
    // vs FR "boul"->"bd"): bridge both forms at query time so existing shards match without rebuilding.
    if langs & (DE | FR) == (DE | FR) {
        let alts: &'static [&'static str] = match w {
            "platz" => &["pl"],
            "pl" => &["platz"],
            "sankt" => &["st"],
            "st" => &["sankt"],
            "doktor" => &["dr"],
            "dr" => &["doktor"],
            _ => &[],
        };
        if !alts.is_empty() {
            return alts;
        }
    }
    if langs & (NL | FR) == (NL | FR) {
        let alts: &'static [&'static str] = match w {
            "plein" => &["pl"],
            "pl" => &["plein"],
            "sint" => &["st"],
            "st" => &["sint"],
            "dokter" => &["dr"],
            "dr" => &["dokter"],
            _ => &[],
        };
        if !alts.is_empty() {
            return alts;
        }
    }
    if langs & (EN | FR) == (EN | FR) {
        match w {
            "blvd" => return &["bd"],
            "bd" => return &["blvd"],
            _ => {}
        }
    }
    &[]
}
const ABBR_FR: &[(&str, &str)] = &[
    ("avenue", "av"),
    ("boulevard", "bd"),
    ("boul", "bd"),
    ("saint", "st"),
    ("sainte", "ste"),
    ("place", "pl"),
    ("docteur", "dr"),
    ("general", "gal"),
    // Expanded to full OSM form so existing shards work without rebuilding
    ("fg", "faubourg"),
    ("imp", "impasse"),
    ("ch", "chemin"),
    ("rte", "route"),
];
const ABBR_NL: &[(&str, &str)] = &[
    ("str", "straat"),
    ("st", "sint"),
    ("dr", "dokter"),
    // Expanded to full OSM form so existing shards work without rebuilding
    ("ln", "laan"),
    ("pl", "plein"),
    ("gr", "gracht"),
    ("wg", "weg"),
    ("kd", "kade"),
];
const ABBR_ES: &[(&str, &str)] = &[
    ("avenida", "av"),
    ("avda", "av"),
    ("doctor", "dr"),
    ("santa", "sta"),
    // Expanded to full OSM form so existing v3 shards work without rebuilding
    ("cl", "calle"),
    ("cra", "carrera"),
    ("crr", "carrera"),
    ("pza", "plaza"),
    ("plz", "plaza"),
    ("pje", "pasaje"),
    ("psje", "pasaje"),
    ("cam", "camino"),
    ("rbla", "rambla"),
    ("glta", "glorieta"),
    ("ctra", "carretera"),
    ("diag", "diagonal"),
    ("dg", "diagonal"),
    ("transv", "transversal"),
    ("tv", "transversal"),
    ("mz", "manzana"),
    ("urb", "urbanizacion"),
    ("gral", "general"),
    ("pdte", "presidente"),
];
const ABBR_PT: &[(&str, &str)] = &[
    ("avenida", "av"),
    ("doutor", "dr"),
    ("rua", "r"),
    ("santa", "sta"),
    ("tv", "travessa"),
    ("trav", "travessa"),
    ("estr", "estrada"),
    ("al", "alameda"),
    ("pc", "praca"),
    ("pca", "praca"),
    ("lgo", "largo"),
    ("rod", "rodovia"),
];
const ABBR_IT: &[(&str, &str)] = &[
    ("piazza", "pza"),
    ("pzz", "pza"),
    ("santa", "sta"),
    ("dottor", "dr"),
    ("vle", "viale"),
    ("cso", "corso"),
    ("lgo", "largo"),
    ("ple", "piazzale"),
    ("vic", "vicolo"),
    ("str", "strada"),
];
// Expanded strictly to full folded OSM forms so existing shards with `langs = 0` work without rebuilding (#45).
const ABBR_PL: &[(&str, &str)] = &[
    ("ul", "ulica"),
    ("al", "aleja"),
    ("pl", "plac"),
    ("os", "osiedle"),
    ("bulw", "bulwar"),
    ("skw", "skwer"),
    ("wyb", "wybrzeze"),
    ("gen", "generala"),
    ("ks", "ksiedza"),
    ("sw", "swietego"),
];
const ABBR_CS: &[(&str, &str)] = &[("ul", "ulice"), ("nam", "namesti"), ("tr", "trida"), ("nabr", "nabrezi"), ("sidl", "sidliste")];
const ABBR_SK: &[(&str, &str)] = &[("ul", "ulica"), ("nam", "namestie"), ("tr", "trieda"), ("nabr", "nabrezie"), ("sidl", "sidlisko")];
const ABBR_RU: &[(&str, &str)] = &[
    ("ул", "улица"),
    ("пер", "переулок"),
    ("пр", "проспект"),
    ("просп", "проспект"),
    ("прт", "проспект"),
    ("наб", "набережная"),
    ("бул", "бульвар"),
    ("бр", "бульвар"),
    ("пл", "площадь"),
    ("ш", "шоссе"),
    ("шос", "шоссе"),
    ("туп", "тупик"),
    ("прд", "проезд"),
    ("прзд", "проезд"),
    ("ал", "аллея"),
    ("кв", "квартал"),
    ("квл", "квартал"),
    ("мкр", "микрораион"),
    ("мкрн", "микрораион"),
];
const ABBR_UK: &[(&str, &str)] = &[
    ("вул", "вулиця"),
    ("ул", "вулиця"),
    ("пров", "провулок"),
    ("пер", "провулок"),
    ("пр", "проспект"),
    ("просп", "проспект"),
    ("наб", "набережна"),
    ("бул", "бульвар"),
    ("пл", "площа"),
    ("ш", "шосе"),
    ("туп", "тупик"),
];
const ABBR_KK: &[(&str, &str)] = &[
    ("көш", "көшесі"),
    ("кош", "көшесі"),
    ("даңғ", "даңғылы"),
    ("данг", "даңғылы"),
    ("орам", "орамы"),
    ("шағ", "шағынауданы"),
    ("тұи", "тұиығы"),
];
const ABBR_TR: &[(&str, &str)] = &[
    ("cad", "caddesi"),
    ("cd", "caddesi"),
    ("sok", "sokak"),
    ("sk", "sokak"),
    ("blv", "bulvari"),
    ("bulv", "bulvari"),
    ("mah", "mahallesi"),
    ("mh", "mahallesi"),
];
const ABBR_BG: &[(&str, &str)] = &[("ул", "улица"), ("бул", "булевард"), ("пл", "площад")];
const ABBR_YU: &[(&str, &str)] = &[("ul", "ulica"), ("bul", "bulevar"), ("ул", "улица"), ("бул", "булевар")];
const ABBR_RO: &[(&str, &str)] = &[
    ("str", "strada"),
    ("bd", "bulevardul"),
    ("bvd", "bulevardul"),
    ("blvd", "bulevardul"),
    ("sos", "soseaua"),
    ("cal", "calea"),
    ("al", "aleea"),
    ("pta", "piata"),
    ("intr", "intrarea"),
    ("spl", "splaiul"),
];
const ABBR_HU: &[(&str, &str)] =
    &[("u", "utca"), ("krt", "korut"), ("rkp", "rakpart"), ("sgt", "sugarut"), ("stny", "setany"), ("ltp", "lakotelep")];
const ABBR_EL: &[(&str, &str)] = &[("λεωφ", "λεωφοροσ"), ("πλ", "πλατεια"), ("οδ", "οδοσ"), ("παρ", "παροδοσ"), ("leof", "leoforos")];
const ABBR_SV: &[(&str, &str)] = &[("gt", "gatan"), ("vg", "vagen"), ("pl", "platsen"), ("gr", "grand")];
const ABBR_NO: &[(&str, &str)] = &[("gt", "gata"), ("vn", "veien"), ("pl", "plass")];
const ABBR_DA: &[(&str, &str)] = &[("gd", "gade"), ("blvd", "boulevard"), ("pl", "plads")];
const ABBR_FI: &[(&str, &str)] = &[("kt", "katu"), ("pk", "polku"), ("kj", "kuja"), ("rn", "ranta")];
const ABBR_LT: &[(&str, &str)] = &[("aik", "aikste"), ("skg", "skersgatvis")];
const ABBR_LV: &[(&str, &str)] =
    &[("iel", "iela"), ("bulv", "bulvaris"), ("pr", "prospekts"), ("gat", "gatve"), ("lauk", "laukums"), ("al", "aleja")];
const ABBR_ET: &[(&str, &str)] = &[("tn", "tanav"), ("mnt", "maantee"), ("pst", "puiestee"), ("pl", "plats")];
const ABBR_ID: &[(&str, &str)] = &[("psn", "persiaran"), ("lbh", "lebuh"), ("lbr", "lebuhraya"), ("kp", "kampung"), ("kg", "kampung")];
const ABBR_VI: &[(&str, &str)] = &[("dg", "duong")];
const ABBR_AR: &[(&str, &str)] = &[("ش", "شارع"), ("ط", "طريق")];
const ABBR_HE: &[(&str, &str)] = &[("רח", "רחוב"), ("שד", "שדרות"), ("דר", "דרך"), ("ככר", "כיכר")];
const ABBR_UZ: &[(&str, &str)] = &[("koch", "kochasi"), ("kuch", "kochasi"), ("куч", "кучаси")];
const ABBR_AZ: &[(&str, &str)] = &[("kuc", "kucesi"), ("pr", "prospekti"), ("dong", "dongesi"), ("meyd", "meydani")];
const ABBR_IS: &[(&str, &str)] = &[("gt", "gata"), ("br", "braut"), ("vg", "vegur")];
const ABBR_SQ: &[(&str, &str)] = &[("rr", "rruga"), ("blv", "bulevardi"), ("sh", "sheshi")];
const ABBR_KA: &[(&str, &str)] = &[("ქ", "ქუჩა"), ("გამზ", "გამზირი"), ("ჩიხ", "ჩიხი"), ("შეს", "შესახვევი")];
const ABBR_HY: &[(&str, &str)] = &[("փ", "փողոց"), ("պ", "պողոտա"), ("պող", "պողոտա"), ("նրբ", "նրբանցք")];
const ABBR_FA: &[(&str, &str)] = &[("خ", "خيابان"), ("ك", "كوچه")];
const ABBR_TH: &[(&str, &str)] = &[];
const ABBR_KO: &[(&str, &str)] = &[];
const ABBR_TL: &[(&str, &str)] = &[("brgy", "barangay"), ("bgy", "barangay"), ("subd", "subdivision")];

const ABBR_TABLES: [&[(&str, &str)]; 40] = [
    ABBR_DE, ABBR_EN, ABBR_FR, ABBR_NL, ABBR_ES, ABBR_PT, ABBR_IT, ABBR_PL, ABBR_CS, ABBR_SK, ABBR_RU, ABBR_UK, ABBR_KK, ABBR_TR, ABBR_BG,
    ABBR_YU, ABBR_RO, ABBR_HU, ABBR_EL, ABBR_SV, ABBR_NO, ABBR_DA, ABBR_FI, ABBR_LT, ABBR_LV, ABBR_ET, ABBR_ID, ABBR_VI, ABBR_AR, ABBR_HE,
    ABBR_UZ, ABBR_AZ, ABBR_IS, ABBR_SQ, ABBR_KA, ABBR_HY, ABBR_FA, ABBR_TH, ABBR_KO, ABBR_TL,
];

/// Calls `f` for each abbreviation table enabled in `langs` in O(popcount(langs)) steps.
#[inline(always)]
fn for_each_abbr_table(mut langs: u64, mut f: impl FnMut(&'static [(&'static str, &'static str)]) -> bool) {
    while langs != 0 {
        let idx = langs.trailing_zeros() as usize;
        langs &= langs - 1;
        if let Some(&t) = ABBR_TABLES.get(idx) {
            if !f(t) {
                return;
            }
        }
    }
}

/// "oe" written for "ö": both sides the same way, so Schoenbrunn, Schönbrunn and Schonbrunn are one word.
fn umlaut(w: &str) -> String {
    if !(w.contains("ae") || w.contains("oe") || w.contains("ue")) {
        return w.to_string();
    }
    w.replace("ae", "a").replace("oe", "o").replace("ue", "u")
}

/// A folded word as the index keeps it.
pub fn canon(w: &str, langs: u64) -> String {
    canon_inner(w, langs, true)
}

/// Canonicalizes `w` for `langs`. When `expand_short` is false, short->long abbreviation rules (`from.len() < to.len()`,
/// e.g. `ch -> chemin`, `str -> strasse`, `ul -> ulica`) are skipped so a live autocomplete prefix at the end of a
/// query keeps matching literal words (`7000 Ch` -> `Chur`, `01067 Dr` -> `Dresden`), while long->short canonical
/// forms (`avenue -> av`, `street -> st`) and German umlaut folding still apply.
fn canon_inner(w: &str, langs: u64, expand_short: bool) -> String {
    if langs != 0 {
        let mut hit: Option<&'static str> = None;
        for_each_abbr_table(langs, |t| {
            if let Some(&(from, to)) = t.iter().find(|(from, _)| *from == w) {
                if expand_short || from.len() >= to.len() {
                    hit = Some(to);
                }
                return false;
            }
            true
        });
        if let Some(to) = hit {
            return if langs & DE != 0 { umlaut(to) } else { to.to_string() };
        }
        if langs & DE != 0 {
            // "Hauptstr" is "Hauptstraße"
            if w.len() > 5 && w.ends_with("str") {
                return umlaut(&format!("{w}asse"));
            }
            return umlaut(w);
        }
    }
    w.to_string()
}

/// If `w` is a short->long abbreviation (`from.len() < to.len()`, e.g. `hbf -> hauptbahnhof`, `ch -> chemin`,
/// `str -> strasse`) in `langs`, returns its canonical expanded form. Used on live prefix tokens so abbreviations
/// remain searchable alongside literal prefix matches.
pub fn short_abbr_expansion(w: &str, langs: u64) -> Option<String> {
    if langs == 0 || w.len() > 12 {
        return None;
    }
    let mut hit: Option<&'static str> = None;
    for_each_abbr_table(langs, |t| {
        if let Some(&(from, to)) = t.iter().find(|(from, _)| *from == w) {
            if from.len() < to.len() {
                hit = Some(to);
            }
            return false;
        }
        true
    });
    hit.map(|to| if langs & DE != 0 { umlaut(to) } else { to.to_string() })
}

/// While a word is still being typed: the canonical words whose written form it begins ("stree" begins
/// "street", which the index keeps as "st").
pub fn prefix_alts(w: &str, langs: u64) -> Vec<&'static str> {
    let mut out = Vec::new();
    if langs == 0 || w.len() < 2 {
        return out;
    }
    for_each_abbr_table(langs, |t| {
        for (from, to) in t {
            if from.len() > w.len() && from.starts_with(w) && !to.starts_with(w) && !out.contains(to) {
                out.push(*to);
            }
        }
        true
    });
    if langs & EN != 0 {
        for &(short, long) in DIR_EN {
            if long.len() > w.len() && long.starts_with(w) && !short.starts_with(w) && !out.contains(&short) {
                out.push(short);
            }
        }
    }
    out
}

/// Rewrites standalone Cyrillic hyphenated street abbreviations (`пр-т`, `б-р`, `пр-д`) before `fold`
/// splits on `-`, so no stray 1-letter suffix token (`т`, `р`, `д`) is left behind.
fn normalize_cyrillic_hyphen_abbr(t: &str) -> String {
    let mut out = String::with_capacity(t.len() + 16);
    for (i, part) in t.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let clean = part.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
        let lower = clean.to_lowercase();
        let repl = match lower.as_str() {
            "пр-т" => Some("проспект"),
            "б-р" => Some("бульвар"),
            "пр-д" => Some("проезд"),
            _ => None,
        };
        if let Some(r) = repl {
            out.push_str(r);
        } else {
            out.push_str(part);
        }
    }
    out
}

/// The words of a name or a query, in the index's form.
pub fn words(t: &str, langs: u64) -> Vec<String> {
    words_query(t, langs, false)
}

/// Like `words`, optionally keeping the last word unexpanded across short->long abbreviation rules
/// (`preserve_last_short`) so live autocomplete prefixes (`7000 Ch` -> `Chur`) are not rewritten into street types.
pub fn words_query(t: &str, langs: u64, preserve_last_short: bool) -> Vec<String> {
    // (full-width digits, dashes between digits, and Japanese block numbers written in kanji)
    let folded = if t.is_ascii() {
        fold(t)
    } else if langs & (RU | UK | KK | BG) != 0 && t.contains('-') {
        fold(&normalize_numbers(&normalize_cyrillic_hyphen_abbr(t)))
    } else {
        fold(&normalize_numbers(t))
    };
    let mut out = Vec::new();
    let mut parts = folded.split(' ').filter(|w| !w.is_empty()).peekable();
    while let Some(w) = parts.next() {
        let expand_short = !(preserve_last_short && parts.peek().is_none());
        if w.is_ascii() || !w.chars().any(is_ngram_script) {
            out.push(canon_inner(w, langs, expand_short));
            continue;
        }
        // runs of a script without spaces become overlapping pairs; the rest stay words
        let chars: Vec<char> = w.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let ng = is_ngram_script(chars[i]) || (chars[i] as u32 >= 0x900 && is_combining_mark(chars[i]));
            let mut j = i;
            while j < chars.len() && (is_ngram_script(chars[j]) || (chars[j] as u32 >= 0x900 && is_combining_mark(chars[j]))) == ng {
                j += 1;
            }
            let run = &chars[i..j];
            if !ng {
                let run_expand = expand_short || j < chars.len();
                out.push(canon_inner(&run.iter().collect::<String>(), langs, run_expand));
            } else if run.len() == 1 {
                if langs & TH != 0 && expand_short {
                    match run[0] {
                        'ถ' => {
                            out.push("ถน".to_string());
                            out.push("นน".to_string());
                        }
                        'ซ' => {
                            out.push("ซอ".to_string());
                            out.push("อย".to_string());
                        }
                        c => out.push(c.to_string()),
                    }
                } else {
                    out.push(run[0].to_string());
                }
            } else {
                for p in run.windows(2) {
                    out.push(p.iter().collect());
                }
            }
            i = j;
        }
    }
    out
}

/// A query as the search reads it: the text, and the house numbers apart from it.
#[derive(Debug, Default, PartialEq)]
pub struct Parsed {
    /// the query without its house numbers: its words, and numbers that are part of a name (`266` in `国道266号`,
    /// `101` in `US-101`), are all required
    pub text: String,
    /// house numbers as normalised for the index (`norm_num`), and how many digits lead
    pub nums: Vec<(String, usize)>,
    /// byte offset in `text` where the first `,` segment ended, when the query contained a comma
    pub comma_at: Option<usize>,
    /// true when a two-token leading bare number + street-kind query (`"100 avenue"`, `"52 st"`) was kept in
    /// `text` as a potential English numbered street, leaving it ambiguous with `<housenumber> <street_type>`
    /// during live autocomplete (#80)
    pub ambiguous_leading_num: bool,
}

const KANJI_DIGITS: &str = "〇一二三四五六七八九";

/// Kanji numerals up to 99 written as digits ("二十三" as "23"); None when `t` is not such a numeral.
fn kanji_number(t: &[char]) -> Option<u32> {
    let d = |c: char| KANJI_DIGITS.chars().position(|k| k == c).map(|v| v as u32);
    match t {
        [a] => d(*a).or((*a == '十').then_some(10)),
        ['十', b] => d(*b).map(|v| 10 + v),
        [a, '十'] => d(*a).map(|v| v * 10),
        [a, '十', b] => Some(d(*a)? * 10 + d(*b)?),
        _ => None,
    }
}

/// Numbers as people type them anywhere: full-width digits and letters as plain ones, the dashes between digits
/// as `-`; Japanese block numbers in their written forms (`三丁目` as `3丁目`, `604番3号` and `604番地3` as `604-3`).
pub fn normalize_numbers(q: &str) -> String {
    if q.is_ascii() {
        return q.to_string();
    }
    let mut chars: Vec<char> = q
        .chars()
        .map(|c| match c as u32 {
            0xFF01..=0xFF5E => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .collect();
    // kanji numerals before 丁目, 番地, 番 or 号
    let mut i = 0;
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    while i < chars.len() {
        let limit = (i + 4).min(chars.len());
        let j = (i..limit).find(|&k| !(KANJI_DIGITS.contains(chars[k]) || chars[k] == '十')).unwrap_or(limit);
        if j > i && j - i <= 3 && j < chars.len() && matches!(chars[j], '丁' | '番' | '号') {
            if let Some(n) = kanji_number(&chars[i..j]) {
                out.extend(n.to_string().chars());
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    chars = out;
    let digit = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_digit());
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut run_has_dash = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let prev = out.last();
        // a dash of any kind between digits
        if matches!(c, '−' | '‐' | '‑' | '‒' | '–' | '—' | 'ー' | '―' | '－' | 'ｰ') && digit(prev) && digit(chars.get(i + 1))
        {
            out.push('-');
            run_has_dash = true;
            i += 1;
            continue;
        }
        // 番地 or 番 between digits
        if c == '番' && digit(prev) {
            let skip = if chars.get(i + 1) == Some(&'地') { 2 } else { 1 };
            if digit(chars.get(i + skip)) {
                out.push('-');
                run_has_dash = true;
                i += skip;
                continue;
            }
            if chars.get(i + skip).is_none_or(|c| c.is_whitespace() || *c == ',') {
                // (the block alone: "604番地")
                i += skip;
                continue;
            }
        }
        // 号 closing a block and house ("604-3号")
        if c == '号' && digit(prev) && run_has_dash {
            i += 1;
            continue;
        }
        if c == '-' {
            run_has_dash = true;
        } else if !c.is_ascii_digit() {
            run_has_dash = false;
        }
        out.push(c);
        i += 1;
    }
    out.into_iter().collect()
}

/// A UK postcode at a token: the outward code (`G2`, `SW1A`, `CA14`, `W1D`) with the inward code (`2ND`) in the
/// next token or in the same one. Returns the postcode as `norm_num` gives it, and whether it took the next token.
fn uk_postcode(t: &str, next: Option<&str>) -> Option<(String, bool)> {
    fn outward(s: &[u8]) -> bool {
        let letters = s.iter().take_while(|b| b.is_ascii_alphabetic()).count();
        (1..=2).contains(&letters)
            && s.len() > letters
            && s[letters].is_ascii_digit()
            && s.len() <= letters + 2
            && s[letters + 1..].iter().all(|b| b.is_ascii_alphanumeric())
    }
    fn inward(s: &[u8]) -> bool {
        s.len() == 3 && s[0].is_ascii_digit() && s[1].is_ascii_alphabetic() && s[2].is_ascii_alphabetic()
    }
    let b = t.as_bytes();
    if !t.is_ascii() {
        return None;
    }
    if outward(b) {
        if let Some(n) = next.filter(|n| n.is_ascii() && inward(n.as_bytes())) {
            return Some((crate::build::norm_num(&format!("{t}{n}")), true));
        }
        return None;
    }
    if b.len() >= 5 && b.len() <= 7 && outward(&b[..b.len() - 3]) && inward(&b[b.len() - 3..]) {
        return Some((crate::build::norm_num(t), false));
    }
    None
}

/// A Dutch postcode (`3521 CB` or `3521CB`): four digits (`1000`..=`9999`) followed by two ASCII letters
/// (excluding PostNL's unused `SA`, `SD`, `SS`). Gated to NL shards by `parse_for` so four-digit postcodes or
/// house numbers followed by two-letter words (`3100 St Pölten`, `1010 Am Graben`, `1234 NE Main St`) in other
/// countries are never eaten.
fn nl_postcode(t: &str, raw_next: Option<&str>) -> Option<(String, bool)> {
    fn valid_pair(p: &[u8]) -> bool {
        p.len() == 2
            && p[0].is_ascii_alphabetic()
            && p[1].is_ascii_alphabetic()
            && !matches!((p[0].to_ascii_lowercase(), p[1].to_ascii_lowercase()), (b's', b'a') | (b's', b'd') | (b's', b's'))
    }
    let b = t.as_bytes();
    if !t.is_ascii() || b.len() < 4 || !matches!(b[0], b'1'..=b'9') || !b[1..4].iter().all(u8::is_ascii_digit) {
        return None;
    }
    if b.len() == 6 && valid_pair(&b[4..6]) {
        return Some((crate::build::norm_num(t), false));
    }
    if b.len() == 4 {
        if let Some(rn) = raw_next {
            let clean = rn.trim_end_matches([',', ';']);
            if clean.is_ascii() && valid_pair(clean.as_bytes()) {
                return Some((crate::build::norm_num(&format!("{t}{clean}")), true));
            }
        }
    }
    None
}

/// Country-specific postcode parsing mode passed to `parse_for`.
/// Unambiguous global shapes (UK `EC3R 7LP`, CA `K1A 0B1`, PT `1000-001`, BR `01310-100`) are always parsed;
/// shapes that could collide with house numbers or words in other countries are gated by shard country.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PostcodeMode {
    #[default]
    Default,
    /// Netherlands (`3521 CB` / `3521CB`)
    Nl,
    /// Ireland Eircode (`D02 X285` / `D02X285`)
    Ie,
    /// Poland (`31-019`)
    Pl,
    /// Czechia, Slovakia, Sweden (`110 00`, `811 01`, `111 22`)
    Spaced5,
    /// Australia, New Zealand (`3/246 Swanston St` -> unit `3`, house number `246`)
    UnitSlash,
}

impl PostcodeMode {
    pub const COUNT: usize = 6;

    #[inline]
    pub fn from_cc(cc: &str) -> Self {
        match cc {
            "nl" => Self::Nl,
            "ie" => Self::Ie,
            "pl" => Self::Pl,
            "cz" | "sk" | "se" => Self::Spaced5,
            "au" | "nz" => Self::UnitSlash,
            _ => Self::Default,
        }
    }
}

/// A Canadian postal code (`K1A 0B1` or `K1A0B1`, format `A1A 1A1`). Unambiguous globally.
fn ca_postcode(t: &str, next: Option<&str>) -> Option<(String, bool)> {
    fn valid_letter(b: u8) -> bool {
        b.is_ascii_alphabetic() && !matches!(b.to_ascii_lowercase(), b'd' | b'f' | b'i' | b'o' | b'q' | b'u')
    }
    fn fsa(s: &[u8]) -> bool {
        s.len() == 3
            && valid_letter(s[0])
            && !matches!(s[0].to_ascii_lowercase(), b'w' | b'z')
            && s[1].is_ascii_digit()
            && valid_letter(s[2])
    }
    fn ldu(s: &[u8]) -> bool {
        s.len() == 3 && s[0].is_ascii_digit() && valid_letter(s[1]) && s[2].is_ascii_digit()
    }
    let b = t.as_bytes();
    if !t.is_ascii() {
        return None;
    }
    if fsa(b) {
        if let Some(n) = next.filter(|n| n.is_ascii() && ldu(n.as_bytes())) {
            return Some((crate::build::norm_num(&format!("{t}{n}")), true));
        }
        return None;
    }
    if b.len() == 6 && fsa(&b[..3]) && ldu(&b[3..6]) {
        return Some((crate::build::norm_num(t), false));
    }
    None
}

/// An Irish Eircode (`D02 X285`, `D6W H522`, or `D02X285`). Gated to IE shards.
fn ie_postcode(t: &str, raw_next: Option<&str>) -> Option<(String, bool)> {
    fn routing_key(s: &[u8]) -> bool {
        s.len() == 3
            && s[0].is_ascii_alphabetic()
            && s[1].is_ascii_digit()
            && (s[2].is_ascii_digit() || (s[0].eq_ignore_ascii_case(&b'd') && s[1] == b'6' && s[2].eq_ignore_ascii_case(&b'w')))
    }
    fn eircode_char(b: u8) -> bool {
        b.is_ascii_digit()
            || matches!(
                b.to_ascii_lowercase(),
                b'a' | b'c' | b'd' | b'e' | b'f' | b'h' | b'k' | b'n' | b'p' | b'r' | b't' | b'v' | b'w' | b'x' | b'y'
            )
    }
    let b = t.as_bytes();
    if !t.is_ascii() {
        return None;
    }
    if b.len() == 7 && routing_key(&b[..3]) && b[3..7].iter().all(|&c| eircode_char(c)) {
        return Some((crate::build::norm_num(t), false));
    }
    if routing_key(b) {
        if let Some(rn) = raw_next {
            let clean = rn.trim_end_matches([',', ';']);
            let nb = clean.as_bytes();
            if clean.is_ascii() && nb.len() == 4 && nb.iter().all(|&c| eircode_char(c)) && nb.iter().any(u8::is_ascii_digit) {
                return Some((crate::build::norm_num(&format!("{t}{clean}")), true));
            }
        }
    }
    None
}

/// Hyphenated numeric postcodes: Brazil (`01310-100`), Portugal (`1000-001`), and (when `pl` is true) Poland (`31-019`).
fn hyphen_postcode(t: &str, pl: bool) -> Option<String> {
    if !t.is_ascii() {
        return None;
    }
    let b = t.as_bytes();
    let is_br = b.len() == 9 && b[5] == b'-' && b[..5].iter().all(u8::is_ascii_digit) && b[6..].iter().all(u8::is_ascii_digit);
    let is_pt = b.len() == 8 && b[4] == b'-' && b[..4].iter().all(u8::is_ascii_digit) && b[5..].iter().all(u8::is_ascii_digit);
    let is_pl = pl && b.len() == 6 && b[2] == b'-' && b[..2].iter().all(u8::is_ascii_digit) && b[3..].iter().all(u8::is_ascii_digit);
    (is_br || is_pt || is_pl).then(|| crate::build::norm_num(t))
}

/// USPS ZIP+4 (`59301-3110` -> `59301`): 5 digits, hyphen, 4 digits. Unambiguous globally.
pub fn us_zip4(t: &str) -> Option<&str> {
    let b = t.as_bytes();
    (b.len() == 10 && b[5] == b'-' && b[..5].iter().all(u8::is_ascii_digit) && b[6..].iter().all(u8::is_ascii_digit)).then(|| &t[..5])
}

/// Spaced European country-prefixed 5-digit postcodes (`S-431 36`, `SE-221 85`, `CZ-110 00`, `SK-811 01`).
pub fn strip_spaced_postal_country_prefix(t: &str, raw_next: Option<&str>) -> Option<(&'static str, String)> {
    if !t.is_ascii() {
        return None;
    }
    let (prefix, head) = t.split_once('-')?;
    let hb = head.as_bytes();
    if hb.len() != 3 || !hb.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let cc = if prefix.eq_ignore_ascii_case("s") || prefix.eq_ignore_ascii_case("se") {
        "se"
    } else if prefix.eq_ignore_ascii_case("cz") {
        "cz"
    } else if prefix.eq_ignore_ascii_case("sk") {
        "sk"
    } else {
        return None;
    };
    let tail = raw_next?.trim_end_matches([',', ';']);
    let tb = tail.as_bytes();
    if tail.is_ascii() && tb.len() == 2 && tb.iter().all(u8::is_ascii_digit) {
        Some((cc, format!("{head}{tail}")))
    } else {
        None
    }
}

/// Spaced 5-digit postcodes (`110 00`, `811 01`, `111 22`) used in CZ, SK and SE. Gated to those shards.
fn spaced5_postcode(t: &str, raw_next: Option<&str>) -> Option<(String, bool)> {
    let b = t.as_bytes();
    if !t.is_ascii() || b.len() != 3 || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    if let Some(rn) = raw_next {
        let clean = rn.trim_end_matches([',', ';']);
        let nb = clean.as_bytes();
        if clean.is_ascii() && nb.len() == 2 && nb.iter().all(u8::is_ascii_digit) {
            return Some((format!("{t}{clean}"), true));
        }
    }
    None
}

/// Strips a European postal country prefix from a postcode token (`LT-19201`, `LV-3120`, `L-8224`,
/// `D-10115`, `A-1010`, `CH-8001`, `PL-00-001`, `PT-1000-001`) and returns `(iso2_cc, digits_tail)`.
/// Requires a known European postal country prefix followed by `-` and a country-appropriate 4-5 digit
/// (or PL/PT hyphenated) postal code so road/route numbers (`A-1`, `B-12`, `D-100`, `I-95`) never match.
pub fn strip_postal_country_prefix(t: &str) -> Option<(&'static str, &str)> {
    if !t.is_ascii() {
        return None;
    }
    let (prefix, tail) = t.split_once('-')?;
    let tb = tail.as_bytes();
    let is_pl_tail = tb.len() == 6 && tb[2] == b'-' && tb[..2].iter().all(u8::is_ascii_digit) && tb[3..].iter().all(u8::is_ascii_digit);
    let is_pt_tail = tb.len() == 8 && tb[4] == b'-' && tb[..4].iter().all(u8::is_ascii_digit) && tb[5..].iter().all(u8::is_ascii_digit);
    let all_digits = tb.iter().all(u8::is_ascii_digit);
    let len = tb.len();
    let mut pb = [0u8; 2];
    if prefix.is_empty() || prefix.len() > 2 || !prefix.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    for (i, &b) in prefix.as_bytes().iter().enumerate() {
        pb[i] = b.to_ascii_lowercase();
    }
    let p = std::str::from_utf8(&pb[..prefix.len()]).ok()?;
    let cc = match p {
        // 1-letter classic European postal prefixes gated to their real digit lengths
        "a" if all_digits && len == 4 => "at",
        "b" if all_digits && len == 4 => "be",
        "d" if all_digits && len == 5 => "de",
        "e" if all_digits && len == 5 => "es",
        "f" if all_digits && len == 5 => "fr",
        "i" if all_digits && len == 5 => "it",
        "l" if all_digits && len == 4 => "lu",
        "n" if all_digits && len == 4 => "no",
        "p" if (all_digits && len == 4) || is_pt_tail => "pt",
        "s" if all_digits && len == 5 => "se",
        // 2-letter ISO-2 European postal prefixes
        "al" if all_digits && len == 4 => "al",
        "at" if all_digits && len == 4 => "at",
        "ax" if all_digits && len == 5 => "ax",
        "az" if all_digits && len == 4 => "az",
        "ba" if all_digits && len == 5 => "ba",
        "be" if all_digits && len == 4 => "be",
        "bg" if all_digits && len == 4 => "bg",
        "by" if all_digits && len == 6 => "by",
        "ch" if all_digits && len == 4 => "ch",
        "cy" if all_digits && len == 4 => "cy",
        "cz" if all_digits && len == 5 => "cz",
        "de" if all_digits && len == 5 => "de",
        "dk" if all_digits && len == 4 => "dk",
        "ee" if all_digits && len == 5 => "ee",
        "es" if all_digits && len == 5 => "es",
        "fi" if all_digits && len == 5 => "fi",
        "fr" if all_digits && len == 5 => "fr",
        "gr" if all_digits && len == 5 => "gr",
        "hr" if all_digits && len == 5 => "hr",
        "hu" if all_digits && len == 4 => "hu",
        "it" if all_digits && len == 5 => "it",
        "li" if all_digits && len == 4 => "li",
        "lt" if all_digits && len == 5 => "lt",
        "lu" if all_digits && len == 4 => "lu",
        "lv" if all_digits && len == 4 => "lv",
        "mc" if all_digits && len == 5 => "mc",
        "md" if all_digits && len == 4 => "md",
        "me" if all_digits && len == 5 => "me",
        "mk" if all_digits && len == 4 => "mk",
        "no" if all_digits && len == 4 => "no",
        "pl" if (all_digits && len == 5) || is_pl_tail => "pl",
        "pt" if (all_digits && len == 4) || is_pt_tail => "pt",
        "ro" if all_digits && len == 6 => "ro",
        "rs" if all_digits && len == 5 => "rs",
        "se" if all_digits && len == 5 => "se",
        "si" if all_digits && len == 4 => "si",
        "sk" if all_digits && len == 5 => "sk",
        "sm" if all_digits && len == 5 => "sm",
        "ua" if all_digits && len == 5 => "ua",
        "va" if all_digits && len == 5 => "va",
        _ => return None,
    };
    Some((cc, tail))
}

/// Normalises a stored or queried postcode, stripping European ISO/UPU country prefixes (`LV-3120` -> `3120`,
/// `LT-19201` -> `19201`, `L-8224` -> `8224`) so both prefixed and bare forms match identically.
pub fn norm_postcode(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some((_, tail)) = strip_postal_country_prefix(trimmed) {
        crate::build::norm_num(tail)
    } else {
        crate::build::norm_num(trimmed)
    }
}

/// Parses Roman numerals `I..=XXIII` (1..=23, used for city district numbering in Budapest, Vienna, etc.).
fn roman_district(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 5 || !s.is_ascii() {
        return None;
    }
    let mut buf = [0u8; 5];
    for (i, &b) in s.as_bytes().iter().enumerate() {
        buf[i] = b.to_ascii_uppercase();
    }
    match std::str::from_utf8(&buf[..s.len()]).ok()? {
        "I" => Some(1),
        "II" => Some(2),
        "III" => Some(3),
        "IV" => Some(4),
        "V" => Some(5),
        "VI" => Some(6),
        "VII" => Some(7),
        "VIII" => Some(8),
        "IX" => Some(9),
        "X" => Some(10),
        "XI" => Some(11),
        "XII" => Some(12),
        "XIII" => Some(13),
        "XIV" => Some(14),
        "XV" => Some(15),
        "XVI" => Some(16),
        "XVII" => Some(17),
        "XVIII" => Some(18),
        "XIX" => Some(19),
        "XX" => Some(20),
        "XXI" => Some(21),
        "XXII" => Some(22),
        "XXIII" => Some(23),
        _ => None,
    }
}

/// Strips a leading district-number prefix before a street address when the rest of the query already carries
/// street text and its own house number (e.g. `XIII, 13 Klapka utca 4, 1134 Budapest` or
/// `III, 03 Monostori út 29, 1031 Budapest`, or a leading zero-padded district `03 Monostori út 29`).
fn strip_leading_district_prefix(q: &str) -> &str {
    let rest_has_street_and_house = |tail: &str| -> bool {
        let mut has_alpha = false;
        let mut has_house = false;
        for raw in tail.split_whitespace() {
            let t = raw.trim_matches(|c: char| !c.is_alphanumeric());
            if t.is_empty() {
                continue;
            }
            if t.chars().any(char::is_alphabetic) && !t.starts_with(|c: char| c.is_ascii_digit()) {
                has_alpha = true;
            } else if t.starts_with(|c: char| c.is_ascii_digit()) {
                let lead = t.bytes().take_while(u8::is_ascii_digit).count();
                if (1..=3).contains(&lead) {
                    has_house = true;
                }
            }
        }
        has_alpha && has_house
    };
    let s = q.trim_start();
    let mut parts = s.split_whitespace();
    let Some(t0) = parts.next() else { return q };
    let c0 = t0.trim_matches(|c: char| !c.is_alphanumeric());
    // Case A: `<roman 1..=23>[,/.] <matching arabic 1..=23> <street + house ...>`
    if let Some(rom) = roman_district(c0) {
        if let Some(t1) = parts.next() {
            let c1 = t1.trim_matches(|c: char| !c.is_alphanumeric());
            if (1..=2).contains(&c1.len()) && c1.bytes().all(|b| b.is_ascii_digit()) && c1.parse::<u32>().ok() == Some(rom) {
                let end = (t1.as_ptr() as usize - s.as_ptr() as usize) + t1.len();
                let tail = s[end..].trim_start_matches(|c: char| c.is_whitespace() || c == ',' || c == ';');
                if rest_has_street_and_house(tail) {
                    return tail;
                }
            }
        }
    }
    // Case B: zero-padded leading district `01..=09 <street + house ...>`
    if c0.len() == 2 && c0.as_bytes()[0] == b'0' && matches!(c0.as_bytes()[1], b'1'..=b'9') {
        let end = t0.len();
        let tail = s[end..].trim_start_matches(|c: char| c.is_whitespace() || c == ',' || c == ';');
        if rest_has_street_and_house(tail) {
            return tail;
        }
    }
    q
}

/// Splits a query into its text and its house numbers. A house number stands alone (`12`, `12a`, `12 a`, `4/2`,
/// `12-14`) or closes a run of Chinese or Japanese characters (`丸の内1-9-1`); a number inside a word or a name
/// stays text.
pub fn parse(q: &str) -> Parsed {
    parse_for(q, PostcodeMode::Default)
}

/// Strips an attached house-number prefix (`N°681`, `Nº681`, `Nr.12`, `No.12`, Russian `д.59`) and returns the number tail.
fn strip_num_prefix(raw: &str) -> Option<&str> {
    if let Some(rest) = raw.strip_prefix("д.").or_else(|| raw.strip_prefix("Д.")) {
        let rest = rest.trim_matches(|c: char| !c.is_alphanumeric());
        return rest.starts_with(|c: char| c.is_ascii_digit()).then_some(rest);
    }
    let b = raw.as_bytes();
    if b.len() < 3 || !matches!(b[0], b'n' | b'N') {
        return None;
    }
    let rest = if let Some(r) = raw[1..].strip_prefix('°').or_else(|| raw[1..].strip_prefix('º')) {
        r
    } else if matches!(b[1], b'r' | b'R' | b'o' | b'O') && b.get(2) == Some(&b'.') {
        &raw[3..]
    } else {
        return None;
    };
    let rest = rest.trim_matches(|c: char| !c.is_alphanumeric());
    rest.starts_with(|c: char| c.is_ascii_digit()).then_some(rest)
}

/// Strips an unambiguous trailing comma-separated country abbreviation (`", UK"`, `", US"`, `", USA"`, `", GB"`,
/// `", AU"`, `", NZ"`, `", UAE"` and dotted variants) and returns the remaining query text together with its
/// ISO-3166-1 alpha-2 country code. Only matches when non-empty alphanumeric text precedes the comma, so bare
/// queries (`"UK"`, `"HSBC UK"`) stay untouched. None of these codes collide with US/CA/AU state abbreviations.
pub fn strip_country_qualifier(q: &str) -> Option<(&str, &'static str)> {
    let comma = q.rfind(',')?;
    let before = q[..comma].trim();
    if before.is_empty() || !before.chars().any(char::is_alphanumeric) {
        return None;
    }
    let after = q[comma + 1..].trim();
    if after.len() < 2 || after.len() > 6 || !after.is_ascii() {
        return None;
    }
    let mut compact = [0u8; 6];
    let mut n = 0usize;
    for b in after.bytes() {
        if b == b'.' {
            continue;
        }
        if !b.is_ascii_alphabetic() || n >= compact.len() {
            return None;
        }
        compact[n] = b.to_ascii_lowercase();
        n += 1;
    }
    let cc = match &compact[..n] {
        b"uk" | b"gb" => "gb",
        b"us" | b"usa" => "us",
        b"au" => "au",
        b"nz" => "nz",
        b"uae" => "ae",
        _ => return None,
    };
    Some((before, cc))
}

/// Standalone house-number prefix (`N° 681`, `Nº 681`, `Nr. 12`, `No. 12`, Russian `д. 59`) immediately before a number token.
fn is_standalone_num_prefix(raw: &str, seg_has_text: bool) -> bool {
    let clean = raw.trim_end_matches([',', ';']);
    clean == "д."
        || clean == "Д."
        || clean.eq_ignore_ascii_case("n°")
        || clean.eq_ignore_ascii_case("nº")
        || clean.eq_ignore_ascii_case("nr.")
        || clean.eq_ignore_ascii_case("nr")
        || clean.eq_ignore_ascii_case("no.")
        || (seg_has_text && clean.eq_ignore_ascii_case("no"))
}

/// Apartment / unit designator (`Depto 503`, `Apt 4`, `Top 5`, `Stiege 2`, `Tür 12`, `Whg 4`, `Suite 200`,
/// `Ste 400`, `Ste G`, `Unit 5`, `Piso 3`, `Of 204`, Swedish `Lgh 1302`, Russian `оф. 140`/`пом. 1008`/`кв. 5`/
/// `стр. 20`, Brazilian `Loja A`/`Sala 204`) stripped only after a house number was already seen in the query.
fn is_unit_label(t: &str) -> bool {
    t.eq_ignore_ascii_case("depto")
        || t.eq_ignore_ascii_case("dpto")
        || t.eq_ignore_ascii_case("dept")
        || t.eq_ignore_ascii_case("apt")
        || t.eq_ignore_ascii_case("apto")
        || t.eq_ignore_ascii_case("suite")
        || t.eq_ignore_ascii_case("ste")
        || t.eq_ignore_ascii_case("unit")
        || t.eq_ignore_ascii_case("lgh")
        || t.eq_ignore_ascii_case("loja")
        || t.eq_ignore_ascii_case("sala")
        || t.eq_ignore_ascii_case("top")
        || t.eq_ignore_ascii_case("stiege")
        || t.eq_ignore_ascii_case("tuer")
        || t == "tür"
        || t == "Tür"
        || t == "TÜR"
        || t.eq_ignore_ascii_case("whg")
        || t.eq_ignore_ascii_case("wohnung")
        || t.eq_ignore_ascii_case("piso")
        || t.eq_ignore_ascii_case("of")
        || t.eq_ignore_ascii_case("oficina")
        || matches!(t, "оф" | "Оф" | "ОФ" | "пом" | "Пом" | "ПОМ" | "кв" | "Кв" | "КВ" | "стр" | "Стр" | "СТР")
}

/// Whether `n` is a short unit/suite identifier (`400`, `1A`, `G`, `B2`, `F13`) rather than a street/saint name
/// (e.g. `Ste Catherine` or `Ste Anne` in French stays untouched).
fn is_unit_value(n: &str) -> bool {
    let b = n.as_bytes();
    if b.is_empty() || b.len() > 6 || !n.is_ascii() {
        return false;
    }
    if b[0].is_ascii_digit() {
        let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
        return d <= 4 && b.len() - d <= 2;
    }
    if b.len() == 1 && b[0].is_ascii_alphabetic() {
        return true;
    }
    b[0].is_ascii_alphabetic() && b.len() <= 4 && b[1..].iter().all(u8::is_ascii_digit)
}

/// Like `parse`, with country-specific postcode merging enabled according to `mode`
/// (e.g. NL `3521 CB`, IE `D02 X285`, PL `31-019`, CZ/SK/SE `110 00`).
/// Recognises a block/building suffix attached after a house number with a space, such as Latvian
/// `k-56`, `k-8`, `k-34`, `k-2a` (korpuss) or Cyrillic `к-2`: one alphabetic letter, `-` or `/`,
/// 1..=3 ASCII digits, and an optional trailing ASCII letter. Capped at 3 digits so it can never
/// match a 4- or 5-digit country-prefixed postcode (e.g. `A-1010`, `D-10117`).
fn is_block_suffix(t: &str) -> bool {
    let mut chars = t.chars();
    let Some(first) = chars.next() else { return false };
    if !first.is_alphabetic() {
        return false;
    }
    if !matches!(chars.next(), Some('-' | '/')) {
        return false;
    }
    let rest = chars.as_str().as_bytes();
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    if !(1..=3).contains(&digits) {
        return false;
    }
    let tail = &rest[digits..];
    tail.is_empty() || (tail.len() == 1 && tail[0].is_ascii_alphabetic())
}

pub fn parse_for(q: &str, mode: PostcodeMode) -> Parsed {
    // "1.mája 12" is the street "1. mája" and the house 12, not the house 1 (Slovak, Czech, German date names)
    let spaced;
    let q = if has_ordinal_without_space(q) {
        spaced = space_after_ordinal(q);
        spaced.as_str()
    } else {
        q
    };
    let owned;
    let q = if q.is_ascii() {
        q
    } else {
        owned = normalize_numbers(q);
        &owned
    };
    let q = strip_leading_district_prefix(q);
    let mut out = Parsed::default();
    for raw_seg in q.split_inclusive([',', ';']) {
        let ends_comma = raw_seg.ends_with(',');
        let seg = raw_seg.trim_end_matches([',', ';']);
        let tokens: Vec<&str> = seg.split_whitespace().collect();
        let mut attach_letter = false;
        let mut attach_block = false;
        let mut seg_has_text = false;
        let mut skip_next = false;
        let mut last_hn_idx: Option<usize> = None;
        for (idx, &raw) in tokens.iter().enumerate() {
            if skip_next {
                skip_next = false;
                continue;
            }
            let t = raw.trim_matches(|c: char| !c.is_alphanumeric());
            if t.is_empty() {
                attach_letter = false;
                attach_block = false;
                continue;
            }
            // A UK postcode ("G2 2ND", "SW1A 2AA", "G22ND") is a postcode, not a word: its outward code starts
            // with a letter, and as a word it is in no entry, so no address that holds it would match.
            let raw_next = tokens.get(idx + 1).copied();
            let next = raw_next.map(|n| n.trim_matches(|c: char| !c.is_alphanumeric()));
            if let Some(pc) = uk_postcode(t, next).or_else(|| ca_postcode(t, next)) {
                skip_next = pc.1;
                out.nums.push((pc.0, 0));
                attach_letter = false;
                attach_block = false;
                continue;
            }
            if let Some(pc) = hyphen_postcode(t, mode == PostcodeMode::Pl) {
                out.nums.push((pc, 0));
                attach_letter = false;
                attach_block = false;
                continue;
            }
            if let Some(zip5) = us_zip4(t) {
                out.nums.push((zip5.to_string(), 5));
                attach_letter = false;
                attach_block = false;
                continue;
            }
            if let Some((_, tail)) = strip_postal_country_prefix(t) {
                let norm = crate::build::norm_num(tail);
                let lead = if tail.contains('-') { 0 } else { norm.len() };
                out.nums.push((norm, lead));
                attach_letter = false;
                attach_block = false;
                continue;
            }
            if let Some((_, pc)) = strip_spaced_postal_country_prefix(t, raw_next) {
                out.nums.push((pc, 5));
                skip_next = true;
                attach_letter = false;
                attach_block = false;
                continue;
            }
            match mode {
                PostcodeMode::Nl => {
                    if let Some(pc) = nl_postcode(t, raw_next) {
                        skip_next = pc.1;
                        out.nums.push((pc.0, 0));
                        attach_letter = false;
                        attach_block = false;
                        continue;
                    }
                }
                PostcodeMode::Ie => {
                    if let Some(pc) = ie_postcode(t, raw_next) {
                        skip_next = pc.1;
                        out.nums.push((pc.0, 0));
                        attach_letter = false;
                        attach_block = false;
                        continue;
                    }
                }
                PostcodeMode::Spaced5 => {
                    if let Some(pc) = spaced5_postcode(t, raw_next) {
                        skip_next = pc.1;
                        out.nums.push((pc.0, 0));
                        attach_letter = false;
                        attach_block = false;
                        continue;
                    }
                }
                PostcodeMode::Default | PostcodeMode::Pl | PostcodeMode::UnitSlash => {}
            }
            // Building / block suffixes immediately after a house number ("11 k-56", "20 k-8", "8 k-34",
            // "11A k-2", or spaced "11 k 56" / "11 k. 56") attach onto the house number so they match the
            // shard's normalized house number ("11k56") instead of becoming stray text words (#70).
            if attach_block && is_block_suffix(t) {
                if let Some((num, _)) = out.nums.last_mut() {
                    num.push_str(&crate::build::norm_num(t));
                }
                attach_letter = false;
                attach_block = false;
                continue;
            }
            if attach_block && (t.eq_ignore_ascii_case("k") || t == "к" || t == "К") {
                if let Some(n) = next.filter(|n| {
                    let b = n.as_bytes();
                    let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
                    (1..=3).contains(&d) && (d == b.len() || (d + 1 == b.len() && b[d].is_ascii_alphabetic()))
                }) {
                    if let Some((num, _)) = out.nums.last_mut() {
                        num.push_str(&crate::build::norm_num(t));
                        num.push_str(&crate::build::norm_num(n));
                    }
                    skip_next = true;
                    attach_letter = false;
                    attach_block = false;
                    continue;
                }
            }
            if attach_letter && raw.len() == 1 && raw.as_bytes()[0].is_ascii_alphabetic() {
                let is_dir = matches!(raw.as_bytes()[0].to_ascii_lowercase(), b'n' | b's' | b'e' | b'w');
                let street_after = if is_dir {
                    let tail = &tokens[idx + 1..];
                    let mut count = 0usize;
                    for (j, tok) in tail.iter().enumerate() {
                        let s = tok.trim_matches(|c: char| !c.is_alphanumeric());
                        if s.is_empty() {
                            break;
                        }
                        let is_street_tok = s.chars().next().is_some_and(char::is_alphabetic)
                            || is_english_ordinal(s)
                            || (is_bare_street_num(s)
                                && tail
                                    .get(j + 1)
                                    .map(|n| n.trim_matches(|c: char| !c.is_alphanumeric()))
                                    .is_some_and(|n| is_en_numbered_street_kind(n) || is_en_cardinal_dir(n)));
                        if is_street_tok {
                            count += 1;
                        } else {
                            break;
                        }
                    }
                    count
                } else {
                    0
                };
                // Keep cardinal directionals (N/S/E/W) separate when followed by street words or numbered
                // streets ("350 N State St", "123 W 42nd St", "500 N 3rd St", "123 W 42 St",
                // "Salt Lake City, 350 N State St"), while preserving European house-number suffixes
                // ("12 e", "12 e, Wien", "Hauptstraße 12 e Wien", "12 A Hauptstraße").
                let directional_prefix = is_dir && ((!seg_has_text && street_after >= 1) || street_after >= 2);
                if !directional_prefix {
                    if let Some((num, _)) = out.nums.last_mut() {
                        num.push(raw.as_bytes()[0].to_ascii_lowercase() as char);
                    }
                    attach_letter = false;
                    continue;
                }
            }
            attach_letter = false;
            attach_block = false;
            // Standalone house-number prefix before a digit token ("N° 681", "Nr. 12", "No. 12", Russian "д. 59")
            if is_standalone_num_prefix(raw, seg_has_text) && next.is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit())) {
                continue;
            }
            // Russian city prefix ("г. Пермь", "г. Москва") before a Cyrillic settlement word
            if matches!(raw.trim_end_matches([',', ';']), "г." | "Г.")
                && next.is_some_and(|n| n.chars().count() >= 2 && n.chars().next().is_some_and(|c| ('\u{0400}'..='\u{04FF}').contains(&c)))
            {
                continue;
            }
            // Trailing apartment / unit designator + value after a house number ("DEPTO 503", "Top 5", "Apt 4",
            // "Ste 400", "Ste G", "Unit 1A", "Lgh 1302", "оф. 140", "пом. 1008", "Loja A"), attached dotted
            // forms ("оф.140", "стр.20", "Ste.400"), and trailing "#29" / "#4B" after street text.
            if !out.nums.is_empty() {
                if is_unit_label(t) && next.is_some_and(is_unit_value) {
                    skip_next = true;
                    continue;
                }
                if let Some((lbl, val)) = t.split_once('.') {
                    if is_unit_label(lbl) && is_unit_value(val) {
                        continue;
                    }
                }
                if seg_has_text && raw.starts_with('#') && is_unit_value(t) {
                    continue;
                }
            }
            // A Czech evidence number written out ("ev.148", "ev. 148") stays one number with its letters,
            // as the shard stores it: the digits alone may be another house on the same street.
            if mode == PostcodeMode::Spaced5 {
                let starts_digit = |s: &&str| s.starts_with(|c: char| c.is_ascii_digit());
                if raw.eq_ignore_ascii_case("ev.") {
                    if let Some(n) = next.filter(starts_digit) {
                        out.nums.push((format!("ev{}", crate::build::norm_num(n)), 0));
                        skip_next = true;
                        continue;
                    }
                }
                let attached = t.get(..3).filter(|p| p.eq_ignore_ascii_case("ev.")).and_then(|_| t.get(3..));
                if let Some(n) = attached.filter(starts_digit) {
                    out.nums.push((format!("ev{}", crate::build::norm_num(n)), 0));
                    continue;
                }
            }
            let prefixed_num = strip_num_prefix(raw);
            let num_tok = prefixed_num.or_else(|| t.starts_with(|c: char| c.is_ascii_digit()).then_some(t));
            if let Some(ntok) = num_tok {
                let lead = ntok.bytes().take_while(u8::is_ascii_digit).count();
                // Hyphenated ordinal street words ("3-ioji", "3-oji", "1-asis", "5-th", "3-я"): keep both
                // the number and ordinal suffix in `out.text` (matching how `words()` indexes street names)
                // so the ordinal number is never mistaken for a house number (#64).
                if (1..=3).contains(&lead) && ntok.as_bytes().get(lead) == Some(&b'-') {
                    let suf = &ntok[lead + 1..];
                    if is_hyphen_ordinal_suffix(suf) {
                        out.text.push_str(&ntok[..lead]);
                        out.text.push(' ');
                        out.text.push_str(suf);
                        out.text.push(' ');
                        seg_has_text = true;
                        attach_letter = false;
                        continue;
                    }
                }
                // English ordinal street tokens ("52nd St", "W 42nd St", "3rd Ave", "14th St NW", "30th Rd"):
                // keep the ordinal in `out.text` so it is matched as a required street word rather than
                // consumed as an extra house number (#75).
                if prefixed_num.is_none() && is_english_ordinal(ntok) {
                    out.text.push_str(ntok);
                    out.text.push(' ');
                    seg_has_text = true;
                    attach_letter = false;
                    attach_block = false;
                    continue;
                }
                // Bare (suffix-less) numbered street ("746 52 St", "123 West 42 Street Manhattan",
                // "52 St, Brooklyn", "52 St 746", "W 42 St New York", "14 St NW", "350 S 400 E"):
                // keep the street number in `out.text` without disturbing prefix street forms
                // ("746 St Marks Ave", "5 Avenue Victor Hugo", "5 Boulevard Haussmann",
                // "12 St. Pöltner Straße", "12 ter Rue de la Paix").
                if prefixed_num.is_none() && is_bare_street_num(ntok) {
                    let prev = idx.checked_sub(1).map(|i| tokens[i].trim_matches(|c: char| !c.is_alphanumeric()));
                    let next2 = tokens.get(idx + 2).map(|s| s.trim_matches(|c: char| !c.is_alphanumeric()));
                    let prev_dir = prev.is_some_and(is_en_cardinal_dir);
                    let preceded_by_hn = last_hn_idx.is_some_and(|p| p + 1 == idx || (p + 2 == idx && prev_dir));
                    let is_kind_next = next.is_some_and(is_en_numbered_street_kind);
                    let is_grid_street = preceded_by_hn && prev_dir && next.is_some_and(is_en_cardinal_dir);
                    let street_first = is_kind_next
                        && (next2.is_none()
                            || next2.is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()) || is_en_any_dir(s))
                            || prev_dir
                            || next.is_some_and(|n| n.eq_ignore_ascii_case("street")));
                    if (is_kind_next && preceded_by_hn) || street_first || is_grid_street {
                        if idx == 0 && !preceded_by_hn && !prev_dir && next2.is_none() {
                            out.ambiguous_leading_num = true;
                        }
                        out.text.push_str(ntok);
                        out.text.push(' ');
                        seg_has_text = true;
                        attach_letter = false;
                        attach_block = false;
                        continue;
                    }
                }
                // Australian / New Zealand unit/housenumber notation ("3/246 Swanston St", "4/227-229 Old Cleveland Rd"):
                // strip the unit prefix before `/` so house lookup matches street number `246` instead of range `1-7`.
                let ntok = if mode == PostcodeMode::UnitSlash {
                    if let Some((unit, hnr)) = ntok.split_once('/') {
                        let ub = unit.as_bytes();
                        let hb = hnr.as_bytes();
                        if (1..=4).contains(&ub.len())
                            && ub.iter().all(u8::is_ascii_alphanumeric)
                            && !hb.is_empty()
                            && hb[0].is_ascii_digit()
                        {
                            hnr
                        } else {
                            ntok
                        }
                    } else {
                        ntok
                    }
                } else {
                    ntok
                };
                let lead = ntok.bytes().take_while(u8::is_ascii_digit).count();
                let norm = crate::build::norm_num(ntok);
                // Attach a following single ASCII letter ("12 a" -> "12a") when the token ends with a digit
                // and is not a standalone postcode before any street or place text.
                let trailing_digit = norm.bytes().last().is_some_and(|b| b.is_ascii_digit());
                let postcode_like = lead >= 5 || (lead == 4 && out.text.is_empty());
                attach_letter = trailing_digit && !postcode_like;
                attach_block = !postcode_like;
                last_hn_idx = Some(idx);
                out.nums.push((norm, lead));
                // (a word after a dash stays text: "3-chome")
                for part in ntok.split(['-', '/', '.']).skip(1) {
                    if part.chars().count() >= 2 && part.chars().all(char::is_alphabetic) {
                        out.text.push_str(part);
                        out.text.push(' ');
                        seg_has_text = true;
                        attach_letter = false;
                        attach_block = false;
                    }
                }
                continue;
            }
            // Missing space after abbreviation dot before house number ("Giesbergstr.27", "Hauptstr.12a")
            if let Some((left, right)) = t.rsplit_once('.') {
                let lead = right.bytes().take_while(u8::is_ascii_digit).count();
                if left.len() >= 3
                    && left.chars().last().is_some_and(char::is_alphabetic)
                    && (1..=4).contains(&lead)
                    && right.len() - lead <= 2
                    && right[lead..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                {
                    out.text.push_str(left);
                    out.text.push(' ');
                    out.nums.push((crate::build::norm_num(right), lead));
                    seg_has_text = true;
                    continue;
                }
            }
            // a number at the end of a run of characters without spaces: digits, then dashes and digits
            if !t.is_ascii() && t.as_bytes().last().is_some_and(u8::is_ascii_digit) {
                let cs: Vec<(usize, char)> = t.char_indices().collect();
                let mut k = cs.len();
                while k > 0 && (cs[k - 1].1.is_ascii_digit() || (cs[k - 1].1 == '-' && k < cs.len() && cs[k].1.is_ascii_digit())) {
                    k -= 1;
                }
                if k > 0 && k < cs.len() && cs[k].1.is_ascii_digit() && is_ngram_script(cs[k - 1].1) {
                    let num = &t[cs[k].0..];
                    let lead = num.bytes().take_while(u8::is_ascii_digit).count();
                    out.nums.push((crate::build::norm_num(num), lead));
                    out.text.push_str(&t[..cs[k].0]);
                    out.text.push(' ');
                    seg_has_text = true;
                    continue;
                }
            }
            out.text.push_str(raw);
            out.text.push(' ');
            seg_has_text = true;
        }
        if ends_comma && out.comma_at.is_none() {
            out.comma_at = Some(out.text.len());
        }
    }
    if out.text.ends_with(' ') {
        out.text.pop();
    }
    if let Some(at) = out.comma_at.as_mut() {
        *at = (*at).min(out.text.len());
    }
    out
}

/// Cyrillic and Greek words in Latin letters, as people type them on a Latin keyboard. None when the word has
/// no such letters.
pub fn translit(w: &str) -> Option<String> {
    if w.is_ascii() {
        return None;
    }
    let mut out = String::with_capacity(w.len());
    let mut any = false;
    let mut chars = w.chars().peekable();
    while let Some(c) = chars.next() {
        // Greek pairs that are one sound
        let pair = match (c, chars.peek().copied()) {
            ('ο', Some('υ')) => Some("ou"),
            ('α', Some('υ')) => Some("av"),
            ('ε', Some('υ')) => Some("ev"),
            ('γ', Some('γ')) => Some("ng"),
            ('μ', Some('π')) => Some("b"),
            _ => None,
        };
        if let Some(p) = pair {
            chars.next();
            any = true;
            out.push_str(p);
            continue;
        }
        let t = match c {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "g",
            'д' => "d",
            'е' => "e",
            'ж' => "zh",
            'з' => "z",
            'и' => "i",
            'й' => "i",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "kh",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "shch",
            'ъ' => "",
            'ы' => "y",
            'ь' => "",
            'э' => "e",
            'ю' => "yu",
            'я' => "ya",
            'і' => "i",
            'ї' => "i",
            'є' => "ye",
            'ґ' => "g",
            'ў' => "u",
            'ј' => "j",
            'љ' => "lj",
            'њ' => "nj",
            'ћ' => "c",
            'ђ' => "dj",
            'џ' => "dz",
            'ѕ' => "dz",
            'ќ' => "k",
            'ѓ' => "g",
            'ә' => "a",
            'ғ' => "g",
            'қ' => "k",
            'ң' => "n",
            'ө' => "o",
            'ұ' => "u",
            'ү' => "u",
            'һ' => "h",
            'α' => "a",
            'β' => "v",
            'γ' => "g",
            'δ' => "d",
            'ε' => "e",
            'ζ' => "z",
            'η' => "i",
            'θ' => "th",
            'ι' => "i",
            'κ' => "k",
            'λ' => "l",
            'μ' => "m",
            'ν' => "n",
            'ξ' => "x",
            'ο' => "o",
            'π' => "p",
            'ρ' => "r",
            'σ' => "s",
            'τ' => "t",
            'υ' => "y",
            'φ' => "f",
            'χ' => "ch",
            'ψ' => "ps",
            'ω' => "o",
            _ => {
                out.push(c);
                continue;
            }
        };
        any = true;
        out.push_str(t);
    }
    if any && !out.is_empty() {
        Some(out)
    } else {
        None
    }
}

/// Kölner Phonetik (Postel 1969): German sounds as digits, so "Thalia" and "Dalia" are the same code.
pub fn koeln(word: &str) -> String {
    let s: Vec<u8> = word.bytes().filter(u8::is_ascii_lowercase).collect();
    let mut out: Vec<u8> = Vec::with_capacity(s.len() + 2);
    for i in 0..s.len() {
        let c = s[i];
        let p = if i > 0 { s[i - 1] } else { 0 };
        let n = if i + 1 < s.len() { s[i + 1] } else { 0 };
        let has = |set: &[u8], x: u8| x != 0 && set.contains(&x);
        match c {
            b'a' | b'e' | b'i' | b'j' | b'o' | b'u' | b'y' => out.push(b'0'),
            b'h' => {}
            b'b' => out.push(b'1'),
            b'p' => out.push(if n == b'h' { b'3' } else { b'1' }),
            b'd' | b't' => out.push(if has(b"csz", n) { b'8' } else { b'2' }),
            b'f' | b'v' | b'w' => out.push(b'3'),
            b'g' | b'k' | b'q' => out.push(b'4'),
            b'c' => out.push(if i == 0 {
                if has(b"ahkloqrux", n) {
                    b'4'
                } else {
                    b'8'
                }
            } else if has(b"sz", p) {
                b'8'
            } else if has(b"ahkoqux", n) {
                b'4'
            } else {
                b'8'
            }),
            b'x' => {
                if has(b"ckq", p) {
                    out.push(b'8')
                } else {
                    out.push(b'4');
                    out.push(b'8')
                }
            }
            b'l' => out.push(b'5'),
            b'm' | b'n' => out.push(b'6'),
            b'r' => out.push(b'7'),
            b's' | b'z' => out.push(b'8'),
            _ => {}
        }
    }
    let mut res = String::with_capacity(out.len());
    for (i, &d) in out.iter().enumerate() {
        if (i == 0 || out[i - 1] != d) && (i == 0 || d != b'0') {
            res.push(d as char);
        }
    }
    res
}

/// A stable 32-bit hash of a phonetic code (FNV-1a).
pub fn code_hash(code: &str) -> u32 {
    code.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193))
}

const SUFFIX_DE: &[&str] = &[
    "strasse",
    "gasse",
    "platz",
    "weg",
    "allee",
    "ring",
    "gurtel",
    "kai",
    "ufer",
    "markt",
    "berg",
    "hof",
    "bahnhof",
    "brucke",
    "steig",
    "zeile",
    "promenade",
    "park",
    "siedlung",
    "kirche",
    "graben",
    "steg",
    "stiege",
    "kogel",
    "damm",
    "chaussee",
];
const SUFFIX_NL: &[&str] = &["straat", "laan", "weg", "plein", "gracht", "kade", "dijk", "singel", "steeg"];

const STREET_KIND_DE: &[&str] = &[
    "strasse",
    "gasse",
    "weg",
    "allee",
    "platz",
    "ring",
    "gurtel",
    "kai",
    "ufer",
    "steig",
    "zeile",
    "promenade",
    "damm",
    "chaussee",
    "pfad",
    "steg",
    "stiege",
];
const STREET_KIND_NL: &[&str] = &["straat", "laan", "weg", "plein", "gracht", "kade", "dijk", "singel", "steeg", "pad", "dreef"];
const STREET_KIND_EN: &[&str] =
    &["st", "rd", "ave", "blvd", "dr", "ln", "ct", "sq", "pl", "way", "terrace", "crescent", "close", "parkway", "pkwy", "hwy"];
const STREET_KIND_FR: &[&str] = &["rue", "av", "bd", "pl", "allee", "chemin", "impasse", "quai", "cours", "route", "passage", "faubourg"];
const STREET_KIND_ES: &[&str] = &["calle", "av", "plaza", "paseo", "pasaje", "camino", "carrera", "ronda"];
const STREET_KIND_IT: &[&str] = &["via", "viale", "pza", "corso", "largo", "vicolo", "strada"];
const STREET_KIND_PT: &[&str] = &["r", "av", "praca", "travessa", "estrada", "alameda"];
const STREET_KIND_PL: &[&str] =
    &["ulica", "aleja", "aleje", "plac", "osiedle", "rynek", "bulwar", "skwer", "rondo", "droga", "szosa", "wybrzeze", "trakt", "pasaz"];
const STREET_KIND_CS: &[&str] = &["ulice", "namesti", "trida", "nabrezi", "sidliste", "cesta", "alej", "sad", "sady", "pasaz"];
const STREET_KIND_SK: &[&str] = &["ulica", "namestie", "trieda", "nabrezie", "sidlisko", "cesta", "alej"];
const STREET_KIND_RU: &[&str] = &[
    "улица",
    "переулок",
    "проспект",
    "набережная",
    "бульвар",
    "площадь",
    "шоссе",
    "тупик",
    "проезд",
    "аллея",
    "тракт",
    "линия",
    "вал",
    "спуск",
];
const STREET_KIND_UK: &[&str] =
    &["вулиця", "провулок", "проспект", "набережна", "бульвар", "площа", "шосе", "тупик", "проізд", "алея", "узвіз", "маидан"];
const STREET_KIND_KK: &[&str] = &["көшесі", "даңғылы", "орамы", "алаңы", "тасжолы", "жолы", "тұиығы"];
const STREET_KIND_TR: &[&str] = &["caddesi", "cadde", "sokak", "sokagi", "bulvari", "bulvar", "meydani", "yolu"];
const STREET_KIND_BG: &[&str] = &["улица", "булевард", "площад"];
const STREET_KIND_YU: &[&str] = &["ulica", "bulevar", "trg", "cesta", "улица", "булевар"];
const STREET_KIND_RO: &[&str] = &["strada", "bulevardul", "soseaua", "calea", "aleea", "piata", "intrarea", "splaiul", "drumul", "pasajul"];
const STREET_KIND_HU: &[&str] = &["utca", "ut", "ter", "korut", "rakpart", "sugarut", "setany", "koz", "sor", "fasor", "dulo"];
const STREET_KIND_EL: &[&str] = &["οδοσ", "λεωφοροσ", "πλατεια", "παροδοσ", "παραλια", "ακτη", "leoforos", "odos"];
const STREET_KIND_SV: &[&str] = &["gatan", "vagen", "platsen", "torget", "grand", "allen", "stigen", "esplanaden"];
const STREET_KIND_NO: &[&str] = &["gata", "gate", "veien", "vei", "vegen", "plass", "torget", "alle"];
const STREET_KIND_DA: &[&str] = &["gade", "vej", "alle", "boulevard", "plads", "torv", "strade", "sti"];
const STREET_KIND_FI: &[&str] = &["katu", "tie", "polku", "kuja", "tori", "aukio", "raitti", "bulevardi", "ranta"];
const STREET_KIND_LT: &[&str] = &["gatve", "g", "prospektas", "pr", "aleja", "al", "plentas", "aikste", "skersgatvis", "takas", "kelias"];
const STREET_KIND_LV: &[&str] = &["iela", "bulvaris", "prospekts", "gatve", "laukums", "aleja", "dambis", "krastmala"];
const STREET_KIND_ET: &[&str] = &["tanav", "maantee", "puiestee", "tee", "plats", "valjak"];
const STREET_KIND_ID: &[&str] = &["jalan", "jl", "jln", "gang", "gg", "lorong", "persiaran", "lebuh", "lebuhraya", "taman"];
const STREET_KIND_VI: &[&str] = &["duong", "pho", "ngo", "hem", "ngach"];
const STREET_KIND_AR: &[&str] = &["شارع", "طريق", "ميدان", "جاده", "زقاق", "ساحه"];
const STREET_KIND_HE: &[&str] = &["רחוב", "שדרות", "דרך", "סמטה", "כיכר", "כביש"];
const STREET_KIND_UZ: &[&str] = &["kochasi", "kuchasi", "shohkochasi", "кучаси"];
const STREET_KIND_AZ: &[&str] = &["kucesi", "prospekti", "dongesi", "meydani", "yolu"];
const STREET_KIND_IS: &[&str] = &["gata", "braut", "vegur", "stigur", "torg"];
const STREET_KIND_SQ: &[&str] = &["rruga", "bulevardi", "sheshi", "lagjja"];
const STREET_KIND_KA: &[&str] = &["ქუჩა", "გამზირი", "ჩიხი", "შესახვევი", "მოედანი"];
const STREET_KIND_HY: &[&str] = &["փողոց", "պողոտա", "նրբանցք", "հրապարակ"];
const STREET_KIND_FA: &[&str] = &["خيابان", "كوچه", "بلوار", "ميدان", "بزرگراه"];
const STREET_KIND_TH: &[&str] = &[];
const STREET_KIND_KO: &[&str] = &["대로", "로", "길"];
const STREET_KIND_TL: &[&str] = &["barangay", "subdivision", "kalye"];

const STREET_KIND_TABLES: [&[&str]; 40] = [
    STREET_KIND_DE,
    STREET_KIND_EN,
    STREET_KIND_FR,
    STREET_KIND_NL,
    STREET_KIND_ES,
    STREET_KIND_PT,
    STREET_KIND_IT,
    STREET_KIND_PL,
    STREET_KIND_CS,
    STREET_KIND_SK,
    STREET_KIND_RU,
    STREET_KIND_UK,
    STREET_KIND_KK,
    STREET_KIND_TR,
    STREET_KIND_BG,
    STREET_KIND_YU,
    STREET_KIND_RO,
    STREET_KIND_HU,
    STREET_KIND_EL,
    STREET_KIND_SV,
    STREET_KIND_NO,
    STREET_KIND_DA,
    STREET_KIND_FI,
    STREET_KIND_LT,
    STREET_KIND_LV,
    STREET_KIND_ET,
    STREET_KIND_ID,
    STREET_KIND_VI,
    STREET_KIND_AR,
    STREET_KIND_HE,
    STREET_KIND_UZ,
    STREET_KIND_AZ,
    STREET_KIND_IS,
    STREET_KIND_SQ,
    STREET_KIND_KA,
    STREET_KIND_HY,
    STREET_KIND_FA,
    STREET_KIND_TH,
    STREET_KIND_KO,
    STREET_KIND_TL,
];

/// Whether `w` (in canonical index form) is a generic thoroughfare kind word for `langs` (e.g. `strasse`,
/// `gasse`, `weg`, `allee`, `platz`, `promenade` in German, `ulica` in Polish, `улица`/`переулок` in Russian,
/// `көшесі` in Kazakh, `jalan` in Indonesian/Malay, `شارع` in Arabic, `רחוב` in Hebrew).
pub fn is_street_kind(w: &str, mut langs: u64) -> bool {
    if langs == 0 || w.len() > 24 {
        return false;
    }
    while langs != 0 {
        let idx = langs.trailing_zeros() as usize;
        langs &= langs - 1;
        if let Some(&t) = STREET_KIND_TABLES.get(idx) {
            if t.contains(&w) {
                return true;
            }
        }
    }
    false
}

/// Administrative settlement/municipality type qualifiers that official address registers often append after a
/// town name (`Rakvere linn`, `Narva linn`, `Schöppenstedt, Stadt`, `Gelvonų mstl.`). Language-gated so words
/// like Estonian `linn` or Lithuanian `mstl` never affect unrelated countries.
const ADMIN_QUAL_DE: &[&str] = &[
    "stadt",
    "gemeinde",
    "markt",
    "marktgemeinde",
    "stadtgemeinde",
    "ortsteil",
    "stadtteil",
    "samtgemeinde",
    "verbandsgemeinde",
    "landkreis",
    "kreis",
];
const ADMIN_QUAL_ET: &[&str] = &["linn", "vald", "alev", "alevik", "kula", "asula", "linnaosa"];
/// English ordinal suffix (`"st"`, `"nd"`, `"rd"`, `"th"`) for a positive integer `n`.
fn english_ordinal_suffix(n: u32) -> &'static str {
    match n % 100 {
        11..=13 => "th",
        _ => match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    }
}

/// Whether `s` is an English ordinal number (`1st`, `2nd`, `3rd`, `4th`, `14th`, `42nd`, `52nd`, `125th`, ...).
pub fn is_english_ordinal(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 3 || b.len() > 6 || !b[0].is_ascii_digit() || b[0] == b'0' {
        return false;
    }
    let digits = b.len() - 2;
    if !b[..digits].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let Ok(n) = s[..digits].parse::<u32>() else { return false };
    n > 0 && s[digits..].eq_ignore_ascii_case(english_ordinal_suffix(n))
}

/// Query-time English cardinal -> ordinal alias (`"52"` -> `"52nd"`, `"1"` -> `"1st"`, `"42"` -> `"42nd"`),
/// gated to English shards so suffix-less numbered street queries (`"746 52 St"`, `"123 West 42 Street"`)
/// match indexed ordinal streets (`"52nd Street"`, `"West 42nd Street"`) on existing shards without
/// rebuilding (#75). Intentionally one-way (cardinal -> ordinal only) so ordinal queries (`"3rd Ave"`) do
/// not pull in unrelated bare numbers (`"Community Board 3"`, `"Ward 3"`, `"Route 3"`).
pub fn ordinal_alt(w: &str, langs: u64) -> Option<String> {
    if langs & EN == 0 {
        return None;
    }
    let b = w.as_bytes();
    if b.is_empty() || b.len() > 3 || b[0] == b'0' || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n: u32 = w.parse().ok()?;
    let suf = english_ordinal_suffix(n);
    let mut out = String::with_capacity(b.len() + 2);
    out.push_str(w);
    out.push_str(suf);
    Some(out)
}

fn is_bare_street_num(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=3).contains(&b.len()) && b[0] != b'0' && b.iter().all(u8::is_ascii_digit)
}

fn is_en_numbered_street_kind(s: &str) -> bool {
    if s.len() < 2 || s.len() > 9 || !s.is_ascii() {
        return false;
    }
    const KINDS: &[&str] = &[
        "st",
        "street",
        "ave",
        "av",
        "avenue",
        "rd",
        "road",
        "blvd",
        "boulevard",
        "pl",
        "place",
        "ln",
        "lane",
        "dr",
        "drive",
        "ct",
        "court",
        "terrace",
        "way",
        "pkwy",
        "parkway",
        "cir",
        "circle",
        "sq",
        "square",
    ];
    KINDS.iter().any(|k| s.eq_ignore_ascii_case(k))
}

fn is_en_cardinal_dir(s: &str) -> bool {
    const DIRS: &[&str] = &["n", "s", "e", "w", "north", "south", "east", "west"];
    s.len() <= 5 && DIRS.iter().any(|d| s.eq_ignore_ascii_case(d))
}

fn is_en_any_dir(s: &str) -> bool {
    const INTER: &[&str] = &["ne", "nw", "se", "sw", "northeast", "northwest", "southeast", "southwest"];
    is_en_cardinal_dir(s) || (s.len() <= 9 && INTER.iter().any(|d| s.eq_ignore_ascii_case(d)))
}

/// Query-time Swedish compound street-suffix abbreviation expansions (`Götabergsg.` -> `gotabergsgatan`,
/// `Östersnäsv.` -> `ostersnasvagen`, `Centrumv.` -> `centrumvagen`, `...gr.` -> `...grand`/`...granden`,
/// `...pl.` -> `...platsen`/`...plan`), gated to Swedish shards (`langs & SV != 0`) and called only when
/// `w` is not itself an exact dictionary word so existing shards work without rebuilding.
pub fn sv_street_suffix_alts(w: &str, langs: u64) -> Vec<String> {
    if langs & SV == 0 || w.len() < 4 || !w.is_ascii() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if w.ends_with("gr") && w.len() >= 5 {
        out.push(format!("{w}and"));
        out.push(format!("{w}anden"));
    } else if w.ends_with("pl") && w.len() >= 5 {
        out.push(format!("{w}atsen"));
        out.push(format!("{w}an"));
    } else if w.ends_with('g') {
        out.push(format!("{w}atan"));
    } else if w.ends_with('v') {
        out.push(format!("{w}agen"));
    }
    out
}

/// When a misspelled street-type word (`boulvard`, `avenu`, `stret`, `piaza`, `avenda`) is within 1 edit
/// of a long form that `words()` canonicalizes to a short token (`boulevard -> bd`, `street -> st`,
/// `piazza -> pza`, `avenida -> av`), return the short canonical token(s) so typo expansion still reaches it
/// even though the long form is not stored in the shard dictionary (#76).
/// Short long-forms (`<= 5` bytes like `place`, `road`, `drive`) only trigger when `w` is absent from the
/// dictionary (`exact_missing`) so real words like French `plage` or English `plate` never turn into `pl`.
pub fn typo_abbr_canons(w: &str, langs: u64, exact_missing: bool) -> Vec<&'static str> {
    if langs == 0 || w.chars().count() < 4 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rem = langs;
    while rem != 0 {
        let bit = rem.trailing_zeros() as usize;
        rem &= rem - 1;
        if let Some(&table) = ABBR_TABLES.get(bit) {
            for &(from, to) in table {
                if from.len() >= 4
                    && to.len() < from.len()
                    && (from.len() >= 6 || exact_missing)
                    && word_distance(w, from, 1) == Some(1)
                    && !out.contains(&to)
                {
                    out.push(to);
                }
            }
        }
    }
    out
}

/// French `-ic` -> `-ique` spelling bridge (`republic -> republique`, `atlantic -> atlantique`,
/// `olympic -> olympique`, `public -> publique`, `clinic -> clinique`) for Pass-2 typo expansion (#76).
pub fn fr_ic_ique_alt(w: &str, langs: u64) -> Option<String> {
    if langs & FR != 0 && w.len() >= 5 && w.is_ascii() && w.ends_with("ic") {
        let mut out = String::with_capacity(w.len() + 2);
        out.push_str(&w[..w.len() - 1]);
        out.push_str("que");
        Some(out)
    } else {
        None
    }
}

/// Short articles and prepositions inside street names (`Place du Capitole`, `Rue de la République`,
/// `Avenue des Champs-Élysées`, `Straße des 17. Juni`, `Via della Pace`) that do not identify a street
/// on their own when combined only with a generic street-kind word (#76).
pub fn is_street_connector(w: &str) -> bool {
    matches!(
        w,
        "de" | "du"
            | "des"
            | "la"
            | "le"
            | "les"
            | "d"
            | "l"
            | "au"
            | "aux"
            | "et"
            | "of"
            | "the"
            | "and"
            | "der"
            | "die"
            | "das"
            | "dem"
            | "den"
            | "am"
            | "an"
            | "im"
            | "in"
            | "zu"
            | "zum"
            | "zur"
            | "von"
            | "vom"
            | "di"
            | "del"
            | "della"
            | "delle"
            | "dei"
            | "degli"
            | "da"
            | "do"
            | "dos"
            | "el"
            | "los"
            | "las"
            | "van"
            | "het"
    )
}

/// Full folded state/province names for standard postal abbreviations in US, AU, CA, and BR.
/// Matched against `adm.state` at query time so addresses using 2-3 letter postal codes (`CA`,
/// `NSW`, `QLD`, `ON`, `SP`) match OSM streets whose admin boundaries store full state names
/// (`California`, `New South Wales`, `Queensland`, `Ontario`, `São Paulo`) without rebuilding shards.
pub fn state_abbr_names(cc: &str, abbr: &str) -> Option<&'static [&'static str]> {
    match cc {
        "us" => match abbr {
            "al" => Some(&["alabama"]),
            "ak" => Some(&["alaska"]),
            "az" => Some(&["arizona"]),
            "ar" => Some(&["arkansas"]),
            "ca" => Some(&["california"]),
            "co" => Some(&["colorado"]),
            "ct" => Some(&["connecticut"]),
            "dc" => Some(&["district of columbia"]),
            "de" => Some(&["delaware"]),
            "fl" => Some(&["florida"]),
            "ga" => Some(&["georgia"]),
            "hi" => Some(&["hawaii"]),
            "id" => Some(&["idaho"]),
            "il" => Some(&["illinois"]),
            "in" => Some(&["indiana"]),
            "ia" => Some(&["iowa"]),
            "ks" => Some(&["kansas"]),
            "ky" => Some(&["kentucky"]),
            "la" => Some(&["louisiana"]),
            "me" => Some(&["maine"]),
            "md" => Some(&["maryland"]),
            "ma" => Some(&["massachusetts"]),
            "mi" => Some(&["michigan"]),
            "mn" => Some(&["minnesota"]),
            "ms" => Some(&["mississippi"]),
            "mo" => Some(&["missouri"]),
            "mt" => Some(&["montana"]),
            "ne" => Some(&["nebraska"]),
            "nv" => Some(&["nevada"]),
            "nh" => Some(&["new hampshire"]),
            "nj" => Some(&["new jersey"]),
            "nm" => Some(&["new mexico"]),
            "ny" => Some(&["new york"]),
            "nc" => Some(&["north carolina"]),
            "nd" => Some(&["north dakota"]),
            "oh" => Some(&["ohio"]),
            "ok" => Some(&["oklahoma"]),
            "or" => Some(&["oregon"]),
            "pa" => Some(&["pennsylvania"]),
            "pr" => Some(&["puerto rico"]),
            "ri" => Some(&["rhode island"]),
            "sc" => Some(&["south carolina"]),
            "sd" => Some(&["south dakota"]),
            "tn" => Some(&["tennessee"]),
            "tx" => Some(&["texas"]),
            "ut" => Some(&["utah"]),
            "vt" => Some(&["vermont"]),
            "va" => Some(&["virginia"]),
            "wa" => Some(&["washington"]),
            "wv" => Some(&["west virginia"]),
            "wi" => Some(&["wisconsin"]),
            "wy" => Some(&["wyoming"]),
            _ => None,
        },
        "au" => match abbr {
            "nsw" => Some(&["new south wales"]),
            "vic" => Some(&["victoria"]),
            "qld" => Some(&["queensland"]),
            "wa" => Some(&["western australia"]),
            "sa" => Some(&["south australia"]),
            "tas" => Some(&["tasmania"]),
            "act" => Some(&["australian capital territory"]),
            "nt" => Some(&["northern territory"]),
            _ => None,
        },
        "ca" => match abbr {
            "ab" => Some(&["alberta"]),
            "bc" => Some(&["british columbia", "colombie britannique"]),
            "mb" => Some(&["manitoba"]),
            "nb" => Some(&["new brunswick", "nouveau brunswick"]),
            "nl" => Some(&["newfoundland and labrador", "terre neuve et labrador"]),
            "ns" => Some(&["nova scotia", "nouvelle ecosse"]),
            "nt" => Some(&["northwest territories", "territoires du nord ouest"]),
            "nu" => Some(&["nunavut"]),
            "on" => Some(&["ontario"]),
            "pe" => Some(&["prince edward island", "ile du prince edouard"]),
            "qc" => Some(&["quebec"]),
            "sk" => Some(&["saskatchewan"]),
            "yt" => Some(&["yukon"]),
            _ => None,
        },
        "br" => match abbr {
            "ac" => Some(&["acre"]),
            "al" => Some(&["alagoas"]),
            "ap" => Some(&["amapa"]),
            "am" => Some(&["amazonas"]),
            "ba" => Some(&["bahia"]),
            "ce" => Some(&["ceara"]),
            "df" => Some(&["distrito federal"]),
            "es" => Some(&["espirito santo"]),
            "go" => Some(&["goias"]),
            "ma" => Some(&["maranhao"]),
            "mt" => Some(&["mato grosso"]),
            "ms" => Some(&["mato grosso do sul"]),
            "mg" => Some(&["minas gerais"]),
            "pa" => Some(&["para"]),
            "pb" => Some(&["paraiba"]),
            "pr" => Some(&["parana"]),
            "pe" => Some(&["pernambuco"]),
            "pi" => Some(&["piaui"]),
            "rj" => Some(&["rio de janeiro"]),
            "rn" => Some(&["rio grande do norte"]),
            "rs" => Some(&["rio grande do sul"]),
            "ro" => Some(&["rondonia"]),
            "rr" => Some(&["roraima"]),
            "sc" => Some(&["santa catarina"]),
            "sp" => Some(&["sao paulo"]),
            "se" => Some(&["sergipe"]),
            "to" => Some(&["tocantins"]),
            _ => None,
        },
        _ => None,
    }
}

pub fn state_abbr_matches(cc: &str, abbr: &str, state_name: &str) -> bool {
    let Some(targets) = state_abbr_names(cc, abbr) else {
        return false;
    };
    if state_name.is_ascii() && !state_name.contains('-') {
        targets.iter().any(|&t| state_name.eq_ignore_ascii_case(t))
    } else {
        let folded = fold(state_name);
        targets.iter().any(|&t| folded == t)
    }
}

/// Whether `suf` after `<digits>-` is an ordinal suffix used in numbered street names (Lithuanian `3-ioji`,
/// `3-oji`, `1-asis`, `3-iasis`; English `1-st`, `2-nd`, `3-rd`, `4-th`; French `1-er`, `2-eme`; Cyrillic
/// `3-я`, `2-й`, `3-ая`, `2-ой`). Excludes nouns like Japanese `3-chome` and numeric ranges like `12-14`.
fn is_hyphen_ordinal_suffix(suf: &str) -> bool {
    if suf.is_empty() || suf.len() > 8 {
        return false;
    }
    let low = fold(suf);
    matches!(
        low.as_str(),
        "oji"
            | "ioji"
            | "asis"
            | "iasis"
            | "st"
            | "nd"
            | "rd"
            | "th"
            | "er"
            | "re"
            | "eme"
            | "me"
            | "te"
            | "ste"
            | "я"
            | "и"
            | "е"
            | "ая"
            | "ии"
            | "ое"
            | "ои"
            | "ыи"
    )
}

const ADMIN_QUAL_LT: &[&str] =
    &["mstl", "miestelis", "miestas", "m", "kaimas", "k", "seniunija", "sen", "raj", "rajonas", "savivaldybe", "sav"];
const ADMIN_QUAL_LV: &[&str] = &["novads", "pagasts", "pilseta", "ciems", "nov", "pag"];
const ADMIN_QUAL_PL: &[&str] = &["gmina", "gm", "miasto", "wies", "powiat"];
const ADMIN_QUAL_CS: &[&str] = &["obec", "mesto", "okres"];
const ADMIN_QUAL_SK: &[&str] = &["obec", "mesto", "okres"];
const ADMIN_QUAL_HU: &[&str] = &["varos", "kozseg", "nagykozseg", "kerulet", "ker"];
const ADMIN_QUAL_FR: &[&str] = &["commune", "arrondissement"];
const ADMIN_QUAL_NL: &[&str] = &["gemeente"];
const ADMIN_QUAL_IT: &[&str] = &["comune", "frazione"];
const ADMIN_QUAL_ES: &[&str] = &["municipio", "ayuntamiento"];
const ADMIN_QUAL_PT: &[&str] = &["freguesia", "concelho", "municipio"];
const ADMIN_QUAL_SV: &[&str] = &["kommun"];
const ADMIN_QUAL_NO: &[&str] = &["kommune"];
const ADMIN_QUAL_DA: &[&str] = &["kommune"];
const ADMIN_QUAL_FI: &[&str] = &["kunta", "kaupunki"];
const ADMIN_QUAL_YU: &[&str] = &["obcina", "opcina", "opstina", "grad"];
const ADMIN_QUAL_RO: &[&str] = &["comuna", "municipiul", "oras", "sat"];

/// Whether `w` (in canonical index form) is a trailing administrative settlement qualifier for `langs`.
pub fn is_admin_qualifier(w: &str, langs: u64) -> bool {
    if langs == 0 || w.len() > 20 {
        return false;
    }
    (langs & DE != 0 && ADMIN_QUAL_DE.contains(&w))
        || (langs & ET != 0 && ADMIN_QUAL_ET.contains(&w))
        || (langs & LT != 0 && ADMIN_QUAL_LT.contains(&w))
        || (langs & LV != 0 && ADMIN_QUAL_LV.contains(&w))
        || (langs & PL != 0 && ADMIN_QUAL_PL.contains(&w))
        || (langs & CS != 0 && ADMIN_QUAL_CS.contains(&w))
        || (langs & SK != 0 && ADMIN_QUAL_SK.contains(&w))
        || (langs & HU != 0 && ADMIN_QUAL_HU.contains(&w))
        || (langs & FR != 0 && ADMIN_QUAL_FR.contains(&w))
        || (langs & NL != 0 && ADMIN_QUAL_NL.contains(&w))
        || (langs & IT != 0 && ADMIN_QUAL_IT.contains(&w))
        || (langs & ES != 0 && ADMIN_QUAL_ES.contains(&w))
        || (langs & PT != 0 && ADMIN_QUAL_PT.contains(&w))
        || (langs & SV != 0 && ADMIN_QUAL_SV.contains(&w))
        || (langs & NO != 0 && ADMIN_QUAL_NO.contains(&w))
        || (langs & DA != 0 && ADMIN_QUAL_DA.contains(&w))
        || (langs & FI != 0 && ADMIN_QUAL_FI.contains(&w))
        || (langs & YU != 0 && ADMIN_QUAL_YU.contains(&w))
        || (langs & RO != 0 && ADMIN_QUAL_RO.contains(&w))
}

/// Maximum custom street-type synonym pairs stored in one shard's metadata.
pub const MAX_SYNONYMS: usize = 4096;

/// Looks up `w` in sorted custom `(abbr, canonical)` synonyms and returns either the canonical target or `w`.
/// Zero heap allocations and zero cost when `synonyms` is empty.
#[inline]
pub fn synonym_of<'a>(w: &'a str, synonyms: &'a [(String, String)]) -> &'a str {
    if synonyms.is_empty() {
        return w;
    }
    match synonyms.binary_search_by(|(from, _)| from.as_str().cmp(w)) {
        Ok(i) => synonyms[i].1.as_str(),
        Err(_) => w,
    }
}

/// Applies sorted custom `(abbr, canonical)` synonyms in place. Zero cost when `synonyms` is empty.
#[inline]
pub fn apply_synonyms(words: &mut [String], synonyms: &[(String, String)]) {
    if synonyms.is_empty() {
        return;
    }
    for w in words.iter_mut() {
        if let Ok(i) = synonyms.binary_search_by(|(from, _)| from.as_str().cmp(w.as_str())) {
            w.clone_from(&synonyms[i].1);
        }
    }
}

/// Loads custom street-type synonyms from a TSV file for `tachyon build --street-synonyms <file.tsv>`.
/// Each non-empty, non-`#` line has either:
/// - `abbr<TAB>canonical` (applies to every shard via key `"*"`)
/// - `cc<TAB>abbr<TAB>canonical` (applies only to country `cc`, or `"*"` for all shards)
pub fn load_synonyms(path: &std::path::Path) -> Result<std::collections::BTreeMap<String, Vec<(String, String)>>, String> {
    const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!("{}: file exceeds 4 MB limit", path.display()));
    }
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut by_cc: std::collections::BTreeMap<String, Vec<(String, String)>> = std::collections::BTreeMap::new();
    for (lineno, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        let (cc, raw_from, raw_to) = match cols.as_slice() {
            [a, b] => ("*".to_string(), *a, *b),
            [c, a, b] => (c.to_ascii_lowercase(), *a, *b),
            _ => return Err(format!("{}:{}: expected 2 or 3 tab-separated columns", path.display(), lineno + 1)),
        };
        let from = fold(raw_from);
        let to = fold(raw_to);
        if from.is_empty() || to.is_empty() || from.contains(' ') || to.contains(' ') {
            return Err(format!("{}:{}: synonym keys and targets must be single words", path.display(), lineno + 1));
        }
        if from == to {
            continue;
        }
        let entry = by_cc.entry(cc).or_default();
        if entry.len() >= MAX_SYNONYMS {
            return Err(format!("{}: exceeds {MAX_SYNONYMS} synonyms for one country", path.display()));
        }
        entry.push((from, to));
    }
    for list in by_cc.values_mut() {
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list.dedup_by(|a, b| a.0 == b.0);
    }
    Ok(by_cc)
}

/// Merges wildcard `"*"` and country-specific synonyms into one sorted, deduplicated list for `cc`.
pub fn synonyms_for_cc(map: &std::collections::BTreeMap<String, Vec<(String, String)>>, cc: &str) -> Vec<(String, String)> {
    let mut merged: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    if let Some(global) = map.get("*") {
        for (k, v) in global {
            merged.insert(k.clone(), v.clone());
        }
    }
    if let Some(local) = map.get(cc) {
        for (k, v) in local {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged.into_iter().take(MAX_SYNONYMS).collect()
}

/// The last part of a compound street or place name: "mariahilferstrasse" is ("mariahilfer", "strasse").
pub fn split_suffix(w: &str, langs: u64) -> Option<(&str, &'static str)> {
    for (l, list) in [(DE, SUFFIX_DE), (NL, SUFFIX_NL)] {
        if langs & l == 0 {
            continue;
        }
        for s in list {
            if w.len() >= s.len() + 3 && w.ends_with(s) && w.is_char_boundary(w.len() - s.len()) {
                return Some((&w[..w.len() - s.len()], s));
            }
        }
    }
    None
}

/// The letters a word has, one bit each: a word missing more of the query's letters than the typos allowed
/// cannot be a match, and that takes one AND and one popcount to know.
pub fn mask(w: &str) -> u64 {
    let mut m = 0u64;
    for c in w.chars() {
        m |= match c {
            'a'..='z' => 1 << (c as u8 - b'a'),
            '0'..='9' => 1 << (26 + c as u8 - b'0'),
            c => 1 << (36 + (c as u32 % 28)),
        };
    }
    m
}

/// `mask` folded onto 32 bits (a v4 shard of layout revision 2 stores this). Each folded bit stands for one or two
/// letters, so a word passes the letter test folded whenever it passes it whole: the filter lets through as many
/// words or more, never fewer.
pub fn fold_mask(m: u64) -> u32 {
    (m | m >> 32) as u32
}

/// The pairs of neighbouring letters a word has, hashed onto 64 bits. One typo destroys at most three pairs, so
/// a word that lacks more of the query's pairs than that is no match; this sieve passes far fewer words than
/// the letters alone.
pub fn pairs(w: &str) -> u64 {
    let mut m = 0u64;
    let mut prev = None;
    for c in w.chars() {
        if let Some(p) = prev {
            let h = (p as u32).wrapping_mul(0x9E37_79B1) ^ (c as u32).wrapping_mul(0x85EB_CA6B);
            m |= 1 << ((h.wrapping_mul(0xC2B2_AE35) >> 26) & 63);
        }
        prev = Some(c);
    }
    m
}

/// Optimal string alignment distance (a swapped pair of letters is one typo), or None beyond `max`.
/// Works on the stack; words longer than 63 units are never close.
pub fn osa<T: Copy + PartialEq>(a: &[T], b: &[T], max: usize) -> Option<usize> {
    let (n, m) = (a.len(), b.len());
    if n.abs_diff(m) > max {
        return None;
    }
    if n == 0 || m == 0 {
        return (n.max(m) <= max).then_some(n.max(m));
    }
    const W: usize = 64;
    if m + 1 > W {
        return None;
    }
    let mut pp = [0usize; W];
    let mut p = [0usize; W];
    for (j, x) in p.iter_mut().enumerate().take(m + 1) {
        *x = j;
    }
    let mut c = [0usize; W];
    for i in 1..=n {
        c[0] = i;
        let mut row_min = c[0];
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (p[j] + 1).min(c[j - 1] + 1).min(p[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(pp[j - 2] + 1);
            }
            c[j] = v;
            row_min = row_min.min(v);
        }
        if row_min > max {
            return None;
        }
        std::mem::swap(&mut pp, &mut p);
        std::mem::swap(&mut p, &mut c);
    }
    (p[m] <= max).then_some(p[m])
}

/// `osa` on two words: bytes when both are ASCII, characters otherwise.
pub fn word_distance(a: &str, b: &str, max: usize) -> Option<usize> {
    if a.is_ascii() && b.is_ascii() {
        return osa(a.as_bytes(), b.as_bytes(), max);
    }
    let mut x = [' '; 64];
    let mut y = [' '; 64];
    let (mut n, mut m) = (0, 0);
    for c in a.chars().take(64) {
        x[n] = c;
        n += 1;
    }
    for c in b.chars().take(64) {
        y[m] = c;
        m += 1;
    }
    osa(&x[..n], &y[..m], max)
}

/// "1.mája" → "1. mája": a space after a number's dot when a letter follows it directly.
pub fn space_after_ordinal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    let mut chars = s.chars().peekable();
    let mut prev_digit = false;
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '.' && prev_digit && chars.peek().is_some_and(|n| n.is_alphabetic()) {
            out.push(' ');
        }
        prev_digit = c.is_ascii_digit();
    }
    out
}

fn has_ordinal_without_space(s: &str) -> bool {
    if !s.as_bytes().contains(&b'.') {
        return false;
    }
    let mut prev_digit = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '.' && prev_digit && chars.peek().is_some_and(|n| n.is_alphabetic()) {
            return true;
        }
        prev_digit = c.is_ascii_digit();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_uk_postcodes() {
        let p = parse("227 West George Street, G2 2ND Glasgow");
        assert_eq!(p.nums, vec![("227".to_string(), 3), ("g22nd".to_string(), 0)]);
        assert_eq!(words(&p.text, EN), vec!["west", "george", "st", "glasgow"]);
        let p = parse("10 Downing Street, London SW1A 2AA");
        assert_eq!(p.nums, vec![("10".to_string(), 2), ("sw1a2aa".to_string(), 0)]);
        let p = parse("3 Oxford Street, CA14 2AL Workington");
        assert_eq!(p.nums, vec![("3".to_string(), 1), ("ca142al".to_string(), 0)]);
        let p = parse("Kenmure Drive, G642RQ Glasgow");
        assert_eq!(p.nums, vec![("g642rq".to_string(), 0)]);
        // an outward code alone, or a word of that shape, stays text
        let p = parse("A1 Road, Newark");
        assert!(p.nums.is_empty());
    }

    #[test]
    fn parses_nl_postcodes_and_street_kinds() {
        let p = parse_for("Croeselaan 18 3521 CB Utrecht Nederland", PostcodeMode::Nl);
        assert_eq!(p.nums, vec![("18".to_string(), 2), ("3521cb".to_string(), 0)]);
        assert_eq!(words(&p.text, NL), vec!["croeselaan", "utrecht", "nederland"]);
        let p = parse_for("Croeselaan 18 3521cb Utrecht", PostcodeMode::Nl);
        assert_eq!(p.nums, vec![("18".to_string(), 2), ("3521cb".to_string(), 0)]);
        // PostNL excludes SA, SD, SS; punctuated abbreviations ("St.") stay text
        let p = parse_for("3521 SS Utrecht", PostcodeMode::Nl);
        assert_eq!(p.nums, vec![("3521".to_string(), 4)]);
        let p = parse_for("3521 St. Utrecht", PostcodeMode::Nl);
        assert_eq!(p.nums, vec![("3521".to_string(), 4)]);
        // Non-NL shards never merge 4-digit + 2-letter tokens ("3100 St Pölten", "1010 Am Graben", "1234 NE Main St")
        let p = parse("3100 St Pölten");
        assert_eq!(p.nums, vec![("3100".to_string(), 4)]);
        assert_eq!(words(&p.text, DE), vec!["sankt", "polten"]);
        let p = parse("1010 Am Graben");
        assert_eq!(p.nums, vec![("1010".to_string(), 4)]);
        assert_eq!(words(&p.text, DE), vec!["am", "graben"]);
        let p = parse("1234 NE Main St");
        assert_eq!(p.nums, vec![("1234".to_string(), 4)]);
        assert_eq!(words(&p.text, EN), vec!["ne", "main", "st"]);
        // Generic street kinds are language-gated
        assert!(is_street_kind("strasse", DE));
        assert!(is_street_kind("gasse", DE));
        assert!(is_street_kind("weg", DE));
        assert!(is_street_kind("allee", DE));
        assert!(!is_street_kind("kohler", DE));
        assert!(!is_street_kind("gasse", EN));
        assert!(is_street_kind("laan", NL));
    }

    #[test]
    fn a_date_street_without_a_space_is_not_a_house_number() {
        let (a, b) = (parse("9.mája 1788/26, Banská Bystrica"), parse("9. mája 1788/26, Banská Bystrica"));
        assert_eq!((a.text, a.nums, a.comma_at), (b.text, b.nums, b.comma_at));
        assert_eq!(space_after_ordinal("1.mája"), "1. mája");
        assert_eq!(space_after_ordinal("Nr.12 a 3.5"), "Nr.12 a 3.5");
    }

    #[test]
    fn parses_numbers() {
        let p = parse("Mariahilfer Straße 120, Wien");
        assert_eq!(p.nums, vec![("120".to_string(), 3)]);
        assert_eq!(words(&p.text, DE), vec!["mariahilfer", "strasse", "wien"]);
        let p = parse("国道266号, 熊本市");
        assert!(p.nums.is_empty());
        assert_eq!(words(&p.text, 0), vec!["国道", "266", "号", "熊本", "本市"]);
        let p = parse("丸の内１−９−１");
        assert_eq!(p.nums, vec![("191".to_string(), 1)]);
        assert_eq!(words(&p.text, 0), vec!["丸の", "の内"]);
        let p = parse("佐久市岩村田604番3号");
        assert_eq!(p.nums, vec![("6043".to_string(), 3)]);
        let p = parse("上小口一丁目3-54");
        assert_eq!(p.nums, vec![("354".to_string(), 1)]);
        assert_eq!(words(&p.text, 0), vec!["上小", "小口", "1", "丁目"]);
        let p = parse("US-101");
        assert_eq!(words(&p.text, EN), vec!["us", "101"]);
        assert_eq!(normalize_numbers("二十三番地"), "23");
        let p = parse("Sakuragaoka 3-chome");
        assert_eq!(words(&p.text, 0), vec!["sakuragaoka", "chome"]);
        assert_eq!(normalize_numbers("A23"), "A23");
        // spaced house-number letter suffixes ("12 a" -> "12a"), without merging across commas, abbreviations or postcodes
        let p = parse("Mariahilfer Straße 12 a, Wien");
        assert_eq!(p.nums, vec![("12a".to_string(), 2)]);
        assert_eq!(words(&p.text, DE), vec!["mariahilfer", "strasse", "wien"]);
        let p = parse("12 A Hauptstraße");
        assert_eq!(p.nums, vec![("12a".to_string(), 2)]);
        assert_eq!(words(&p.text, DE), vec!["hauptstrasse"]);
        let p = parse("Hauptstraße 12-14 b");
        assert_eq!(p.nums, vec![("1214b".to_string(), 2)]);
        let p = parse("Hauptstraße 12, a");
        assert_eq!(p.nums, vec![("12".to_string(), 2)]);
        assert_eq!(words(&p.text, DE), vec!["hauptstrasse", "a"]);
        let p = parse("1010 a");
        assert_eq!(p.nums, vec![("1010".to_string(), 4)]);
        assert_eq!(words(&p.text, DE), vec!["a"]);
        let p = parse("Hauptstraße 12 a. M.");
        assert_eq!(p.nums, vec![("12".to_string(), 2)]);
        assert_eq!(words(&p.text, DE), vec!["hauptstrasse", "a", "m"]);
        // cardinal directional prefixes after house numbers stay text ("350 N State St"), while trailing
        // house-number letters ("Hauptstraße 12 e", "12 e, Wien", "Hauptstraße 12 e Wien") still attach
        let p = parse("350 N State St Salt Lake City");
        assert_eq!(p.nums, vec![("350".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["n", "state", "st", "salt", "lake", "city"]);
        let p = parse("Salt Lake City, 350 N State St");
        assert_eq!(p.nums, vec![("350".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["salt", "lake", "city", "n", "state", "st"]);
        let p = parse("Salt Lake City 350 N State St");
        assert_eq!(p.nums, vec![("350".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["salt", "lake", "city", "n", "state", "st"]);
        let p = parse("Hauptstraße 12 e");
        assert_eq!(p.nums, vec![("12e".to_string(), 2)]);
        let p = parse("Hauptstraße 12 e, Wien");
        assert_eq!(p.nums, vec![("12e".to_string(), 2)]);
        let p = parse("Hauptstraße 12 e Wien");
        assert_eq!(p.nums, vec![("12e".to_string(), 2)]);
        let p = parse("12 e, Wien");
        assert_eq!(p.nums, vec![("12e".to_string(), 2)]);
        assert_eq!(p.comma_at, Some(0));
        // comma_at records the exact byte split after the first comma
        let p = parse("Am Graben 5, Wesel am Rhein");
        let at = p.comma_at.unwrap();
        assert_eq!(words(&p.text[..at], DE), vec!["am", "graben"]);
        assert_eq!(words(&p.text[at..], DE), vec!["wesel", "am", "rhein"]);
        let p = parse("Berlin, 10115");
        let at = p.comma_at.unwrap();
        assert_eq!(words(&p.text[..at], DE), vec!["berlin"]);
        assert!(words(&p.text[at..], DE).is_empty());
        assert_eq!(parse("Stephansplatz Wien").comma_at, None);
        // house-number prefixes (N°/Nº/Nr./No.), unit/apartment designators after a house number,
        // and missing space after abbreviation dot before house number
        let p = parse("PJE. LAS ACACIAS N°681 DEPTO 503, Santiago");
        assert_eq!(p.nums, vec![("681".to_string(), 3)]);
        assert_eq!(words(&p.text, ES), vec!["pasaje", "las", "acacias", "santiago"]);
        let p = parse("Gral. Baquedano Nº 42 Piso 3");
        assert_eq!(p.nums, vec![("42".to_string(), 2)]);
        assert_eq!(words(&p.text, ES), vec!["general", "baquedano"]);
        let p = parse("Pdte. Riesco 5561 Of 204");
        assert_eq!(p.nums, vec![("5561".to_string(), 4)]);
        assert_eq!(words(&p.text, ES), vec!["presidente", "riesco"]);
        let p = parse("Mariahilfer Straße 120 Top 5, 1070 Wien");
        assert_eq!(p.nums, vec![("120".to_string(), 3), ("1070".to_string(), 4)]);
        assert_eq!(words(&p.text, DE), vec!["mariahilfer", "strasse", "wien"]);
        let p = parse("Hauptstraße Nr. 12 Tür 4");
        assert_eq!(p.nums, vec![("12".to_string(), 2)]);
        assert_eq!(words(&p.text, DE), vec!["hauptstrasse"]);
        // unit word before any house number stays street name
        let p = parse("Top Street 5");
        assert_eq!(p.nums, vec![("5".to_string(), 1)]);
        assert_eq!(words(&p.text, EN), vec!["top", "st"]);
        // missing space after abbreviation dot before house number
        let p = parse("Giesbergstr.27, 34117 Kassel");
        assert_eq!(p.nums, vec![("27".to_string(), 2), ("34117".to_string(), 5)]);
        assert_eq!(words(&p.text, DE), vec!["giesbergstrasse", "kassel"]);
    }

    #[test]
    fn parses_us_numbered_and_ordinal_streets() {
        // Ordinal streets with leading/trailing house numbers and directional prefixes (#75)
        let p = parse("746 52nd St, Brooklyn, NY 11220");
        assert_eq!(p.nums, vec![("746".to_string(), 3), ("11220".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["52nd", "st", "brooklyn", "ny"]);

        let p = parse("746 52 St, Brooklyn, NY 11220");
        assert_eq!(p.nums, vec![("746".to_string(), 3), ("11220".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["52", "st", "brooklyn", "ny"]);

        let p = parse("123 W 42nd St, New York");
        assert_eq!(p.nums, vec![("123".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["w", "42nd", "st", "new", "york"]);

        let p = parse("123 West 42 Street Manhattan");
        assert_eq!(p.nums, vec![("123".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["west", "42", "st", "manhattan"]);

        let p = parse("123 W 42 St, New York");
        assert_eq!(p.nums, vec![("123".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["w", "42", "st", "new", "york"]);

        let p = parse("500 N 3rd St, Phoenix, AZ");
        assert_eq!(p.nums, vec![("500".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["n", "3rd", "st", "phoenix", "az"]);

        let p = parse("1350 14th St NW, Washington, DC 20005");
        assert_eq!(p.nums, vec![("1350".to_string(), 4), ("20005".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["14th", "st", "nw", "washington", "dc"]);

        let p = parse("14-33 30th Rd, Queens, NY 11102");
        assert_eq!(p.nums, vec![("1433".to_string(), 2), ("11102".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["30th", "rd", "queens", "ny"]);

        let p = parse("W 42nd St 123, New York");
        assert_eq!(p.nums, vec![("123".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["w", "42nd", "st", "new", "york"]);

        let p = parse("52nd St 746, 11220 Brooklyn");
        assert_eq!(p.nums, vec![("746".to_string(), 3), ("11220".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["52nd", "st", "brooklyn"]);

        let p = parse("52 St 746, 11220 Brooklyn");
        assert_eq!(p.nums, vec![("746".to_string(), 3), ("11220".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["52", "st", "brooklyn"]);

        let p = parse("350 S 400 E, Salt Lake City");
        assert_eq!(p.nums, vec![("350".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["s", "400", "e", "salt", "lake", "city"]);

        // Prefix street names and European house numbers must never be mistaken for numbered streets
        let p = parse("746 St Marks Ave, Brooklyn");
        assert_eq!(p.nums, vec![("746".to_string(), 3)]);
        assert_eq!(words(&p.text, EN), vec!["st", "marks", "ave", "brooklyn"]);

        let p = parse("5 Avenue Victor Hugo, Paris");
        assert_eq!(p.nums, vec![("5".to_string(), 1)]);
        assert_eq!(words(&p.text, FR), vec!["av", "victor", "hugo", "paris"]);

        let p = parse("5 Boulevard Haussmann, Paris");
        assert_eq!(p.nums, vec![("5".to_string(), 1)]);
        assert_eq!(words(&p.text, FR), vec!["bd", "haussmann", "paris"]);

        let p = parse("12 ter Rue de la Paix, Paris");
        assert_eq!(p.nums, vec![("12".to_string(), 2)]);

        let p = parse("12 St. Pöltner Straße, Wien");
        assert_eq!(p.nums, vec![("12".to_string(), 2)]);
        assert_eq!(words(&p.text, DE), vec!["sankt", "poltner", "strasse", "wien"]);

        let p = parse("10 Dr. Karl Renner Ring, Wien");
        assert_eq!(p.nums, vec![("10".to_string(), 2)]);

        let p = parse("Hauptstraße 12 e 1010 Wien");
        assert_eq!(p.nums, vec![("12e".to_string(), 2), ("1010".to_string(), 4)]);

        // UK postcodes ending in ordinal-like inward codes still parse as postcodes
        let p = parse("G2 2ND");
        assert_eq!(p.nums, vec![("g22nd".to_string(), 0)]);
        assert!(p.text.is_empty());

        // One-way cardinal -> ordinal expansion on English shards only
        assert_eq!(ordinal_alt("1", EN).as_deref(), Some("1st"));
        assert_eq!(ordinal_alt("2", EN).as_deref(), Some("2nd"));
        assert_eq!(ordinal_alt("3", EN).as_deref(), Some("3rd"));
        assert_eq!(ordinal_alt("11", EN).as_deref(), Some("11th"));
        assert_eq!(ordinal_alt("12", EN).as_deref(), Some("12th"));
        assert_eq!(ordinal_alt("13", EN).as_deref(), Some("13th"));
        assert_eq!(ordinal_alt("21", EN).as_deref(), Some("21st"));
        assert_eq!(ordinal_alt("52", EN).as_deref(), Some("52nd"));
        assert_eq!(ordinal_alt("52", DE), None);
        assert_eq!(ordinal_alt("3rd", EN), None);
        assert_eq!(ordinal_alt("0", EN), None);
        assert_eq!(ordinal_alt("1000", EN), None);
    }

    #[test]
    fn parses_zip4_units_sv_ru_and_au_unit_slash() {
        // US ZIP+4 normalizes to 5-digit ZIP
        let p = parse("16 N 7TH ST, MILES CITY, MT 59301-3110");
        assert_eq!(p.nums, vec![("16".to_string(), 2), ("59301".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["n", "7th", "st", "miles", "city", "mt"]);

        // Trailing ", Us" / ", GB" / ", AU" / ", NZ" stripped, while US states stay untouched
        assert_eq!(strip_country_qualifier("2201 18th St S, Fargo, Nd, Us"), Some(("2201 18th St S, Fargo, Nd", "us")));
        assert_eq!(strip_country_qualifier("10 Downing St, London, GB"), Some(("10 Downing St, London", "gb")));
        assert_eq!(strip_country_qualifier("10 George St, Sydney, AU"), Some(("10 George St, Sydney", "au")));
        assert_eq!(strip_country_qualifier("10 Queen St, Auckland, NZ"), Some(("10 Queen St, Auckland", "nz")));
        assert_eq!(strip_country_qualifier("100 Main St, Sacramento, CA"), None);
        assert_eq!(strip_country_qualifier("100 Main St, Newark, DE"), None);

        // US/CA/SE/RU/BR suite & unit labels (digits, single letters, alphanumeric, #unit, dotted)
        let p = parse("1809 Canton Rd, Ste 400, Marietta, GA 30066");
        assert_eq!(p.nums, vec![("1809".to_string(), 4), ("30066".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["canton", "rd", "marietta", "ga"]);

        let p = parse("1119 S Milliken Ave Ste G, Ontario, CA 91761");
        assert_eq!(p.nums, vec![("1119".to_string(), 4), ("91761".to_string(), 5)]);
        assert_eq!(words(&p.text, EN), vec!["s", "milliken", "ave", "ontario", "ca"]);

        let p = parse("3810 Taschereau Blvd #29, Greenfield Park, QC J4V 2H9");
        assert_eq!(p.nums, vec![("3810".to_string(), 4), ("j4v2h9".to_string(), 0)]);
        assert_eq!(words(&p.text, EN | FR), vec!["taschereau", "blvd", "greenfield", "park", "qc"]);

        // French "Ste Catherine" / "Ste Anne" must NOT be stripped as a suite label
        let p = parse("5 Rue Ste Catherine, Bordeaux");
        assert_eq!(p.nums, vec![("5".to_string(), 1)]);
        assert_eq!(words(&p.text, FR), vec!["rue", "ste", "catherine", "bordeaux"]);
        let p = parse("5 Rue Ste Anne, Paris");
        assert_eq!(words(&p.text, FR), vec!["rue", "ste", "anne", "paris"]);

        // Spaced European country-prefixed postcodes (SE/S/CZ/SK) and Swedish Lgh
        let p = parse_for("Tegelformsgatan 10, S-431 36 Mölndal, Sweden", PostcodeMode::Spaced5);
        assert_eq!(p.nums, vec![("10".to_string(), 2), ("43136".to_string(), 5)]);
        assert_eq!(words(&p.text, SV), vec!["tegelformsgatan", "molndal", "sweden"]);

        let p = parse_for("Nedre Vagen 100 SE-975 92, Lulea", PostcodeMode::Spaced5);
        assert_eq!(p.nums, vec![("100".to_string(), 3), ("97592".to_string(), 5)]);
        assert_eq!(words(&p.text, SV), vec!["nedre", "vagen", "lulea"]);

        let p = parse_for("Lerbrannarg 5 A Lgh 1302, Gothenburg, 43148", PostcodeMode::Spaced5);
        assert_eq!(p.nums, vec![("5a".to_string(), 1), ("43148".to_string(), 5)]);
        assert_eq!(words(&p.text, SV), vec!["lerbrannarg", "gothenburg"]);

        assert_eq!(sv_street_suffix_alts("gotabergsg", SV), vec!["gotabergsgatan"]);
        assert_eq!(sv_street_suffix_alts("ostersnasv", SV), vec!["ostersnasvagen"]);
        assert!(sv_street_suffix_alts("gotabergsg", DE).is_empty());

        // Postal state/province abbreviations (US, AU, CA, BR)
        assert!(state_abbr_matches("us", "ca", "California"));
        assert!(state_abbr_matches("us", "nd", "North Dakota"));
        assert!(state_abbr_matches("us", "dc", "District of Columbia"));
        assert!(!state_abbr_matches("us", "nc", "South Carolina"));
        assert!(state_abbr_matches("au", "nsw", "New South Wales"));
        assert!(state_abbr_matches("au", "qld", "Queensland"));
        assert!(state_abbr_matches("ca", "qc", "Québec"));
        assert!(state_abbr_matches("ca", "pe", "Île-du-Prince-Édouard"));
        assert!(state_abbr_matches("br", "sp", "São Paulo"));
        assert!(!state_abbr_matches("de", "ca", "California"));

        // Misspelled canonicalized street kinds & French -ic/-ique bridge (#76)
        assert_eq!(typo_abbr_canons("boulvard", FR, false), vec!["bd"]);
        assert_eq!(typo_abbr_canons("avenu", FR, false), vec!["av"]);
        assert!(typo_abbr_canons("plage", FR, false).is_empty());
        assert_eq!(typo_abbr_canons("plce", FR, true), vec!["pl"]);
        assert_eq!(typo_abbr_canons("stret", EN, false), vec!["st"]);
        assert_eq!(fr_ic_ique_alt("republic", FR).as_deref(), Some("republique"));
        assert!(fr_ic_ique_alt("republic", EN).is_none());
        assert!(is_street_connector("du"));
        assert!(!is_street_connector("capitole"));

        // Russian г. city prefix, д. house prefix, оф./пом./стр. units
        let p = parse("г. Пермь, ул. Ленина, д. 59");
        assert_eq!(p.nums, vec![("59".to_string(), 2)]);
        assert_eq!(words(&p.text, RU), vec!["пермь", "улица", "ленина"]);

        let p = parse("Руставели ул., 13А, оф.140, Санкт-Петербург, 195253");
        assert_eq!(p.nums, vec![("13а".to_string(), 2), ("195253".to_string(), 6)]);
        assert_eq!(words(&p.text, RU), vec!["руставели", "улица", "санкт", "петербург"]);

        // Australian/NZ unit/housenumber slash stripping (gated to PostcodeMode::UnitSlash)
        let p = parse_for("3/246 Swanston St, Melbourne, VIC 3000", PostcodeMode::UnitSlash);
        assert_eq!(p.nums, vec![("246".to_string(), 3), ("3000".to_string(), 4)]);
        assert_eq!(words(&p.text, EN), vec!["swanston", "st", "melbourne", "vic"]);
        // On non-AU/NZ shards, 3/246 remains untouched
        let p_de = parse_for("Hauptstraße 3/246, Wien", PostcodeMode::Default);
        assert_eq!(p_de.nums, vec![("3246".to_string(), 1)]);
    }
    #[test]
    fn folds() {
        assert_eq!(fold("Mariahilfer Straße 12"), "mariahilfer strasse 12");
        assert_eq!(fold("  Café  Central!"), "cafe central");
        assert_eq!(fold("Maria-Theresien-Straße"), "maria theresien strasse");
        assert_eq!(fold("Łódź"), "lodz");
        assert_eq!(fold("Ærøskøbing"), "aeroskobing");
        assert_eq!(fold("Москва́"), "москва");
        assert_eq!(fold("Αθήνα"), "αθηνα");
        assert_eq!(fold("الْقَاهِرَة"), "القاهره");
        assert_eq!(fold("서울특별시"), "서울특별시");
        assert_eq!(fold("दिल्ली"), "दिल्ली");
        // ASCII fast path handles punctuation, leading/trailing spaces, digits and case identically
        assert_eq!(fold("  --Stephans-Platz 12/A!!  "), "stephans platz 12 a");
        assert_eq!(fold("   "), "");
        assert_eq!(fold("ABC123"), "abc123");
    }
    #[test]
    fn german_rules() {
        assert_eq!(words("Mariahilfer Str. 12", DE), vec!["mariahilfer", "strasse", "12"]);
        assert_eq!(words("Schoenbrunn", DE), words("Schönbrunn", DE));
        assert_eq!(words("St. Pölten", DE), vec!["sankt", "polten"]);
        assert_eq!(words("Hauptstr", DE), vec!["hauptstrasse"]);
        assert_eq!(split_suffix("mariahilferstrasse", DE), Some(("mariahilfer", "strasse")));
        assert_eq!(split_suffix("mariahilferstrasse", EN), None);
    }
    #[test]
    fn english_rules() {
        assert_eq!(words("Baker Street", EN), vec!["baker", "st"]);
        assert_eq!(words("St. James's Square", EN), vec!["st", "james", "s", "sq"]);
        assert_eq!(prefix_alts("stree", EN), vec!["st"]);
        assert!(prefix_alts("northw", EN).contains(&"nw"));
        assert_eq!(directional_alt("n", EN), Some("north"));
        assert_eq!(directional_alt("north", EN), Some("n"));
        assert_eq!(directional_alt("nw", EN), Some("northwest"));
        assert_eq!(directional_alt("northwest", EN), Some("nw"));
        assert_eq!(directional_alt("n", DE), None);
        assert_eq!(words("Rue Saint-Honoré", 0), vec!["rue", "saint", "honore"]);
        assert_eq!(strip_country_qualifier("Cambridge, UK"), Some(("Cambridge", "gb")));
        assert_eq!(strip_country_qualifier("Cambridge, U.K."), Some(("Cambridge", "gb")));
        assert_eq!(strip_country_qualifier("10 Downing St, London, UK"), Some(("10 Downing St, London", "gb")));
        assert_eq!(strip_country_qualifier("Austin, USA"), Some(("Austin", "us")));
        assert_eq!(strip_country_qualifier("Austin, U.S.A."), Some(("Austin", "us")));
        assert_eq!(strip_country_qualifier("Dubai, UAE"), Some(("Dubai", "ae")));
        assert_eq!(strip_country_qualifier("HSBC UK"), None);
        assert_eq!(strip_country_qualifier("UK"), None);
        assert_eq!(strip_country_qualifier(", UK"), None);
        assert_eq!(strip_country_qualifier("Berlin, DE"), None);
    }
    #[test]
    fn scripts_without_spaces() {
        assert_eq!(words("東京タワー", 0), vec!["東京", "京た", "たわ"]);
        assert_eq!(words("とうきょう　１２３", 0), words("トウキョウ 123", 0));
        assert_eq!(words("ｲﾍﾞﾝﾄﾊﾞｰ", 0), words("イベントバー", 0));
        assert_eq!(words("東北たﾞへﾞさ", 0), words("東北だべさ", 0));
        assert_eq!(fold("がっこう"), fold("かっこう"));
        assert_eq!(words("東", 0), vec!["東"]);
        assert_eq!(words("Tokyo 東京", 0), vec!["tokyo", "東京"]);
        assert_eq!(words("ถนนสุขุมวิท", 0).len(), 10);
        assert!(is_ngram_script('東'));
        assert!(is_ngram_script('ｱ'));
        assert!(!is_ngram_script('ö'));
        assert!(!is_ngram_script('а'));
    }
    #[test]
    fn transliterates() {
        assert_eq!(translit("москва").as_deref(), Some("moskva"));
        assert_eq!(translit("αθηνα").as_deref(), Some("athina"));
        assert_eq!(translit("ερμου").as_deref(), Some("ermou"));
        assert_eq!(translit("wien"), None);
    }
    #[test]
    fn koeln_codes() {
        assert_eq!(koeln("thalia"), koeln("dalia"));
        assert_eq!(koeln("weyringer"), koeln("weiringer"));
        assert_eq!(koeln("mullerludenscheidt"), "65752682");
    }
    #[test]
    fn distances() {
        assert_eq!(osa(b"salzbrug", b"salzburg", 1), Some(1));
        assert_eq!(osa(b"innsbruk", b"innsbruck", 1), Some(1));
        assert_eq!(osa(b"stefansplatz", b"stephansplatz", 2), Some(2));
        assert_eq!(osa(b"abc", b"xyz", 1), None);
        assert_eq!(word_distance("москва", "мосвка", 1), Some(1));
    }
    #[test]
    fn parses_international_postcodes() {
        // Canada (unconditional)
        let p = parse("24 Sussex Dr, Ottawa K1A 0A2");
        assert_eq!(p.nums, vec![("24".to_string(), 2), ("k1a0a2".to_string(), 0)]);
        assert_eq!(p.text, "Sussex Dr Ottawa");
        let p = parse("K1A0B1");
        assert_eq!(p.nums, vec![("k1a0b1".to_string(), 0)]);
        // Ireland Eircode (gated to IE)
        let p = parse_for("15 Grafton Street, D02 X285", PostcodeMode::Ie);
        assert_eq!(p.nums, vec![("15".to_string(), 2), ("d02x285".to_string(), 0)]);
        assert_eq!(p.text, "Grafton Street");
        let p = parse_for("D6W H522 Dublin", PostcodeMode::Ie);
        assert_eq!(p.nums, vec![("d6wh522".to_string(), 0)]);
        // Does not swallow ordinary 4-letter English word after routing-key-like token
        let p = parse_for("D02 Park Dublin", PostcodeMode::Ie);
        assert!(p.nums.is_empty());
        // Brazil & Portugal hyphenated postcodes (unconditional)
        let p = parse("Av. Paulista 1000, 01310-100 São Paulo");
        assert_eq!(p.nums, vec![("1000".to_string(), 4), ("01310100".to_string(), 0)]);
        let p = parse("Rua Augusta 10, 1100-053 Lisboa");
        assert_eq!(p.nums, vec![("10".to_string(), 2), ("1100053".to_string(), 0)]);
        // Poland NN-NNN (gated to PL)
        let p = parse_for("ul. Floriańska 1, 31-019 Kraków", PostcodeMode::Pl);
        assert_eq!(p.nums, vec![("1".to_string(), 1), ("31019".to_string(), 0)]);
        // CZ/SK/SE spaced NNN NN (gated to Spaced5)
        let p = parse_for("Václavské náměstí 12, 110 00 Praha", PostcodeMode::Spaced5);
        assert_eq!(p.nums, vec![("12".to_string(), 2), ("11000".to_string(), 0)]);
        let p = parse_for("Sveavägen 50, 111 22 Stockholm", PostcodeMode::Spaced5);
        assert_eq!(p.nums, vec![("50".to_string(), 2), ("11122".to_string(), 0)]);
    }
    #[test]
    fn extended_global_languages() {
        assert_eq!(words("Borgartun gt.", IS), vec!["borgartun", "gata"]);
        assert_eq!(words("Rr. Myslym Shyri", SQ), vec!["rruga", "myslym", "shyri"]);
        assert_eq!(words("Blv. Dëshmorët", SQ), vec!["bulevardi", "deshmoret"]);
        assert_eq!(words("ქ. რუსთაველის გამზ.", KA), vec!["ქუჩა", "რუსთაველის", "გამზირი"]);
        assert_eq!(words("Աբովյան փ.", HY), vec!["աբովյան", "փողոց"]);
        assert_eq!(words("خ. ولیعصر", FA), vec!["خيابان", "وليعصر"]);
        assert_eq!(words("ถ. สุขุมวิท", TH)[..2], ["ถน", "นน"]);
        assert_eq!(words("ซ. ทองหล่อ", TH)[..2], ["ซอ", "อย"]);
        assert_eq!(words("Brgy. San Antonio", TL), vec!["barangay", "san", "antonio"]);
        assert_eq!(words("Diag. 74 Transv. 12 Mz. 5", ES), vec!["diagonal", "74", "transversal", "12", "manzana", "5"]);
        assert_eq!(country_langs("ph"), EN | TL);
        assert_eq!(country_langs("ir"), FA);
        assert_eq!(country_langs("is"), IS);
        assert_eq!(country_langs("al"), SQ);
        assert_eq!(country_langs("ge"), KA);
        assert_eq!(country_langs("am"), HY);
        assert_eq!(country_langs("th"), TH);
        assert_eq!(country_langs("kr"), KO);
    }
}
