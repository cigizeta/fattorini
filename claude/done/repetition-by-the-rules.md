# Repetitions by the rules (2026-12-17)

Two faults let the arena decide a repetition other than the rules of chess would. Found while
drafting the book's chapter on Zobrist hashing.

## The faults

1. **The arena trusts the hash alone.** `crates/arena/src/game.rs` declares threefold repetition
   when three entries of `ancestor_hashes` equal the board's hash, and `self_play.rs` declares its
   deliberate twofold one the same way. A collision would record a draw the game never reached. A
   search survives a false repetition (it only misjudges a line); a program that ends games by the
   rules cannot.
2. **The board records an en passant square nothing can use.** `Board::make_move` sets
   `en_passant_square` after every double push, and `Board::from_fen` keeps whatever the FEN says;
   `zobrist.rs` hashes it either way (its `EN_PASSANT` doc comment accepts that "it can only ever
   cause a missed repetition"). Two positions the rules count as the same then get different
   hashes, so the arena misses a real threefold and plays on, and the search misses repetitions
   too.

## The rule (the developer, 2026-12-17)

A position has an en passant square only when a legal en passant capture can be made on it: a pawn
of the side to move attacks the square, and the capture does not leave its own king in check. A
pinned pawn does not count, nor a capture that uncovers the king along the rank. This is the rules'
own sense of "the same position" (FIDE Article 9.2), and the one the book now uses
(`docs-editing.md`).

## Fix 2: the en passant square

**Board.** A new `Board` method decides whether a legal en passant capture exists on a target
square for the side to move: the side's pawns that attack the target, each capture tried with
`make_move`, `is_in_check`, and `unmake_move` (the capture is not a double push, so the call does
not recurse further). Called:

- in `make_move`, after a `DoublePawnPush`, once the side to move has swapped: the square is set
  and hashed only if the method says yes;
- in `from_fen` (and `from_placement`), before the hash is computed: an en passant field no legal
  capture can use is dropped, as Stockfish `sf_19` does (`position.cpp`, `Position::set`).

`unmake_move` and the null move need no change: they restore whatever square was saved.

**Cost.** The test runs only after a double push with an enemy pawn beside the pushed pawn, a rare
event; a bench before and after confirms the speed is unchanged within noise.

**Zobrist.** Nothing changes in `zobrist.rs` but the `EN_PASSANT` doc comment, which now states the
rule instead of accepting the miss.

**Consumers of `en_passant_square()`**, each checked:

- `movegen/pawn.rs`: generates en passant captures from the square. Unchanged; it simply finds
  none to filter out any more.
- `fen.rs` `to_fen`: prints `-` where it used to print a dead square. FENs the engine writes
  (PGN headers, logs) change accordingly; any test comparing such a FEN is updated.
- `tablebase.rs`: passes the square to the probe. Unchanged; a dead square never mattered to it.
- `polyglot.rs`: Polyglot's own rule counts a pawn beside the pushed pawn even if pinned. With the
  new board, a pinned-only capture leaves no square, so the Polyglot key differs from the standard
  in that rare case. Accepted (decision 1).
- `features.rs`, `network/rows.rs`, `network/accumulator.rs`: the network's en passant rows. Their
  input changes: a dead square no longer activates a row. Accepted (decision 2).
- `smithy/src/lc0/record.rs`: writes a FEN from Lc0's record; independent of `Board`, unchanged.

**Tests.** `make_move.rs` tests that expect `Some(E3)` after e2e4 from the start position now
expect `None`, and new tests cover: a capturable double push (square set), a pawn beside but pinned
(square dropped), the rank pin (both pawns on the king's rank, square dropped), a FEN with a dead
square (dropped on read), and a repetition through a double push now found by the search's
`is_repetition`. Perft counts do not change, since move generation already found no capture on a
dead square; the perft suite confirms it.

## Fix 1: the arena confirms a repetition

The hash finds candidates; a comparison of the positions decides. Beside `ancestor_hashes`, the
arena keeps the positions themselves, `ancestor_positions`, one entry a ply: the placement, the
side to move, the castling rights, and the en passant square, without the clocks. A `Board` method
(`same_position`) compares two boards on exactly those facts.

When the hash count reaches 3 (2 in self-play), the arena counts again, this time the earlier
positions equal to the board by `same_position`, and declares the repetition only if that count
also reaches the threshold. A collision then costs one comparison and nothing else. The check runs
at most once a ply and only on a hash match, so its cost does not show.

`ancestor_hashes` stays as it is: the search's `MoveRequest` takes it, and the search keeps
trusting the hash, as a search may.

**Tests.** A game whose moves repeat a position three times still ends a draw; a forged pair of
equal hashes with different positions (a test-only constructor, or `same_position` tested directly)
does not end the game.

## Decisions (the developer, 2026-12-17)

1. **Polyglot keys with a pinned capturer:** accepted as they are. The Polyglot code is to be
   removed, so `polyglot.rs` gets no change and no doc comment for this.
2. **The network's en passant rows:** fixed in the code, with no match and no retraining. The
   completed training saw dead squares fire their row; after the fix they do not, and the
   developer accepts that the trained networks are slightly off there, which should not change
   their substance. New training data follows the new rule from the start.
3. **Bench reference:** the new node count becomes the reference, recorded in the same commit as
   the fix, after a speed check (nodes per second, same machine, idle) confirms the en passant
   test costs nothing visible.

## Order

1. Fix 2 in the board, with its tests; perft and the test suite pass.
2. Fix 1 in the arena, with its tests.
3. Bench speed check, and the new reference count.
4. This document to `done/`.
