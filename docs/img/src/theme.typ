// Shared look of the README graphics. Pages are laid out in points; render-graphics.py renders at 144 ppi, so one
// point is two pixels (an 800 x 480 pt page becomes a 1600 x 960 px image).
#import "@preview/cetz:0.4.2"

#let data = toml("figures.toml")

// the planet on disk in GB (figures.toml gives Tachyon in GiB, as `tachyon info` prints it) and how much smaller it
// is than Photon's
#let tachyon-gb = data.planet.disk.tachyon_gib * 1.073741824
#let disk-ratio = data.planet.disk.photon_gb / tachyon-gb

#let bg = rgb("#f5f2ea")
#let paper = rgb("#fdfbf7")
#let ink = rgb("#0f1014")
#let accent = rgb("#e63b13")
#let stone = rgb("#c5c0b4")
#let track = rgb("#ece7de")
#let muted = rgb("#6e6a62")
#let gridline = rgb("#ece8df")
#let good = rgb("#2f7a3e")

#let sans = "Inter"
#let mono = "DejaVu Sans Mono"

// ---- numbers ----

// `x` with exactly `d` decimals
#let fixed(x, d) = {
  let s = str(calc.round(float(x), digits: d))
  let parts = s.split(".")
  if d == 0 { return parts.at(0) }
  let frac = if parts.len() > 1 { parts.at(1) } else { "" }
  parts.at(0) + "." + frac + "0" * (d - frac.len())
}

// `x` with `d` decimals and thousands separators: 20292 -> "20,292"
#let num(x, d: 0) = {
  let parts = fixed(x, d).split(".")
  let whole = parts.at(0)
  let n = whole.len()
  let out = ""
  for (i, c) in whole.clusters().enumerate() {
    if i > 0 and calc.rem(n - i, 3) == 0 { out += "," }
    out += c
  }
  if parts.len() > 1 { out + "." + parts.at(1) } else { out }
}

// 5387075 -> "5.4M"
#let mega(x) = fixed(x / 1e6, 1) + "M"

// a ratio rounded for a headline: 9.56 -> "9.6", 2.0 -> "2", 65.0 -> "65"
#let times(x) = {
  let s = if x < 10 { fixed(x, 1) } else { fixed(x, 0) }
  if s.ends-with(".0") { s.slice(0, -2) } else { s }
}

// ---- page and decoration ----

#let decor(w, h) = {
  for x in range(0, int(w / 1pt) + 1, step: 20) {
    place(line(start: (x * 1pt, 0pt), end: (x * 1pt, h), stroke: 0.5pt + gridline))
  }
  for y in range(0, int(h / 1pt) + 1, step: 20) {
    place(line(start: (0pt, y * 1pt), end: (w, y * 1pt), stroke: 0.5pt + gridline))
  }
  // two faint sweeping lines
  place(curve(
    stroke: 0.6pt + rgb("#e6e1d6"),
    curve.move((0pt, h * 0.30)),
    curve.cubic((w * 0.30, h * 0.12), (w * 0.62, h * 0.02), (w, h * 0.16)),
  ))
  place(curve(
    stroke: 0.6pt + rgb("#e9e4da"),
    curve.move((0pt, h * 0.64)),
    curve.cubic((w * 0.35, h * 0.50), (w * 0.70, h * 0.78), (w, h * 0.58)),
  ))
  // corner brackets
  let c = 0.75pt + rgb("#a29d93")
  let i = 20pt
  let a = 8pt
  place(line(start: (i, i), end: (i + a, i), stroke: c))
  place(line(start: (i, i), end: (i, i + a), stroke: c))
  place(line(start: (w - i, i), end: (w - i - a, i), stroke: c))
  place(line(start: (w - i, i), end: (w - i, i + a), stroke: c))
  place(line(start: (i, h - i), end: (i + a, h - i), stroke: c))
  place(line(start: (i, h - i), end: (i, h - i - a), stroke: c))
  place(line(start: (w - i, h - i), end: (w - i - a, h - i), stroke: c))
  place(line(start: (w - i, h - i), end: (w - i, h - i - a), stroke: c))
}

// `#show: graphic.with(800, 480)` at the top of each graphic
#let graphic(w, h, body) = {
  set page(width: w * 1pt, height: h * 1pt, margin: 0pt, fill: bg, background: decor(w * 1pt, h * 1pt))
  set text(font: sans, fill: ink, size: 9pt, hyphenate: false)
  set par(leading: 0.45em)
  body
}

// ---- building blocks ----

// place `body` with its top-left corner at (x, y) points from the top-left of the enclosing page or card
#let at(x, y, body) = place(top + left, dx: x * 1pt, dy: y * 1pt, body)

#let mono-text(body, size: 8.5pt, fill: muted, weight: "regular", tracking: 0.04em) = text(
  font: mono,
  size: size,
  fill: fill,
  weight: weight,
  tracking: tracking,
  body,
)

#let kicker(items, fill: accent) = mono-text(upper(items.join("   ·   ")), size: 8.5pt, fill: fill, tracking: 0.06em)

#let headline(body, size: 24pt) = text(weight: 800, size: size, tracking: -0.015em, body)

#let card(w, h, body, stroke: ink, fill: paper) = block(
  width: w * 1pt,
  height: h * 1pt,
  fill: fill,
  stroke: 1pt + stroke,
  radius: 8pt,
  body,
)

#let badge(body, fill: ink) = box(
  fill: fill,
  radius: 3pt,
  inset: (x: 6pt, y: 4.5pt),
  mono-text(body, size: 8pt, fill: white, weight: "bold"),
)

// a CeTZ canvas of w x h points whose drawing gets `p(x, y)`, mapping points from the top-left (as on the page) to
// canvas coordinates, so charts and page use the same coordinates
#let chart(w, h, draw) = cetz.canvas(length: 1pt, {
  import cetz.draw: *
  rect((0, 0), (w, h), stroke: none)
  draw((x, y) => (x, h - y))
})

// a filled bar from (x, y) top-left, `len` long and `h` high
// (the colour is not called `fill`: cetz.draw exports a function of that name)
#let bar(p, x, y, len, h, color, radius: 3) = {
  import cetz.draw: rect
  if len > 0 { rect(p(x, y), p(x + len, y + h), fill: color, stroke: none, radius: calc.min(radius, len / 2)) }
}
