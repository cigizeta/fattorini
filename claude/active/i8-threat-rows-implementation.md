# `i8` threat rows, the implementation plan

The design: i8-threat-rows.md ("The trainer's bound", decided 2026-12-04). Threat factor rows
within ±127/510 and threat rows within ±127/510 in training; threat rows quantized at a fixed 255
into `i8`, added as `q << shift`; anything past 127 refused at export and at load, never clipped.

Status: planned 2026-12-04, not started.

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
