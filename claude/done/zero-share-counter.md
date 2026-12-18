# The zero share of the first hidden layer's inputs, counted in the search

**Status:** planned 2026-12-03 (the developer: "Yes"), written the same day (the developer:
"Write"), measured: done, A stays closed (the run log). `node_stats::first_layer_inputs` with a private `zeros` and its test;
the call in `evaluate_sums`; the line in `network_bench`. The block share is printed as the bytes
in all-zero blocks over all bytes.

## Why

Option A, the sparse first layer, was closed on 2026-11-28 (sparse-i8-first-layer.md): all-zero
blocks of four were 35.1% on screlu and 25.5% on pairwise, and the sparse kernel ran at 0.90x the
dense one on pairwise. It reopens only if a real v1 network's share is much higher. halfk v1's
round 40 network, `(96,028 +> 512) * 2 -> 16 -> 32 -> 1` screlu, is the first real v1 network.
The tool that measured the share, `nnue_bench --first-layer`, no longer exists.

## The design

**Where:** `evaluate::evaluate_sums`, in the `Head::Hidden` arm, right after `pack_u8_avx2` fills
`buffers.packed`, the `u8` inputs that `dots_i8_8` reads in blocks of four. Under
`#[cfg(feature = "node-stats")]`, one call: `node_stats::first_layer_inputs(&buffers.packed)`.
The engine without the feature is unchanged.

**What it counts** (three new `NodeStats` fields, scalar code, speed irrelevant under the feature):

- `first_layer_inputs`: bytes seen.
- `zero_inputs`: bytes equal to zero.
- `zero_blocks`: blocks of four consecutive bytes, all zero, the unit the sparse kernel skips.

The blocks counted are four bytes in the order the file stores them, as the old kernel read them.
No lane reordering (the old 46.4% "reordered" figure): if the plain share is close to the
threshold, reordering gets its own step.

**Why from the search:** the share depends on the positions. Counting each evaluation the search
makes weighs positions the way a game does, unlike the old tool's fixed list.

**Printed** by `network_bench`'s `search`, beside the per-node lines:

```
  first layer inputs: 73.4% zero, 30.2% all-zero blocks of 4
```

Only for a network with a hidden head (a psq v1 network, output head only, prints nothing).

## Run

On an idle machine:

```
cargo bench --bench network_bench --features node-stats -- --search 10 ../../data/halfk-v1-r40.nnue
```

## The decision

Recorded in sparse-i8-first-layer.md's line of thought: at 35% the sparse kernel did not win. Well
above 50% all-zero blocks, reopen A with the old kernels (`cd8e039^`); near 35%, A stays closed.

## Run log

**2026-12-03, measured, A stays closed** (tests and clippy clean with the feature, one clippy
suggestion applied: `as_chunks::<4>`). halfk v1's round 40 network, `--search 10`, 2,738,598
nodes: **76.4% zero inputs, 35.2% all-zero blocks of 4**, the old screlu network's 35.1% again. At
that share the sparse kernel lost to the dense one, so option A stays closed. The same run: 0.904
updates and 0.715 evaluations a node, 8.7% of updates never read, 17.99 rows an updated
perspective, refreshes 3.5% of perspectives. A later network can be read with the same command; a
share well above 50% would reopen A.

## Tests

- `first_layer_inputs` on a hand-made slice: known bytes, known blocks, known counts.
- `cargo test -p fattorini --features node-stats` and clippy with the feature, as before.
