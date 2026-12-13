// docs/img/how-it-works.webp (1600 x 880 px)
#import "theme.typ": *
#show: graphic.with(800, 440)

#let ar = data.architecture
#let sh = ar.shard
#let lines(s) = s.split("\n").join(linebreak())

#at(32, 22, kicker(("Architecture", "From keystroke to GeoJSON in < 1 ms")))
#at(31, 39, headline(size: 25pt)[What happens between a key and an answer])

// ---- the four steps ----
#let steps = (
  ("Typed input", lines(ar.example_input), [No map position needed. Abbreviated, mixed case, typos, or CJK block addresses.]),
  ("Normalize & route", lines(ar.example_normalized),
    [#ar.mask_bits\-bit letter masks and #ar.bloom_bytes_per_word B/word bloom filters skip irrelevant shards in RAM.]),
  ("Rarest word first", [#num(ar.example_gathered) of #mega(sh.entries) entries],
    [Hanau is rarer than Hauptstrasse, so only its entries are gathered and scored.]),
  ("Ranked answer", lines(ar.example_answer),
    [Scored by exactness, town, house number, and view distance. Sub-millisecond median.]),
)
#for (i, (title, main, body)) in steps.enumerate() {
  let hot = i == 2
  at(32 + i * 187, 91, card(175, 165, fill: white, stroke: if hot { accent } else { ink }, {
    at(14, 14, mono-text(size: 7.5pt, fill: if hot { accent } else { ink }, tracking: 0.12em,
      weight: if hot { "bold" } else { "regular" })[0#(i + 1) / #upper(title)])
    at(14, 36, box(width: 150pt, par(leading: 0.5em, mono-text(size: 14pt, fill: if hot { accent } else { ink },
      tracking: 0em, main))))
    at(14, 112, box(width: 147pt, par(leading: 0.6em, text(size: 8.5pt, fill: rgb("#2a2b2f"), body))))
  }))
}

// ---- inside one shard ----
#at(32, 285, text(size: 14pt, weight: 700)[Inside one read-only mmap shard (#sh.country)])

#let palette = (accent, rgb("#101213"), rgb("#47484c"), rgb("#737471"), rgb("#a39f97"), rgb("#cecbc1"), rgb("#e2ded4"))
#let secs = sh.sections
#let total = secs.map(s => s.mb).sum()
#let gap = 3
#let min-w = 66
#let room = 736 - gap * (secs.len() - 1)
// widths in proportion to size, but at least min-w so every label fits
#let widths = {
  let small = secs.map(s => room * s.mb / total < min-w)
  for _ in range(3) {
    let fixed-room = room - small.filter(x => x).len() * min-w
    let rest = secs.zip(small).filter(((s, m)) => not m).map(((s, m)) => s.mb).sum(default: 1)
    small = secs.zip(small).map(((s, m)) => m or fixed-room * s.mb / rest < min-w)
  }
  let fixed-room = room - small.filter(x => x).len() * min-w
  let rest = secs.zip(small).filter(((s, m)) => not m).map(((s, m)) => s.mb).sum(default: 1)
  secs.zip(small).map(((s, m)) => if m { min-w } else { fixed-room * s.mb / rest })
}
#let x = 32
#for (i, s) in secs.enumerate() {
  let w = widths.at(i)
  let color = if "color" in s { rgb(s.color) } else { palette.at(calc.rem(i, palette.len())) }
  at(x, 315, chart(w, 33, p => bar(p, 0, 0, w, 33, color, radius: 3)))
  let note = s.note.replace("{entries}", mega(sh.entries)).replace("{house_numbers}", mega(sh.house_numbers))
  at(x, 355, box(width: (w - 2) * 1pt, {
    text(size: 8.5pt, weight: 700, s.name)
    linebreak()
    text(size: 6.5pt, fill: muted, note)
    linebreak()
    mono-text(size: 6.5pt, tracking: 0em)[#fixed(s.mb, 1) MB]
  }))
  x += w + gap
}

#at(32, 401, line(length: 736pt, stroke: 0.75pt + rgb("#e3ddd2")))
#at(32, 410, mono-text(size: 7.5pt, tracking: 0em)[Full byte-level specification in docs/format.md · #data.planet.shards read-only country shards + world.idx · #sh.country shard #fixed(total, 1) MB])
#place(top + right, dx: -32pt, dy: 410pt, mono-text(size: 7.5pt, fill: ink, weight: "bold", tracking: 0.08em)[TACHYON #upper(ar.format) FORMAT])
