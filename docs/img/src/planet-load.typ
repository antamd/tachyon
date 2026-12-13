// docs/img/planet-load.webp (1600 x 960 px)
#import "theme.typ": *
#show: graphic.with(800, 480)

#let pl = data.planet
#let c8 = pl.cap_8gb
#let c2 = pl.cap_2gb
#let ph = pl.photon

#at(32, 22, kicker((
  "Whole planet benchmark",
  str(pl.shards) + " shards",
  "Open loop",
  "CPUs " + pl.cpus,
  str(pl.connections) + " connections",
)))
#at(31, 40, headline[#num(c8.rps) req/s on 8 GB RAM. #num(c2.rps) req/s on 2 GB RAM.])

// ---- sustained capacity ----
#at(32, 79, card(736, 166, {
  at(17, 16, mono-text[SUSTAINED PLANET CAPACITY #h(4pt) (p99 ≤ #pl.p99_limit_ms ms, 0 errors)])
  place(top + right, dx: -16pt, dy: 10pt, badge(fill: accent)[> #times(c8.rps / ph.rps_below)x FASTER])

  let rows = (
    ([Tachyon (8 GB cap)], [p50 #fixed(c8.p50_ms, 2) ms, p99 #fixed(c8.p99_ms, 2) ms, #fixed(c8.cores, 2) cores],
      c8.rps, accent, text(fill: accent)[#num(c8.rps) req/s], ink),
    ([Tachyon (2 GB cap)], [p50 #fixed(c2.p50_ms, 2) ms, #fixed(c2.cores, 2) cores, #c2.ooms OOMs],
      c2.rps, ink, [#num(c2.rps) req/s], ink),
    ([Photon #ph.version (8 GB)], ph.note, 0, stone, text(fill: accent)[< #num(ph.rps_below) req/s], muted),
  )
  let full = 380
  for (i, (name, sub, rps, fill, value, name-fill)) in rows.enumerate() {
    let y = 40 + i * 41
    at(17, y, text(size: 11pt, weight: 700, fill: name-fill, name))
    at(17, y + 17, mono-text(size: 7.5pt, tracking: 0em, sub))
    let len = calc.max(9, full * rps / c8.rps)
    at(207, y, chart(len, 20, p => bar(p, 0, 0, len, 20, fill, radius: if rps == 0 { 4.5 } else { 3 })))
    at(207 + len + 10, y + 2, mono-text(size: 13pt, fill: ink, tracking: 0em, value))
  }
}))

// ---- disk and the 1,000 req/s point ----
#at(32, 261, card(359, 188, {
  at(17, 16, mono-text[PLANET ON DISK #h(4pt) (#times(disk-ratio)x SMALLER)])
  let full = 235
  let x0 = 98
  let rows = (
    ([Tachyon], tachyon-gb, accent, text(fill: accent)[#fixed(pl.disk.tachyon_gib, 2) GiB], ink),
    ([Photon #ph.version], pl.disk.photon_gb, stone, none, muted),
  )
  for (i, (name, gb, fill, value, name-fill)) in rows.enumerate() {
    let y = 38 + i * 27
    let len = full * gb / pl.disk.photon_gb
    at(17, y + 2, text(size: 10.5pt, weight: 700, fill: name-fill, name))
    at(x0, y, chart(len, 18, p => bar(p, 0, 0, len, 18, fill)))
    if value != none {
      at(x0 + len + 8, y + 2, mono-text(size: 11pt, tracking: 0em, value))
    } else {
      at(x0, y + 3.5, box(width: len * 1pt - 10pt, align(right, mono-text(size: 9pt, fill: ink)[#fixed(gb, 1) GB])))
    }
  }
  at(17, 100, line(length: 325pt, stroke: 0.75pt + rgb("#e3ddd2")))
  at(17, 116, mono-text[AT 1,000 REQ/S (PLANET, 8 GB CAP)])
  let a = pl.at_1000
  let stats = (
    (fixed(a.p50_ms, 2) + " ms", "p50 latency", accent),
    (fixed(a.p99_ms, 2) + " ms", "p99 latency", ink),
    (fixed(a.cores, 2), "CPU cores", ink),
    (num(a.heap_mb) + " MB", "own heap", ink),
  )
  for (i, (value, label, fill)) in stats.enumerate() {
    let x = 17 + i * 83
    at(x, 137, mono-text(size: 15pt, fill: fill, tracking: 0em, value))
    at(x, 161, text(size: 8pt, fill: muted, label))
  }
}))

// ---- overload burst ----
#at(407, 261, card(361, 188, {
  let b = pl.burst
  at(17, 16, mono-text(fill: accent)[#num(b.rps) REQ/S OVERLOAD BURST #h(4pt) (#times(b.rps / c8.rps)x CAPACITY)])
  let w = 327
  let h = 83
  at(17, 37, chart(w, h, p => {
    import cetz.draw: *
    rect(p(0, 0), p(w, h), fill: rgb("#f5f2ea"), stroke: 0.75pt + rgb("#e3ddd2"), radius: 6)
    rect(p(w * 0.25, 0.5), p(w * 0.75, h - 0.5), fill: rgb("#f3e5da"), stroke: none)
    // the stall before the fix: a dashed arc over the burst window
    bezier(p(w * 0.24, 66), p(w * 0.74, 66), p(w * 0.40, -14), p(w * 0.60, -14),
      stroke: (paint: rgb("#9d988e"), thickness: 0.8pt, dash: "dashed"))
    // Tachyon's latency: flat, slightly higher during the burst (illustrative)
    let pts = ()
    for i in range(0, 131) {
      let x = 8 + i * (w - 16) / 130
      let inside = x > w * 0.25 and x < w * 0.74
      let y = (if inside { 61 } else { 67 }) + 1.6 * calc.sin(i * 2.7) * calc.cos(i * 0.9)
      pts.push(p(x, y))
    }
    line(..pts, stroke: (paint: accent, thickness: 1.4pt, join: "round"))
  }))
  at(25, 46, mono-text(size: 7.5pt)[\-\-\- before: #num(b.before_stall_ms) ms stall])
  at(25, 110, mono-text(size: 7.5pt, fill: accent)[Tachyon: #fixed(b.p50_ms, 2) ms p50, #fixed(b.p99_ms, 2) ms p99, #b.recovery_s s recovery])
  at(17, 136, mono-text(size: 8.5pt, fill: ink)[#num(b.small_rps)/s burst: #b.small_answered_pct% answered (Photon: #b.small_photon_answered_pct%)])
  let cs = pl.cold_start
  at(17, 157, mono-text(size: 8.5pt)[Cold start (#cs.rps/s): ready #cs.ready_s_8gb s on 8 GB, #fixed(cs.p50_ms_2gb, 2) ms p50 on 2 GB])
}))

#at(32, 459, mono-text(size: 7.5pt, tracking: 0em)[Open loop, zero answer cache (\-\-answer-cache-mb 0). Full tables in docs/benchmark.md. Measured on #pl.measured.])
