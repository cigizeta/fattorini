# Threats in the piece accumulator: implementation plan

Design: threat-shared-accumulator.md. Status: planned 2026-11-30, nothing applied.

## What the code does today

- `Search::update_accumulators` updates eagerly at every move: `accumulators[ply + 1]` from
  `accumulators[ply]` through `QuantizedPsq::update_with_move`, one `update_i16_avx2` pass per
  perspective, or `refresh_through_cache` for a perspective whose king changed bucket or mirror.
- `refresh_by_color` and `refresh_through_cache` hold piece and state rows only. The refresh cache
  entries must stay that way, since they are keyed by the pieces.
- `evaluate_by_color_cp` finds the threat (and defence) rows of both perspectives, adds them in
  `i32` into `THREAT_SCRATCH` copies and saturates (`add_rows_saturating_i16_avx2`).

That answers the design's two open questions. The update is eager, at make. The row lists go in a
second per-ply vector beside `accumulators`.

## Step 1: the overflow count (decides whether the rest goes ahead)

`nnue_bench --threat-overflow <network>`, on the positions `--threat-parts` reads (trial 37's).
For each position and perspective, take today's path, the `i32` sum of the accumulator plus its
threat rows, and count the lanes outside `[-32768, 32767]`. Print positions, lanes checked, lanes
out of range and positions with any. Run it on the champion and on the defence network.

- Zero, or a handful of positions in many thousands: go on.
- More: stop here and return to the design (a real bound in quantization or training).

## Step 2: the shared accumulator

In nnue.rs:

- `refresh_by_color` adds each perspective's threat rows (`push_threat_rows`) with wrapping adds
  after the pieces, so the root and every from-scratch sum include them.
- A new `update_with_move_and_threats(parent_acc, child_acc, parent_rows, child_rows, parent,
  child, mv)`, used only when `self.threats`. It finds the child's rows per perspective into
  `child_rows`, sorted, and merges them against `parent_rows`, sorted, into removed and added
  lists. These join the piece changes in the same `update_i16_avx2` call. A refreshed perspective
  (king bucket or mirror) gets `refresh_through_cache` into the child, then its threat rows added
  with wrapping adds on top. The cache entry is copied before this, so it stays piece-only.
- `evaluate_by_color_cp` drops the `THREAT_SCRATCH` branch: with threats in the accumulators, it
  calls `evaluate_lanes` directly for every kind. `THREAT_SCRATCH` and
  `add_rows_saturating_i16_avx2` go, if nothing else uses them.
- `QuantizedPsq::evaluate(board)`, the non-incremental path, uses `refresh_by_color` and so
  includes the threats, wrapped, the same way.
- The comment at the quantize bound changes: threat rows are added with wrapping, and the step 1
  measurement is why that is accepted. The code comment inlines the numbers, without naming this
  doc.

In search.rs:

- `Search` gains `threat_rows: Vec<[Vec<u16>; 2]>`, sized like `accumulators` in `set_evaluator`,
  with entry 0 filled from the root. It stays empty for networks without threats.
- `update_accumulators` calls the threats variant when the network has threats.

## Step 3: tests

- The existing incremental tests (updates along random games equal `refresh_by_color`) run on a
  threat network and on a defence network (`lively_halfk_screlu_hidden_defence_network_in`). They
  must match bit for bit, including through king-bucket and mirror changes, castling, en passant,
  promotions and null moves.
- `evaluate_by_color_cp` on the incremental accumulators equals `evaluate(board)` along the same
  games.

```
cargo test -p fattorini --release
```

## Step 4: speed, then keep or revert

On one idle machine, today's binary against the new one:

- `bin/fattorini bench-network` on the champion and on the defence network, three runs each.
- `nnue_bench` search-only on both, as in threat-defence-implementation.md's run log.

The change is kept only if it is faster on both networks, and reverted otherwise. The finding cost
is now paid at every make, including nodes that are never evaluated, which is the main risk.

## Run log

- 2026-11-30, step 1, the champion (`lc0-halfk-threats-screlu-hidden-512-8-budget-g1-a1`) on trial
  37's positions: 94,565 positions, 96,834,560 lanes, **0 lanes outside `i16`**. Wrapping changes no
  evaluation of it there. Step 2 goes ahead. The defence network gets the same count when trained.
- 2026-11-30, step 2 written. `update` and `update_with_move` find the parent's rows from scratch,
  and the search uses `update_with_move_and_threats` with its per-ply lists.
  `add_rows_saturating_i16_avx2` and `THREAT_SCRATCH` are gone. `evaluate_pawns` and
  `first_layer_inputs` wrap to `i16` as the accumulators do. The existing "with saturated lanes"
  tests now check that the wrapping incremental path equals the wrapping from-scratch path, and
  still force lanes past `i16`. Step 3: tests pass (805). The refresh-cache test adds the threat
  rows on top of the cache, as an update does.
- 2026-11-30, step 4, same machine, today's from-scratch binary (stashed) against the new one:
  champion 1.644M / 1.642M against 1.616M / 1.623M nps (**-1.4%**); random defence network
  0.916M (0.811M an outlier) against 0.966M / 0.970M (**+5%**). Threats alone are too sparse
  (1.8 rows) to gain, and finding them at every make costs more. **Decided (the developer,
  2026-11-30): option 2,** the shared accumulator for defence networks only
  (`threats_in_accumulator`); every other threats network keeps the saturating `i32` add at
  evaluation, restored. Defence networks wrap, the others saturate (`narrow_lane`).
- 2026-11-30, option 2 measured: the champion first ran at 1.603M / 1.614M / 1.614M, 2% slower
  though its path was unchanged, so `update_from` became generic over `THREATS`, the champion's copy
  holding no threat code. Then the champion ran at 1.685M / 1.673M / 1.666M (**+1.7%** over 1.643M)
  and the defence network at 0.967M / 0.966M (**+5%** over 0.92M). Kept.
