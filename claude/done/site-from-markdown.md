# The site, the EPUB and the PDF from Markdown, by Quarto (design, 2026-12-07)

**Revised the same day:** the sections "The project" and "The look" below describe the first, book
only design. What was built instead is under "As built", at the end; the rest stands.

The developer writes the site's pages (docs-editing.md), and writing prose in HTML is clumsy. The
pages move to Markdown, and every output is generated, never committed: **one source of truth**
(the developer, 2026-12-07). From the same Markdown, three outputs: **the website, an EPUB and a
PDF** (the developer, 2026-12-07).

**The tool: Quarto** (the developer, 2026-12-07), already chosen once for the dropped companion
book (companion-book.md). A first design had a converter of our own (a Rust crate over
`pulldown-cmark`); with EPUB and PDF required it would have grown into a small Quarto, and it was
dropped before any commit. **The PDF goes through Typst, never LaTeX** (the developer, 2026-12-07):
Typst ships inside Quarto, nothing else to install.

## The project

- **A Quarto book project in `docs/`:** `docs/_quarto.yml`, `docs/index.md`, one folder a chapter,
  one `.md` a page. A book, not a website project: only a book renders to HTML, EPUB and PDF from
  one table of contents.
- **The table of contents is `_quarto.yml`:** one `part` a chapter, its pages in reading order.
  It replaces the index's hand-made lists; Quarto builds the navigation (a sidebar, previous and
  next links) from it.
- **`index.md`** is the book's opening page: the developer's two lead paragraphs.
- **A page's front matter:** `title`, and `description` for the line the old index showed (Quarto's
  own key, used as the meta description). The pages' `what` becomes `description`.
- **Output:** `docs/_book/`, gitignored, rebuilt by each render: the site, `fattorini.epub`,
  `fattorini.pdf`. The site offers both files for download from every page (`downloads: [pdf, epub]`).
- **Paths change:** a page's URL becomes `search/alpha-beta.html` as today if the folders are kept,
  but the homepage's look becomes Quarto's (below).

## The look

Quarto's book theme, light and dark (`theme: light: ..., dark: ...`, a toggle on the page), with
`style.css` reworked as a Quarto SCSS theme in the logo's palette: cream, deep green and brass. The
hero with the large logo becomes the book's cover (`cover-image`) in the EPUB and PDF, and the
site's title page. The site will not look exactly as today: a sidebar of chapters replaces the
homepage's contents list.

## Diagrams

SVG files beside the page that shows them, drawn by Claude from the developer's description (a
drawing is not prose), included as images: `![The search tree.](flow.svg)`. They work in all three
outputs. As images they cannot read the page's colours, so each is drawn in colours that read on
both the light and the dark background.

## Building

- **Locally:** Quarto installed once on each machine that builds the site (`winget install
  Posit.Quarto`). `bin/site` renders `docs/` (`quarto render docs`); the preview is
  `docs/_book/index.html` in a browser, or `quarto preview docs` for a live reload while writing.
- **Published:** a workflow on every push to main, on `windows-latest`: Quarto set up by
  `quarto-dev/quarto-actions/setup`, `quarto render docs`, then `docs/_book/` uploaded and deployed
  to GitHub Pages. The developer switches Pages' source to "GitHub Actions", once.
- **Checks:** Quarto warns on a broken cross-reference. The em and en dash check (CLAUDE.md) runs in
  `bin/site` before rendering, a `grep` over `docs/**/*.md` that stops the build.

## Open

1. **Typst for a book:** to confirm on the Quarto version installed that a book project renders to
   `typst` (not only single documents). If it does not, the PDF waits for a Quarto that does; LaTeX
   stays out.
2. **Releases:** whether each release also attaches `fattorini.pdf` and `fattorini.epub`.
   Proposed: not yet; the site's downloads are enough until the pages are written.
3. **Citations:** a `references.bib` as the companion book planned, or none. Proposed: none until a
   page needs one.

## As built (2026-12-07)

**Two profiles, not one book.** A book's HTML is a sidebar of chapters, which the developer did not
want; the site became a Quarto website project and the book stayed for the EPUB and the PDF only.
`_quarto.yml` holds the shared settings and makes `website` the default profile;
`_quarto-website.yml` renders the site into `_site/`; `_quarto-book.yml` the EPUB and the PDF
(Typst, the orange-book template, which requires an `author`) into `_book/`. Typst for a book was
confirmed (open point 1). The book's chapter list is the one list of the pages; the homepage's
contents follow it by hand.

**The look, each point the developer's, 2026-12-07:**

- A wiki, plain and usable; **light only**, in the logo's palette (the dark theme deleted).
- **No search, no menu.** A hamburger was tried and dropped: a visitor cannot be counted on to open
  it, so every target is visible. The green bar is **pinned** and holds only the logo and the name,
  leading home.
- **One layout at every width, mobile first:** nothing changes with the screen but the column's
  width (Quarto's default, at most 800 px).
- **The homepage:** the large logo, the two leads, then the contents, a heading for each chapter
  and its pages. Its own links, Download, Source and Author, stand stacked at its top right, below
  the bar, on the cream (`_links.html`, inserted on the homepage alone by `nav.lua`, on the site only): tried in the bar (crowded on
  a phone) and in the footer ("the worst place") first. Only these carry Wikipedia's box-and-arrow
  mark; links in the text stay plain.
- **A page:** a small trail above the title, "Home > chapter > page", Home and the chapter as
  ordinary links (`nav.lua`, which writes the title itself, Quarto's title block off). The
  description was dropped: not shown, then removed from the pages' front matter by the developer. No previous and next links, no breadcrumb rule, no contents box: tried
  after the Chess Programming Wiki and Quarto's guide, and dropped.
- **Section headings:** no anchor symbol; `[Top]` at the right, the brackets muted, as Wikipedia's
  `[edit]` (`top-links.lua`). A heading reached by a link stops below the pinned bar.
- **The footer:** "Last revised" and the build's date (`bin/site` passes `revised`), right after
  the text, under a line, left aligned, at the same inset as the logo (one variable for both).

## What the dropped converter leaves to undo

`crates/site/` (never committed) to delete; the workspace's `pulldown-cmark` already removed; the
pages' `.md` already written, their `what` to become `description`; `docs/index.md` to lose its
chapter lists to `_quarto.yml`; `bin/site`, the workflow and DEV.md's "The site" to rewrite for
Quarto.
