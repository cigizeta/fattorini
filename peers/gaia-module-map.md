# Gaia, mapped to Fattorini's modules

- **Repository:** https://github.com/jromang/gaiachess
- **Tag:** `v4.5.1`
- **Source at the tag:** https://github.com/jromang/gaiachess/tree/v4.5.1
- **License:** GPL-3.0-or-later, compatible with Fattorini's AGPL-3.0 (its section 13). An idea
  taken from Gaia is credited to the engine and the tag.

Where Gaia keeps the code of each of Fattorini's planned modules, one section a module. Paths are
from the repository root; a line number is where the item is defined, at the tag. Gaia is written in
Rust, one crate, its Syzygy prober in C.

## uci.rs: the UCI loop

| What | Where |
|---|---|
| Entry point | `src/main.rs:531` `fn main` |
| The command loop | `src/uci.rs:664` `fn uci_loop` |
| The stdin reader thread | `src/uci.rs:207` `spawn_stdin_reader`, `:235` `read_commands` |
| The session | `src/uci.rs:337` `struct UciSession` |
| Commands dispatched | `src/uci.rs:396` `fn command` |
| `position` | `src/uci.rs:426` (the match arm), `:693` `fn parse_position` |
| `go` | `src/uci.rs:442` (the match arm), `:763` `fn parse_go`; `go perft` at `:428` |
| `setoption` | `src/uci.rs:520` (the match arm) |

## board.rs: the position

| What | Where |
|---|---|
| The position | `src/position.rs:193` `struct Position` |
| Zobrist keys | `src/zobrist.rs:12` `struct Zobrist`, `:28` `const ZOBRIST` |
| FEN read | `src/position.rs:813` `fn from_fen` |
| Make and unmake | `src/position.rs:1270` `make_move`, `:1560` `unmake_move` |
| Draws and repetition | `src/position.rs:1802` `is_draw` |
| Upcoming repetition | `src/position.rs:1856` `upcoming_repetition`, `src/cuckoo.rs:142` `upcoming_repetition` |
| Cuckoo tables | `src/cuckoo.rs:32` `struct CuckooTables`, `:122` `static CUCKOO` |
| In check | `src/position.rs:1719` `in_check` |
| Attackers to a square | `src/bitboard.rs:843` `attackers_to` |
| SEE | `src/see.rs:62` `fn see` |
| Legality of a pseudo-legal move | `src/movegen.rs:830` `is_legal` |
| A move from elsewhere | `src/movegen.rs:938` `is_pseudo_legal` |

Gaia places these differently from Stockfish: SEE in a file of its own, attackers to a square with
the bitboards, both legality checks with move generation.

## attacks.rs: attacks

| What | Where |
|---|---|
| Knight, king, pawn tables, filled at compile time | `src/bitboard.rs:338`, `:339`, `:340` |
| Magic tables | `src/bitboard.rs:879` `ROOK_MAGICS`, `:948` `BISHOP_MAGICS` |
| Magic lookups | `src/bitboard.rs:405` `magic_bishop_attacks`, `:414` `magic_rook_attacks` |
| PEXT tables built | `src/bitboard.rs:697` `fn init_pext` |
| Sliders, as called | `src/bitboard.rs:732` `bishop_attacks`, `:750` `rook_attacks` |
| On ARM, without magic tables | `src/bitboard.rs:429` `mod aarch64_hq` |
| A SIMD variant of the sliders | `src/simd_attacks.rs:482` `bishop_attacks`, `:489` `rook_attacks` |

No file of its own: step tables, magics, and PEXT are all in `bitboard.rs`.

## movegen.rs: move generation

| What | Where |
|---|---|
| Legal moves | `src/movegen.rs:35` `generate_legal_moves` |
| Captures | `src/movegen.rs:64` `generate_captures` |
| Quiet moves | `src/movegen.rs:269` `generate_quiets` |
| The generator | `src/movegen.rs:496` `generate_moves` |
| Perft | `src/perft.rs:14` `fn perft` |

## tablebase.rs: Syzygy

| What | Where |
|---|---|
| Loading | `src/tb.rs:218` `fn init` |
| The WDL probe | `src/tb.rs:332` `probe_wdl` |
| The root, by DTZ or WDL | `src/tb.rs:415` `probe_root_dtz`, `:450` `probe_root_wdl` |
| The prober, Pyrrhic, in C | `src/pyrrhic/tbprobe.c`, `src/pyrrhic/tbchess.c` |

Gaia also probes Nalimov tables (`src/nalimov.rs`), DTM tables (`src/dtm.rs`), and Lichess's online
tablebase (`src/online_tb.rs`).

## tt.rs: the transposition table

