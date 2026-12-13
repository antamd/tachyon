// docs/img/banner.webp (1600 x 560 px)
#import "theme.typ": *
#show: graphic.with(800, 280)

#let pl = data.planet

#at(43, 36, text(weight: 800, size: 50pt, tracking: 0.035em)[TACHYON])
#at(45, 101, text(size: 17pt, fill: rgb("#2a2b2f"))[A world geocoder in a single Rust binary.])
#at(45, 132, kicker(("No JVM", "No OpenSearch", "Drop-in Photon API", "MIT")))

// the mark: two chevrons
#at(612, 92, chart(90, 58, p => {
  import cetz.draw: *
  let chevron(x, fill) = line(
    p(x, 2),
    p(x + 50, 29),
    p(x + 8, 56),
    p(x + 22, 29),
    close: true,
    fill: fill,
    stroke: none,
  )
  chevron(3, ink)
  chevron(38, accent)
}))

#let stats = (
  (times(disk-ratio) + "x less", "Disk space vs Photon", ink),
  (num(pl.cap_8gb.rps) + " req/s", "Planet capacity (8 GB)", accent),
  (num(pl.cap_2gb.rps) + " req/s", "Whole planet in 2 GB RAM", ink),
  (fixed(pl.at_1000.p50_ms, 2) + " ms", "Median at 1,000 req/s", ink),
)
#for (i, (value, label, color)) in stats.enumerate() {
  let x = 44 + i * 152
  at(x, 206, line(start: (0pt, 0pt), end: (0pt, 34pt), stroke: 1.5pt + color))
  at(x + 11, 205, mono-text(value, size: 17pt, fill: color, tracking: 0em))
  at(x + 11, 229, text(size: 8.5pt, fill: muted, label))
}
