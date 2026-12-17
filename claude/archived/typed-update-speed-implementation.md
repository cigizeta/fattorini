# Typed threats' update made cheaper: the implementation plan

**Superseded (2026-12-17): Stockfish's threat set replaced typed threats, see stockfish-threats.md.**

The design: typed-update-speed.md. **Decided (the developer, 2026-12-03):** option 1 first, its
count before any code that cancels; the threshold for dropping it decided once the count is read.

Every step's check: tests and clippy clean; for a speed step, `bin/fattorini bench-network` on
`data/networks/graft/typed-from-champion.nnue` at depth 16, idle machine, the node count
164,511,808 unchanged, its nodes/s against 1.13M (two runs).

## Step 1: count the pairs a move would cancel

- `full_threats::cancelled_pairs(changes) -> usize`: how many attacks among `changes` appear once
  made and once broken, each change in at most one pair. Quadratic, for counting only.
- `node_stats::typed_changes(changes, cancelled_pairs)`; `NodeStats::typed_cancelled_pairs`; the
  bench's typed line prints the pairs a move and their share of the changes.
- `update_typed` calls it under the `node-stats` feature alone: the engine never pays for it.

**Tests:** a rook leaving `a3` for `a5` between two rooks on the `a` file cancels exactly the two
x-ray attacks it uncovers and blocks again; a move with nothing to cancel counts zero.

**Reading (the developer):** `nnue_bench --features node-stats --search-only` on the graft; the
pairs a move against 11.67 changes a move. Then the threshold, and step 2 (cancelling) or not.

## Step 2: fixed buffers, each change's rows written as found (the design's option 2)

**Decided (the developer, 2026-12-03):** option 1 dropped at 0.69 pairs a move (about 2% at most,
within the benches' noise); option 2 next.

- `full_threats::for_each_move_change(parent, ops, sink)`: `push_move_changes`'s walk handing each
  `ThreatChange` to an inlined closure, nothing stored; `push_move_changes` now a wrapper of it
  collecting into a `Vec`, for the tests and the counter, unchanged in behaviour.
- `TypedScratch`: per thread, `[[usize; MAX_TYPED_ROWS]; 2]` added and removed with counts
  (`MAX_TYPED_ROWS` = 256 + 16), never zeroed; an overflow panics. The ops `Vec` only for `update`
  without a move; with one, `PieceChanges::entries` read in place, no copy.
- `update_typed`: the piece rows first, then each change mapped to both perspectives' rows in the
  closure (a refreshed perspective skipped), the mirrors read once; one `update_i16_avx2` pass a
  perspective. Under `node-stats` alone, the changes are also collected to count them.

**Check:** the existing exactness tests (step 6's multiset test through the wrapper, step 7's
incremental test through the new path, the graft's) unchanged; the speed run as above.

## Step 3a: orientation and mirror as one XOR

**Decided (the developer, 2026-12-03).** Simpler than the design's "once per attacker": orienting a
square is `^ 56` for Black and mirroring `^ 7`, so `row_of` XORs each index with one mask a
perspective instead of calling `oriented_square`, which builds and checks a `Square`
(`Square::try_from(...).unwrap()`) every time. `push_rows_from` goes through `row_of` too, so a
refresh gains alike. **Check:** `the_rows_are_every_attack_on_the_board_typed` compares against
`row` over `oriented_square` itself, independent of `row_of`; the speed run as before.

## Run log

**2026-12-03, step 1 written**, tests and clippy (with `node-stats`) clean the same day, the
feature's old `needless_return`s fixed with it (the developer).

**2026-12-03, step 1 read** (the developer, the graft, `nnue_bench --features node-stats
--search-only`, depth 9, the same 3,211,525 updates): **0.69 pairs a move cancelling, 11.9% of the
11.67 changes.** So about 1.4 of the about 15 rows a perspective sums a move (12 typed, 2 to 4
pieces) are fetched for nothing: about 9% of the rows. Against the profile's about 25% summing
rows, about 2% of the time at most, some 15 to 20 ns a node of 884, before the cost of finding the
pairs. Below the design's suggested threshold (one a move); the decision is the developer's.

**2026-12-03, option 1 dropped, step 2 written.** Benched by the developer, `bench-network` at
depth 16 on the graft: 164,511,808 nodes (exact), **1,161,945 and 1,141,640 nodes/s** (mean
1.152M) against step 1's one run of 1,131,849: about 1.8% faster, about 16 ns a node of 884. Within
the spread of two runs of one build (the champion's two at the default depth differed by 2.2%), so
not yet a result: an interleaved A/B against the step 1 build to settle it.

**The A/B, interleaved** (the developer, same command, step 1's 929b279 then step 2's 1488948):
step 1 1,123,799, step 2 1,157,070. With the runs before: **step 1 1.124M and 1.132M, step 2
1.142M, 1.157M and 1.162M**, the ranges apart; means 1.128M against 1.154M, **+2.3%**, about 20 ns a
node (887 to 867). Kept.

**2026-12-03, step 3a written**, tests and clippy clean, committed with this plan, its design and
typed-threats-graft.md, until then untracked (the developer). **Its A/B, interleaved by `git
stash`** (step 2 then 3a, two cycles): step 2 1,139,434 and 1,092,491, step 3a 1,162,784 and
1,161,396. 3a ahead in both pairs and steady at 1.162M; step 2's five runs since its commit range
1.092M to 1.162M, so the gain is at most about 2% and may be under 1%. Kept: no slower, and simpler.
The graft now about 1.16M nodes/s, 73% of the champion's 1.59M.
