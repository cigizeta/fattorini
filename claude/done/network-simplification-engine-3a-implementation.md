# Network simplification, step 3a: quantize and evaluate from scratch, the implementation plan

The design: network-simplification-engine.md, "order of work", 3a. Additive: nothing in the search
changes; the old `nnue.rs` stays until 3c.

## Step 3a.1: `network/quantized.rs`

```rust
pub struct Quantized {
    pub architecture: Architecture,
    /// `one << shift`: the transform's 1.0, 255 << shift.
    pub shift: u32,
    pub bias: Vec<i16>,          // [embedding_dim]
    pub table: Vec<i16>,         // [engine rows][embedding_dim]
    pub head: Vec<QuantizedHead>, // one a piece-count set
}

pub enum QuantizedHead {
    /// No hidden layer: the output reads the products, `i16` weights on one scale.
    Output { weights: Vec<i16>, scale: f32, bias: f32 },
    /// The first hidden layer `i8`, a scale a row; the later layers and the output `f32`.
    Hidden { first: I8Rows, rest: Vec<file::Layer> },
}

pub struct I8Rows { inputs, outputs, weights: Vec<i8>, scales: Vec<f32>, bias: Vec<f32> }
```

`Quantized::from(&file::Network) -> Result<Quantized, String>`:

- **The shift:** for each lane, the worst over the groups (psq one group of 768 piece rows; halfk
  each bucket's 704) of `|bias| + ` the 37 largest of the group's rows and the 12 state rows, plus
  half a unit a term; the largest shift (0 to 8) at which every lane and every transform weight fits
  `i16` and `one << shift` does. None fits at 0: refused, naming the lane's reach.
- **The table and bias:** `round(value * (255 << shift))`, threat rows included (each weight must fit).
- **The head:** with hidden layers, the first quantized as the champion's `QuantizedRows::quantize`
  (its rule moved here: each row its own scale, its largest weight to 127); without, the output's
  weights on one scale, largest to `i16::MAX`. Widths up to 64 outputs a layer (the old engine's
  limit), refused above.

The constants (`HALF_ONE = 255`, `PRODUCT_ONE = 255 * 255 / 512`, the product's rounding) move from
`nnue.rs` with their reasons, `nnue.rs` keeping its own until 3c deletes it.

## Step 3a.2: `network/evaluate.rs`

Scalar first, SIMD in 3b, so the oracle tests every integer step plainly:

- `sums(quantized, board, perspective) -> Vec<i16>`: bias plus each of `rows::push_engine_rows`'
  rows, **wrapping**.
- `products(quantized, ours, theirs) -> Vec<u8>`: each lane `(clamp(sum, 0, one) + round) >> shift`,
  then screlu's `product(a, a)` or pairwise's `product(first, second)`, `product(a, b) =
  (a * b + 256) >> 9`, the side to move's first.
- `head(quantized, set, products) -> f32`: pawns. `Output`: `bias + dot / (PRODUCT_ONE * scale)`.
  `Hidden`: the `i8` dot a row, `bias + sum / (PRODUCT_ONE * scale)`, clamped to `[0, 1]`; then the
  `f32` layers, clamped between them; the output.
- `evaluate(quantized, board) -> f32`: the three, the set from `rows::piece_count_set`.

## Tests

- **Oracle 2, quantized against reference:** random networks of realistic magnitudes (transform
  within ±0.05, threat rows smaller, head within ±0.5, biases alike), every spec variant (psq_v1,
  halfk_v1, pairwise, piece counts, no threats, 10 and 32 buckets, no hidden layer, one hidden
  layer), on positions from the start, middlegames, endgames and 40 random plies after each:
  `|evaluate - reference::evaluate|` within a tolerance **set by the first run and recorded here**
  (the champion's drift was a few centipawns: about 0.05 pawns expected).
- **The shift:** a network with a lane near the bound gets the expected shift; one beyond `i16` at
  shift 0 is refused; a weight beyond `i16` is refused.
- **Wrapping is exact:** sums whose order passes `i16` midway but ends inside equal the `i32` sum.
- **The measured fit (`#[ignore]`, run by hand on a candidate):** over a few hundred thousand
  positions, a v1 candidate's largest true lane (in `i32`) against `i16::MAX`, with the margin
  printed. Run on each v1 network before 3c plays one.

## Not in this step

Incremental updates, the refresh cache, SIMD (3b); the search, loading and deletions (3c).

## Run log

**2026-12-03, 3a written** (not yet compiled): `network/quantized.rs` and `network/evaluate.rs`, as
planned. `MAX_SHIFT` 7 (`255 << 8` would not fit `i16`). The tolerance starts at 0.05 pawns, to be
confirmed or changed by the first run's printed differences. Not yet written: the measured-fit
test, which needs a trained v1 network; it comes before 3c plays one.

First run: every variant at shift 5, the largest difference from the reference 0.0065 to 0.0192
pawns (psq screlu 0.0187, halfk_v1's shape 0.0151, its pairwise and piece-count variant 0.0173,
halfk 10 without threats 0.0192, halfk 32 pairwise 0.0065, psq pairwise 0.0142). Tolerance set to
0.03. Clippy's two `clone`s on a `Copy` board removed.
