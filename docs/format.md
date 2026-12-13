# The shard file

A shard is one read-only file for one country (`at.idx`, `de.idx`), or `world.idx` for the places known
everywhere. The server maps it into memory and reads it in place. Nothing is parsed when it opens, so opening
takes milliseconds, and the operating system keeps in memory only the pages searches touch.

## Layout

```text
+-------------------------------------------------------------------+
| Header: magic "TACHYON\x04" (8 B) | n_sections (u64) | directory  |
|   Each directory entry: section id (u64), offset (u64), len (u64) |
+-------------------------------------------------------------------+
| Hot routing sections (kept in RAM):                               |
|   Meta (JSON), Coverage (8 KB bitmap), WordBloom (~1.25 B/word)   |
+-------------------------------------------------------------------+
| Dictionary & typo-scan sections:                                  |
|   Words (front-coded), Word masks (8 B), Word pairs (8 B),        |
|   Word lengths (1 B), Sounds (DE phonetic), Prefix entries        |
+-------------------------------------------------------------------+
| Inverted index & spatial grid:                                    |
|   Postings + offsets (rank-ordered), Places + Place words +       |
|   Place members, Classes, Grid (0.01 deg cells)                   |
+-------------------------------------------------------------------+
| Payload sections (read only for surviving candidates):            |
|   Entry hot rows + cold records, House numbers, Street lines      |
|   (reverse), Translated names, Strings (front-coded)              |
+-------------------------------------------------------------------+
```

All numbers are little-endian. Every section starts on an 8-byte boundary. Sections are found through the
directory and may come in any order: a format 4 shard writes `Meta` last, because the hot rows' offset widths
are known only once the rows are built. `Shard::open` validates section bounds, metadata lengths, and every offset table before a shard is accepted for serving.

Shards of the format before (`TACHYON\x03`, entries as one varint record each) are still read, and
`tachyon build --format 3` still writes them for servers older than format 4.

A format 4 shard says in `Meta` under `rev` which revision of the layout it has. This document describes
revision 2, which `tachyon build` writes. Revision 1 (v0.2.0-rc.1) is still read. It differs only in the hot
rows (whole bytes per field, see below) and in the word masks (64 bits a word, not folded onto 32). `tachyon build --format 4.1` still writes it. A format 4 shard without `rev` (the first format 4 builds, which had a
table of house OSM offsets, absolute house number offsets in the cold records and one street line offset a
street) is refused when it is opened and has to be built again. Format 3 shards have no revision and are not
affected.

## How one query walks a shard

1. **Shard routing (`World::guess`):** Each country shard checks its compact `WordBloom` (and `Coverage` bitmap when a map view is given) in RAM so irrelevant countries never page their dictionaries from disk.
2. **Word expansion (`Words`, `Word masks`, `Word pairs`, `Word lengths`):** Exact and prefix lookups binary-search the front-coded `Words` blocks. When typos are needed, SIMD (AVX2 + POPCNT) filters candidate dictionary words by length, 64-bit letter mask and 64-bit letter-pair mask before any edit distance runs.
3. **Candidate gathering (`Postings`, `Place members`, `Grid`):** Search starts from the rarest query word (and nearby grid cells when a map view is given). Because every list is stored in entry-rank order, capped walks naturally see the highest-importance candidates first.
4. **Scoring (`Entry hot rows`, `Places`, `House numbers`):** Each candidate's fixed-width row and word numbers are found by position and read without touching its cold record or display strings. Town/district/state tokens are checked via its shared `Places` tuple, and house numbers are scanned linearly in a few bytes per street.
5. **Formatting (`Strings`, `Translated names`):** Only the top `limit` winners decode their display strings and optional language-specific names into GeoJSON.

## Encodings used throughout

- **Varint**: 7 bits a byte, low bits first, the high bit says another byte follows. Signed values are zigzag-coded
  first.
- **Front-coded strings**: sorted strings in blocks of 16. The first of a block is written in full, every other
  one as the number of bytes it shares with the string before it and the bytes that follow. A table has the offset
  of every block. Finding a string is a binary search over the blocks' first strings and a walk through one block.
- **Coordinates**: units of 0.00001 degrees (about a metre), counted from the shard's south-west corner.

## Sections

