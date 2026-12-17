# The book and the site with each release

**Status:** done 2026-12-17 (release-book-and-site-implementation.md); the site's deploy is seen
working only at the first published release. Amends binary-release.md, decision 9 ("only the `.exe`
is uploaded").

## Decisions (the developer, 2026-12-09)

1. **A release has three files beyond the source:** the `.exe`, the book's PDF, and its EPUB.
2. **The site, the PDF, and the EPUB change only at a release:** never on a push to main. What a
   reader finds online is what the released engine is. This is one reason for the candidates
   (release-2027-1-0.md, "Release candidates"): the book is proven with the engine before the tag.

3. **Each says its version, as an edition** (the developer, 2026-12-09): the site, the PDF, and the
   EPUB name the release they belong to.

## Design

### The version, as an edition

- **One source:** `Cargo.toml`'s version, the one the tag must match (binary-release.md, decision
  11). `bin/site` reads it and passes it to Quarto as metadata (`-M version:2026.12.0`), as it
  passes `revised`; nothing typed twice. A development build shows the version too, the one being
  prepared.
- **"Version 2026.12.0"** (the developer, 2026-12-09), the same words on the site and both covers.
- **Where:**
  - the site's footer: "Version 2026.12.0", replacing "Last revised <date>", which loses its meaning once
    the site changes only at releases (the developer); `revised` is no longer passed;
  - the PDF's cover, small, under the logo (the template sets the author's line from a plain
    string, with no room after it);
  - the EPUB's cover, under the logo likewise: drawn by `docs/cover.typ` over `logo/cover.svg`
    (`--input version=...`), so the SVG stays fixed and the version is never typed into it.
- **Done ahead of the rest (2026-12-09),** so it is not forgotten: `bin/site` reads the version and
  passes it; the footer, both covers. The metadata of the two files is left out: Pandoc has no
  version field.
- **The files' names carry the tag, as the `.exe`'s** (the developer, 2026-12-09):
  `fattorini-v2026.12.0.pdf` and `fattorini-v2026.12.0.epub`. A permanent link to the latest
  file is then not possible; the site links the latest release's page
  (`.../releases/latest`), where the three files are.

### The PDF and the EPUB: built by `arena release`, at the tag

- **Built, not picked up:** a PDF lying in `docs/_book/` may come from an earlier edit. So
  `arena release` renders the book itself, after its checks of the tag and the clean tree (step 2)
  and before the draft (step 7): the cover (`quarto typst compile docs/cover.typ ...`), then
  `quarto render docs --profile book --epub-title-page=false`, the same commands as `bin/site`.
  - The two commands live in one place: `bin/site` gains `--book` (the book alone), and the arena
    runs `bin/site --book` through Git Bash (`bash bin/site --book`), so neither repeats the other.
    To check: that `Command` finds `bash` on the PATH (Git Bash's), as `cargo` and `gh` are found.
- **Named by the tag,** as the `.exe`: copied from `docs/_book/` into `target/release-build/` as
  `fattorini-v2026.12.0.pdf` and `fattorini-v2026.12.0.epub`.
- **Checked:** both exist and are not empty; a failed render stops
  the release before any upload, as a failed build does.
- **Uploaded together:** `gh release create <tag> <exe> <pdf> <epub> --draft --verify-tag ...`.
- **`--dry-run`** renders both too, and says where, so they are read before any tag.
- **A candidate's** PDF and EPUB are part of what is checked; a candidate changing only `docs/`
  gets new book files and keeps its gauntlet (release-2027-1-0.md).

### The site: deployed when a release is published

- `.github/workflows/site.yml`: `on: release: types: [published]` (and `workflow_dispatch`), no
  longer `push: branches: [main]`. Its checkout takes the release's tag (the event's own ref), so
  the site is the tagged commit's, as the PDF and the EPUB.
- **Candidates never deploy:** a candidate is a draft (binary-release.md, decision 8), and a draft
  fires no `published`. A pre-release would: the job is skipped when
  `github.event.release.prerelease` is true, in case one is ever made.
- The workflow's header comment says the new trigger and why.
- Between releases, the developer sees the site locally (`bin/site`), as now.

## To change

1. `bin/site`: `--book` renders the cover and the book alone (as `--site` the site alone); the
   version read from `Cargo.toml` and passed to every render and to the cover.
2. The version shown: the site's footer (`_quarto-website.yml`), the PDF's cover
   (`docs/typst-show.typ`), the EPUB's cover (`docs/cover.typ`).
3. `crates/arena/src/release.rs`: step 5b renders the book (`bash bin/site --book`), copies and
   names the two files, checks them; step 7 uploads three files; the module comment says so;
   `--dry-run` prints the two paths.
4. `.github/workflows/site.yml`: the trigger, the tag's checkout, the pre-release guard, the comment.
5. binary-release.md: decision 9 amended, pointing here.
6. DEV.md, "Releases": the release uploads three files, the site follows publication.

## Settled (the developer, 2026-12-15)

- **Downloads from the site:** nothing to change. The homepage's Download link (`docs/_links.html`)
  points at `.../releases`, whose top is the latest release, with its three files; as good as
  `/releases/latest`, since candidates are drafts and no pre-release is ever made.
- **Quarto on the release machine:** `arena release` needs it, as `bin/site` does. Checked in
  step 3 with `cargo about` and `gh`, before any build: missing, the release fails, saying so.
