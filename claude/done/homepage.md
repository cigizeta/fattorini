# Fattorini's homepage

Status: done (the developer, 2026-11-30). `docs/` serves Fattorini's homepage at
`cigizeta.github.io/fattorini/`, the technique pages one folder per chapter beneath it
(mini-cpw.md).

## Decided (the developer, 2026-11-30)

- **One page.** The homepage is the hero, then a short introduction of the engine carrying the
  `#inside` anchor, saying that what follows briefly explains its techniques, then the contents by
  chapter. No "Inside Fattorini" heading, and never called a wiki: no wiki framework is behind it.
  The planned `docs/wiki/` was dropped. The README links `#inside`.
- **A top bar on every page, after stockfishchess.org's:** the small logo and "Fattorini" left (a
  link home on the technique pages, plain on the homepage, which would only link to itself), three
  links right: **Download**
  (`https://github.com/cigizeta/fattorini/releases`, every release), **Source** (the repository),
  **Author** (`https://cigizeta.github.io/`, the author's page).
- **The hero:** "Fattorini" large in brass, then the tagline; no headline, no buttons (the bar's
  Download and Source are enough). The large logo right, a soft glow behind it; stacked on a phone.
- **No ratings on the homepage:** neither CCRL nor Lichess, nothing to go stale. The README's
  Strength section keeps them. The name's story stays in the README too.
- **Style:** the logo's palette, light and dark following the system; hand-written HTML, one shared
  `style.css`, no script, no external font. The footer holds the revision date alone.
- **Links name the file** (`index.html`, `../index.html`), not the folder, so a local `file://`
  preview works as Pages does.
- **The author's page is a user site, `cigizeta/cigizeta.github.io`,** a separate repository,
  maintained there. Nothing about it is written here beyond the Author link, now live.
