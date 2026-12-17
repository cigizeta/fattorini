# halfk_threats_screlu_hidden_count: implementation plan

Status: written and applied 2026-11-29 (the developer: "proceed"); tests and clippy clean the same
day (the developer), after clippy's new `chunks_exact_to_as_chunks` lint was fixed in `simd.rs`.
Applied as below, with `StackedNetwork` gone since the grid's removal, so no stacked arm to test.
Implements screlu-hidden-count.md, its open questions
settled by the developer the same day: `unit: elo`; the count buckets a property of any halfk head
(two hidden layers or dual, screlu or pairwise), one path for all, not one more kind beside
pairwise dual count.

## Findings that shape the plan (2026-11-29, from the code)

- **The engine already holds a halfk count head as a stack:** `PsqNetwork::dual_count` is
  `halfk && stack.is_some()`, the stack's `l1`, `l2`, `output` one `Layer` per piece-count bucket.
  No psq stack is halfk, so that test stays the count head's, whatever the head.
- **The dual head is told by its shape** (`dual`: the second layer reads `2 * (first - 1)`), and
  the transform by the tag. So a count head is dual or two-hidden by the same shape test, per
  bucket.
- **Both heads' arithmetic exists for one set of layers:** two-hidden `stack_head_value` (the
  quantized `TwoHidden` already calls it) and `evaluate_stack_accumulators`' clipped layers in f32;
  dual `dual_head_value` and `dual_head`. A count head picks its bucket's layers and calls the same.
- **Squares or products, one input:** the quantized head reads `products`, which are a screlu
  network's squares (`reads_products`); f32 builds products for pairwise alone today
  (`evaluate_dual_count_accumulators`).
- **The state rows** are `halfk && (pairwise || dual)` in the engine (`halfk_state`) and asserted the
  same in the trainer (`nnue_network.rs`, `export.rs`). A screlu two-hidden count head has neither,
  so the rule widens to `halfk && (pairwise || dual || counted)`. Tags 20 and 21 keep none.
- **The trainer's bucketed layers exist:** `stack_head::bucketed_linear` (one draw copied to every
  bucket) and `bucketed_forward`, `Head::DualCount` built from them, the bucket from the batch's
  `COUNT_COLUMN`.

## Steps

### 1. The engine (`crates/fattorini/src/nnue.rs`)

- **Generic:** `dual_count` becomes `counted` (halfk with a stack), its doc the count head of any
  halfk kind. `evaluate_dual_count_accumulators` becomes `evaluate_counted_accumulators`: products
  or squares by the transform, then the bucket's layers, dual by shape (`dual_head`) or two clipped
  hidden layers and the output. `validate_dual_count` becomes `validate_counted`: 8 sets of each
  layer, the second's input `2 * (first - 1)` (dual) or `first` (two-hidden).
- **`QuantizedHead::DualCount` becomes `Counted { first, second, output, dual: bool }`:** the
  bucket's layers through `dual_head_value` or `stack_head_value`. The other match arms (buckets,
  first-layer access) renamed with it.
- **Tags 38, 39, 40** (32, 8, 10 king buckets), `FEATURE_SET_HALFK*_THREATS_SCRELU_HIDDEN_COUNT`,
  a seventh row of `HALFK_TAGS`; names; `shape_of` (`rows_with_state`, 1); `write` picks it for a
  screlu counted two-hidden network; `from_bytes` reads 8 sets each, the second at `first`. Tags
  32 to 34 unchanged, read through the generic path. Checked first: 38 to 40 free.
- **`halfk_state`:** `halfk && (pairwise || dual || counted)`.
- **Tests,** beside the dual-count ones: a screlu two-hidden count sample (each bucket's weights
  shifted, as `lively_halfk_dual_count_network_in`); it writes and loads under each layout's tag;
  its f32 value is its bucket's two-hidden head over the squares, a wrong bucket moving it;
  quantized close to f32, vectorized equal to scalar, incremental equal to from scratch, on
  `DUAL_COUNT_POSITIONS`; its state rows present. The dual-count tests pass unchanged.

### 2. The trainer (`smithy`)

- **`ArchitectureKind::HalfkThreatsScreluHiddenCount`** (`net_config.rs`): halfk, screlu, two
  hidden widths, `FeatureSet::HalfKav2HmState`, exported as halfk.
- **`HeadShape::HiddenCount`** beside `DualCount` (`stack_head.rs`); every match over head shapes
  gains it where `DualCount` is.
- **`Head::DualCount` becomes `Head::Counted { first, second, output, dual }`** (`nnue_network.rs`):
  built by `bucketed_linear`, the second layer's input `2 * (first - 1)` or `first`; forward per
  bucket, dual or two clipped layers. The state-rows assertion widened as the engine's.
- **`export::dual_count_network_from` becomes `counted_network_from`:** screlu or pairwise, dual or
  two-hidden; `candidates.rs`' arms and `feature_set_of` (`HalfKav2HmState`).
- **Tests:** the stacked arms against the unstacked network and the export through a file, each
  with the screlu two-hidden count case; every bucket starting equal (exists).

### 3. Config and docs

- `configs/lc0-halfk-threats-screlu-hidden-count-512-8-budget.yaml`: screlu-hidden-512-8-budget's,
  the kind changed, `unit: elo`; the config tests' list.
- TODO.md: the item, written.

## Commands for the developer

After any running trial, never beside it:

```bash
cargo test --workspace --release
```

```bash
cargo clippy --workspace --all-targets --release -- -D warnings
```
