# Network simplification, step 2: the trainer, the implementation plan

The design: network-simplification.md, "order of work", step 2. Step 1 (network-simplification-rows-implementation.md)
gave the shared library code: `fattorini::network::{spec, rows, header}`. This step makes smithy train,
checkpoint and export the simplified networks, `configs/lc0-psq-v1.yaml` and `configs/lc0-halfk-v1.yaml`,
and removes every old kind from the trainer.

## What exists (survey of 2026-12-03)

- **Config:** `net_config::Architecture` holds `embedding_dim`, `value_head`, `king_buckets` and a
  flattened `ArchitectureKind` (24 NNUE variants and `Transformer`, tagged by `kind`), with a
  predicate a variant group (`halfk()`, `pairwise()`, `screlu()`, `stack()`, `material()`, ...) and
  `head_shape()`. `read()` checks per kind.
- **Data:** buckets on disk hold canonical positions and labels, never rows. Rows are computed per
  batch on worker threads (`batch::host_batch`), by one function a `FeatureSet` (6 variants), factor
  rows appended there (`with_factor_rows`, `with_full_factor_rows`). A batch packs its rows as flat
  `i32` indices `row * width + feature`, asserted under `i32::MAX`, and carries 5 bucket columns from
  `stack_buckets` whatever the kind.
- **Model:** `nnue_network::Network` (3 variants) over `NetworkPsq`: the transform an
  `embedding_bag` over `transform.table` `[training rows, embedding]`; the transform output pairwise,
  screlu or plain; then one of 6 `Head`s (`Plain`, `Stack`, `Taper`, `HiddenBeside`, `Dual`,
  `Counted`). `start_factorised` zeroes the halfk piece rows and typed threat rows at a fresh start.
- **Export:** `candidates::write_engine_network` picks one of 12 `export.rs` functions by kind,
  each filling the engine's `nnue::PsqNetwork` (factors folded) and writing it in the old format.
- **Tests:** an agreement test a kind in `export.rs` (tch's forward against the engine's), shape
  and gradient tests a kind in `nnue_network.rs`, `batch.rs` bag tests a `FeatureSet`, refusals a
  kind in `net_config.rs`.

## The one thing step 2 cannot do

**Play.** The round robin and the gate play candidates through the engine, which reads only the old
format until step 3. So step 2 trains and exports; an attempt stops at its round robin until the
engine reads the new files, then resumes there. Checked in 2f: that an attempt whose round robin
cannot start stops cleanly and resumes at that phase, not at its training.

## Order of work (the developer, 2026-12-03)

Not 2a first: the config's `Architecture` is read about 220 times by the old batch, model and
export code (its predicates, `head_shape()`), so switching it alone breaks everything and forces
2a to 2e into one commit. Instead, built beside the old code, each sub-step compiled, tested and
pushed alone, the running trainer unchanged:

1. **2b**, the batch, a new `host_batch` over `spec::Architecture`.
2. **2c**, the model, a new file.
3. **2d**, `fattorini::network::{file, reference}` and the trainer's export of the new model.
4. **2a and 2e together, the switch:** the config reads the new keys, smithy runs the new path
   alone, and every old kind, `FeatureSet`, `stack_head.rs` and the old exports go in the same
   commit, mostly deletions, onto code already tested.
5. **2f**, the checks.

## The switch, in detail (2026-12-03, after surveying what reads the old types)

What changes, file by file:

- `net_config.rs`: `Architecture` an enum, `Nnue(spec::Architecture)` or `Transformer(Transformer)`,
  read through a `serde_yaml::Value` (`try_from`): a `kind:` key means the transformer if it says
  `transformer`, else it is refused as retired; without one, the new keys, read strictly (unknown
  keys refused), then `validate`. Every predicate and its tests go.
- **`unit: lc0` refused for an NNUE config:** the version 4 header carries no unit; every simplified
  network trains in Elo's. The transformer keeps the key as it is.
- `candidates.rs`: `write_engine_network` loads the checkpoint into `network_model::Network`, then
  `file::write(&network.export())`. `feature_set_for`, `feature_set_of` and the kind match go.
- `smithy.rs`: the NNUE branch builds `network_batch` batches and `network_model::Network`.
  **The round robin's gate:** `budget_round_robin` of an NNUE attempt returns an error saying the
  engine does not read version 4 networks yet, before publishing or playing anything; the attempt
  stops there and resumes at that phase once step 3 removes the gate.
