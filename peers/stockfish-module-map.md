# Stockfish, mapped to Fattorini's modules

- **Repository:** https://github.com/official-stockfish/Stockfish
- **Tag:** `sf_19`
- **Source at the tag:** https://github.com/official-stockfish/Stockfish/tree/sf_19/src
- **License:** GPL-3.0, compatible with Fattorini's AGPL-3.0 (its section 13). An idea taken from
  Stockfish is credited to the engine and the tag.

Where Stockfish keeps the code of each of Fattorini's planned modules, one section a module. Paths
are under `src/`; a line number is where the function is defined, at the tag. Fattorini's layout
places code where Stockfish places it, so each section maps to one module.

## uci.rs: the UCI loop

| What | Where |
|---|---|
| The command loop | `uci.cpp:94` `UCIEngine::loop` |
| `go`: limits parsed | `uci.cpp:238` `UCIEngine::go` |
| `position`: FEN and moves | `uci.cpp:498` `UCIEngine::position` |
| Options (`Hash`, `Threads`, ...) | `ucioption.cpp`, `ucioption.h` |
| The engine object the loop drives | `engine.cpp`, `engine.h` |
| Entry point | `main.cpp` |
| Tunable parameters as options (SPSA) | `tune.cpp`, `tune.h` |

## board.rs: the position

| What | Where |
|---|---|
| Bitboard type, squares, files, ranks, shifts | `bitboard.h`, `bitboard.cpp`, `types.h` |
| The position: `byTypeBB`, `byColorBB`, mailbox, state | `position.h` (class `Position`, struct `StateInfo`) |
| Zobrist keys and cuckoo tables built | `position.cpp:120` `Position::init` |
| FEN read | `position.cpp:170` `Position::set` |
| Make and unmake | `position.cpp:817` `Position::do_move`, `position.cpp:1086` `Position::undo_move` |
| Draws and repetition | `position.cpp:1496` `is_draw`, `:1506` `is_repetition`, `:1527` `upcoming_repetition` |
| Attackers to a square | `position.cpp:643` `Position::attackers_to` |
| Legality of a pseudo-legal move (pins, checkers) | `position.cpp:662` `Position::legal` |
| A move from elsewhere | `position.cpp:705` `Position::pseudo_legal` |
| SEE | `position.cpp:1389` `Position::see_ge` |

## attacks.rs: attacks

| What | Where |
|---|---|
| Tables built (magics, step attacks) | `attacks.cpp:164` `init` |
| Sliding attacks by repeated steps | `attacks.h:197` `sliding_attack` |
| Lookups for every piece type | `attacks.h:277`, `:287`, `:330`, `:347` `attacks_bb` |
| Pawn attacks of a whole set | `bitboard.h:121` `pawn_attacks_bb` |

## movegen.rs: move generation

| What | Where |
|---|---|
| Captures, quiets, evasions, non-evasions | `movegen.cpp:252` `generate<Type>` |
| Legal moves | `movegen.cpp:272` `generate<LEGAL>` |
| Perft | `perft.h` |

## tablebase.rs: Syzygy

| What | Where |
|---|---|
| Loading | `syzygy/tbprobe.cpp:1521` `Tablebases::init` |
| WDL and DTZ probes | `syzygy/tbprobe.cpp:1693` `probe_wdl`, `:1725` `probe_dtz` |
| Root move filtering | `syzygy/tbprobe.cpp:1790` `root_probe` |

## tt.rs: the transposition table

| What | Where |
|---|---|
| Entry layout, probe | `tt.h`, `tt.cpp` (`TranspositionTable::probe`) |
| Store | `tt.cpp:150` `TTWriter::write` |
| Resize and clear | `tt.cpp:181` `resize`, `tt.cpp:204` `clear` |

## search.rs: the search

| What | Where |
|---|---|
| Starting a search | `search.cpp:191` `Search::Worker::start_searching` |
| Iterative deepening, aspiration windows | `search.cpp:270` `Search::Worker::iterative_deepening` |
| Alpha-beta, pruning, reductions, extensions | `search.cpp:721` `Search::Worker::search` |
| Quiescence | `search.cpp:1653` `Search::Worker::qsearch` |
| Correction history | `search.cpp:85` `correction_value`, `search.cpp:109` `update_correction_history` |

## movepick.rs: move ordering

| What | Where |
|---|---|
| The move picker: stages, scoring | `movepick.cpp`, `movepick.h` (`MovePicker`) |

## history.rs: histories

| What | Where |
|---|---|
| The history tables | `history.h` |

## thread.rs: threads

| What | Where |
|---|---|
| The pool, starting and stopping workers, the best thread | `thread.cpp`, `thread.h` |

## time.rs: time management

| What | Where |
|---|---|
| Optimum and maximum time | `timeman.cpp:46` `TimeManagement::init`, `timeman.h` |
| When to stop an iteration | inside `iterative_deepening`, `search.cpp:270` |

## network.rs: the evaluation

| What | Where |
|---|---|
| Entry point from the search | `search.cpp:1901` `Search::Worker::evaluate`, `evaluate.cpp` |
| Architecture | `nnue/nnue_architecture.h` |
| Inputs: king-relative pieces, threats | `nnue/features/half_ka_v2_hm.cpp`, `nnue/features/full_threats.cpp`, `nnue/features/pp_3wide.cpp` |
| Accumulator and its updates | `nnue/nnue_accumulator.cpp`, `nnue/nnue_feature_transformer.h` |
| Layers | `nnue/layers/` |
| Loading, inference | `nnue/network.cpp` |
| SIMD | `nnue/simd.h` |

## Outside the twelve modules

- `benchmark.cpp`: the `bench` command; Fattorini's goes to its training and measurement crate.
- `memory.cpp`, `numa.h`, `shm.h`: large pages, NUMA, shared memory for the network.
- `misc.cpp`, `score.cpp`: utilities and score printing.
