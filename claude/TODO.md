# TODO

Open items only, one line each where possible; designs live in `active/`, `done/` and `archived/`.
Everything settled is in git: the version of this file before the commit that pruned it (last
pruned 2026-12-17). The project was Rotor, Temper, Kalo, and Fattorini from 2026-11-07
(fattorini-rename.md); older documents use the older names.

## The other machines

Before a machine's next arena run (the arena reads a machine's own `data/networks/` before Drive's):
`ls data/networks` and remove every folder but `lc0-halfk-v1` and `lc0-alpha-pieces*`, and any
`data/halfk-v1-r40.nnue`. Drive and this machine are clean (2026-12-17).

## Now: after 2027.1.0 (released 2027-01-01)

- **First: the updates** (the developer, 2026-12-18 and 2026-12-22), before any other work on the
  next version; no training runs during them. Done 2027-01-01: most of winget's packages, Rust
  1.101.0 (rust-1.101.md), the compatible crates, and the major versions of `shakmaty` (with
  `pgn-reader` and `shakmaty-syzygy`), `rusqlite`, `zstd` and `windows-sys`, and `tch` 0.28 with
  libtorch 2.16, no Python run any more (libtorch-2.16.md). `ureq` stays at 2 while it gets fixes
  (the developer, 2027-01-01): 3 would change the timeouts and errors `lan-http` tuned, for no gain on
  the LAN.
- **`_CL_` leaves `.cargo/config.toml`** with the first `tch` whose C++ no longer names a type `module`
  (tch-rs issue 1082, PR 1083).
- **`mimalloc` 3 waits** (0.1.52 kept, 2027-01-01): Microsoft now maintains the crate, and 3.7.3 has
  two open issues, microsoft/mimalloc #1562 (blocks of 24 to 80 KiB 3 to 12x slower than in 3.6.1)
  and #1574 (`realloc` to 32 MiB or more). Once they are closed: the three crates that use it
  together, self-play's speed measured before and after.
- **2027.2.0's release notes** say that Fattorini no longer makes opening books
  (opening-books-removal.md, done 2027-01-01).
- **Before a bench, wait until Google Drive has finished syncing:** on 2027-01-01 the same program gave
  a median of 1,423,061 nodes a second, probably while an attempt's checkpoints were still uploading,
  and 1,472,824 after.
- **The engine in twelve files** (engine-layout.md), then **the board on Stockfish's layout**
  (stockfish-board.md), nodes a second never lower.
- **The search rewritten**, its initial parameters chosen independent of centipawns, then the pawn
  scale removed (`network/pawn_scale.rs`, `SearchParameters::translated`); reread
  expected-score-margins.md and search-defaults.md first. The tune budget revised with it (today 64
  × 1024 games for 12 parameters).
- **The clock's reserve late in a game:** at 10+0.1 the new version lost one game of 2,400 on time,
  about 0.2 s left by the PGN's rounded move times (release-2027-1-0.md, step 9).
- **`arena release` refuses a final tag whose commit is not on `origin/main`:** on 2027-01-01 it
  drafted 2027.1.0 from a stale branch, and only the book's old subtitle gave it away.
- **PGO** tried again after the search rewrite (pgo-release.md); samply on both builds says why. It
  gained 1.5% and 1.2% in the two release builds of 2027-01-01, against -0.6% on 2026-12-17.
- **The book's code in Rust** instead of Python (docs-editing.md).

## Nodes a second

**Goal: at least Stockfish's, one thread, same machine.** On 2026-12-15, to depth 12, Fattorini
searched 42x the nodes and Stockfish ran 1.42x faster: the tree, not the speed, is the gap. The
study of the peers starts with Stockfish (`peers/stockfish-reading-path.md`), then Tony
(tony-translation.md), Reckless and Gaia.

Not yet measured, from the 2026-12-04 profile (accumulator update 50%, evaluation 23%):
- The threat walk's `push_changes` (12%): `by_type` once a move, a narrower `attackers_to`, or
  Stockfish's way, changes collected in `do_move`.