| Section | What it holds | How |
| --- | --- | --- |
| Meta | country, languages, sources, dates, counts, bounding box, origin, country names | JSON |
| Strings | every name, place name, postcode and tag value once, sorted | front-coded |
| Words | the dictionary: every word of every name, sorted, so the words a prefix begins are one range | front-coded |
| Word masks | per word, which letters it has, one bit each; revision 2 folds the 64 bits onto 32 (`m \| m >> 32`), so a bit stands for one or two letters and the typo filter can only let more words through, never fewer | 4 bytes a word (revision 1: 8), padded to a whole 8 bytes |
| Word pairs | per word, which pairs of neighbouring letters it has, hashed onto 64 bits | 8 bytes a word |
| Word lengths | per word, its length in characters | 1 byte a word |
| Postings | per word, the entries that carry it in a name, in what their kind is called or in their street, in rank order | count, then the gaps between entry numbers as varints |
| Posting offsets | where each word's list begins | 4 bytes a word |
| Entry hot rows | per place, street or named object, in rank order: what scoring, reverse and routing read | bit-packed fixed-width rows in blocks of 16, each block followed by its entries' word numbers, see below |
| Entry hot offsets | where each block of 16 rows begins | 8 bytes a block |
| Entry cold records | per entry, what only an answer shows | varints, see below |
| Entry cold offsets | where each block's cold records begin | 8 bytes a block |
| Places | the (town, district, county, state, country, locality) tuples entries lie in, each once, with the words of the town, district and locality (near) and of the county, state and country (far) | varints |
| Place words | which place tuples a word names | sorted pairs of 4 + 4 bytes |
| Place members | per place tuple, the entries that lie in it, in rank order | offsets, gaps as varints |
| Classes | the (key, value) pairs entries have, each once, with the words people call that kind of object | varints |
| House numbers | per street, its numbers in order with their points | see below |
| Grid | per cell of 0.01 degrees, its entries in rank order | sorted cell keys, offsets, gaps as varints |
| Sounds | German shards: words by the hash of their phonetic code | sorted pairs of 4 + 4 bytes |
| Prefix entries | for beginnings shared by more than 1,500 words, their 64 most important entries | 16-byte keys, 64 entry numbers each |
| Coverage | which one-degree cells of the world the shard has anything in | a bitmap of 8,100 bytes |
| Street lines | simplified polylines of streets for reverse geocoding, in blocks of 16 streets | delta varints, see below |
| Street line offsets | per block of 16 streets, its first street and where the block begins: `(ent_id << 32 \| off)` (format 3: one for every street) | sorted, 8 bytes a block |
| Translated names | `name:de`, `name:fr`, `name:it` when different from `name` | sorted 8-byte `(ent_id, lang, str_id)` |
| Adm lang names | translated `city`/`district`/`county`/`state`/`locality` (`en`, `de`, `fr`, `it`) | sorted 8-byte `(adm_id, field, lang, str_id)` |
| Word bloom | compact 2-hash Bloom filter of dictionary words and 3-char prefixes (~1.25 bytes/word) for positionless routing | bit array |
| House OSM ids | optional per-house `(osm_type, osm_id)` for streets with OSM house numbers, read only during JSON formatting | per-type zigzag delta varints, found through the street's cold record, see below |
| House OSM offsets | format 3 only: where each street's house OSM ids begin | sorted 8-byte `(ent_id << 32 \| off)` |

### An entry

Entries are numbered by rank: importance first, places before streets before objects. Because every posting list
and every grid cell is in entry order, the first entries of any list are its most important ones, and a search
that cannot look at everything looks at the best first.

An entry is split in two. Its **hot row** has what every candidate is judged by, at a fixed place: entry `i` is
row `i % 16` of block `i / 16`, so nothing is walked or decoded to find it. A row is a fixed number of bits,
its fields packed one after the other with no gaps, little-endian bit order: bit `k` of a block is bit `k % 8`
of its byte `k / 8`, and a field's low bits come first. The fields whose size depends on the shard (a small
country needs fewer bits for a coordinate than the United States) take as many bits as the shard's largest
value of them needs, as `Meta` gives them under `hot`. A field is read with one 8-byte load, a shift and a
mask.

| Hot row field | Bits |
| --- | --- |
| flags: kind (place, street, object), has extent, has house numbers, has an OpenStreetMap id, has an English name, has an address of its own, joined name | 8 |
| importance | 8 |
| address type (bits 0..3), place size (bits 4..6), has postcode (bit 7) | 8 |
| counts: display words, name words, extra words, street words | `hot.counts`, one width each |
| class | `hot.class` |
| place tuple (plus one, 0 for none) | `hot.adm` |
| x, y | `hot.x` and `hot.y` |
| where its words begin behind the block's rows, in bytes | `hot.word_at` |
| where its cold record begins in the block's cold records, in bytes | `hot.cold_at` |

