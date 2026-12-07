# The site, the EPUB and the PDF by Quarto: implementation (2026-12-07)

The design is site-from-markdown.md, its open points settled as proposed (the developer,
2026-12-07): no EPUB or PDF attached to releases yet, no `references.bib` yet; Typst for a book is
confirmed by the first render.

## Files

- `docs/_quarto.yml`: the book, its table of contents (one part a chapter), the downloads, the
  formats (html with a light and a dark theme, epub, typst).
- `docs/theme-light.scss`, `docs/theme-dark.scss`: the logo's palette over Quarto's `cosmo`.
- `docs/index.md`: the opening page, the developer's two leads. Each page `.md`: `title` and
  `description`, its body TO BE FILLED.
- `bin/site`: the dash check, then `quarto render docs`.
- `.github/workflows/site.yml`: on a push to main, on `windows-latest`, Quarto set up, `bin/site`,
  `docs/_book/` deployed to Pages.
- `.gitignore`: `/docs/_book/`, `/docs/.quarto/`.
- DEV.md, "The site".

## Removed by the developer

The hand-written HTML (`docs/index.html`, `docs/*/*.html`), `docs/.nojekyll`, `docs/style.css`
(replaced by the two themes), and `crates/site/` (the dropped converter, never committed).

## Checks

1. `./bin/site` renders all three formats without error; if Typst refuses a book, the PDF waits
   (`--to html,epub` meanwhile) and the design is revisited, never with LaTeX.
2. `docs/_book/index.html` in a browser, light and dark, the toggle, the sidebar, the downloads.
3. `fattorini.epub` in a reader, `fattorini.pdf` in a viewer.
4. On main: Pages' source switched to "GitHub Actions", the first deploy checked.
