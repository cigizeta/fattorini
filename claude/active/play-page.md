# The Play page and the homepage's four buttons (2026-12-10)

**Postponed (the developer, 2026-12-10):** the Play page needs a light Fattorini network, smaller
and trained separately. The networks of today are too large for a browser: a halfk + threats table
of 8 king buckets has N = 65,452 rows, so `(65,452 +> 512) * 2` weighs about 134 MB as the `.nnue`'s
`f32` (past GitHub Pages' 100 MB a file) and about 36 MB quantized (`i16` piece and state rows, `i8`
threat rows); 768 wide, about 201 MB and 55 MB. Estimated from the file format, not measured. The
decisions below stand for when the light network exists; its size sets how the page loads it. Until then the homepage keeps its three text links: they become
buttons only together with the Play page.

**The Play page's engine plays like a human (the developer, 2026-12-10):** nobody enjoys playing a
super-human engine. Not a handicapped Fattorini (human-rotor.md's direction, which plays like a weak
engine, not like a person). How to build one is an open problem (the developer, 2026-12-10).
Training on human games by rating (Maia) predicts about half of the moves played, but plays the
mode of many players, stronger and more consistent than any one of them; it models no calculation,
so its mistakes are not human ones; it sees no game as a whole (fatigue, time trouble); and
matching moves measures imitation, not whether its opponent feels a person across the board. No
design yet, nor a way to measure success; the Play page waits on both.

**Styles (the developer, 2026-12-10):** the engine plays in a style the visitor picks, as aggressive
or strategic, much as an LLM has styles. An LLM's style comes from conditioning (a prompt),
fine-tuning on a corpus, or preference tuning by a judge; chess has each: a style input beside the
position, games selected by player or by a classifier, and a judge (a style classifier, or an
evaluation biased toward king attack or sharp positions). A style, unlike "human", can be checked:
a classifier tells whether the engine's games read as aggressive. Open: how each style is defined,
by quantities one can count (sacrifices, pawn storms, pieces aimed at the king for aggressive; the
harder strategic, closed structures and quiet improving moves).

The homepage's three text links (Download, Source, Author, in `docs/_links.html`) become four
buttons: Download, Source, Author, and Play. Play opens a page of the site where a visitor plays
Fattorini in the browser, the engine compiled to wasm.

## Decisions (the developer, 2026-12-10)

- **wasm32 is the one sanctioned second target.** Windows stays the only native platform; still no
  Linux. CLAUDE.md's platform section records the exception.
- **simd128** for the accumulator's and the head's loops in the browser, beside the AVX2 ones.
- **Chessground** for the board (GPL-3, AGPL-compatible), vendored as static files.
- **Claude makes the docs/ changes:** the buttons, the Play page, and the leaving-the-site sentence
  of `docs-editing.md`, reviewed by the developer as `git diff docs/`.

## The buttons

- One row on a wide screen, a 2 × 2 grid on a narrow one: one CSS grid rule in `theme-light.scss`.
- Download, Source, and Author keep their addresses and the leaving-the-site mark; Play points to
  the site's own page and carries none.
- `docs-editing.md`'s Links section: "only the homepage's own links (Download, Source, Author)
  carry the leaving-the-site mark" becomes the homepage's buttons that leave the site.

## The engine on wasm32

The library must compile for `wasm32-unknown-unknown`. What stands in the way, and the fix:

| Obstacle | Fix |
|---|---|
| `windows-sys` (memory, core pinning, home's gateway) | Target-specific dependency, code under `cfg(windows)` |
| `mimalloc` | Binary only, never in the library's wasm build |
| `shakmaty-syzygy` with `mmap` | Target-specific dependency; no tablebases in the browser |
| AVX2 loops | A `simd128` twin under `cfg(target_arch = "wasm32")` |
| Lazy SMP | One thread: GitHub Pages cannot send the COOP/COEP headers threads need |
| `std::time::Instant` panics | A small clock reading `performance.now()` on wasm |
| The embedded network's size | To measure first; compress if it is large |

Every `cfg` added is a pair Windows/wasm32 only, never a Linux path.

## The crate

`crates/fattorini-web`: a thin `wasm-bindgen` wrapper exposing one call, a UCI line in, the output
lines back. A Web Worker runs it, so a search never freezes the page; the page speaks plain UCI to
the worker, and the engine knows nothing of the browser.

## The Play page

- Chessground's board; the visitor picks a color and a strength (a fixed movetime).
- New game and take back. No accounts, nothing stored.
- Chessground's files vendored under `docs/`, its license in the third-party notices.

## The build

- `site.yml` adds the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`.
- `bin/site` builds `fattorini-web` and copies the `.wasm`, its JS glue, and the worker into
  `docs/_site/play/`. Nothing built is committed.

## Open

- The network's size in the wasm, measured before the page's loading is designed.
- simd128's speed against AVX2, measured once the twin exists, to set the strengths' movetimes.

## Order

1. The library compiles for wasm32 (dependencies and `cfg` pairs), scalar first, tests green on
   Windows.
2. The simd128 loops, checked against the scalar ones bit for bit.
3. `fattorini-web` and the worker.
4. The Play page with Chessground.
5. The buttons, and `docs-editing.md`'s sentence.
6. `site.yml` and `bin/site`.