| What | Where |
|---|---|
| Entry | `src/tt.rs:45` `struct TTEntry` |
| Cluster | `src/tt.rs:121` `struct Cluster` |
| Probe result | `src/tt.rs:160` `struct TTHit` |
| The table | `src/tt.rs:184` `struct TT` |
| Resize and clear | `src/tt.rs:219` `resize`, `:249` `clear` |
| Probe and store | `src/tt.rs:315` `probe`, `:362` `store` |
| Mate scores to and from the table | `src/tt.rs:726` `score_to_tt`, `:757` `score_from_tt` |

## search.rs: the search

| What | Where |
|---|---|
| Iterative deepening, from the root | `src/search.rs:1094` `fn search` |
| Aspiration windows | the loop inside `search`, `src/search.rs:1256` |
| Alpha-beta | `src/search.rs:1659` `fn alpha_beta` |
| Quiescence | `src/search.rs:4353` `fn quiescence` |
| Correction history prefetched | `src/search.rs:138` `prefetch_corrections` |
| Tunable parameters | `src/tune.rs:184` the `tunable!` block, `:896` `set_param` |
| The reduction table | `src/lmr_factorized.rs` |

The correction history's tables are in `history.rs`; the tunable parameters have a file of their
own.

## movepick.rs: move ordering

| What | Where |
|---|---|
| Stages | `src/movepick.rs:204` `enum Stage` |
| The picker | `src/movepick.rs:225` `struct MovePicker` |
| The next move | `src/movepick.rs:388` `fn next` |
| Quiet moves generated and scored | `src/movepick.rs:706` `generate_quiets` |
| The best one picked | `src/movepick.rs:872` `pick_best` |

## history.rs: histories

| What | Where |
|---|---|
| Quiet history | `src/history.rs:80` `ButterflyHistory` |
| Pawn history | `src/history.rs:167` `PawnHistory` |
| Capture history | `src/history.rs:332` `CaptureHistory` |
| Continuation history | `src/history.rs:423` `ContinuationHistory` |
| Correction history | `src/history.rs:585` `enum CorrKind`, `:627` `SharedCorrectionHistory`, `:746` `ContCorrectionHistory` |
| Continuation history updated | `src/search.rs:432` `update_continuation_histories` |

## thread.rs: threads

| What | Where |
|---|---|
| A thread's state, the shared state | `src/threads.rs:517` `ThreadData`, `:429` `SharedState` |
| The pool | `src/threads.rs:1270` `struct ThreadPool` |
| A search started | `src/threads.rs:1569` `start_search` |
| Stop flags | `src/threads.rs:118` `should_stop`, `:1029` `ThreadData::should_stop` |
| The best thread | `src/threads.rs:1933` `select_best_thread` |
| Worker threads | `src/workers.rs:237` `run` |
| NUMA | `src/numa.rs` |

## time.rs: time management

| What | Where |
|---|---|
| The manager | `src/timeman.rs:335` `struct TimeManager`, `:353` `new` |
| The optimum time | `src/timeman.rs:474` `optimum_ms` |
| The soft and hard stops | `src/timeman.rs:480` `should_stop_soft`, `:486` `should_stop_hard` |
| The clock | `src/time.rs:63` `elapsed` |

## network.rs: the evaluation

| What | Where |
|---|---|
| The network, the evaluation | `src/nnue/mod.rs:175` `struct Network`, `:329` `evaluate`, `:606` `forward` |
| Inputs | `src/nnue/features.rs:74` `feature_index`; `threats.rs`, `pawn_pairs.rs`, `move_threats.rs` beside it |
| The accumulator | `src/nnue/accumulator.rs:280` `struct Accumulator`, `:361` `refresh` |
| Inference | `src/nnue/kernels.rs`, `src/nnue/forward.rs` |
| SIMD | `src/nnue/simd/` (AVX2, AVX-512, VNNI, NEON, WebAssembly, scalar) |
| Loading | `src/nnue/network.rs:819`, `:841` `load_internal`, `:915` `load_from_file`, `:969` `load_from_bytes` |
| The file's magic number | `src/nnue/integrity.rs:40` `MAGIC` |
| The evaluation as the search calls it | `src/eval.rs:386` `evaluate` |

## Outside the twelve modules

- Front ends: `gui/`, `studio/`, `play/`, `console.rs`, `sound/`, `web/` (the engine and a GUI in
  WebAssembly).
- Engine extras: `book/` (an opening book), `skill.rs`, `wdl.rs`.
- Data and tools: `datagen.rs`, `relabel.rs`, `dump.rs`, `bench.rs`, `bench_stats.rs`, `tree.rs`.
- Statistics: `stats.rs`, `ttstat.rs`, `qsstat.rs`, `mostat.rs`.
- Memory and processor: `largemem.rs`, `shm.rs`, `cpu.rs`, `cpuload.rs`.
