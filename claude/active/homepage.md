# Fattorini's homepage: design and plan

Status: designed (the developer, 2026-11-30), not yet applied.

`docs/` today serves "Inside Fattorini" alone (mini-cpw.md) at `cigizeta.github.io/fattorini/`.
It becomes Fattorini's homepage, with the wiki one level down.

## Decided (the developer, 2026-11-30)

1. **The wiki moves to `docs/wiki/`**, served at `/fattorini/wiki/`; the homepage owns
   `/fattorini/`. No wiki page is published yet, so no link breaks. mini-cpw.md's layout (one
   folder per topic) now holds under `docs/wiki/`.
2. **The author's page is a user site, `cigizeta/cigizeta.github.io`,** served at
   `cigizeta.github.io/`: a separate repository the developer creates, listing their projects
   (Fattorini, Aio64 once public). Not in this repository: the developer's name and profile stay
   out of its files. Claude drafts its content as text for the developer to paste; nothing about it
   is written here beyond the link.
3. **No ratings on the homepage:** neither CCRL nor Lichess, nothing to go stale. The README's
   Strength section keeps them.
4. **Today's style, reorganized:** the same palette and plain look, `style.css` shared by both
   pages; hand-written HTML, no script, no external fonts. **Superseded the same day (the
   developer, 2026-11-30): a header after stockfishchess.org's,** below.

## One page (the developer, 2026-11-30, superseding decision 1 and "Inside" below)

The wiki's contents follow the hero on the homepage itself, after a horizontal line, under
"Inside Fattorini" (`#inside`); the bar's "Inside" link is removed, and `docs/wiki/index.html`
deleted (`git rm` by the developer). Its topic pages, once written, still go one folder per topic.
The README links `#inside`.

## The header and hero, after stockfishchess.org (the developer, 2026-11-30)

- **A top bar on every page,** homepage and wiki alike: the small logo and "Fattorini" left (a
  link home), four links right: **Download** (the latest release), **Source** (the repository),
  **Inside** (the wiki), **Author** (`https://cigizeta.github.io/`, the author's page, which lists
  the related projects). "Inside" opens `wiki/index.html` under the same bar, so to the visitor
  the content changes under a fixed header; the current page's link is marked.
- **The homepage's hero:** "Fattorini" large in brass, then the tagline (no headline, the developer, 2026-11-30); the large logo
  right, a soft glow behind it. Stacked on a phone. No buttons (the developer, 2026-11-30): the
  bar's Download and Source are enough. Nothing below the hero but the footer (the developer,
  2026-11-30): the "Inside Fattorini" and "The name" paragraphs removed; the name's story stays in
  the README.
- **Light and dark follow the system,** both from the logo's palette; no script, no external font.
- The footer keeps AGPLv3 only: the author's link moved to the bar.
- Links name the file (`wiki/index.html`, `../index.html`), not the folder, so a local `file://`
  preview works as Pages does.

## The homepage, `docs/index.html`

- Title `Fattorini`; the large logo, centred, as today.
- The tagline: a UCI chess engine, written in Rust, whose neural networks are trained on a limited
  compute budget.
- A row of three links: **Download** (the repository's releases page), **Source** (the
  repository), **Inside Fattorini** (`wiki/`).
- The name's story, moved from today's lead paragraph: Antonio Fattorini and the first chess clock.
- Footer: free software under the GNU AGPLv3; "Author" linking to `https://cigizeta.github.io/`.
  Shipped now, dead until the user site exists (the developer, 2026-11-30: it will be fixed).
- The move of step 1 is a `git mv` the developer runs, so the wiki keeps its history.

## The wiki, `docs/wiki/index.html`

Today's `index.html` moved as is, but for:

- a header link back home (`../`, the existing `.page-header` and `.home-link` classes);
- asset paths one level up: `../style.css`, `../logo/...`;
- its lead paragraph shortened to what the wiki is, the engine's description now on the homepage.

## Steps

1. `docs/wiki/index.html`: today's page, edited as above.
2. `docs/index.html`: the homepage, written new.
3. `docs/style.css`: a `.links` row (three links, wrapping on a phone, each at least 44px tall);
   its header comment from "the mini CPW's" to "the site's".
4. README: the "companion website" link to `https://cigizeta.github.io/fattorini/wiki/`, and the
   homepage linked near the top.
5. mini-cpw.md and mini-cpw-implementation.md: a line each that the wiki now lives under
   `docs/wiki/` (homepage.md).
6. Checked by opening both pages in a browser, light and dark, at phone width; then committed by the
   developer.
