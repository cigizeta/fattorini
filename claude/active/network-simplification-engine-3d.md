# Network simplification, step 3d: speed, the design

The parent design: network-simplification-engine.md, "order of work", 3d. The target is Stockfish's
2M nodes a second, one thread, at halfk_v1's size, `(96,028 +> 512) * 2 -> 16 -> 32 -> 1`.
Correctness came first (3a to 3c); every change here keeps an oracle that is bit for bit, so speed
never changes an evaluation.

## Where we start

`network_bench` (network-simplification-engine-3c-implementation.md, 2026-12-03), random weights:

| | push | evaluate | push + evaluate |
|---|---|---|---|
| psq v1, `(91,164 +> 256) * 2 -> 1` | 183 ns | 28 ns | 211 ns |
| halfk v1 | 311 ns | 330 ns | 642 ns |

**The budget:** 2M nodes a second is 500 ns a node, for the move generation, the move picker, the TT
and the network together. Not every node pushes and evaluates: a node a pruning or a TT cutoff ends
may do neither. So the budget in network terms is `500 ns` against
`push x (pushes a node) + evaluate x (evaluations a node)`, and those two ratios are the first thing
to measure: they decide whether the push or the evaluation is worth more.

## Step 1: measure, before any change

1. **The ratios on the new search.** `node_stats` still counts updates, the updates an evaluation
   reads, and evaluations (and those of a position the TT held). `network_bench --search <depth>`:
   the bench positions searched to `depth` with the network (random v1 or a `.nnue`), printing nodes
   a second, and under `--features node-stats` the ratios. Random weights grow odd trees, but a
   node's cost is the code's, not the weights'.
2. **A profile** (samply) of that search on halfk v1: the share of the push, the evaluation, the
   refresh cache, the move generation and the rest. The parent design asks for depth 16 on a v1
   network; on a random one first, repeated on a candidate when the training machine is back.
3. **On a candidate (waits for the training machine):** the share of the first hidden layer's
   inputs that are zero, which decides what sparsity is worth (option A), and nodes a second at
   depth 16.

The ranking below is by expected saving; step 1's numbers reorder it before anything is written.

## The options

### A. The sparse first hidden layer (the evaluation)

Halfk's evaluation is nearly all the dense `1,024 -> 16` layer in `i8`: 16,384 multiply-adds. A
screlu input is zero wherever its lane is clipped at 0, and trained networks clip many: Stockfish
finds the nonzero blocks of four inputs (`find_nnz`) and sums only those. The kernels existed in
`simd.rs` (`nonzero_blocks_avx2`, `sparse_sums_i8` with its block-major weights, deleted in 3c.3,
in git) with their tests; they come back on the new evaluation.

- **Expected:** proportional to the zero share. At half the blocks zero, about 330 to under 200 ns.
  On random weights nothing: measured on a candidate only.
- **Oracle:** the sparse sums equal the dense ones exactly (integer sums), so `evaluate_sums` is
  unchanged bit for bit; the existing SIMD-against-scalar test holds as it is.

### B. Lazy updates (the push)

Today every searched move pushes. An update an evaluation never reads (the child cut off by the TT,
by a pruning before its evaluation, by a mate distance) is wasted. Lazy: a move marks its ply dirty
with its changes; an evaluation at ply `p` first applies the dirty plies from the last clean one up
to `p`. Earlier measured (an old network, 2026-10-07): 8.9% of updates never read. Step 1 measures
it on the new search.

- **Expected:** the never-read share of the push, plus whatever pushes happen today before a node
  learns it needs no evaluation.
- **Oracle:** the search's node counts and best moves equal the eager search's at every depth (the
  evaluations are equal, so the trees are); every applied ply equals a refresh from scratch (the
  existing test).

### C. Fewer threat rows a push

A move's typed threats come as made and broken attacks; an attack both made and broken within one
move (a slider's x-ray uncovered and blocked again) costs two rows for nothing. Earlier counters
(deleted in 3c.3 with the old update) measured these pairs; step 1 restores the count in the new
update under `node-stats` before anything is cancelled. Beside it: the rows a push reads, in the
order they sit in the table, and prefetched as the move is made rather than when the push runs.

- **Expected:** unknown until counted; the push is about 311 ns, its rows most of it.
- **Oracle:** update equals refresh, bit for bit (the existing test, over random games).

### D. An evaluation the TT already holds

10.7% of evaluations were of a position the TT held (2026-10-07). If the TT stores the static
evaluation, a hit skips both the evaluation and, with B, the push under it. To check first: whether
the TT entry already carries it.

- **Oracle:** node counts and best moves unchanged with a single thread (the stored evaluation is the
  network's own).

### Not here

The head beyond the first hidden layer (`16 -> 32 -> 1` in `f32`, a few hundred flops), the refresh
cache's policy, and anything that changes an evaluation (a smaller network, fewer threats): those
are architecture questions, for the trainer's configs.

## Order of work

1. **3d.1:** `network_bench --search`, the typed-threat counts in `node_stats`; the ratios and a
   profile on random halfk v1. Then this document's ranking revised.
2. **3d.2 onwards:** the options in the revised order, each its own plan and commit, each measured by
   `network_bench` (calls) and `--search` (nodes a second) on the same machine, before and after.
3. **On a candidate**, when the training machine is back: the zero share, then A; nodes a second at
   depth 16 against 2M.
