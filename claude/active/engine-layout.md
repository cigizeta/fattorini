# The engine in nine files

**Status:** planned (2026-12-16), for after 2027.1.0. Not started. Goes with stockfish-board.md,
which rewrites the board inside this layout.

## Why

The developer wants to rewrite the engine line by line, with Claude's help, in a layout as plain as
Tony's single file but with Rust's module boundaries (the developer, 2026-12-16). Today's crate
spreads the engine over folders and many files (`board/`, `movegen/` with 12 files, `network/`,
`search/`), and mixes playing code with training and measurement code. The new layout has one
file per module, and modules that follow the stages of the study of Tony (tony-translation.md),
which follow the book's chapters.

## Decisions (the developer, 2026-12-16)

- **One file per module, nine modules.** No folder of submodules, no `mod.rs`.
- **Tests in separate files,** in `tests/`, one file per module, calling only `pub` items. They test
  each module through its interface, the sealed design stockfish-board.md wants.
- **No opening book** after 2027.1.0: books are made by `../aio64` with a general engine, and
  Fattorini does not support them. `polyglot.rs` goes; the release notes of the version that drops
  it say so.
- **SEE in `search.rs`,** where it is used, so `attacks.rs` stays pure functions of squares and
  occupancy.
- **Time management in its own file,** `time.rs`.
- **`search.rs` whole,** as Tony's search is: move ordering and histories stay in it.
- **Training and measurement in a separate crate** of the workspace, using the engine as a library:
  `labels.rs`, `pipeline/` (SPSA's driver included), `pesto.rs`, the benchmarks, the node and move
  statistics.
- **Tunable parameters in their modules:** `SearchParameters` in `search.rs`, `TimeParameters` in
  `time.rs`, each with its file parsing. `uci.rs` loads them, embedded or given for a tuning run.

## The layout

```
crates/fattorini/
  src/
    lib.rs        declares the nine modules
    main.rs       starts the UCI loop
    uci.rs
    board.rs
    attacks.rs
    movegen.rs
    tablebase.rs
    tt.rs
    search.rs
    time.rs
    network.rs
  tests/
    board.rs      one file per module, through its pub interface
    ...
```

| Module | Holds | Tony 2.1 lines | Fattorini today |
|---|---|---|---|
| `uci.rs` | the UCI loop: commands, options, output; loading the parameters | 6774-6988 | `uci.rs` |
| `board.rs` | the position: squares, pieces, bitboards and mailbox, Zobrist keys, FEN, make and unmake; private fields, public methods | 1-82, 111-130, 243-382, 751-844 | `board/` |
| `attacks.rs` | step tables, sliding attacks (PEXT), attackers to a square | 131-241 | `movegen/attacks.rs`, `movegen/sliding.rs`, the step tables |
| `movegen.rs` | pseudo-legal moves, captures and quiet moves, legality, moves from elsewhere, perft | 383-750 | `movegen/`, `perft.rs` |
| `tablebase.rs` | Syzygy probing | 5907-6515 | `tablebase.rs` |
| `tt.rs` | the transposition table: entries, packing, probe, store | 3157-3230, 4276-4363 | `tt.rs` |
| `search.rs` | alpha-beta, quiescence, draws and repetition, SEE, ordering and histories, correction history, iterative deepening, threads; `SearchParameters` | most of 3231-5906 | `search.rs`, `search/move_picker.rs`, `movegen/see.rs` |
| `time.rs` | time management; `TimeParameters` | 3351-3390 | inside `search.rs` and `uci.rs` |
| `network.rs` | inputs, accumulator, inference, SIMD | 845-3156, 4364-4697 | `network/`, `features.rs`, `eval.rs`, `simd.rs` |

The Tony lines locate the matching region of `data/peers/tony/tony.en.t`, to compare while writing.

## Order

The modules are written in the order of their dependencies, which is also the order of the study:

1. `board.rs` and `attacks.rs`, with stockfish-board.md's steps.
2. `movegen.rs`, checked by perft against today's engine.
3. `tt.rs`, `tablebase.rs`.
4. `search.rs`, `time.rs`.
5. `network.rs`.
6. `uci.rs`, `lib.rs`, `main.rs`, and the training crate moved out.

## Checks

- **Perft** equal to today's on the perft suite, after every step that touches the board or the
  moves.
- **The node count of a fixed-depth bench unchanged** where a step only moves code: a moved function
  must search the same tree.
- **Nodes a second never lower** than before the step (the developer, 2026-12-14: "I cannot accept
  a slower nodes/sec"), measured with `network_bench --search 12`, every side of a comparison on the
  same idle machine.
- `cargo test` green, the new `tests/` included.

## Open

- How the move from today's crate happens: module by module in place, or a new crate written beside
  the old one and swapped in when it plays the same. To decide when the work starts.
- The training crate's name and what of the engine it needs as `pub`.
