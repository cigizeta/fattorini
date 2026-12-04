# `i8` threat rows, the implementation plan

The design: i8-threat-rows.md ("The trainer's bound", decided 2026-12-04). Threat factor rows
within ±127/510 and threat rows within ±127/510 in training; threat rows quantized at a fixed 255
into `i8`, added as `q << shift`; anything past 127 refused at export and at load, never clipped.

**Status: done 2026-12-04, kept (the developer).** Step 4 on the restarted run's round 8
(`halfk-v1-bounded-r8.nnue`, shift 0), idle machine, three runs a side, `network_bench --search 12`:
10,382,920 nodes on both sides (exact); `i16` (39c845a) 1,160,934, 1,155,475, 1,165,420 nodes/s,
mean 1,160,610; `i8` 1,171,297, 1,186,155, 1,186,036, mean 1,181,163: **+1.8%**, far below the
expected "up to about 15%". Likely: a threat row still spans 8 scattered cache lines, so the misses
counted per row barely changed, and the widening adds work; a profile of the `i8` engine would say.
**It did (samply, 2026-12-04):** `_mm256_sll_epi16` 8.2% of self time, the threat rows' shift by a
register's count, a no-op at shift 0. The kernel now has a version without it, chosen once an update
(`const SHIFTED: bool`). Same 10,382,920 nodes; 1,350,804, 1,314,367, 1,324,220 nodes a second, mean
1,329,797: **+12.6% on the shifted `i8`, +14.6% on the `i16` engine**, the design's expected 15%.

Planned 2026-12-04. After step 3 (2026-12-04): the restarted run's rounds took 109 s against
104 s; the whole-table ±1.5 bound clamped the threat blocks before their own, twice a step. Bullet
clamps each weight once, inside its AdamW kernel (`adam.rs`). Now the table's bounds are disjoint
blocks (pieces and state, threats, piece factors, threat factors), one clamp a weight: the same
weights bit for bit (127/510 lies within 1.5), so the run resumes unchanged. Tests passed; measured
2026-12-04: round 8 104.1 s (round 7, the restart's, 106.0 s), the unbounded run's 104 s: the bound
costs no training time. Step 1 done 2026-12-04 (`adamw::Bound`, whole or a block of rows;
`THREAT_BOUND`), tests passed. Step 3 done 2026-12-04, tests passed (and a flaky premise fixed in
`with_piece_counts_each_position_reads_its_own_set_and_trains_only_it`: its hidden units set to
0.5, so no set's units can all clamp to 0 by the draws): the check in
`candidates::write_engine_network`, every `.nnue`'s one writer. Correction to step 3's plan: a run
writes its candidates only when it finishes, so that check alone would catch a bug after the run;
what catches it before any run is `a_network_trained_to_its_bounds_loads_in_the_engine` (every
weight pushed onto its bound, exported, quantized: loads with the bounds, refused without them),
and `bin/smithy export` mid-run goes through the same check. Step 2 done 2026-12-04, tests passed
(the evaluation's tolerance against the reference raised to 0.06: psq's random network at shift 5,
its threats coarser by design): one kernel,
`simd::update_avx2`, applies both tables in one pass (`Tables`, `RowChanges`); threat rows keep their
engine row numbers everywhere, the kernel subtracts the first; `Quantized::row` an iterator of `i16`,
threat weights widened and shifted. Note for step 4: node counts equal the `i16` engine's only at
shift 0; at a higher shift the threats are coarser than they were (fixed 255, by design).

## Step 1: the trainer's bound

- `network_model.rs`: `THREAT_BOUND = 127.0 / 510.0`, beside `TRANSFORM_BOUND`, its doc the
  why (an exported threat weight is a row plus its factor, each within it, so within 127/255, `i8`
  at the engine's fixed 255; Bullet's per-tensor clip, an even split).
- A bound covers a block of rows: `weight_bounds` returns `(name, Option<Range<usize>>, bound)`
  (or a small `Bound` struct); for a network with threats, `transform.table` gets two more, the
  threat rows `rows.threat_row()..engine_rows()` and the threat factor rows
  `threat_factor_row()..training_rows()`, after the whole table's ±1.5 (the tighter ones clamp last).
- `adamw.rs`: `AdamW::bound` takes the optional row range and clamps `param.narrow(0, start, len)`
  at once and after every step, in the order given; `step_reference` the same. The moments untouched,
  as today.
- `training.rs:289` and its callers (`smithy.rs:3879`, `training.rs:686`) pass the new shape.
- Tests: `adamw.rs`, a range bound clamps its rows alone, at once and after a step, and a range
  inside a wider bound ends at the tighter one; `network_model.rs`, the bounds a threats network
  gets, and none of the new ones for a network without threats.

## Step 2: the engine's `i8` threat table

- `quantized.rs`: `Quantized` gains `threat_table: Vec<i8>`, `[threats][embedding_dim]`, the threat
  rows quantized at `HALF_ONE` (255) whatever the shift; `table` keeps the piece and state rows
  alone. `from` refuses, naming the row and lane, a threat weight whose `round(w * 255)` is past
  127. `row()` split into the `i16` rows and a `threat_row()`. The shift's choice unchanged (it
  already reads the piece and state rows alone).
- `simd.rs`: an `i8` twin of `update_i16_blocks` (load 16 `i8`, `cvtepi8_epi16`, shift left by
  `shift`, add or subtract); `accumulator.rs:237` and `:247` split `added`/`removed` at
  `threat_row()` and apply each part from its table.
- The refresh (`accumulator.rs:65`), the scalar reference (`evaluate.rs:20`) and `fit.rs:30` read a
  threat row as `i16::from(q) << shift`, so the engine stays exact against its own reference.
- `evaluate.rs:296` and `:307`'s tests set weights past the new bound (200.0 for a threat): moved
  under it, or to a piece row, keeping what they test.
- `network_bench.rs`'s `--weights` mode (its question answered) removed, with its notes.
- Tests: the existing exactness tests (incremental against refresh against reference) on a threats
  network; a network at its bounds loads and is exact; one past 127 is refused.

## Step 3: refused at export

- Smithy's export (the per-round `.nnue` and `bin/smithy export`) runs `Quantized::from` on the
  exported network before writing, and writes nothing if it fails: a bug shows at round 1.
- Test: a trained-shape network with its bounds pushed to the edges exports, and the engine loads
  it with nothing refused.

## Step 4: judged

- Exactness: the tests above, node counts unchanged against the `i16` engine on a bounded network
  (same values, `i8` storage only).
- Speed: `network_bench --search` against the commit before step 2, on one bounded network (an
  early round of the restarted run), three runs a side, idle machine.
- Then halfk v1 restarts from scratch with the bound (TODO.md, item 3).
