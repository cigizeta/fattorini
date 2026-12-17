# TODO

Loose, running list of outstanding action items -- not full designs (those live in
`active/`/`done/`/`archived/`), just things not to forget.

**Pruned 2026-11-06 and again 2026-12-05:** only open items are kept. Everything settled,
superseded or moot before then, the reasoning behind it included, is in git: the version of this
file before the commit that pruned it. The documents in `claude/` keep their own history as written.

**Names:** the project was Rotor until 2026-11-04, then Temper, Temper Games, Kalo Games and Kalo
Chess, and Fattorini from 2026-11-07 (fattorini-rename.md). Older documents use the older names and
paths.

## Now: Stockfish's threat set (stockfish-threats.md, its plan stockfish-threats-implementation.md)

The threat inputs follow Stockfish's 59,808 rows, the threat weights bounded to `i8` by the trainer
(i8-threat-rows.md). **`lc0-halfk-v1-a1` has finished training** (592 rounds, begun 2026-12-04);
its time tune runs since 2026-12-11. Its readings below are not yet recorded here. In order (the
plan's step 4):

1. Its final test loss against the old champion's, `lc0-halfk-threats-screlu-hidden-512-8-budget`
   attempt 1: best 0.614117 at round 590 of 592 (on Lc0's whole corpus, the same test set). The
   earlier halfk run's readings (in the plan) cover only rounds 9 to 40.
2. Its speed: the final round exported, `network_bench --search 12` on our 49 positions against
   Stockfish's 1,591,155 nodes a second (same machine, one thread, depth 12).
3. **Elo: a1 against release 2026.11.0**, two binaries over UCI through cutechess-cli (the arena
   cannot load 2026.11.0's network). Before it, a match plan in `claude/active/`: time control and
   game count agreed with the developer.
   The duel is a1 untuned against 2026.11.0's tuned network: a loss within the tunes' worth (a few
   tens of Elo) is no verdict on the threat set.
4. Then psq v1 from scratch, on the training machine.
5. **Perhaps search work before a1's tunes (the developer, 2026-12-05):** the search before any
   SPSA, since a tune fits the search it runs on.

**Purge on every other machine, before its next arena run:** the arena reads a machine's own
`data/networks/...` before Drive's (`arena/src/match_player.rs`), so a leftover copy of the purged
attempts would shadow the restarted `lc0-halfk-v1-a1`. On each, from the repository root, list:

    ls -d data/networks/lc0-halfk-v1 data/networks/lc0-psq-v1 data/halfk-v1-r40.nnue 2>/dev/null

and remove what it lists:

    rm -rf data/networks/lc0-halfk-v1 data/networks/lc0-psq-v1 data/halfk-v1-r40.nnue

## Nodes a second

**The goal: nodes a second at least Stockfish's, one thread, on the same machine.** On 2026-12-04
Stockfish was about 1.05x to 1.2x ours, and reached depth 12 in 7.1x fewer nodes: the distance is
mostly the search. Strength at equal time, a duel, is what decides.

**2026-12-15, the release's network** (`lc0-halfk-v1-g1-a1`, search-tuned, one thread, the same
machine, depth 12): Stockfish's `bench 16 1 12 default depth` 1,502,492 nodes, 2,081,013 nps;
`network_bench --search 12` on the network and the snapshot's `bench 12` alike 63,283,116 nodes,
1.41M to 1.47M nps. **42x the nodes, Stockfish 1.42x faster: 62x the time to depth 12.** Not
exact (49 positions against 50, a fresh table a position), but the tree, not the speed, is the gap.
The study of the peers starts there, Stockfish first (the developer, 2026-12-16), along
`peers/stockfish-reading-path.md`; Tony (tony-translation.md), Reckless and Gaia then serve as
comparisons.

Profile at shift 0 (samply, `network_bench --search 12 halfk`, random network, 2026-12-04): the
accumulator update 50% of the search, the evaluation 23% (`dots_i8_8` 10%, `dpbusd` near its
floor), the move picker 5.1%. Tried and closed: lazy updates, prefetching threat rows, masked
indices (in git and the documents). **Left, none measured yet:**

- The threat walk's `push_changes` (12%), spread over `Bitboard::next`, `bitor`, `piece_type`,
  `attackers_to`, `piece_on`. Ideas: `by_type` built once a move; `attackers_to` restricted to the
  types that can target the piece, plus the sliders (needed for `beyond`); the mailbox read once a
  square; or Stockfish's way, the changes collected in `do_move` beside the attack bookkeeping.
- The sink (`update::closure$4`, 5.4%): `row_of` once a perspective (judged under 0.5%), and
  `Scratch::push`'s `assert!` and branch on `added`.
- The update kernel's loads, add and sub (about 20%), bound by memory: fewer rows through
  Stockfish's double update, or a smaller `i8` piece table.
- `RefreshCache::refresh`'s threat walk (`push_rows_from`, 2.0%).
- The move picker's `sort_descending` (2.4%), the search's own share (about 22%).
- The first layer's sparsity: 27.4% zero inputs, 0.5% zero blocks of 4, so little to gain.
- **Copy-make against make/unmake (the developer, 2026-12-13):** Fattorini makes and unmakes
  (`board/make_move.rs`); some strong engines copy the position onto a stack, one per ply. Find
  which do, from their source, then decide by an A/B on one idle machine.

samply needs xperf from the Windows Performance Toolkit and an administrator Git Bash.

## After the best halfk network is found

- **A drastic simplification (the developer, 2026-12-02):** backward compatibility removed, one
  network implementation alone in the engine, every `.nnue` tag reset.
- **Lc0's data to 10B** (lc0-ten-billion.md), after a halfk release for CCRL. When data is added,
  the skipped tars are retried: deleting a tar's rows in Drive's `data/lc0/skipped.tsv` has the
  next Convert try it again.
- **Every network encodes castling rights and en passant (the developer, 2026-11-23),** for the
  planned MCTS experiments: a network without them is retrained with them, then deleted.
- **The `elo` unit everywhere** (elo-scale.md): everything retrained under `unit: elo`, the
  historical networks deleted.
- **Every network: trained, then its search tuned, then its time** (tuned-units.md,
  time-management-spsa.md), each on idle machines only, 32k pairs at 10+0.1 each.

## Housekeeping

- **To move to `done/` (the developer):** fused-adamw-python.md, fused-adamw-python-implementation.md,
  training-step-speed.md, training-step-speed-implementation.md; and many finished documents in
  `active/` (the pairwise, dual-head, defence and typed-threats work among them), to review.
- **To delete on Drive and locally:** attempt 2 (`-a2`) of the typed-threat config, a scaled test;
  the scaled attempt of `lc0-halfk-threats-pairwise-dual-512-8-budget` waiting at generation 2.
- **Leftover names, optional:** `training::Arm`, `OneArm`, `open_one_arm`, `Labelling`'s `arms`.
- **Atan support:** deprecated by the 2026-11-05 verdict (training-corrections.md); to remove after
  checking nothing still needs it. The Tests form's network select, if still there, goes with the
  grid, already removed.
- **Lichess:** the `temper-chess` account to close.
- **CCRL:** watch for results and ratings of new versions.

## Opening books leave Fattorini (the developer, 2026-12-16)

From the version after 2027.1.0, Fattorini has no knowledge of books: the engine reads none
(engine-layout.md drops `polyglot.rs`), and this repository builds none. Books are made by
`../aio64`, with a general engine. This reverses 2026-11-25's "Fattorini owns book generation".
The book work once listed here (fragments, `book-simulate`, `book-polyglot`, Lc0's book in
lc0-book.md, the old book code and the page's Books screen) is dropped from Fattorini; its state is
in git and in book-expansion.md. The Lichess bot never read a Polyglot book: Lichess supplied the
opening moves.

- **To remove in the rewrite:** every book file, chore, command and screen; the release notes of
  that version say the engine reads no book.
- **To move to `archived/`:** book-expansion.md, book-expansion-implementation.md, lc0-book.md,
  each with a "superseded: books leave Fattorini, see TODO.md" note.

## After 2027.1.0

- **The engine in twelve files** (engine-layout.md): one file per module, code placed as
  Stockfish places it, tests in `tests/`, training and measurement in a crate of their own.
- **The board on Stockfish's layout** (stockfish-board.md), written inside that layout, nodes a
  second never lower.
- **The book's code in Rust** instead of Python (docs-editing.md).

## Before the next release

- **On whichever machine releases, before the first candidate:** `rustup component add
  llvm-tools` for PGO (pgo-release.md), and Quarto for the book; `arena release` names any tool
  missing. Claude reminds the developer at step 6 of release-2027-1-0.md.

- **PGO:** measured by every `arena release`, not shipped (2026-12-17: about -0.6%,
  pgo-release.md). To try again after the search rewrite; samply on both builds would say why.
- **README** (readme-for-humans.md): Strength with its full methodology (ccrl-conditions.md), Inside
  brought to the released architecture, the opening paragraph up to date.
- **Every page of `docs/` checked against the code** (the developer, 2026-12-06): the homepage's
  "Inside" describes the released engine, the halfk network and the threat inputs included.
- **Every mention of Fattorini in `docs/` reviewed** (the developer, 2026-12-15): the book is no
  longer a book on Fattorini, so each "In Fattorini" section and line (as "Fattorini does not use
  ProbCut" in pruning.md) is kept, rewritten, or dropped. Claude reminds the developer before the
  release.
- **`docs/` is now a book on building a chess engine, not on Fattorini (the developer,
  2026-12-13):** remove every page's "In Fattorini" section, and rethink the book's title.
- **`docs/` complete, with an introduction, before anything reaches main** (the developer,
  2026-12-07): `docs/introduction.md` written by the developer (search, the tree too large to
  explore, so an evaluation), then every other page (docs-editing.md).
- **Fill in `RELEASE-NOTES.md`'s blanks** (`<ESTIMATE>`, `<GAIN ± ERROR>`) from the gauntlet, the
  same figures as the README's.
- **The search tune's gain, for choosing the gauntlet's anchors** (2026-12-07): trial 38, a duel
  at 10+0.1, `lc0-halfk-v1-g1-a1@search-tuned` against `@untuned`, won by the challenger: 225
  pairs, 245 of 450 points (54.4%), about **+31 Elo, ± 19 at 95%**. A duel stops on a good run, so
  the figure leans high: an estimate for the anchors, never the release's number (the gauntlet's).
  The time tune ended 2026-12-11, accepted by trial 39 at 10+0.1: `@search-time-tuned` 291 of 542
  points against `@search-tuned` (53.7%, about +26 Elo, leaning high).
- **The final network duels the previous release** (the developer, 2026-12-07): once tuned for
  search and time, `@search-time-tuned` against the last released engine, before the gauntlet.
- **Say what ships:** the README and `RELEASE-NOTES.md` name the network plainly.
- **Credit Lc0's data only if an Lc0 network ships:** `about.hbs` and `RELEASE-NOTES.md` credit it
  whatever the network.
- The CCRL anchors' matches again if the network or the search changed (DEV.md's steps).
- **The search will be rewritten, and the tune budgets revised with it** (the developer,
  2026-12-06): today's tune is 64 × 1024 games for 12 parameters; the next release's is to be
  larger (96 × 1024 was floated), set once the new search's parameters are known.
- Reaching testers only with the next release: the 100 ms Move Overhead and its margin, and the
  short `id name` (dev-name.md).

## Written, not yet seen working for real

Each to confirm the first time it happens:

- A scatter resuming after a stop (resumable-scatter.md).
- A failed segment read waited out, the wait on the page (segment-read-wait.md).
- A non-training phase resumed on a machine without CUDA (cpu-phases.md).
- The polyline measurement's live bar and its Stop (polyline-from-buckets.md).
- A test killed without ending (a power cut) still listed and resumable (test-row-at-start.md).
- The continuous bars (continuous-bars.md) and one progress line for every bar (progress-line.md,
  its "Checks"): every bar moves at each redraw, never overshoots, never steps back; then both to
  `done/`.
- A test's Stop from its screen, having opened the Trials list first (fixed 2026-11-19).
- A failed arena claim's reason on the page, and the 1 min backoff cap (written 2026-11-18).
- The site deployed by a published release, from its tag, and a manual run deploying the latest
  release's tag (release-book-and-site.md).
- The UCI `nps` at 8 threads, about 16M on the next snapshot (threaded-node-count.md).

## To design

- **Upgrade `tch` and libtorch** (0.24 to 0.27 or later), not for speed: the matching libtorch on
  every machine that runs smithy, the `.fattorini` venv's paths checked, tests and a scaled attempt
  after it. Not while an attempt trains.
- **A scaled run's share of a partial source:** `scaled_share` takes 1/s of the positions that
  exist; proposed 1/s of the full corpus's size, capped at what exists. Not decided.
- **Continuous training** (continuous-training.md): designed, not planned.
- **Another learning-rate rule, much later** (learning-rate-rules.md, gentle-rate-steps.md): shelved.
- **The round robin's results column, desktop only:** `+wins -losses =draws` between candidate and
  points, hidden on a phone; `round-robin.tsv` already stores each pair's game counts.
- **The GPU's idle 12 to 15% in training:** a kernel timeline of a short scaled run (Nsight
  Systems cannot attach on Windows), on an idle machine. Not urgent.

## Evaluation

- **X-rays and pins in the threats, and attacks on one's own pieces:** Fattorini's own experiments,
  on top of the final halfk architecture, one change against it. A design in `claude/active/` first.
- **The whole head in integers, Stockfish's way (the developer, 2026-12-09):** today the first
  hidden layer is `i8` and the later layers and the output `f32`, as Reckless does; Stockfish and
  Gaia (jromang/gaiachess) are integer end to end. One duel against the current head, after this
  release. Reckless and Gaia also both use pairwise products after the accumulator, not SCReLU.
- **Every accumulator row in `i8`, Gaia's way (the developer, 2026-12-09):** Gaia stores its piece
  rows in `i8` as well as its threat rows; ours are `i16`, threats alone `i8`. First check how
  Reckless (piece rows `i16`, read 2026-12-09) and Stockfish store theirs, then one duel against
  `i16` piece rows. The sums and outputs stay `i16`.
- **Width 512 on psq** (psq-threats-screlu-512.md): its state is there.
- **The transformer track, later** (rotor-transformer.md): not before the NNUEs are its baseline;
  MCTS, PUCT with certainty propagation, a policy head (lc0-policy.md, mcts-nnue.md).
- **The move head** (best-eval-together-with-best-move.md): a move-ordering hint for alpha-beta.
- **PeSTO's network, to run again:** PeSTO's hand-crafted evaluation tuned first, its corpus
  played by tuned PeSTO (tuned-self-play.md). Before the training machine trains on it: delete any
  local `data/pesto` and `data/buckets/pesto*` there.

## Search

- **Initial search parameters chosen again, for the 2027 search redesign (the developer,
  2026-12-10):** a sensible set, as independent of centipawns as possible, so that an untuned
  network (a round robin's candidates) searches sensibly without translation; then the pawn scale
  removed for good (`network/pawn_scale.rs`, `SearchParameters::translated` and their callers).
  Reread expected-score-margins.md first. Not in 2026.12.0, whose book no longer explains the pawn
  scale.
- **With generational or continuous training, Stockfish's way:** a new network starts from the
  tuned parameters of the one it replaces (nnue-pytorch's `run_games.py` changes only `EvalFile`).
- **`blend` as two weights tuned by SPSA**, when SPSA tunes search code.
- **Singular extensions and capture history, retried with a network on both sides:** one duel each.
- **Captures ordered by MVV-LVA (the developer, 2026-12-12):** the move picker's `capture_score`
  ranks a capture by its victim alone (7 × the victim's value, plus a promotion's), with no
  tie-break on the attacker; the book's move ordering chapter describes standard MVV-LVA. Add the
  least valuable attacker as tie-break, or capture history (the item above), decided by a duel.
- **A `[from][to]` history table** beside or instead of `[piece][to]`, decided by a match.
- **Per-technique benchmarking:** a switch per technique and the bench positions with it on and off.
- **The book's Making and unmaking moves (the developer, 2026-12-13):** weigh copy-make against
  make/unmake from what engines do, checked in their source, never from memory, and say what the
  search chapters' `position.play(move)` stands for. The snippets keep `play` until then.

## Data and tools

- **Lc0's Convert, if it runs again:** skip a slow tar only while another worker downloads at normal
  speed, and stop retrying a tar skipped N times.
- **The scatter, faster:** only Drive's download bounds it; then the single scattering thread.
- **One smithy on any machine** (smithy-anywhere.md): step 7, reproducible buckets; step 8, checks
  across two machines.
- **The smithy as a window** (smithy-window.md): an idea, not urgent.
- **An analysis tool, for Mentes, a separate project:** label any PGN with a player's search.

## The Chess Programming Wiki page

Drafted in cpw-page.md: facts only, no rating claimed. **Blocked since 2026-11-17:** the wiki is
read-only during a recovery. Then a wiki account, and a minimal author page filled in by the
developer on the wiki, never in a file here.

## When self-play comes back

Self-play is paused since 2026-11-02.

- **A warm start fine-tunes:** its rates begin at 3e-4.
- **A 1B-position generation 2**, matching generation 1's corpus size; a failed gate ends it.
- **A self-play generation's buckets outlive it:** delete them once the generation is decided and
  at the run's end.
- **Self-play segments by time, not positions.** To design: elapsed play across a restart, Drive's
  many more files.

## After chess settles

- **Other games** (temper-games-restart.md): Go first, not started.
- **Chess variants**, only where a rating list of independently built engines exists. Chess960 is
  dropped for now.
- **Four ways to use the engine,** label source (its own or Lc0's) by hardware (CPU or GPU),
  among them a GPU network in a release without Python or libtorch.
