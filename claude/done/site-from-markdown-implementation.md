# The site, the EPUB and the PDF by Quarto: implementation (2026-12-07)

The design is site-from-markdown.md, "As built" included; its open points settled as proposed (the
developer, 2026-12-07): no EPUB or PDF attached to releases yet, no `references.bib` yet; Typst for
a book confirmed by the first render.

## Files

- `docs/_quarto.yml`: the shared settings; `website` the default profile.
- `docs/_quarto-website.yml`: the site into `docs/_site/`: the pinned bar, no search, the footer,
  the theme, the filters.
- `docs/_quarto-book.yml`: the EPUB and the PDF into `docs/_book/`; its chapter list is the one
  list of the pages.
- `docs/theme-light.scss`: the logo's palette over Quarto's `cosmo`, and every rule of the look.
- `docs/nav.lua`: the trail above each page's title, the page's part read from the book's list.
- `docs/top-links.lua`: `[Top]` at the right of each section heading.
- `docs/_links.html`: the homepage's Download, Source and Author, inserted on the homepage by `nav.lua`, on the site only (as an `include-before-body`, it broke
  the PDF: Typst cannot take HTML).
- `docs/index.md`: the large logo, the developer's two leads, the contents. Each page `.md`:
  `title` alone (the descriptions removed by the developer, 2026-12-07).
- `bin/site`: the dash check, then the website (with `revised`), then the book unless `--site`.
- `.github/workflows/site.yml`: on a push to main, on `windows-latest`, Quarto set up,
  `bin/site --site`, `docs/_site/` deployed to Pages.
- `.gitignore`: `/docs/_site/`, `/docs/_book/`, `/docs/.quarto/`.
- DEV.md, "The site".

## Removed by the developer

The hand-written HTML (`docs/index.html`, `docs/*/*.html`), `docs/.nojekyll`, `docs/style.css`,
`docs/theme-dark.scss`, and `crates/site/` (the dropped converter, never committed).

## Checks

1. `./bin/site` renders the site, the EPUB and the PDF without error.
2. `docs/_site/index.html` in a browser, wide and at 400 px: the bar, the homepage, a page's trail,
   `[Top]`, a chapter link landing below the bar, the footer's alignment.
3. `fattorini.epub` in a reader, `fattorini.pdf` in a viewer.
4. On main: the first deploy checked (Pages' source is already "GitHub Actions").
