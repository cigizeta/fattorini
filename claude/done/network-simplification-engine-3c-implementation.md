# Network simplification, step 3c: the switch, the implementation plan

The design: network-simplification-engine.md, "order of work", 3c. Steps 3a and 3b gave
`network::{quantized, evaluate, changes, accumulator}`, each against its oracle. This step puts the
search, loading, the arena, the smithy and `main.rs` on them, removes the round robin's gate, and
deletes the old network code.

## Step 3c.1: `network/engine.rs`, additive

```rust
/// The network the engine plays with: quantized, its pawn measured, its tuning beside its file.
pub struct Engine { quantized: Quantized, vectorized: bool, pawn_percent: i32, tuning: Tuning }

/// A search thread's network state: the per-ply stack, the scratch, the refresh cache, the buffers.
pub struct Evaluator { stack: Vec<Accumulator>, scratch: Scratch, cache: RefreshCache, buffers: Buffers }
```

- `Engine::load(path)` and `Engine::from_bytes(bytes, name)`: `file::read`, any other version refused
  with the header's message; `Quantized::from`; the pawn scale measured as today
  (`measure_label_percent_through`, over the embedded positions, Elo's curve); `load` adds the tuning
  beside the file (`read_tuning_beside`, unchanged).
- `Engine::evaluate(board) -> i32`, from scratch: for `material.rs`, the pawn scale and the tests.
- `Evaluator::new(engine)`, `root(board)` (ply 0 refreshed through the cache), `push(ply, parent_board,
  child_board, changes)` (ply + 1 updated from ply), `evaluate(ply, board) -> i32` (`evaluate_sums`
  where `vectorizable`, else the scalar head), centipawns as today: `round(100 * pawns)`.
- The format-neutral code moves from `nnue.rs` unchanged: the pawn scale's measurement and its
  embedded positions, `Tuning`, `read_tuning_beside`, `read_time_tuning_beside`, the `*_file_beside`
  paths. `MAGIC` moves into `header.rs`.

**Tests:** `Evaluator`'s evaluation at every ply of random games equals `Engine::evaluate` from
scratch; a version 3 file refused by name; the pawn scale of a random network in its usual range.

## Step 3c.2: the switch, one commit

- **Search** (`search.rs`, about 60 lines): `Option<nnue::Network>` becomes `Option<Arc<Engine>>`;
  the per-ply `[Vec<i16>; 2]` stack becomes the thread's `Evaluator`; `update_accumulators` calls
  `push` with `PieceChanges::of_move` (or `none()` after a null move); `evaluate` calls the
  evaluator. The defence networks' `threat_rows` stack goes. The test pinning incremental against
  from-scratch is rewritten on a small random `Engine`.
- **UCI and the build:** the embedded file read by `Engine::from_bytes`; an old file refused at
  startup with the header's message. `shown_centipawns` goes: every network is Elo's.
- **`main.rs`:** `bench`, `bench-network`, `pawn-scale`, `about` and `tm-probe` on `Engine`
  (`with_output_scale` goes: it translated the old unit); `graft-typed` goes.
- **Arena:** every `Network::load` becomes `Engine::load`; the tuning and pawn-scale reads unchanged.
- **Smithy:** `material.rs` on `Engine` (one curve); `refuse_teacher_in_another_unit`,
  `NetConfig::network_version` and their tests go; the round robin's gate goes.
- **`node_stats.rs`:** its typed counters move to the new update, or go if nothing reads them.

## Step 3c.3: the deletions, one commit

`nnue.rs`; `features::psq`, `psq_threats`, and the parts of `features::halfk` and `full_threats` only
the old code reads (the trainer's factor rows stay: `rows.rs` reads them); `stack_buckets.rs`;
`simd.rs`'s kernels nothing calls; `benches/nnue_bench.rs`, replaced by a small bench of
`Evaluator::push` and `evaluate` on a v1-shaped random network.

## Step 3c.4: checks

1. Tests and clippy clean; `bin/fattorini bench` runs (no embedded network: PeSTO).
2. **The measured fit** (3a's ignored test, written here): on a v1 candidate, the largest true lane
   over a few hundred thousand positions against `i16::MAX`. Before any game.
3. The scaled attempts resume at their round robin and play it, then the gate: the first games
   ever of a simplified network.
4. Nodes a second at depth 16 on a v1 candidate, recorded as 3d's starting point.

## Run log

**2026-12-03, 3c.1 written** (not yet compiled): `network/engine.rs`, `Engine` and `Evaluator`, and
`network/testing.rs`, the random test network shared by the tests (moved out of `evaluate.rs`'s).
One change from the plan: the pawn scale, `Tuning` and `read_tuning_beside` are called where they
live, in `nnue.rs`, not moved yet, so this step stays additive; they move in 3c.3, with the
deletions. Tests: a random halfk 8 network with threats and piece counts, two openings, 60 random
plies: the evaluator's evaluation at every ply equal to the engine's from scratch, every pushed ply's
sums equal to a refresh from scratch; its pawn scale inside the clamp; a version 3 file refused by
its version. Committed and pushed (the developer).

**2026-12-03, 3c.2 written** (not yet compiled). Changes from the plan:

- **`Engine` renamed `network::engine::Network`:** `uci.rs` has its own `Engine` (the UCI engine),
  and every caller already said `Network` for the loaded network, so most call sites changed only
  their import. **`Evaluator` holds no network:** the search holds a borrowed `&Network`, so every
  `Evaluator` call takes it (`new(network, plies, root)`, `push(network, ...)`,
  `evaluate(network, ...)`).
- **Search:** `accumulators` and `threat_rows` became one `network: Option<Evaluator>`; `evaluate`
  takes `&mut self` (the evaluation's buffers); `None` with a network set is the from-scratch path,
  as the old empty stack was. The incremental-against-scratch search test runs on a random halfk 8
  network with threats and piece counts.
- **UCI:** `shown_score` and its test gone (one unit); `format_info_line` lost its evaluator.
- **`main.rs`:** `graft-typed` and `bench-network --scale` gone.
- **Arena and smithy:** every load on the new `Network`. `material.rs` reads Elo's curve alone.
  `refuse_teacher_in_another_unit`, `NetConfig::network_version` and their tests gone. The round
  robin's gate gone.
- **`network::testing` public**, with `write_sample(path)`: the arena's and UCI's tests write a
  version 4 file through it.
- Still in `nnue.rs` until 3c.3: `Tuning`, the tuning files' readers and paths, the pawn scale's
  measurement, `MAGIC`; `node_stats`' typed counters (only the old update calls them).
- **`benches/nnue_bench.rs` deleted here, not in 3c.3:** it passed the old network to the search;
  porting 2,779 lines of old-kind modes only to delete them a step later made no sense. Its small
  replacement still comes in 3c.3. Tests passed; clippy found only the bench. Committed and pushed
  (the developer).

**2026-12-03, 3c.3 written** (not yet compiled):

- **Moved:** the pawn scale into `network/pawn_scale.rs` (Elo's curve alone, so the `_through`
  variants went), `Tuning` and the tuning files into `network/tuning.rs` (its test reads the files
  directly, no network loaded), `MAGIC` into `header.rs`.
- **Deleted:** `nnue.rs`, `stack_buckets.rs`; `features::psq` and `psq_threats`; `halfk` down to
  `Layout`, `piece_row`, `factor_row` and the counts the spec reads; `full_threats::cancelled_pairs`
  and `push_move_changes` (its tests now collect `for_each_move_change`); `simd.rs` down to the
  kernels `network::{accumulator, evaluate}` call (the sparse first-layer kernels went with them: in
  git, should 3d want them); `node_stats`' typed counters; the dev-dependencies only `nnue_bench`
  read.
- **Tests replaced:** `rows.rs`' two tests against the old `psq` and `halfk` became hand-computed rows
  (psq and halfk 32, unmirrored and mirrored) and the state rows' perspective and mirror, ported from
  `halfk`'s own.
- **Added:** `benches/network_bench.rs`: `push`, `evaluate` and from scratch, in nanoseconds, on
  random networks of the two v1 shapes or a given `.nnue`, over each bench position's 40 random
  plies.

**2026-12-03, 3c.3 first bench** (`network_bench`, two runs agreeing within a few percent; random
weights, so a trained network's sparsity is not in it):

| | push | evaluate | push + evaluate | from scratch |
|---|---|---|---|---|
| psq v1, `(91,164 +> 256) * 2 -> 1` | 183 ns | 28 ns | 211 ns | 1,660 ns |
| halfk v1, `(96,028 +> 512) * 2 -> 16 -> 32 -> 1` | 311 ns | 330 ns | 642 ns | 3,210 ns |

3d's starting point. Stockfish's 2M nodes a second leaves about 500 ns a node for everything; halfk
spends more than that on the network alone where a node both updates and evaluates. Its evaluation
is nearly all the dense `1,024 -> 16` layer, where the sparse kernels deleted here would act on a
trained network's zeros; the push is the typed threats' rows.

**2026-12-03, 3c.4's measured fit written** (not yet compiled): a subcommand rather than an ignored
test, `bin/fattorini threat-fit <network.nnue> [<plies>]` (`network/fit.rs`): each of the pawn
scale's 10,000 positions and 30 random legal plies from each, about 300,000 positions, both
perspectives, every lane summed in `i32` from scratch; the largest against `i16::MAX`, and the lanes
past it. The positions are compiled in, so it runs wherever a candidate is. Its test: on a random
network that fits, the accumulator's refresh is the true sum wrapped. Decision rule, set before
measuring: below 70% of `i16::MAX`, the attempts resume their round robins; above, the shift is
revisited first.
