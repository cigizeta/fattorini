# The network simplification: one implementation, specified by a few keys

**Status:** designing, 2026-12-03. Decided by the developer the same day: the simplification starts
now, not after the best halfk network is found (TODO.md, 2026-12-02), since every network is
retrained on the new implementation anyway; every old network is deleted; Fattorini 2026.11.0's
network, the one CCRL rates, stays reproducible from its git tag (`v2026.11.0`), which holds the
code that runs it. No implementation plan yet: this document first, then its plan.

## Why

The engine and the trainer grew one network kind at a time: 43 engine tags, about 25
`ArchitectureKind`s in smithy, each kind a name bundling its choices (piece rows, threats,
activation, head), each with its own flags, paths and exporters. Two consequences:

- **The code cannot be understood.** A reader meets `Threats`, `halfk_state()`, `halfk_typed()`,
  three monomorphized shapes of `update_from`, tag splits by king layout, refusals by name. Nothing
  says which combinations matter and which are history.
- **It is slow, and was never designed for speed.** The champion, `(9728 +> 512) * 2 -> 16 -> 32 -> 1`,
  searches about 1.59M nodes/s against Stockfish's about 2.0M, with an accumulator a sixth as wide;
  typed threats grafted onto it, 1.16M (typed-threats-graft.md, typed-update-speed.md). The cost
  per node was never budgeted as a whole.

The goal, in this order: code a developer can read, whose structure follows the specification;
then speed, designed and measured as a whole, each optimization justified by a bench and its "why"
written beside it.

## The specification (the developer, 2026-12-03)

`configs/psq_v1.yaml` and `configs/halfk_v1.yaml` are the two first networks. An architecture is:

```yaml
architecture:
  core: halfk              # psq or halfk
  king_buckets: 8          # halfk only: 8, 10 or 32
  threats: true            # typed and full; false for a baseline without threats
  embedding_dim: 512
  transform_output: screlu # or pairwise
  head:
    hidden_dim: [16, 32]   # [] for an output layer alone
    piece_counts: false    # true: the whole head in 8 copies, one picked by the piece count
```

What each key means, and what follows from it:

- **`core`, the piece rows.** Two cases, not one: they differ in tables, and the code shares
  everything else.
  - `psq`: 12 planes (6 piece types, own or opponent) of 64 squares, oriented by the perspective
    (Black's mirrored by rank), no king buckets, **no left-right mirror** (the developer,
    2026-12-03). Mirroring belongs with king buckets: it is how halfk halves them, its rows being
    relative to the own king. Psq has no bucket to halve; a mirror there would make its rows depend
    on the king's half of the board, a step towards halfk, no longer the plain baseline psq is
    meant to be, and would add refreshes on king moves.
  - `halfk`: Stockfish's HalfKAv2_hm, 11 planes (both kings on one, which only the bucket makes
    unambiguous), in `king_buckets` buckets, mirrored left-right by the own king's file. At least 2
    buckets: with one, the shared king plane cannot tell the kings apart, and that case is psq's.
    Trained with the piece factor, folded into every bucket at export.
- **The castling and en passant rows, always,** 12, in every network: future MCTS work needs them
  (the developer). Not a key.
- **`threats`:** `true` is typed threats, `features::full_threats` (every attack on the board by
  either colour on either colour, by attacker and target type, 2 x 3,766 pairs x 12 target
  identities, 90,384 rows), mirrored with the core's mirror; trained with their untyped factor rows.
  `false` has none, the baseline that measures what threats are worth. The untyped threats and
  defence go.
- **`embedding_dim`,** the accumulator's width a perspective.
- **`transform_output`,** how each perspective's accumulator becomes the head's input: `screlu`
  clips and squares every lane (the head reads `2 * embedding_dim`), `pairwise` clips and multiplies
  the two halves (the head reads `embedding_dim`).
- **`head.hidden_dim`,** the hidden layers' widths, each clipped to `[0, 1]`, then one output.
- **`head.piece_counts`,** the whole head (every hidden layer and the output, or the output alone)
  in 8 independent copies, one picked a position by `(pieces - 1) / 4`, kings counted. One rule
  whether the head is hidden or not: an index into an array of weight sets.

The two first networks in the notation, the rows derived from the keys (the 12 state rows
included, the factors aside):

- psq_v1: `(768 + 12 + 90,384 = 91,164 +> 256) * 2 -> 1`, squared lanes.
- halfk_v1: `(8 x 704 + 12 + 90,384 = 96,028 +> 512) * 2 -> 16 -> 32 -> 1`, squared lanes.

The row counts are never written by hand: every one derives from the keys, in the trainer, the
engine and the file alike.

