// Quarto's typst-show.typ partial for its book format (orange-book 0.7.1), copied as is from Quarto's
// own, with one argument added: heading-style 1 (the developer, 2026-12-09), chapter titles in a
// closed box inside the margins instead of style 0's box open on the right and bleeding off the
// page. Quarto passes no option for it. The logo is set here too. Re-copy from Quarto's on a Quarto upgrade that changes it.
#import "@preview/orange-book:0.7.1": book, part, chapter, appendices

#show: book.with(
$if(title)$
  // The cover's type (the developer, 2026-12-09): the title much larger than the template's 25pt,
  // in the deep green, spaced; the subtitle in italic; more space before the author, whose line
  // the template sets from a plain string. The book's own Libertinus Serif throughout, a typeface
  // Typst carries, so the cover renders the same on any machine.
  title: text(size: 2.2em, fill: rgb("#2f4a3a"), tracking: 0.06em)[$title$],
$endif$
$if(subtitle)$
  subtitle: [#text(style: "italic", size: 0.8em)[$subtitle$] #v(1.2cm)],
$endif$
$if(by-author)$
  author: "$for(by-author)$$it.name.literal$$sep$, $endfor$",
$endif$
$if(date)$
  date: "$date$",
$endif$
$if(lang)$
  lang: "$lang$",
$endif$
  // The logo's palette, as on the site (theme-light.scss), instead of the template's blue (the
  // developer, 2026-12-09): deep green for titles, boxes, bars, and links.
  main-color: rgb("#2f4a3a"),
  // The logo on the cover, not on the Preface's page (the developer, 2026-12-09); Quarto's own
  // partial takes it from a _brand.yml, which the book has none of.
  logo: none,
  // The cover all cream, the logo's ground, the logo below the title and the author (the
  // developer, 2026-12-09). The template places `cover` at the page's bottom, inside the margins:
  // a block the page's size, stretched over its margins (the template's 3cm, 3cm top, 2.5cm
  // bottom), cream. The title band is left unfilled. The logo is centered between the band (7.5cm
  // tall, centered on the page) and the page's foot: a region from the band's lower edge down to
  // the foot, half the page less 3.75cm tall. Not moved down over a bottom margin: measured on the
  // rendered cover, the region already ends at the page's foot.
  // Under the logo, small, the edition: "Version 2026.12.0" (the developer, 2026-12-09),
  // which bin/site passes as `version`.
  cover: block(width: 100%, height: 100%, outset: (x: 3cm, top: 3cm, bottom: 2.5cm), fill: rgb("#f4efe2"), context align(bottom, block(width: 100%, height: page.height / 2 - 3.75cm, align(center + horizon, stack(spacing: 0.6cm, image("logo/logo-light-large.svg", width: 6cm, height: auto, alt: "Fattorini's logo: two clocks on a tilting beam, a tumbling chess clock"), text(size: 0.9em, fill: rgb("#24382c"))[$if(version)$Version $version$$endif$]))))),
  cover-background: none,
  heading-style: 1,
  // The text at 12pt, not the template's 10pt, small on a line A4's 15cm wide (the developer,
  // 2026-12-09). Every size in the template is relative to it, the headings' and the cover's too.
  font-size: 12pt,
  // A 17cm x 24cm page, a technical book's, not A4 (the developer, 2026-12-09), and the page fitted
  // to a screen shows the text larger.
  width: 17cm,
  height: 24cm,
  // Side margins of 1.3cm, not the template's 3cm (the developer, 2026-12-17): a 14.4cm line, so a
  // code block holds the snippets' 80 characters at the code size below, measured on the rendered
  // page (75 at 1.7cm). Top and bottom stay the
  // template's. The part pages and the cover still stretch their color 3cm to each side, past the
  // page's edge, which only clips it.
  margin: (x: 1.3cm, bottom: 2.5cm, top: 3cm),
$if(toc-depth)$
  outline-depth: $toc-depth$,
$endif$
$if(lof)$
$if(crossref.lof-title)$
  list-of-figure-title: "$crossref.lof-title$",
$else$
$if(quarto.language.crossref-lof-title)$
  list-of-figure-title: "$quarto.language.crossref-lof-title$",
$endif$
$endif$
$endif$
$if(lot)$
$if(crossref.lot-title)$
  list-of-table-title: "$crossref.lot-title$",
$else$
$if(quarto.language.crossref-lot-title)$
  list-of-table-title: "$quarto.language.crossref-lot-title$",
$endif$
$endif$
$endif$
$if(quarto.language.crossref-ch-prefix)$
  supplement-chapter: "$quarto.language.crossref-ch-prefix$",
$endif$
$if(margin-geometry)$
  padded-heading-number: false,
$endif$
)

// Code blocks smaller than the template's (the developer, 2026-12-17): on the 11cm line a code line
// held about 57 characters and the snippets, written to 80, wrapped. Inline code keeps its size.
// Highlighted blocks are not `raw`: Pandoc draws them with its own `Skylighting` function, defined
// before this partial, so that function is wrapped; the `raw` rule covers blocks without a language.
// Both kinds get a gap above and below (the developer, 2026-12-17), so a block does not touch the
// paragraphs around it.
#show raw.where(block: true): it => block(above: 1em, below: 1em, text(size: 0.85em, it))
#let pandoc-skylighting = Skylighting
#let Skylighting(..args) = block(above: 1em, below: 1em, {
  set text(size: 0.85em)
  pandoc-skylighting(..args)
})

$if(margin-geometry)$
// Configure marginalia page geometry for book context
// Geometry computed by Quarto's meta.lua filter (typstGeometryFromPaperWidth)
// IMPORTANT: This must come AFTER book.with() to override the book format's margin settings
#import "@preview/marginalia:0.3.1" as marginalia

#show: marginalia.setup.with(
  inner: (
    far: $margin-geometry.inner.far$,
    width: $margin-geometry.inner.width$,
    sep: $margin-geometry.inner.separation$,
  ),
  outer: (
    far: $margin-geometry.outer.far$,
    width: $margin-geometry.outer.width$,
    sep: $margin-geometry.outer.separation$,
  ),
  top: $if(margin.top)$$margin.top$$else$1.25in$endif$,
  bottom: $if(margin.bottom)$$margin.bottom$$else$1.25in$endif$,
  // CRITICAL: Enable book mode for recto/verso awareness
  book: true,
  clearance: $margin-geometry.clearance$,
)
$endif$
