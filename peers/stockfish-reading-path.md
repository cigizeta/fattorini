# Reading Stockfish

- **Repository:** https://github.com/official-stockfish/Stockfish
- **Tag:** `sf_19`
- **Where things are:** `stockfish-module-map.md`, beside this file.

Fattorini's planned layout places code where Stockfish places it, so Stockfish is read first, before
Tony, Reckless and Gaia, which then serve as comparisons. Fattorini is rewritten in place, one module
a step: each module is studied here, then rewritten, and the engine plays after every step. The
order is UCI first, then bottom-up, and this path follows it, one sitting at a time, each a few
hundred lines. Paths are under `src/`; line numbers hold at the tag. A range is where to start and
roughly where to stop, not an exact cut.

## Sitting 0: UCI (uci.rs)

`main.cpp` (61 lines), then `uci.cpp:94-500`: `UCIEngine::loop`, `go`, `position`; `engine.cpp` and
`ucioption.cpp` as they are called.

Look for: how a command reaches the engine object, how `go`'s limits are parsed, how `position`
builds the position and plays the moves, how options are declared. Everything else in Stockfish is
called from here: the map in code form. Fattorini's `uci.rs` is rewritten first, on today's engine
below it.

## Sitting 1: types and bitboards (attacks.rs, board.rs)

`types.h` (498 lines), skimming; `bitboard.h` (285 lines).

Look for: `Square`, `Piece`, `Move` and its 16 bits, `Value`; the bitboard helpers, shifts, and
`pawn_attacks_bb`, the attacks of a whole set of pawns at once.

## Sitting 2: attacks (attacks.rs)

`attacks.h` (354 lines), then `attacks.cpp` (198 lines).

Look for: the magic tables and how `init` (`attacks.cpp:164`) fills them; `sliding_attack`
(`attacks.h:197`), the slow method that fills them; the `attacks_bb` lookups (`attacks.h:277` on).
Compare with Fattorini's PEXT tables built at compile time.

## Sitting 3: the position (board.rs)

`position.h` (447 lines), then `position.cpp:120-540`: `Position::init` (Zobrist keys, cuckoo
tables), `Position::set` (FEN).

Look for: `byTypeBB`, `byColorBB`, the mailbox `board[]`, `StateInfo` and what it keeps per ply;
which unions are stored and which computed (the question stockfish-board.md asks).

## Sitting 4: make and unmake (board.rs)

`position.cpp:817-1130`: `Position::do_move`, `Position::undo_move`.

Look for: what `StateInfo` copies and what it recomputes; the key updated incrementally; the
`DirtyPiece` and `DirtyThreats` records handed to the network's accumulator.

## Sitting 5: questions about a position (board.rs)

`position.cpp:643-816`: `attackers_to`, `legal`, `pseudo_legal`; then `position.cpp:1389-1600`:
`see_ge`, `is_draw`, `is_repetition`, `upcoming_repetition`.

Look for: the pins and checkers `legal` reads from `StateInfo`, computed once a position; how
`pseudo_legal` checks a move from the transposition table; SEE's swap loop; the cuckoo lookup.

## Sitting 6: move generation (movegen.rs)

`movegen.cpp` (291 lines), then `perft.h` (71 lines).

Look for: `generate<CAPTURES>`, `QUIETS`, `EVASIONS`, `NON_EVASIONS`, and `LEGAL`, which filters
with `legal`; the pawn moves of all pawns at once; the evasions, generated only when in check.

## Sitting 7: the transposition table (tt.rs)

`tt.h` (125 lines), then `tt.cpp` (298 lines).

Look for: the entry's 10 bytes and the cluster of 3; `probe`, `TTWriter::write` (`tt.cpp:150`),
the replacement rule, the generation; `resize` and `clear` across threads.

## Sitting 8: tablebases (tablebase.rs)

`syzygy/tbprobe.cpp:1521-1968`: `Tablebases::init`, `probe_wdl`, `probe_dtz`, `root_probe`. The file's
first 1,500 lines decode the tables' format: read them only if the format matters.

Look for: what the search asks of the tables, and how the root moves are filtered.

## Sitting 9: histories (history.rs)

`history.h` (261 lines).

Look for: every table (butterfly, capture, continuation, pawn, low-ply, correction), its index, and
the gravity of its bonus.

## Sitting 10: the move picker (movepick.rs)

`movepick.h` (78 lines), then `movepick.cpp` (383 lines).

Look for: the stages, the scoring of captures and of quiet moves from the histories, the bad
captures kept for the end, the partial sort.

## Sitting 11: the search, iterative deepening (search.rs)

`search.h` (439 lines), skimming; `search.cpp:191-720`: `start_searching`, `iterative_deepening`,
and what follows it.

Look for: the aspiration windows, the stop decision with the time manager, the root moves and
MultiPV.

## Sitting 12: the search, before the move loop (search.rs)

`search.cpp:721-1117`, steps 1 to 13.

Look for: the transposition table lookup and its cutoff; the static evaluation and its correction
(`correction_value`, `search.cpp:85`); the tablebase probe; razoring, futility pruning, the null
move, internal iterative reductions, ProbCut.

## Sitting 13: the search, the move loop (search.rs)

`search.cpp:1118-1430`, steps 14 to 21.

Look for: the shallow-depth pruning; singular extensions; the late move reductions and what adjusts
them; the full-depth and PV re-searches.

## Sitting 14: the search, after the move loop (search.rs)

`search.cpp:1430-1652`, steps 22 to 24; then `update_correction_history` (`search.cpp:109`).

Look for: the new best move, the history updates on a cutoff, mate and stalemate, the store into
the table.

## Sitting 15: quiescence (search.rs)

`search.cpp:1653-1900`.

Look for: the stand pat, which moves it searches, the pruning, the store.

## Sitting 16: time (time.rs)

`timeman.cpp` (144 lines).

Look for: `TimeManagement::init` (`timeman.cpp:46`), the optimum and maximum times, and how
iterative deepening uses them to stop.

## Sitting 17: threads (thread.rs)

`thread.cpp` (464 lines).

Look for: the pool, how workers start and wait, how the best thread's move is chosen.

## Sitting 18: the network's shape (network.rs)

`evaluate.cpp` (105 lines), `nnue/nnue_architecture.h` (174 lines), `nnue/network.cpp` (367 lines).

Look for: the architecture, written in Fattorini's notation `(N +> H) * 2 -> ...`; how the search's
evaluation calls the network; loading.

## Sitting 19: the network's inputs (network.rs)

`nnue/features/half_ka_v2_hm.cpp` (106 lines), `nnue/features/full_threats.cpp` (324 lines).

Look for: the king-relative piece inputs and their buckets; the threat inputs Fattorini follows
(stockfish-threats.md).

## Sitting 20: the accumulator (network.rs)

`nnue/nnue_feature_transformer.h` (440 lines), then `nnue/nnue_accumulator.cpp` (953 lines), in two
parts if needed.

Look for: the incremental update from `DirtyPiece` and `DirtyThreats`, the refresh cache, the double
update, the SIMD.
