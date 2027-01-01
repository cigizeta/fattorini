# The engine in twelve files

**Status:** planned 2026-12-16; **its order is superseded 2027-01-01 by parallel-fattorini.md**, which grows
a new search beside the current engine instead of rewriting every module in place. What still holds
here: the twelve modules and what each one holds.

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
  Fattorini has no knowledge of them. Done 2027-01-01, `polyglot.rs` deleted
  (opening-books-removal.md).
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

## Order: UCI first, then bottom-up, in place (the developer, 2026-12-16)

The engine is rewritten in place, one module a step, in the same crate: each step replaces one of
today's modules with its rewritten version, and before the next step the engine builds, passes its
checks, and plays. No step leaves a half-written engine ("I need code that works").

Each module is studied in Stockfish, then rewritten, in this order, which is also the order of
`peers/stockfish-reading-path.md`:

1. `uci.rs` first, calling today's search, board and network as the old one did: the map of the
   whole engine, with code that works from the start. `main.rs` with it.
2. `attacks.rs`.
3. `board.rs`, with stockfish-board.md's steps.
4. `movegen.rs`.
5. `tt.rs`.
6. `tablebase.rs`.
7. `history.rs`.
8. `movepick.rs`.
9. `search.rs`.
10. `time.rs`.
11. `thread.rs`.
12. `network.rs`.
13. `lib.rs` declaring the twelve, and the training crate moved out.

After UCI, the order is bottom-up so that a rewritten module's callers are either today's modules
or ones already rewritten against its final interface: no module is adapted twice, but `uci.rs`, a
little, when the board and the search below it change their calls.

The new code replaces the old gradually, one component at a time:

- **New in, old out, in the same commit.** A step adds the rewritten module and deletes the old
  code it replaces. Between the first step and the last, the crate mixes old and new, and plays at
  every point.
- **Old folders give way to new files.** `board.rs` replaces the `board/` folder in its step: Rust
  allows no file and folder of the same module name side by side.
- **Some old modules are taken apart across steps.** Today's `movegen/` goes to three places:
  `movegen/attacks.rs` and `movegen/sliding.rs` at the attacks step; `movegen/legal.rs` and
  `movegen/see.rs` at the board step, into `board.rs`; the rest at the movegen step. The same holds
  for draws and time management, taken out of today's `search.rs` and `uci.rs` at their steps.
- **Old code calls new code in between.** After the board step, today's search, move generation and
  network call the new board through its sealed interface: that is a step's "update its callers".
- **`lib.rs` lists both kinds** until the last step, new single-file modules beside old folders; at
  the last it lists only the twelve. Which files are new shows how far the work has gone.

Each step:

1. Study the module in Stockfish (the reading path's sitting).
2. Rewrite Fattorini's.
3. Update its callers in the same step.
4. The checks below.
5. Commit.

## Checks

- **The engine builds and plays** after every step.
- **Perft** equal to today's on the perft suite, after every step that touches the board or the
  moves.
- **The node count of a fixed-depth bench unchanged** where a step only moves code: a moved function
  must search the same tree.
- **Nodes a second never lower** than before the step (the developer, 2026-12-14: "I cannot accept
  a slower nodes/sec"), measured with `network_bench --search 12`, every side of a comparison on the
  same idle machine.
- `cargo test` green, the new `tests/` included.

## Open

- The training crate's name and what of the engine it needs as `pub`.
