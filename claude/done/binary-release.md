# Binary releases

**Status:** done 2026-11-11: Fattorini 2026.11.0 released by this design (decision 10 superseded,
see there). Earlier: design, to discuss (the developer, 2026-11-06). Rewritten the same day: replaces the
2026-10-25 plan (a `bin/release` script, networks zipped beside the `.exe`, `EvalFile`), which
predated snapshots.md, and a GitHub Actions design discussed and rejected the same day ("Why do
not we make it simple? ... No GitHub Actions. I compile myself."). Kept from 2026-10-25: the order,
the static C runtime, the notices, debugging while private.

## Decisions

1. **A release is a snapshot built at a tag** (the developer, 2026-11-06): the same build
   (snapshots.md: network and tuned parameters embedded, no `EvalFile`, `about`, `id name`), the
   description saying the tag where a snapshot says the commit:
   `Fattorini v0.2.0 lc0-psq-threats-screlu-g1-r1@tuned 2026-11-20 10:00 UTC`.
2. **Built locally, uploaded by the arena** (the developer, 2026-11-06): `bin/arena release
   <player>@<tuned|untuned>`, hidden like `snapshot`, the snapshot's rule (PeSTO or a full run's
   passed winner). No GitHub Actions, nothing of the network committed.
3. **Only at a clean tag:** HEAD exactly at a tag (`git describe --exact-match --tags`), the working
   tree unmodified, the tag already on GitHub (`gh release create --verify-tag` refuses otherwise,
   instead of creating the tag from the default branch).
4. **A draft:** `gh release create <tag> --draft --verify-tag`, the developer's own `gh` login; the
   developer reads it and publishes it on GitHub.
5. **Portable:** `x86-64-v3` (`.cargo/config.toml`'s, which `main` checks) and the C runtime linked
   statically (`crt-static`), so no Visual C++ Redistributable. Its own target directory,
   `target/release-build`; `RUSTFLAGS` replaces the config's, so it says both. The imports checked
   for no `VCRUNTIME140.dll`, and `bench` run once, before any upload.
6. **Kept from 2026-10-25:** released only once the network experiments settle and the chosen
   network is tuned; debugged as drafts while the repository is private, published with it; the
   dependency notices (`cargo-about`, `about.toml` and `about.hbs`, tried 2026-10-27) with the ODbL
   notice for the training data.
7. **Dropped:** several networks zipped for `EvalFile` (there is none: another network is another
   release); GitHub Actions and a committed manifest.

8. **Release candidates** (the developer, 2026-11-06): `v0.1.0-rc.1`, `-rc.2`, ... each a draft,
   a broken one's draft deleted; `v0.1.0` tagged on the candidate that worked. A tag seen by anyone
   is never moved nor reused.
9. **Only the `.exe` is uploaded** (the developer, 2026-11-06), not the network. The notes and any
   accompanying text need a design of their own (below). **Amended 2026-12-09:** the book's PDF and
   EPUB are uploaded beside it, three files in all, rendered at the tag (release-book-and-site.md).

10. **Superseded (the developer, 2026-11-11):** Stockfish's Skill Level is a poor anchor, a
    handicapped search rather than an engine of a known strength, and appears nowhere in the
    release. The release claims the CCRL Blitz estimate from the three anchors of
    ccrl-conditions.md, with its method, which the CCRL submission needs anyway. The decision as
    it was:

    **Strength: no Elo, two rows against Stockfish's Skill Level** (the developer, 2026-11-06):
    the highest Skill Level the release beats and the lowest that beats it, adjacent if possible,
    bracketing its strength with nothing claimed on a rating scale. Each row names the Stockfish
    version and the conditions, since a Skill Level's strength depends on both:

    | Opponent | Time control | Threads / Hash | Book | Games | W-L-D | Score |
    |---|---|---|---|---|---|---|
    | Stockfish *version*, Skill Level *n* | | | | | | |
    | Stockfish *version*, Skill Level *n + 1* | | | | | | |

    Measured again for each release against the same Stockfish version while it can be, so
    releases compare. Each row a full match, `bin/arena match stockfish-<level> <player>@tuned
    --full ...`: 400 games, all played (the developer, 2026-11-06), at 10+0.1, one thread, 64 MB,
    the UHO book, as the duels, both sides with Syzygy tables up to 6 pieces (the arena gives them
    `SyzygyPath` and refuses to start without the tables). "Beats" is the match's own verdict, a score above 50%; exactly 50%
    is not expected (the developer).

11. **The version checked** (the developer, 2026-11-06): `arena release` refuses when the tag,
    less its `v`, differs from `Cargo.toml`'s version (in `id name` as `Fattorini 0.1.0`), so the
    two never disagree; a candidate's tag `v0.1.0-rc.1` passes against `0.1.0`, so candidates need
    no version change of their own. **The version is CalVer since 2026-11-11** (calver.md):
    `2026.11.0`, tags `v2026.11.0` and `v2026.11.0-rc.1`, the month checked against the current one.

12. **The notes, a committed file** (the developer, 2026-11-06): `RELEASE-NOTES.md` at the
    repository's root, edited before each release (the version, the network, the strength table
    filled), committed, then tagged; `gh release create <tag> --draft --verify-tag --notes-file
    RELEASE-NOTES.md`, the file passed as it is, no placeholders. The arena refuses when the file
    does not name the tag's version, so a release never carries the previous notes. The two
    matches are played before the tag, on a snapshot of the commit before the notes' commit: the
    notes name no commit, so nothing says otherwise.

## Proposed

- **The notices embedded:** the dependencies' MIT and Apache notices must accompany a distributed
  binary, and the ODbL asks an attribution: generated by `cargo-about`, embedded by `build.rs`,
  printed by `fattorini licenses`. One file still.
- **The notes:** what it is (the description), requirements (Windows, x86-64-v3, writes nothing),
  use (any UCI GUI; `Hash`, `Threads`, Syzygy; no network option), strength (only if measured),
  license (AGPLv3, the source at the tag, `fattorini licenses`). Kept in `RELEASE-NOTES.md`
  (decision 12).
- **Shared code:** `snapshot::describe` takes the commit or the tag; `build_embedded` takes the
  target directory and extra flags.

## Open

Nothing left (2026-11-06).
