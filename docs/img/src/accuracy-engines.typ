// docs/img/accuracy-engines.webp (1600 x 980 px)
#import "theme.typ": *
#show: graphic.with(800, 490)

#let ac = data.accuracy
#let engines = ac.engines
#let ours = engines.at(0)
#let speedups = engines.slice(1).map(e => ours.rps / e.rps)
#let all-ahead = ac.countries.all(c => c.tachyon > c.photon)
#let ahead = ac.countries.filter(c => c.tachyon > c.photon).len()

#at(32, 22, kicker((
  "Quality & five-engine showdown",
  num(ac.sealed_queries) + " sealed queries",
  "Never opened during tuning",
)))
#at(31, 40, headline[
  #if all-ahead [More accurate in every country] else [More accurate in #ahead of #ac.countries.len() countries],
  plus #times(calc.min(..speedups))x to #times(calc.max(..speedups))x faster.
])

// ---- one card per country ----
#let pts(d) = (if d >= 0 { "+" } else { "" }) + fixed(d, 1) + " pts"
#for (i, c) in ac.countries.enumerate() {
  let hl = c.at("highlight", default: false)
  at(32 + i * 187, 80, card(174, 178, stroke: if hl { accent } else { ink }, {
    at(12, 9, text(size: 15pt, weight: 800, c.name))
    at(12, 29, mono-text(size: 7.5pt)[#num(c.queries) queries])
    place(top + right, dx: -10pt, dy: 10pt, badge(fill: if hl { accent } else { ink }, pts(c.tachyon - c.photon)))
    let base = 138
    let height(v) = (v - ac.axis_from) * 2.1
    let cols = ((c.tachyon, accent, 26, [Tachyon], ink, 11pt), (c.photon, stone, 99, [Photon], muted, 9.5pt))
    for (v, color, x, label, label-fill, size) in cols {
      let h = height(v)
      at(x, base - h, chart(48, h, p => bar(p, 0, 0, 48, h, color, radius: 2)))
      at(x - 6, base - h - size / 1pt - 6, box(width: 60pt, align(center, mono-text(
        size: size,
        fill: if color == accent { accent } else { muted },
        tracking: 0em,
        weight: if color == accent { "bold" } else { "regular" },
      )[#fixed(v, 1)%])))
      at(x - 6, base + 7, box(width: 60pt, align(center, text(size: 7.5pt, weight: 600, fill: label-fill, label))))
    }
    at(11, base, line(length: 152pt, stroke: 0.75pt + rgb("#e3ddd2")))
    at(0, 160, box(width: 174pt, align(center, if "planet" in c {
      mono-text(size: 8pt, fill: ink, tracking: 0em)[Planet: #fixed(c.planet, 1)%]
    } else {
      mono-text(size: 8pt, fill: good, tracking: 0em)[Behind in NONE]
    })))
  }))
}

// ---- five engines ----
#let es = ac.engines_setup
#at(32, 274, card(431, 183, {
  at(16, 15, mono-text[FIVE-ENGINE COMPARISON #h(4pt) (#upper(es.region), #upper(es.cap), CPUs #es.cpus)])
  for (i, e) in engines.enumerate() {
    let y = 37 + i * 27
    let first = i == 0
    at(16, y, text(size: 10pt, weight: if first { 800 } else { 600 }, e.name))
    let w = 174
    at(117, y + 1, chart(w, 11, p => {
      bar(p, 0, 0, w, 11, track, radius: 2)
      bar(p, 0, 0, w * e.found / 100, 11, if first { accent } else { stone }, radius: 2)
    }))
    at(300, y, mono-text(size: 9.5pt, fill: if first { accent } else { muted }, tracking: 0em)[#fixed(e.found, 1)%])
    place(top + right, dx: -16pt, dy: y * 1pt, mono-text(size: 9.5pt, fill: if first { ink } else { muted }, tracking: 0em, e.label))
  }
}))

// ---- reverse geocoding and neighbours ----
#at(479, 274, card(289, 183, fill: ink, {
  at(16, 15, mono-text(fill: accent)[REVERSE GEOCODING #h(4pt) (STREET POLYLINES)])
  for (i, r) in ac.reverse.enumerate() {
    let y = 40 + i * 47
    at(16, y, text(size: 10pt, weight: 600, fill: white)[#r.name (#r.points pts)])
    place(top + right, dx: -16pt, dy: y * 1pt + 1pt, mono-text(size: 8.5pt, fill: accent, tracking: 0em)[
      #pts(r.tachyon - r.photon), #fixed(r.ms, 1) ms
    ])
    let scale = 2.0
    at(16, y + 16, chart(r.tachyon * scale, 8, p => bar(p, 0, 0, r.tachyon * scale, 8, accent, radius: 1)))
    at(16 + r.tachyon * scale + 5, y + 15, mono-text(size: 8.5pt, fill: white, tracking: 0em)[#fixed(r.tachyon, 1)%])
    at(16, y + 27, chart(r.photon * scale, 8, p => bar(p, 0, 0, r.photon * scale, 8, rgb("#3a3b3e"), radius: 1)))
    at(16 + r.photon * scale + 5, y + 26, mono-text(size: 8.5pt, fill: rgb("#8d8a83"), tracking: 0em)[#fixed(r.photon, 1)%])
  }
  let n = ac.neighbours
  at(16, 136, line(length: 257pt, stroke: 0.5pt + rgb("#3a3b3e")))
  at(16, 145, mono-text(size: 7.5pt, fill: rgb("#a29d93"))[#n.countries NEIGHBOURS IN ONE SERVER (#upper(n.queries))])
  at(16, 160, mono-text(size: 13pt, fill: white, tracking: 0em, weight: "bold")[
    #fixed(n.tachyon, 1)% vs Photon #fixed(n.photon, 1)% #h(2pt) (#pts(n.tachyon - n.photon))
  ])
}))

#at(32, 467, mono-text(size: 7.5pt, tracking: 0em)[Tachyon in vermilion, competitors in grey. Full per-group breakdowns and 95% intervals in docs/benchmark.md. Measured on #ac.measured.])
