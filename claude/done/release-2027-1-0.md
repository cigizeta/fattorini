# Release 2027.1.0

## Resume here: on or after 2027-01-01 UTC

Steps 1 to 12 below are done (2026-12-18), the README and RELEASE-NOTES included, and all is merged
into main. Only the release itself is left. Until the tag, nothing but text goes into main: the next
release's work stays on its own branch.

A candidate, `v2027.1.0-rc.1`, proved `arena release` on 2026-12-18: `bench` counted 4415727, the
downloaded `.exe` was the local one byte for byte, and the PDF and the EPUB were checked by eye. Its
tag stays; its draft on GitHub can be deleted.

1. On main, pulled, with `git status` clean. `arena release` refuses the final tag before January
   UTC.

   ```bash
   git switch main
   ```

   ```bash
   git pull
   ```

   ```bash
   git status
   ```

2. Tag. The tag is annotated (`-a`), so that Git prefers it to a candidate's on the same commit.

   ```bash
   git tag -a v2027.1.0 -m "Fattorini 2027.1.0"
   ```

   ```bash
   git push origin v2027.1.0
   ```

3. Build and draft. It must end with `drafted v2027.1.0`, not a candidate's name; otherwise stop.

   ```bash
   ./bin/arena release lc0-halfk-v1-g1-a1@search-time-tuned --bench-nodes 4415727
   ```

   Do not check the count with `./bin/fattorini bench`: a development build embeds no network and
   counts other nodes.
4. Read the draft on GitHub (the notes, the three files), then publish it.
5. Watch the `site` workflow in the Actions tab: this is its first run ever. Then open
   https://cigizeta.github.io/fattorini/ and some chapters the README links to. Until then every
   link to the book gives a 404, as expected.
6. Move the version on to `2027.1.1` (DEV.md, "Releases", step 7).
7. Once the site works, post announcement-2027-1-0.md: a new CCRL topic, and a reply on TalkChess
   (its current topic to be found). Join each paragraph into one line first, since the forums keep
   line breaks.
8. Move this file and announcement-2027-1-0.md to `done/`, and go on with TODO.md, "After 2027.1.0".

Planned as 2026.12.0; moved to the first days of January 2027 by choice (the developer,
2026-12-15), the version already 2027.1.0 in `Cargo.toml`.

## The steps, in order (the developer, 2026-12-15)

The checklist to follow; the sections below give the reasons and the details.

**A. On the working branch, before any candidate**

1. **Search tune, time tune, verifying duel:** done 2026-12-11 (step 1 below).
2. **The versions' match:** done 2026-12-11, D about +230 (below).
3. **The book complete:** done 2026-12-17 by the developer's word. Playing chess, Tuning (Tuning
   hand-crafted evaluations, SPSA), Trials (Games between engines, Matches, Duels, SPRT); the PDF
   and the EPUB checked by eye; every mention of Fattorini reviewed (TODO.md); every page checked against the code;
   `bin/site` run, the title's fit on both covers and the site's links checked.
4. **The release code** (release-book-and-site.md, "To change"): `bin/site --book`; `arena release`
   checking Quarto, rendering the book, naming and checking the PDF and the EPUB, uploading the
   three files; `site.yml` deploying on a published release, from its tag; binary-release.md and
   DEV.md amended. Tested with `arena release --dry-run`. **Done 2026-12-17**
   (release-book-and-site-implementation.md); a dry run now only warns on the month.
5. **PGO in `arena release`** (TODO.md, decided 2026-12-04): **done 2026-12-17, measured, not
   shipped** (pgo-release.md): about -0.6% on this engine, so 2027.1.0 ships the plain build, and
   every release measures PGO again.

**No tag before main (the developer, 2026-12-17):** the gauntlet runs, the README is fixed, the
branch is squash-merged, and only then is a tag made, on main. No candidates: B and C below
replace the earlier candidate plan (Release candidates, below, kept for its reasons). The code
for candidates in `arena release` (`-rc.<n>` tags, their month exemption) stays, unused.

**B. On the working branch, no tag**