- The update kernel (about 20%, memory-bound): Stockfish's double update, or `i8` piece rows.
- The sink (5.4%), `RefreshCache::refresh` (2.0%), the move picker's sort (2.4%).
- Copy-make against make/unmake: which strong engines copy, from their source, then an A/B.

samply needs xperf (Windows Performance Toolkit) and an administrator Git Bash.

## Evaluation

- **Networks to come:** psq v1 from scratch on Stockfish's threat set; width 512 on psq
  (psq-threats-screlu-512.md); every network with castling rights and en passant, under `unit: elo`
  (elo-scale.md), trained then search-tuned then time-tuned (tuned-units.md); Lc0's data to 10B
  (lc0-ten-billion.md).
- **X-rays, pins and attacks on one's own pieces** in the threats: a design first.
- **The head in integers end to end**, Stockfish's and Gaia's way: one duel.
- **Every accumulator row in `i8`**, Gaia's way: check Stockfish's and Reckless's first, one duel.
- **PeSTO's network again** (tuned-self-play.md): delete the training machine's local `data/pesto`
  and `data/buckets/pesto*` first.
- **Later:** the move head (best-eval-together-with-best-move.md); the transformer and MCTS track
  (rotor-transformer.md, transformer-on-buckets.md and its implementation plan, mcts-nnue.md,
  lc0-policy.md); the Play page, once a light network exists (play-page.md). **Princhess** (`github.com/princesslana/princhess`,
  0.22.0 at CCRL 40/15 3251) already does that track's work: MCTS with policy networks and a small CPU
  value network. A reference to study when it starts, perhaps a fifth peer engine (license first).

## Search

Each decided by a duel: captures with the least valuable attacker as tie-break, or capture history;
singular extensions again; a `[from][to]` history table; `blend` as two SPSA weights; a new network
starting from its predecessor's tuned parameters. Also a switch per technique, for benchmarking.

## Written, not yet seen working

Each confirmed the first time it happens, then its document to `done/`:
- A scatter resuming (resumable-scatter.md); a failed segment read waited out (segment-read-wait.md).
- A non-training phase resumed without CUDA (cpu-phases.md).
- A killed test still listed and resumable (test-row-at-start.md); a test's Stop from its screen.
- The polyline's live bar and Stop; the continuous bars (continuous-bars.md).
- A failed arena claim's reason on the page, and the 1 min backoff cap.
- The UCI `nps` at 8 threads, about 16M (threaded-node-count.md).
- The arena's tournaments, step 7: the three `data/tournaments/check-*` configs, after the gauntlet
  (arena-tournaments-implementation.md).

## Tools and data

- **One smithy on any machine** (smithy-anywhere.md): steps 7 and 8.
- Not decided: a scaled run's share of a partial source; the round robin's `+w -l =d` column.
- Not urgent: the GPU's idle 12 to 15%; continuous training (continuous-training.md); another
  learning-rate rule (learning-rate-rules.md); the smithy as a window (smithy-window.md); Lc0's
  Convert skipping slow tars, if it runs again.
- **Atan stays** while Lc0's corpus is read (`Curve::Atan(LC0_FILES)`, checked 2026-12-17).
- Optional: rename `training::Arm`, `OneArm`, `open_one_arm`, `Labelling`'s `arms`.

## Outside the code

- **Lichess:** close the `temper-chess` account.
- **CCRL:** the forum's topic "Fattorini", sent 2027-01-01, waits for a moderator's approval; then
  watch for results of new versions.
- **The CPW page** (cpw-page.md): blocked while the wiki is read-only.

## Later

- **Self-play**, paused since 2026-11-02: when it returns, warm starts at 3e-4, a 1B-position
  generation 2, buckets deleted once a generation is decided, segments by time.
- **After chess settles:** Go (temper-games-restart.md); variants with a rating list; a GPU network
  in a release without Python or libtorch.
