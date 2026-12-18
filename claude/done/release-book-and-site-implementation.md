# The book and the site with each release: implementation

**Status:** done 2026-12-17: the tests pass, `bin/site` refuses an unknown option, the dry run
renders the PDF and the EPUB (both covers saying "Version 2027.1.0"); the `github-pages` environment
allows tags `v*` beside `main` (a manual run is checked against its branch, a release against its
tag). The site's deploy is seen working only at the first published release. This is step 4 of release-2027-1-0.md. Implements release-book-and-site.md,
"To change"; its items 2 (the version shown) and part of 1 (the version read and passed) are done.

## Decided while planning (the developer, 2026-12-17)

- **Git Bash, never WSL's `bash`:** given a bare name, Rust's `Command` searches System32 before the
  PATH on Windows, so `bash` may start `C:\Windows\System32\bash.exe`, WSL's. `bin/arena`, already
  Git Bash, exports its own shell as a Windows path, `FATTORINI_BASH="$(cygpath -w "$BASH")"`; the
  arena runs that, and refuses with a message when it is unset (the arena not started through
  `bin/arena`).
- **A dry run passes in any month:** `check_month` refuses a real release as now, but a dry run only
  warns and goes on, so the release code is tested in December with the version already 2027.1.0.
  The month check for candidates (release-2027-1-0.md, step 6) stays open.
- **The site workflow's manual button, kept but pinned to the latest release's tag:** the site is
  never built from a branch (the developer, 2026-12-17: "I should never release from a branch").
  A manual run redeploys the released site, as after a failed deploy.

## Changes

1. **`bin/site`:** `--book` renders the EPUB's cover and the book alone, without the site, as
   `--site` renders the site alone; any other argument is refused with the usage. The header comment
   says both options and that the site deploys when a release is published, no longer on a push to
   main.
2. **`bin/arena`:** exports `FATTORINI_BASH` before the `exec`, with a comment saying why.
3. **`crates/arena/src/release.rs`:**
   - Step 2: on a dry run, a month mismatch prints a warning and goes on.
   - Step 3: `quarto --version` checked beside `cargo about`, on a dry run too.
   - A new step after the `.exe`'s checks, the book: `$FATTORINI_BASH bin/site --book`, its
     output shown as it runs; then `docs/_book/fattorini.pdf` and `docs/_book/fattorini.epub`
     copied into `target/release-build/` as `fattorini-<tag>.pdf` and `fattorini-<tag>.epub`
     (`v0.0.0-dry-run` on a dry run), each checked to exist and be non-empty. The old copies in
     `docs/_book/` are deleted before the render, so a failed render can never leave stale files
     behind to be copied.
   - Step 7: `gh release create <tag> <exe> <pdf> <epub> ...`; the dry run prints all three paths.
   - The module comment: three files uploaded, the book rendered at the tag, Quarto and
     `FATTORINI_BASH` needed, the dry run's month warning.
   - Tests: the dry run's month rule, if it is a pure function (`check_month` stays as it is).
4. **`.github/workflows/site.yml`:** `on: release: types: [published]` plus `workflow_dispatch`;
   `push` removed. Checkout of `github.event.release.tag_name`; on a manual run, of the latest
   published release's tag (`gh release view --json tagName`), never the branch it was started
   from. The `build` job skipped when
   `github.event.release.prerelease` is true. The header comment says the trigger and why.
5. **binary-release.md** (in `done/`): decision 9 amended: three files, see
   release-book-and-site.md.
6. **DEV.md, "Releases":** three files uploaded; Quarto needed on the releasing machine; the site
   follows publication; the dry run warns on the month.

## Test

- `cargo test -p arena release`.
- `bin/site --book` alone, then `bin/site --site` alone, then `bin/site` with no argument.
- `./bin/arena release lc0-halfk-v1-g1-a1@search-time-tuned --dry-run`: the month warning, the
  `.exe`'s checks, the book rendered, three paths printed; the PDF and the EPUB opened by eye.
- The workflow cannot be tested before a published release; it is read through once more instead.