6. **The code frozen:** a commit. **Done 2026-12-17 at `50f41e6`:** the snapshot
   `fattorini-lc0-halfk-v1-g1-a1-search-time-tuned-20261217-1336.exe` (Drive's `data/snapshots/`),
   its `about` naming `50f41e6`, no `-dirty`. From here, a change to the code means the trials and the
   gauntlet again; a change to text alone does not.
7. **The cheap trials,** on the snapshot of step 6, the one the gauntlet plays (settled, the
   developer, 2026-12-17):
   - **The release checks** (release-checks.md): its four cutechess-cli smoke tests, on any idle
     machine plugged in with at least 8 physical cores (for the 8-thread check). PGNs in
     `data/checks/2027.1.0/`, apart from 2026.11.0's, since `-pgnout` appends.
     1. 8 threads against 1, 10+0.1, 20 games: **passed 2026-12-17**, every game ended by mate or a
        drawing rule; 8 threads +5 -1 =14 (60%).
     2. Repeating 40/20, 16 games: **passed 2026-12-17**, every game ended by mate or a drawing
        rule (+1 -3 =12 between the two copies).
     3. 100 ms a move, `timemargin=0`, 20 games: **passed 2026-12-17**, no move over 100 ms, every
        game ended by mate or a drawing rule (+3 -3 =14).
     4. 1+0.01, `timemargin=0`, 20 games: **passed 2026-12-17**, no game lost on time, every game
        ended by mate or a drawing rule (+4 -5 =11).

     **All four passed** (read from each match's summary of how every game ended).
   - **No GUI matrix:** cutechess-cli without errors is enough. 2026.11.0 was played by CCRL testers
     in their own GUIs without a reported fault.
   - **The Lichess soak: one day without a fault** (no crash, disconnect, time forfeit or illegal
     move in lichess-bot's log), lichess-bot's `config.yml` pointed at the snapshot.
     **Started 2026-12-18; taken as passed** (the developer, 2026-12-18): no Lichess fault in a long
     time, so its log is not read before the gauntlet.

   A fault is fixed on the branch, from step 6.
8. **The anchors chosen** from the CCRL 40/15 list of that day (The double gauntlet, below).
   **Chosen 2026-12-17** (the developer), from the complete list computed 2026-12-14, single CPU:
   2026.11.0 at R = 3231 ± 54 (68 games), so with D about +230 the targets are 3202, 3260, 3317,
   3375, 3432 and 3490.

   **GitHub releases preferred (the developer, 2026-12-17):** each anchor is installed from its
   author's GitHub release of that version, the Windows `.exe` among its assets.

   | Target | Anchor | CCRL 40/15 | Games | GitHub release, Windows asset |
   |---|---|---|---|---|
   | 3202 | Simbelmyne 1.10.0 | 3192 ± 8 | 3,791 | `sroelants/simbelmyne` `v1.10.0`: `simbelmyne-v1.10.0-x86_64-v3.exe` |
   | 3260 | Princhess 0.22.0 | 3251 ± 15 | 956 | `princesslana/princhess` `0.22.0`: `princhess.exe` |
   | 3317 | RubiChess 1.9 | 3316 ± 12 | 1,530 | `Matthies/RubiChess` `1.9`: `RubiChess-1.9-BMI2.exe` (from the zip, 2026-12-18: the AVX2 build warns of unused BMI2 on a CPU with it; NNUE off by default, its network only in `Windows-stable-binaries-1.9-new.zip`; CCRL rated it with NNUE, its details page, 2026-12-18, so the zip and NNUE on) |
   | 3375 | Ethereal 12.75 | 3375 ± 9 | 2,660 | `AndyGrant/Ethereal` `v12.75`: `Ethereal12.75-x64-popcnt-avx2.exe` |
   | 3432 | Tucano 12.00 | 3432 ± 10 | 2,134 | `alcides-schulz/Tucano` `12.00`: `tucano.1200.zip`, Windows `.exe` inside |
   | 3490 | Seer 2.6.0 | 3487 ± 7 | 3,741 | `connormcmonigle/seer-nnue` `v2.6.0`: `seer_v2.6_x64_avx2_popcnt.exe` |

   First chosen, then replaced for want of a GitHub release: Dark Toga 1.1 (Patreon only),
   Cadie 2.1 (a blog's attachments), Fire 7.1 (closed source, under a GPL dispute), SlowChess
   Blitz 2.9 (the author's site). The six rows read again on the gauntlet's day. Installed only on
   the gauntlet's machine.
9. **The double gauntlet,** the same build, on one idle machine plugged in. Its `bench` node
   count recorded here: **4415727** (the snapshot of step 6, 2026-12-17; the release dry runs
   counted the same); the release proves its `.exe` searches the same (step 13).
   **Started 2026-12-18** (`data/tournaments/release-2027-1-0/`), 10 pairs at once, each on its own
   physical core. The arena's build of `@search-time-tuned` benched 4415727, the snapshot's count,
   its `-dirty` from uncommitted text alone. A first start was cleared before its games counted:
   its build, left from an earlier dirty tree, benched 4399862. Stopped once when Simbelmyne
   promoted as `b7b8Q`, in capitals: the arena now reads other engines' moves in any case
   (`parse_engine_move`), the engine untouched; resumed, its build benched 4415727 again.
   **Ended 2026-12-18, all 4,800 games.** Ordo: 2027.1.0 at 3423 ± 12, 2026.11.0 at 3204 ± 13
   (CCRL: 3231 ± 54, so the method holds), the gain 219 ± 17 from the error matrix (`-e`). The
   arena's own combination agrees: 3417 ± 11, 3208 ± 12, +214 ± 15. Anchor by anchor, 2027.1.0's
   estimate runs from 3348 (Seer) to 3474 (Ethereal), wider than the errors, which count chance
   alone. Nine games lost on time, eight by anchors, one by 2027.1.0, already lost at -6.36, its
   clock nearly spent. The estimate lies above the band's centre, so by the rule below no second
   gauntlet is needed.
   **If needed, a second gauntlet (the developer, 2026-12-17):** D = +230 came from a head-to-head
   match at a fast control, likely an overestimate. If the first gauntlet lands well below the band's
   centre, six new anchors are chosen in a narrower band around its estimate, by the same rules
   (CCRL 40/15, GitHub releases), and played the same way; January leaves the time. **Then the
   second alone is reported** (the developer, 2026-12-17): the README and RELEASE-NOTES take its
   figures, not a combination. Both versions play it, a double gauntlet as the
   first (the developer, 2026-12-17).
10. **The README and RELEASE-NOTES:** what does not depend on the gauntlet first (the README's
    Inside, the released network named), then its figures; no `<...>` blank left; committed.

**C. The release, on main**

11. Squash-merge the branch into main; main changes only here.
12. **On whichever machine releases (any will do, the developer, 2026-12-17):** the tools DEV.md's
    "Releases" lists, `rustup component add llvm-tools` (for PGO, pgo-release.md), Quarto,
    `cargo about` and `gh auth login`; `arena release` names any missing. In January: the final tag
    alone must be of its month.
13. On main: tag `v2027.1.0` and push the tag; `arena release <player> --bench-nodes <n> --dry-run`,
    then without, `<n>` from step 9: a `bench` counting other nodes refuses the release.
14. Read the draft on GitHub (notes, three files), then publish it: `site.yml` deploys the site
    from the tag.
15. Check the site online, and the release page's three files.
16. **Move the version on at once:** `2027.1.1` (DEV.md, "Releases", step 7).
17. **The announcement:** the CCRL topic and TalkChess (step 6 below).

**`--bench-nodes <n>`** in `arena release`, required on a final tag (the developer, 2026-12-17):
implemented 2026-12-17.

## Earlier plan (2026-12-05)

**Status: planned (2026-12-05).** The network: `lc0-halfk-v1-g1-a1@search-time-tuned`, after its
search and time tunes (a1-vs-2026-11-0.md: untuned, it already beats 2026.11.0 at depth 9 and at
10+0.1).

## Steps

1. Search tune, then time tune, then the verifying duel (`@search-time-tuned` against
   `@search-tuned`, at 10+0.1: STC is enough, the developer, 2026-12-11, as the last time tune's
   180+2 duel was dropped). The machines idle beside them.
   **Done 2026-12-11:** trial 39 won by the challenger, `@search-time-tuned` 291 of 542 points
   (53.7%, about +26 Elo, leaning high as every duel's figure).
2. The versions' match (below), to place the anchors.
3. The double gauntlet (below).
4. The README (below): a template since 2026-12-05, its `<...>` blanks filled from the gauntlet
   and from CCRL's 40/15 list as of the release; none left before the tag.
5. Squash-merge into main, tag `v2027.1.0` there, `arena release` with `--dry-run` first (DEV.md,
   "Releases"), then publish the draft: the site follows (release-book-and-site.md).
6. The announcement: the CCRL topic and TalkChess, as ccrl-announcement.md, with the new estimate.
   No credit for borrowed ideas (ccrl-announcement.md, "Decided").

## Release candidates (the developer, 2026-12-09)

Once handed to the CCRL testers, the release takes no patches: so it is proven as a candidate
first (binary-release.md, decision 8, gives the tags and the drafts).

- **The candidate and the release, built twice (the developer, 2026-12-15):** the candidates are
  tagged and gauntleted on the working branch; the README and the notes then take the gauntlet's
  results there; the branch is squash-merged into main, and `v2027.1.0` (the version moved to
  January, 2026-12-15) is tagged on main and built again by `arena release`. The same source code,
  only the README and the notes changed since the candidate that passed, so its gauntlet holds;
  a change to the code after it makes a new candidate. Main is changed once, by the squash.
- **The trials run on the candidate's own `.exe`,** downloaded from its draft, never a local build.
- **A later candidate changing only the book (`docs/`) or other text** keeps the gauntlet already
  played; one changing the code, a new gauntlet (the developer). **One exception (the developer,
  2026-12-18):** `about`'s copyright line in `main.rs` becomes 2026-2027, as the README's, after
  the gauntlet ends: a text with no effect on play or on `bench`, so the gauntlet holds. The cheap trials run again on
  every candidate.
- **The trials:** the release checks (release-checks.md); a GUI matrix as the testers set it up; a
  soak on Lichess; then, **last**, the double gauntlet (below), just before the tag, so the anchors'
  CCRL ratings are the latest when the estimate is computed (the developer, 2026-12-09). A
  candidate changing the code before that point costs no gauntlet; one after it, a new one.
- **Decided (the developer, 2026-12-17):** a soak of one day without a fault; no GUI matrix,
  cutechess-cli without errors being enough.

## The versions' match (the developer, 2026-12-05)

A first estimate of the gain, D, to place the anchors: a match, not a duel, since a duel stops at
its verdict and says little of the size (a1's untuned duel: about +175, +-130 or so, after 28
games). 400 games, all played, about +-30 Elo, at the tunes' control, on one idle machine:

```bash
./bin/arena match fattorini-2026-11-0 lc0-halfk-v1-g1-a1@search-time-tuned 400 --time 10+0.1 --full
```

Read with two discounts: a match between versions of one engine overstates the gap, and the
gauntlet's longer clock usually narrows it. The anchors then follow the rule below (The anchors),
spaced by D.

**Result, 2026-12-11:** `@search-time-tuned` 316 of 400 points against 2026.11.0 (+259 -27
=114, 79.0%), in 21 min: **D about +230 Elo, 95% from about +200 to +263**, overstated as any match
between versions. By the rule below, the anchors' targets: about -29, +29, +86, +144, +201, and +259
above 2026.11.0's CCRL 40/15 rating.

## The double gauntlet (the developer, 2026-12-05)

Both 2026.11.0 and 2026.12.0 play the same anchors, under the same conditions, on the same idle
machine, through `arena tournament` (a gauntlet). **400 games a pairing at 10+0.1 (STC), all
played** (the developer, 2026-12-17; before, 200 games at CCRL Blitz's control scaled), 128 MB
hash, one thread, 6-piece Syzygy for both sides, UHO openings in colour-reversed pairs: 4,800
games in all.

- **Why double:** both versions in one Ordo fit, so their difference against the same anchors is
  free of what the matches share (machine, book, load); 2026.11.0's own figure from the fit, set
  beside its CCRL rating, checks the method.
- **The anchors:** six (the developer, 2026-12-05: more anchors, so the anchors' own CCRL errors
  average down and no one engine weighs much). Chosen
  on CCRL 40/15, where 2026.11.0 is rated, though the gauntlet plays at the release's control:
  single CPU. **Binaries only** (the developer, 2026-12-05): each anchor runs its author's released
  Windows `.exe`, as 2026.11.0 runs its release, never a build from source; an engine with no such
  release is passed over for its neighbour on the list. **The rule:** with 2026.11.0 at 0 and 2026.12.0 at D (from
  the versions' match above), six anchors evenly spaced from -D/8 to D + D/8, centred on the two
  versions' midpoint, so each version has anchors on both sides, the new one a stronger anchor
  too. For D = 200: -25, 25, 75, 125, 175, 225 above 2026.11.0's rating; the worst pairing then
  scores about 19% or 76%. Targets only: the nearest engines within about 15 Elo of each. The estimate adds to the anchors'
  40/15 ratings, the list named: an estimate only, the precise rating being the CCRL testers' duty
  (the developer).
  **To choose (the developer):** (names, ratings), only just before the gauntlet, from the CCRL
  list of that day, never earlier (the developer, 2026-12-09).
- **2026.11.0 on CCRL (2026-12-04):** no Blitz rating yet; on 40/15, 3222 +- 66 from 44 games
  (+6 -10 =28), against opponents from 3090 to 3419. So 2026.11.0 calibrates through its own
  estimate for now, and through CCRL's figure once one is firm. **Read 2026-12-18, the list computed
  2026-12-14 (Bayeselo):** 3231 +- 54 from 68 games; the six anchors as in the config.
  **Frozen (the developer, 2026-12-18):** the estimate uses this list, even if CCRL computes a newer
  one before the tag; no second fit.
- **The estimate: Ordo** (the developer, 2026-12-17), one fit over every game of both versions,
  in place of the matches combined by inverse variance by hand. The author's 64-bit Windows build,
  `ordo-win64.exe` from release `v1.2.6` of `github.com/michiguel/Ordo` (GPL-3.0), in
  `data/ordo/ordo-1.2.6-win/` with its MANUAL.pdf; checked on its sample games 2026-12-17. The
  anchors are **loose** (`-y`): a file of rows `"Name",Rating,Uncertainty`, each anchor's CCRL 40/15
  rating and ± of the gauntlet's day, so the reported error includes the anchors' own.
  **The uncertainty is ± / 1.96** (the developer, 2026-12-18): Ordo's `-y` takes a standard error
  (MANUAL.pdf, "Loose anchors": 68% within ±), while CCRL computes its list with Bayeselo, whose ±
  is taken as a 95% interval, its default; no CCRL page states it, and precision here matters
  little, the Elo figures being what counts. The file: `data/tournaments/release-2027-1-0/anchors.csv`. The command's
  form: `-p` the gauntlet's PGNs, `-y` that file, `-W` and `-D` (White's advantage and the draw rate
  fitted), `-s 1000` (errors by simulation), `-o` the table. To confirm on a trial before the
  gauntlet: that loose anchors alone set the scale (no `-a` needed), and that the PGNs' player names
  match the file's. 2026.11.0's figure from the same fit reported beside the new version's.

## The README

Everything apart from the gauntlet is done (checked 2026-12-18): "Behind Fattorini" names the
network, RELEASE-NOTES and `about.hbs` credit Lc0's data, the Acknowledgments say Fattorini ships
with a network trained on it. Left for the gauntlet, in the README: the estimate (the opening and
Strength), 2026.11.0's CCRL rating and the list's date, and the table's results (its anchors filled
from the config, 2026-12-18; the games at once written as the arena's rule, not a count, which
would describe the machine); in RELEASE-NOTES, the estimate and the gain.
