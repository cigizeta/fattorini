# The EPUB's cover as a PNG, made by bin/site

## Problem

The EPUB's cover is `docs/logo/cover.svg` (1600 x 2400, portrait, the title, the subtitle, the
author, and the logo on cream). Thorium shows it fitted to the window's width and cropped in height:
the logo, at the bottom, is cut off. The EPUB's cover page sizes a bitmap by its pixels, which an SVG
does not give it in the same way. A PNG of the same cover is expected to show whole.

## Design

- `docs/logo/cover.svg` stays the one source of the cover, written by hand, committed.
- `bin/site` renders it to `docs/logo/cover.png`, 1600 x 2400, before rendering the book, with the
  Typst that ships with Quarto: `quarto typst compile` over a small Typst file holding one page the
  size of the SVG, no margin, the SVG filling it.
  - The Typst file: `docs/cover.typ`, committed, a few lines:
    `#set page(width: 1600pt, height: 2400pt, margin: 0)` and
    `#image("logo/cover.svg", width: 100%, height: 100%)`; at `--ppi 72` a point is a pixel.
  - Typst draws the SVG's text with the fonts it finds; Georgia is on Windows, the only platform.
- `docs/logo/cover.png` is generated, never committed: one line in `.gitignore`.
- `_quarto-book.yml`'s `cover-image` points to `logo/cover.png`.
- The site does not use the cover; only the book profile needs the PNG, so `bin/site` makes it just
  before `quarto render docs --profile book`.

## Not chosen

- A PNG committed once and redone by hand: a binary in the history, and a cover that falls behind
  the title the day someone forgets.
- The PDF's first page as the cover: needs the book's Typst source kept (`keep-typ`) and a second
  compile of the whole book.

## Steps

1. `docs/cover.typ` as above.
2. `bin/site`: before the book render, `quarto typst compile docs/cover.typ docs/logo/cover.png --ppi 72`.
3. `.gitignore`: `docs/logo/cover.png`.
4. `_quarto-book.yml`: `cover-image: logo/cover.png`.
5. The developer runs `bin/site`, deletes the book from Thorium's library, imports it again, and
   checks the cover whole on one page, then the title page gone (`--epub-title-page=false`).

## Outcome (2026-12-09)

Done and checked in Thorium. The PNG renders right, but the crop was not the SVG's fault: Thorium's
two-page mode gives the cover a column too short for a portrait image, and fits it to the width.
`docs/epub.css` caps the cover at the screen's height, which fixed it; scrolling mode was always
whole. The generated title page is gone too: `--epub-title-page=false` on `bin/site`'s command line,
since Quarto's YAML drops that option (and has no `pandoc-args`).

## Open (answered)

- Whether `quarto typst compile` accepts `--ppi` and a `.png` output as the Typst CLI does; if not,
  the first run's error says, and the step changes.
- Whether the page's `docs/cover.typ` is picked up by Quarto as a page of the site or the book; it
  should not be, being neither `.md` nor `.qmd`.
