// The EPUB's cover as a PNG (bin/site renders it to logo/cover.png): an e-reader sizes a bitmap
// cover by its pixels and shows it whole, where it crops an SVG one. One page the size of
// logo/cover.svg, the cover's one source, with no margin; at 72 pixels an inch, a point is a pixel.
#set page(width: 1600pt, height: 2400pt, margin: 0pt)
#image("logo/cover.svg", width: 100%, height: 100%)