- `training.rs`: the `Model` implementation for `network_model::Network` (one `loss` for training
  and test); its test fixtures in the new keys.
- `batch_rows.rs`: its tally reads the new `HostBatch` (the bags' rows directly).
- `transformer_network.rs`: reads `net_config::Transformer` instead of the old struct.
- `adamw.rs`: loads its moments directly. **`upgrade_transform` goes:** it read checkpoints from
  before the transform was a table, and every old checkpoint is deleted.
- **Moved into `network_model.rs`, then `nnue_network.rs` deleted:** `bce_loss`, `score`, the
  transform's bound, `load_store`.
- **Deleted:** `batch.rs`, `feature_set.rs`, `stack_head.rs`, `export.rs`, `nnue_network.rs`, and
  the `allow(dead_code)` of the two new files.
- `examples/net_psq.yaml` rewritten in the new keys. The configs-load test restored over every
  forge config in `configs/` (the transformer's included, `kind: transformer`).

## Step 2a: the config

`architecture:` read into `fattorini::network::spec::Architecture`:

```yaml
architecture:
  core: halfk            # psq | halfk
  king_buckets: 8        # halfk only, required for it: 8, 10 or 32
  threats: true
  embedding_dim: 512
  transform_output: screlu   # screlu | pairwise
  head:
    hidden_dim: [16, 32]
    piece_counts: false
```

- `net_config::Architecture` becomes `enum { Nnue(spec::Architecture), Transformer { .. } }`: a file
  with `kind: transformer` is the transformer, unchanged (stale, left for the MCTS work); any other
  `kind:` is refused naming the key (`kind:` is retired); the new keys are read strictly (unknown
  keys refused), then `spec::Architecture::validate`.
- `Debug`, the frozen `architecture` line of `attempt_config.txt`, is the notation plus the core:
  `halfk 8, (96,028 +> 512) * 2 -> 16 -> 32 -> 1, screlu`. Old attempts' frozen lines differ, so
  they refuse to resume: intended, they are deleted.
- Every predicate and `head_shape()` go.

**Tests:** both committed configs load (the test removed on 2026-12-03 restored, over every forge
config in `configs/`, not a list); each key's refusals; `kind:` refused; the transformer's fixture
still loads.

## Step 2b: one batch

- `batch::host_batch(records, architecture)`: per record, `board_from_canonical`, then
  `rows::push_training_rows` for the side to move and the other side. No `FeatureSet`.
- **Packing, changed:** a bag's rows as `u32` features and a length a bag, not flat `row * width +
  feature` indices: halfk with 32 buckets (about 130,000 training rows) times a test batch of 16,384
  passes `i32::MAX`, and halfk_v1 already reaches 1.85 billion. On the device, `features` (`Int64`)
  and `offsets` (the lengths' exclusive cumulative sum), the opponent's bags after the own's, what
  `embedding_bag` reads today.
- **One bucket column:** the piece-count set (`rows::piece_count_set`), read only with piece counts.
  The other four columns (kings, material, phase) go with the heads that read them.
- `HostBatch`, `DenseBatch` become one struct each; `TestCache`, `BucketStream` and the worker pool
  unchanged (they are generic).

**Tests:** each bag holds exactly `push_training_rows`' rows, for psq_v1, halfk_v1 and a variant (10
buckets, no threats); the offsets cover every bag, the opponent's after the own's; a batch at
halfk 32's width and 16,384 rows builds (the overflow the old packing had); the bucket column.

## Step 2c: one model

`nnue_network::Network`, one struct, built from `spec::Architecture`:

- `transform.table` `[training rows, embedding_dim]` and `transform.bias`, initialized as today
  (uniform, bounds by the row count), with `start_factorised`'s rule on a fresh start: halfk's piece
  rows and every typed threat row zero, their factors carrying them.
- The transform output, screlu or pairwise (`spec::TransformOutput`).
- The head: `head_sets()` copies of every hidden layer and the output. One set: `nn::Linear`s, as
  `ValueHead`. Piece counts: each layer one tensor `[sets, out, in]` and `[sets, out]`, a batch's
  rows gathering their set (`stack_head::bucketed_linear`'s method, moved here). Clipped to `[0, 1]`
  between layers.
- `weight_bounds`: the transform's bound always (the engine's `i16` quantization), the first hidden
  layer's when there is one (the engine's `i8` first layer), as today.
- Parameter names: `transform.table`, `transform.bias`, `head.{set}.layer{i}.weight/bias` (one set:
  `head.0.`), so an export reads them by name.

**Tests:** shapes for each architecture of the variants; the sparse transform equal to its dense
matmul and differentiating alike (today's test, one architecture each core); piece counts reading
each row's set (rows of different sets give different outputs, a set's gradient reaches only its
rows' weights); a fresh halfk network's piece and typed rows zero.

## Step 2d: one export, and a reference forward pass

**The file:** `header::write(architecture)`, then little-endian `f32` blocks in this order: the
transform bias `[embedding_dim]`; the transform `[engine rows][embedding_dim]`, row-major, factors
folded in (each halfk piece row plus its factor row, each typed threat row plus its factor row) and
dropped; then for each head set, for each layer, its weight `[out][in]` then its bias `[out]`. Floats,
as today's files: the engine quantizes at load (step 3). `fattorini::network::file::{write, read}`,
in the library, the one definition of the body.

**`fattorini::network::reference`:** a plain `f32` forward pass over a file's weights, from
`rows::push_engine_rows`: slow, exact, no SIMD. The trainer's agreement test reads it now, and step
3's engine is tested against it later: one oracle for both steps.

`candidates::write_engine_network` becomes one call: load the checkpoint, fold, `file::write`. The 12
export functions go.

**Tests:** tch's forward pass on a random checkpoint against `reference` through a written file, on
`AGREEMENT_POSITIONS`, for psq_v1, halfk_v1 and the variants (pairwise, piece counts, no threats, 10
and 32 buckets), to float tolerance; the folding checked by random factor rows (a dropped factor
fails it); a perspective swap would fail it (today's guard test kept); a file round-trips.

## Step 2e: wiring, and removing the old kinds

- `smithy.rs` (batch builder, network construction, the transformer branch kept), `candidates.rs`,
  `training.rs` (the frozen line), `batch_rows.rs` (the training row count from the spec).
- Removed: `ArchitectureKind`'s NNUE variants and predicates, `FeatureSet` and `feature_set.rs`,
  the old `HostBatch` and `DenseBatch` variants, `stack_head.rs` (its bucketed linear moved),
  every `export.rs` function and its agreement test, the refusal tests of removed combinations.
- If the transformer stops compiling against the changed shared code, it leaves the build behind a
  cargo feature, off by default (network-simplification.md).

## Step 2f: checks

1. Tests and clippy clean.
2. **A scaled attempt end to end, on this machine,** of each config (scaled-attempt-rounds.md's check):
   16 rounds, nine candidates `r8` to `r16` written in the new format, each read back by
   `file::read` and evaluated by `reference`; then its round robin refused cleanly for want of an
   engine that reads them, and the attempt resumable at that phase.
3. Then psq_v1 and halfk_v1 full attempts on the training machine, while step 3 is written.

## Not in this step

The engine's evaluation, the quantization of the new files, speed. `fattorini::nnue` and
`features`' old modules stay until step 3 removes them; smithy stops using them here, except where
it reads an engine network to play or measure (`material.rs`, the arenas), which keeps the old
format until step 3.

## Run log

**2026-12-03, step 2b written** (not yet compiled): `crates/smithy/src/network_batch.rs`, beside
`batch.rs`. `HostBatch` (rows as `u32`, a length a bag, labels, piece-count sets as `u8`), `upload`
to `Batch` (`features`, `offsets` from the lengths' exclusive cumulative sum, `labels`, `sets`), and
a test-only `dense(width)`. Tests: each bag equal to `push_training_rows` for psq_v1's, halfk_v1's
and halfk 10 without threats' rows, side to move first; labels and sets; the dense view's ones;
32,768 positions on halfk 32 with threats, past where flat indices overflow. Corrected from the
plan: halfk 32 with threats (130,012 training rows) at a test batch of 16,384 is 2.13 billion, just
under `i32::MAX`, so the old packing fit today, but only up to about 16,500 positions.
Tests and clippy clean, committed and pushed (the developer).

**2026-12-03, step 2c written** (not yet compiled): `crates/smithy/src/network_model.rs`, beside
`nnue_network.rs`. Three changes from the plan:

- **One head representation:** every layer one tensor `[sets, out, in]`, `sets = 1` without piece
  counts, so one code path, not `nn::Linear`s for one case and gathers for the other. Names
  `head.layer{i}.weight/bias` and `head.output.weight/bias`, no set number in them; the export
  slices each set.
- **One start rule for both cores:** the transform drawn for a fan-in of 4,876 (the old psq_threats
  width, the champion's start's), not at its own training rows, then halfk's piece rows and every
  typed threat row zeroed, their factors carrying them. Psq's piece rows have no factor and stay
  drawn.
- **Weight bounds: the transform's alone.** The head's quantization is step 3's to decide; the
  champion's halfk head was not bounded either.

Tests: every variant's output shape and parameter names; the sparse transform equal to the dense
matmul, values and gradients, for psq_v1's, halfk_v1's and the pairwise 10-bucket shapes; piece
counts reading and training only each position's set; one set without them; a fresh network's
factorised start, block by block. Tests and clippy clean, committed and pushed (the developer).

**2026-12-03, step 2d written** (not yet compiled):

- `rows::factor_row(architecture, engine_row)`: an engine row's factor, if any, the one definition
  `push_training_rows` and the export both read.
- `network/file.rs`: `file::Network` (the architecture, the transform's bias, the engine rows'
  table, each head set's layers as `file::Layer`), `write` (panics on blocks of the wrong length, a
  writer's bug) and `read` (an error for a file short or long). Tests: three variants round-trip
  with every value distinct; a short and a long file refused; a misshapen network refused at write.
- `network/reference.rs`: `evaluate(network, board)`, plain `f32`, from `push_engine_rows`.
- `network_model::Network::export`: the engine rows with their factors folded, each head set
  sliced. The trainer's agreement test: every variant, every weight drawn (factor rows included),
  written and read back, `reference::evaluate` equal to the trainer's pawns on four positions, both
  sides to move, within 1e-4. A dropped factor, a misplaced row, a block out of order or the sides
  swapped would each fail it, so no separate guard tests.
- Not yet: wiring the export into `candidates::write_engine_network`, which is the switch's (2a and
  2e), as the old export functions go then.

Tests and clippy clean, committed and pushed (the developer).

**2026-12-03, the switch (2a and 2e) written** (not yet compiled), as "The switch, in detail" says,
the developer having agreed to each point (only Elo's unit; the round robin's gate; `upgrade_transform`
deleted; `nnue_network.rs` deleted, its survivors moved; the new files keep their names). Details:

- `net_config::Architecture` reads through `try_from = "serde_yaml::Value"`; `Debug` gives the
  frozen line, `halfk 8, (96,028 +> 512) * 2 -> 16 -> 32 -> 1, screlu`. `NetConfig::unit` is Elo's
  for any NNUE network, the key absent or `elo`; `lc0` refused. The transformer's `Transformer`
  struct keeps its fields as they were.
- `write_engine_network(config, checkpoint, output)`: no step and no rate any more, the version 4
  header carries neither (`candidate.txt` and `history.tsv` keep both).
- `network_model.rs` lost `forward` and `architecture()`, which nothing called, and never took
  `score`, which only the old `forward` read.
- The NNUE training test now trains halfk 8 with threats and piece counts end to end, and reads
  every candidate back as a version 4 file of its architecture.
- The developer deletes `batch.rs`, `feature_set.rs`, `stack_head.rs`, `export.rs` and
  `nnue_network.rs` (`git rm`), already out of `main.rs`.
- Later, separately: removing the `unit:` key altogether (the developer, 2026-12-03, "we might").

Tests and clippy clean, committed and pushed (the developer).

**2026-12-03, step 2f, the scaled check:** a scaled attempt of each v1 config, run end to end on a
machine without a GPU (the developer): scattered, trained 16 rounds, its candidates exported, then
stopped at its round robin by the gate, generation 1, phase round robin saved: "the round robin waits
for an engine that reads format version 4 networks; the candidates are exported, and the attempt
resumes at its round robin". **Step 2 done.** The full attempts on the training machine may start;
they stop at the same gate until step 3.
