# The engine in twelve files

**Status:** planned (2026-12-16), for after 2027.1.0. Not started. Goes with stockfish-board.md,
which rewrites the board inside this layout.

## Why

The developer wants to rewrite the engine line by line, with Claude's help, in a layout as plain as
Tony's single file but with Rust's module boundaries (the developer, 2026-12-16). Today's crate
spreads the engine over folders and many files (`board/`, `movegen/` with 12 files, `network/`,
`search/`), and mixes playing code with training and measurement code. The new layout has one
file per module, and places code where Stockfish places it.

## Decisions (the developer, 2026-12-16)

- **One file per module, twelve modules.** No folder of submodules, no `mod.rs`.
- **Code placed as Stockfish places it** (sf_19): what asks about a position, given the position
  alone, is a method of the position. So draws and repetition, attackers to a square, SEE, and the
  legality of a move live in `board.rs`, as `Position::is_draw`, `upcoming_repetition`,
  `attackers_to`, `see_ge`, `legal`, and `pseudo_legal` do in `position.cpp`. This reverses the
  same day's first choices, SEE and draws in `search.rs`. `attacks.rs` keeps pure lookups, and
  `movegen.rs` only generates. The maps of Stockfish's, Reckless's and Gaia's code onto these
  modules are in `peers/` (`stockfish-module-map.md`, `reckless-module-map.md`,
  `gaia-module-map.md`), committed, each with its repository and tag.
- **The search split as Stockfish splits it:** move ordering (`movepick.cpp`), histories
  (`history.h`), and threads (`thread.cpp`) each in a module of their own. Not further: UCI and the
  network stay one file each, where Stockfish uses several (`ucioption.cpp`, `engine.cpp`;
  `nnue/`).
- **Time management in its own file,** `time.rs`, as `timeman.cpp`; the check that stops an
  iteration stays in iterative deepening, as in `search.cpp`.
- **Tests in separate files,** in `tests/`, one file per module, calling only `pub` items. They test
  each module through its interface, the sealed design stockfish-board.md wants.
- **No opening book** after 2027.1.0: books are made by `../aio64` with a general engine, and
  Fattorini has no knowledge of them. `polyglot.rs` goes; the release notes of the version that
  drops it say so.
- **Training and measurement in a separate crate** of the workspace, using the engine as a library:
  `labels.rs`, `pipeline/` (SPSA's driver included), `pesto.rs`, the benchmarks, the node and move
  statistics.
- **Tunable parameters in their modules:** `SearchParameters` in `search.rs`, `TimeParameters` in
  `time.rs`, each with its file parsing. `uci.rs` loads them, embedded or given for a tuning run.

## The layout

```
crates/fattorini/
  src/
    lib.rs        declares the twelve modules
    main.rs       starts the UCI loop
    uci.rs
    board.rs
    attacks.rs
    movegen.rs
    tablebase.rs
    tt.rs
    search.rs
    movepick.rs
    history.rs
    thread.rs
    time.rs
    network.rs
  tests/
    board.rs      one file per module, through its pub interface
    ...
```

| Module | Holds | Stockfish sf_19 | Fattorini today |
|---|---|---|---|
| `uci.rs` | the UCI loop: commands, options, output; loading the parameters | `uci.cpp`, `ucioption.cpp`, `engine.cpp`, `main.cpp` | `uci.rs`, `main.rs` |
| `board.rs` | the position: bitboards and mailbox, Zobrist keys and cuckoo tables, FEN, make and unmake, draws and repetition, attackers to a square, SEE, legality, moves from elsewhere; private fields, public methods | `position.cpp`, `position.h`, `bitboard.h`, `types.h` | `board/`, `movegen/see.rs`, `movegen/legal.rs`, draws in `search.rs` |
| `attacks.rs` | step tables, sliding attacks (PEXT), pawn attacks of a set | `attacks.cpp`, `attacks.h` | `movegen/attacks.rs`, `movegen/sliding.rs`, the step tables |
| `movegen.rs` | captures, quiet moves, evasions, legal moves, perft | `movegen.cpp`, `perft.h` | `movegen/`, `perft.rs` |
| `tablebase.rs` | Syzygy probing | `syzygy/tbprobe.cpp` | `tablebase.rs` |
| `tt.rs` | the transposition table: entries, packing, probe, store | `tt.cpp`, `tt.h` | `tt.rs` |
| `search.rs` | iterative deepening, aspiration, alpha-beta, quiescence, correction history; `SearchParameters` | `search.cpp` | `search.rs` |
| `movepick.rs` | the move picker: stages, scoring | `movepick.cpp` | `search/move_picker.rs` |
| `history.rs` | the history tables | `history.h` | inside `search.rs` |
| `thread.rs` | the thread pool, starting and stopping, the best thread's move | `thread.cpp` | inside `search.rs` |
| `time.rs` | time management; `TimeParameters` | `timeman.cpp` | inside `search.rs` and `uci.rs` |
| `network.rs` | inputs, accumulator, inference, SIMD | `evaluate.cpp`, `nnue/` | `network/`, `features.rs`, `eval.rs`, `simd.rs` |

Tony's matching regions, for a second comparison, are in `data/peers/tony/reading-guide.md`'s map.

## Order

The modules are written in the order of their dependencies:

1. `attacks.rs`, then `board.rs`, with stockfish-board.md's steps.
2. `movegen.rs`, checked by perft against today's engine.
3. `tt.rs`, `tablebase.rs`.
4. `history.rs`, `movepick.rs`, `search.rs`, `time.rs`, `thread.rs`.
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
