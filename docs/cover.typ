// The EPUB's cover as a PNG (bin/site renders it to logo/cover.png): an e-reader sizes a bitmap
// cover by its pixels and shows it whole, where it crops an SVG one. One page the size of
// logo/cover.svg, the cover's one source, with no margin; at 72 pixels an inch, a point is a pixel.
// The edition, "Version 2026.12.0" (the developer, 2026-12-09), drawn under the logo:
// bin/site passes it (`--input version=...`), so the SVG never carries it.
#set page(width: 1600pt, height: 2400pt, margin: 0pt)
#place(image("logo/cover.svg", width: 100%, height: 100%))
#let version = sys.inputs.at("version", default: none)
#if version != none {
  place(top + center, dy: 2290pt, text(font: ("Georgia", "Libertinus Serif"), size: 56pt, fill: rgb("#24382c"), "Version " + version))
}