## The file: self-describing, no tags

A `.nnue` file carries the architecture's keys in its header, not a tag: core, king buckets,
threats, embedding_dim, transform output, the hidden widths, piece counts, then the weights in the
order the keys imply. The engine builds its tables and buffers from the header and checks each
weight block's length against what the keys imply. A new format version; every older file is
refused with a message naming the version, and the old tags, their names and their shape tables
go. The unit is Elo's alone: the curves of format versions 1 and 2 (atan, the old logistic) go
with them.

The quantization stays what the champion has (the transform in `i16`, the first hidden layer in
`i8` as i8-first-layer.md, the rest as today), written in the header only if it ever varies.

## What the engine keeps and drops

**Keeps:** the search, PeSTO's evaluation, the move generator; and one network implementation:

- the core's rows (one function a core, its tables), the state rows, the typed threat rows
  (`features::full_threats`, its incremental changes from the move, steps 6 and 7 of
  typed-threats-engine-implementation.md);
- one accumulator update (piece rows and typed changes from the move, one pass), one refresh with
  the refresh cache for halfk's buckets;
- one evaluation: the transform's output, then the head through its weight set.

**Drops:** every kind that is not this one: psq without threats as a kind of its own, psq pairwise,
the stacks (king and material buckets), the material, phase, taper and kings heads, untyped
threats, defence, the dual heads, the count heads as kinds (piece counts become a key), the
`Threats` enum, the three `update_from` shapes, the per-kind exporters' engine side, the graft
command, `nnue_bench`'s modes for kinds that no longer exist.

## What the trainer keeps and drops

**Keeps:** the forge, the pipeline, the labels and polyline, the budget, AdamW and its fused step,
the round robin and gate, the opening book tools, Lc0's conversion.

**Replaces:** `ArchitectureKind` by a struct of the keys; the feature sets by one batch format
that the keys parametrize (core rows, state rows, typed threat rows, factors, the piece-count
bucket); the many exporters by one, writing the self-describing header.

**Drops:** every kind listed above, `stack_head.rs` and the factorised stacks, the material and
phase sets, the dual heads.

**Left as it is:** smithy's transformer model (`transformer_network.rs`, `transformer_batch.rs`,
`transformer_vocab.rs`), not an engine network, resumed with the MCTS work (the developer,
2026-12-03). It may go stale; if it stops compiling against the changed shared code, it leaves
the build behind a cargo feature, off by default, rather than being fixed.

## The structure the code follows

- One place a key: the core (tables, rows, mirror, buckets), the threats, the transform's output,
  the head. A reader who knows the specification knows where to look.
- Nothing in the code that the specification cannot name.
- Readable first. A specialization for speed (a monomorphized copy, a per-thread buffer, an unrolled
  case) only with a bench that justifies it, and its reason in a comment beside it.

## Speed: the design after the measurement

Before the network code is rewritten for speed, a node's cost is measured whole on the champion
(the profile to rerun on an idle machine, typed-update-speed.md): move generation, make and
unmake, the update, the evaluation, the transposition table, ordering, the search's bookkeeping,
in ns a node. The new implementation is then designed against that budget, with Stockfish's and
Reckless's layouts read for how they organize the same work (the accumulator beside the position,
the update done while the move is made, lazy updates, the refresh cache, memory layout). The
measurements of 2026-12-03 carry over as inputs: 11.67 typed changes a move, 0.69 cancelling pairs,
the graft at 73% of the champion.

## On disk

Every old network is deleted, on Drive and locally (the developer's to do, once the new
implementation trains): `data/networks/*`, the attempts' checkpoints, their tune files, and the
configs of the old kinds in `configs/`. Lichess's snapshot `.exe` embeds its network and keeps
playing until replaced. The trials' records (`trials.tsv`) stay as history.

## The order of work (the developer, 2026-12-03)

1. **The shared row code,** in the library's `features.rs`, which trainer and engine both use:
   each core's rows, the state rows, typed threats, the piece-count bucket, the header's keys. One
   implementation tested once, so the two agree by construction.
2. **The trainer:** the keys as a struct, one batch format, one exporter writing the new header.
   Then psq_v1 and halfk_v1 train on the training machine, hours each. It also restores the test
   that every committed forge config loads (removed 2026-12-03, when `configs/` came to hold only
   `lc0-psq-v1` and `lc0-halfk-v1`, which the old loader cannot read; a test now asserts they are
   an error, not a panic), and runs the scaled attempt's end-to-end check of
   scaled-attempt-rounds.md.
3. **The engine, while they train:** the champion's whole-node profile first, then the inference
   code designed against it, reading the new header; ready when the networks are.

Each step its own implementation plan, written before its code.
