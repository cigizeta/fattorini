# Network simplification, step 3: the engine, the design

The design: network-simplification.md, "order of work", step 3. Step 2
(network-simplification-trainer-implementation.md) left the trainer writing format version 4 files
(`fattorini::network::file`) and an attempt stopped at its round robin until the engine reads them.
This step makes the engine read and play them, and deletes the old network code.

## Decisions (the developer, 2026-12-03)

- **Old files stop loading.** Versions 1 to 3, the release network and any player or snapshot made
  with one included, are refused by name. The release stays reproducible from its git tag.
- **The pawn scale stays as it is:** measured at every load over the embedded positions, the arena's
  clock and untuned search parameters read through it. A search question, not a network one.
- **The target is Stockfish's speed, 2M nodes/s** (the developer's figure, 2026-12-03), at halfk_v1's
  size, not the champion's 1.59M. **Correctness first, then speed, measured on the new
  implementation:** a profile of the old engine describes code this step deletes.

## What exists (survey of 2026-12-03)

- The search touches the network in about 60 lines of `search.rs`: a stack of two accumulators a ply,
  written for ply + 1 from ply when a move is sure to be searched (and after a null move), never on
  unmake; `evaluate` at four call sites; a from-scratch fallback when a ply has no slot.
- Behind it, `nnue.rs` (7,509 lines, about 3,500 of them tests): one `Network::Psq` with a dozen
  head variants, a `SHAPE` const generic, nine thread-local scratch buffers, a refresh cache (the
  Finny table), quantization at load, and the pawn scale. `benches/nnue_bench.rs` (2,779 lines) is
  tied to it.
- Worth keeping: `simd.rs`'s AVX2 kernels; `full_threats::for_each_move_change`; the refresh cache's
  method; the quantization's scheme, proven on the champion.
- The network is embedded at build time (`FATTORINI_EVALFILE`, `build.rs`); no UCI option loads one.

## The design

### Files

`crates/fattorini/src/network/`, beside step 1's `spec`, `rows`, `header`, `file`, `reference`:

- `quantized.rs`: a `file::Network` quantized at load, the engine's weights.
- `accumulator.rs`: a perspective's sums, by refresh and by update.
- `evaluate.rs`: the transform output and the head, in integers.
- `engine.rs`: what the search holds (`network::Engine`): the quantized network, the pawn scale,
  the tuning beside the file, loading.

`MAGIC` moves into `header.rs`. Every row any of them reads comes from `rows.rs`, so the engine and
the trainer cannot disagree; the only runtime choices are the spec's keys.

### Quantization, the champion's scheme carried over

- **Transform:** `i16`, every weight and the bias scaled by `one << shift`, `one` 255 (the head reads
  products: screlu squares, pairwise multiplies), the shift the largest at which the worst lane fits:
  the bias plus its 37 largest piece and state rows (halfk's bucket by bucket), as the champion's.
  **Typed threats are not in the bound,** as the old engine: summed wrapping, which is exact
  whenever the true sum fits `i16`, whatever the order. Counting up to 128 threat rows at their
  largest refused a network no real position came near (2026-10-16), while no lane of a threats
  network left `i16` over 94,565 positions of a duel (2026-11-30). So the fit is measured, not
  bounded: a test over many positions per v1 network, the largest true lane against `i16`. A network
  whose piece bound fits at no shift, or a weight beyond `i16`, is refused at load, by name.
- **Transform output:** a lane `(clamp(sum, 0, one << shift) + round) >> shift`, then the product
  `(a * b + 256) >> 9`, 0 to 127: screlu `a * a`, pairwise each first-half lane times its second-half
  lane.
- **Head:** each set's first hidden layer `i8` with one scale a row (the champion's), its sums in
  `i32`; later layers and the output in `f32`, clamped to `[0, 1]` between layers. Without a hidden
  layer, the output reads the products directly, `i16` weights, one scale. Every piece-count set
  quantized alike.

### The accumulator

- The search's per-ply stack and its timing unchanged: written for ply + 1 from ply when a move is
  searched, nothing on unmake.
- **Update:** from the move's piece changes (at most four), each changed piece's row
  (`rows::piece_row` with the perspective's `KingView`); the state rows when the castling rights or
  the en passant file change; with threats, `full_threats::for_each_move_change` mapped through the
  threat block's first row. Added and removed rows applied in one pass a perspective.
- **Refresh:** when a perspective's `KingView` changes (halfk: a bucket or the mirror), through the
  refresh cache: the sums kept per (perspective, bucket, mirror) with the pieces they hold, the
  difference applied. Psq never refreshes in search.
- **Scratch:** fixed arrays sized by the most changes a move can make, owned by the search thread's
  state, not thread-locals; a move needing more is a bug the census test would have found, and
  panics.

### Evaluation

The side to move's sums and the other side's, through the transform output, the head's set
(`rows::piece_count_set`, 0 without piece counts), its layers: pawns, then centipawns through the
pawn scale. Always Elo's unit: version 4 has no other.

### Three oracles, each a test

1. **Update equals refresh,** bit for bit: random games from varied positions, every ply's
   incremental sums against a refresh, every spec variant.
2. **Quantized equals reference,** within a fixed tolerance: `evaluate` against
   `reference::evaluate` on the same file, over positions with every head shape; random networks of
   realistic magnitudes and the v1 candidates.
3. **SIMD equals scalar,** bit for bit, for every kernel used.

### The rest of the engine

- **Search:** `nnue::Network` replaced by `network::Engine`; the from-scratch fallback is a refresh.
- **Loading:** the embedded file read as version 4; any other refused with the header's message.
- **Arena and smithy:** load and evaluate through `Engine`. `refuse_teacher_in_another_unit` and
  `NetConfig::network_version` go (one unit). The UCI display's conversion to Lc0's centipawns goes.
  The round robin's gate goes.
- **`main.rs`:** `bench`, `bench-network`, `pawn-scale` and `about` kept on `Engine`; `graft-typed`
  goes.

### Deleted

`nnue.rs`; `features::psq`, `psq_threats` and the parts of `features::halfk` only the old networks
read; `stack_buckets.rs`; the old-kind parts of `simd.rs`; `benches/nnue_bench.rs`, replaced by a
bench of the new update and evaluation; `node_stats.rs`' old counters.

## Order of work

1. **3a, quantize and evaluate from scratch:** `quantized.rs`, `evaluate.rs` over a refresh, against
   the reference (oracle 2). Nothing in the search yet.
2. **3b, the accumulator:** update and refresh cache (oracle 1), its SIMD (oracle 3).
3. **3c, the switch:** the search, loading, arena, smithy and `main.rs` on `Engine`; the gate removed;
   the old code deleted. The scaled attempts resume at their round robin and play.
4. **3d, speed:** a profile of the new implementation at depth 16 on a v1 network, toward 2M nodes/s.
   Its own design once the profile is in.

Each gets its implementation plan before code, as step 2 had.