A block's rows end on a whole byte. Behind them come, per entry and starting on a whole byte, its word numbers
(names, then extras: joined and split forms, transliterations, then the street's words) at `hot.word` bits each,
and for a street its extent, which scoring measures the distance to the map's centre from. The section ends with
8 zero bytes, so any field or word can be loaded as eight bytes.

In revision 1 every field is whole bytes and `hot` gives bytes: each count 1 byte, `class`, `adm`, `x`, `y` and
`word` the bytes `hot` gives (1 to 4), and the two offsets 2 bytes each (`hot.counts`, `hot.word_at` and
`hot.cold_at` are absent). Read as bits, that is the same row, so one reader serves both revisions.

The block tables are checked when a shard is opened; a row's two offsets are checked when it is read. A row
of a damaged file that points outside its section reads as an entry without words, and its cold record as
zeros. A cold record whose house numbers lie outside `House numbers` reads as a street without numbers.

Its **cold record** is read only for the hits of an answer, and for candidates of a query with a house number
or postcode:

| Cold record field | Size |
| --- | --- |
| name | varint |
| postcode | varint, optional (present when bit 7 of rank is set) |
| OpenStreetMap id and type: `id << 2 \| type` (1 node, 2 way, 3 relation; 0 and one more byte for any other) | varint, optional |
| extent of what is not a street | as below, optional |
| English name | varint, optional |
| street and house number of a named object | 2 varints, optional |
| house numbers: where they begin (counted from the block's base), how many, and where their OSM ids begin (counted from the block's base, plus one; 0 for none) | 3 varints, optional |

A block of 16 cold records in which any entry has house numbers begins with two varints, before the record
of its first entry: where the house numbers of the block's first such street begin in `House numbers`, and
where the first house OSM ids of the block begin in `House OSM ids` (0 when no street of the block has any).
The streets of the block count from these two bases, so an offset takes one or two bytes instead of four. A
block without house numbers has no such head, and nothing reads one. A record is still found directly: the
offset in the hot row counts from the block's beginning, the head included.

An extent is the distance from the point to the west edge, doubled, with the low bit saying whether the
distances to the north, east and south edge follow as three more varints. The extent of a point is one byte.

An entry does not store the words of its town, county or state. Those belong to its place tuple, which thousands
of entries share. In the other direction every tuple lists its entries, so "Hauptstraße" in "Hanau" starts from
the few thousand entries of Hanau and never looks at the other Hauptstraßen of the country.

### House numbers

A street's numbers are sorted by their leading number. Each is written as the gap to the number before it, an
optional rest (`a`, `-16`, `/3`), and the distance of its point to the point before it. Most take 3 to 4 bytes.

### House OSM ids

For a street with at least one house that has an OpenStreetMap id: one varint a house, in the order of the
street's house numbers. 0 is a house without an id. Any other value is `zigzag(delta) << 2 | type` (1 node,
2 way, 3 relation), where the delta is taken from the last id of the same type in this street.

The street's cold record says where its ids begin, so an answer with a house number reads them without a
search (format 3 has a sorted table of `(ent_id << 32 | off)` instead, `House OSM offsets`, which format 4
does not write). An offset is not checked when a shard is opened. One that points outside the section in a
damaged file reads as a house without an id, as does a house past the street's count.

### Street lines

The streets that have lines are grouped in blocks of 16, in entry order. `Street line offsets` has one
8-byte entry a block: the number of its first street in the high half, where the block begins in the low
half. A block is

- the length of its head in bytes (varint),
- the head: for every street of the block after the first, how far its entry number is from the street
  before it and how many bytes the lines of that street before it take (2 varints),
- the lines of its streets, one street after the other.

A street's lines are the number of its polylines, then for each the number of its points and the points as
zigzag deltas, the first from the street's own point. A street is found by a binary search for the last
block that begins at or before it and a walk through at most 15 pairs of the head. Index and heads together
take under a third of the bytes that one 8-byte offset a street did (format 3 still has those, and no heads).

The block entries are checked when a shard is opened: every offset lies in the section, and entry numbers
and offsets ascend. A head is checked when it is read: one that reaches past the section, or names no such
street, reads as a street without lines.

## Why not a search engine library

A geocoder's index is written once and read a million times, its documents are short, and its queries are mostly
prefixes typed one key at a time. A general inverted index pays for updates, segments, scoring models and long
documents that are never needed here. The format above is small because it only does what a geocoder asks of it.
