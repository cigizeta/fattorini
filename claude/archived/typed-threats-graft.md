# Typed threats grafted onto the champion: a speed bench without a trained network

**Superseded (2026-12-17): Stockfish's threat set replaced typed threats, see stockfish-threats.md.**

**Status:** designed and written 2026-12-03, before the typed threats attempt ends. Part of
typed-threats-engine.md's readings (its plan, typed-threats-engine-implementation.md, steps 5 and 8).

## Why

A well-trained typed threats network takes hours on the training machine. Its readings split in
two:

- **What its weights decide:** quantized drift, `threat_lanes_out_of_i16`, strength, and the tree
  it grows, so the depth it reaches at equal time. These wait for the trained network.
- **What the code decides:** nodes/s, the typed changes a move, and whether stages A and B are
  exact in a real search. An evaluation's and an update's cost do not depend on the weights' values:
  the same rows are read and summed, from the same table of about 60M weights (8 buckets x 704 piece
  rows aside). These need only a network of the right kind.

## The graft

`fattorini graft-typed <champion.nnue> <out.nnue>`: a halfk network with untyped threats and 8 king
buckets (the champion, `lc0-halfk-threats-screlu-hidden-512-8-budget`) turned into a typed one, tag
45, which evaluates as it does:

- the piece rows, the head, the unit (the source file's version) unchanged;
- the castling and en passant rows the source's if it has them, else zero;
- the untyped threat rows zero, as smithy's export writes them (never active in a typed network);
- every typed row of the perspective's own piece attacking an opponent piece, from `from` to `to`,
  whatever the two types, the source's untyped row `(from, to)`. Both are oriented and mirrored
  alike, and both use the same attack rules (plain attack sets, kings included, no x-rays);
- every other typed row zero: the opponent's attacks and every defence. Still read and summed, at
  a trained network's cost.

So for every position the typed rows summed are the source's threat rows, and the grafted network's
accumulator is the source's piece-square accumulator plus its threats. The one difference is
arithmetic: the champion adds its threats at evaluation, saturating, the typed network keeps them in
the accumulator, wrapping. They differ only on a lane leaving `i16`, never seen
(`threat_lanes_out_of_i16`, 2026-11-30). The command checks it: the two evaluations compared on the
pawn scale's positions, the mismatches counted and printed.

## What it measures

1. **Exactness in a real search:** `bin/fattorini bench-network` at a fixed depth on both files
   gives the same node count. A difference is a bug in the typed path (or a lane out of `i16`),
   which the unit tests missed.
2. **Nodes/s, the tree held constant:** the ratio is the cost of typed threats alone. Cleaner than
   the trained network's would be, whose different evaluation also changes the tree. Against the
   design's prediction (about 1.1M to 1.2M nodes/s against the champion's 1.59M).
3. **The typed changes a move:** `nnue_bench --features node-stats --search-only` on the champion's
   tree, against the design's estimate (6 to 12 a quiet move).
4. **Stage A's baseline:** a build of 7a76003 loads tag 45, so the same file gives step 5's nodes/s
   baseline, with no network trained.

## What it cannot measure

The depth a trained typed network reaches at equal time: its tree is its own, shaped by its
evaluation, not the champion's. Nor its drift, its lanes or its strength. Those wait for the attempt.

## Where the file goes

The gitignored `data/`, as `data/networks/graft/typed-from-champion.nnue`, no tuning beside it (both
benches then run `@untuned`, the champion too, for a like-for-like search).
