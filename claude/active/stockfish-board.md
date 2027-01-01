# The board rewritten on Stockfish's layout, behind a sealed interface

**Status:** step 4 of parallel-fattorini.md since 2027-01-01, after its list of the data each search
feature needs. Proposed 2026-12-16 (the developer). The developer writes the code line by line; Claude
explains, reviews and checks. After 2027.1.0, all of it (the developer, 2026-12-16): the release
is done but for the book (release-2027-1-0.md). Its own branch. Written in Rust from the first
attempt, plain structs and functions, with no prototype in another language (the developer,
2026-12-16); the book's snippets move to Rust in the same version (docs-editing.md).

## The goal

More nodes per second. The developer accepts a weaker network and a weaker search, not a slower
engine: with a smaller network, speed is what Fattorini has to give. The board is the first place
rewritten, on Stockfish's layout (`sf_19`), with `Board` a black box: public methods, private
fields, so that its layout can change again without touching a caller.

Every step below is kept only if it is faster, measured; a step that measures as noise is kept only
if a later step needs it.

## Where it stands

`Board` (`crates/fattorini/src/board/mod.rs`) keeps 12 bitboards, one for each piece of each color,
and the mailbox. Nothing else is stored: `occupancy(color)` ORs six bitboards on every call,
`all_occupancy()` twelve. Every change goes through `place_piece` and `remove_piece`
(`board/make_move.rs`); the bitboards are built directly only by `from_fen` (`board/fen.rs`) and
`from_placement` (`board/mod.rs`).

The fields are already private, and `Bitboard` wraps its `u64` privately. The interface leaks in
one place: `pieces()` returns the raw array of twelve, indexed by `piece as usize`, and its one
caller, the threat walk's `Scratch` (`features.rs`), keeps its own copy of the twelve and ORs both
colors of a type when it needs the type (`features.rs`, the `by_type` closure).

What to expect, from TODO.md's profile (samply, 2026-12-04): the accumulator update is 50% of the
search, the evaluation 23%, the move picker 5.1%. Board code does not stand out on its own. The
threat walk's `push_changes` (12%) does, spread over `Bitboard::next`, `bitor`, `piece_type`,
`attackers_to` and `piece_on`: there, types across both colors and stored occupancy are what
Stockfish's layout gives for free. The gain is likely a few percent, not a large one. Stockfish was
1.42x our nodes per second on 2026-12-15 (TODO.md), and most of that gap is not the board.

## The target layout (Stockfish `sf_19`, `src/position.h`)

- `by_type: [Bitboard; 6]`: each piece type, both colors together.
- `by_color: [Bitboard; 2]`: the pieces of each side.
- `occupied: Bitboard`: every piece (Stockfish's `byTypeBB[ALL_PIECES]`).
- `mailbox: [Option<Piece>; 64]`, unchanged.

Nine bitboards. Putting a piece ORs its square into its type, its color and `occupied`; removing
XORs it out of the same three. Stockfish moves a piece with one XOR of `from | to` on each of the
three (`move_piece`), instead of a removal and a placement.

## The interface

The methods callers use today keep their signatures, their bodies rewritten:

| Method | Today | On the target layout |
|---|---|---|
| `bitboard(piece)` | one load | `by_type[t] & by_color[c]` |
| `occupancy(color)` | six ORs | one load |
| `all_occupancy()` | twelve ORs | one load |
| `piece_at(square)` | the mailbox | unchanged |

New methods, added only where a caller gains from them:

- `by_type(piece_type)`: a type across both colors, one load (the threat walk, SEE's attackers).
- `pieces_of(color, piece_type)` if `bitboard(piece)` reads awkwardly at call sites.

`pieces()` goes: it is the leak. `Scratch` either reads the board through its methods or is given
`by_type` and `by_color` and keeps those, whichever measures faster.

## Steps

Each step one commit, each with perft, the tests, and the bench below.

0. **Baseline.** The bench's nodes per second, three runs, and a fresh samply profile of the same
   bench, on an idle machine. The profile says where `occupancy`, `all_occupancy` and `bitboard`
   stand before anything changes.
1. **Seal the interface.** `pieces()` removed; `Scratch` gets what it needs through methods. No
   layout change. Expected to measure as noise; kept because every later step needs it.
2. **Stored unions on the twelve.** `by_color` and `occupied` added beside the twelve,
   `occupancy` and `all_occupancy` read them. Small and safe: about forty lines, no caller touched.
   It shows how much of the target's gain comes from the unions alone.
3. **The target layout.** The twelve replaced by `by_type`; `bitboard(piece)` becomes the
   intersection. The step that decides between 12 and Stockfish's split: kept only if faster than
   step 2.
4. **Callers that gain.** One at a time, each measured: the threat walk's `by_type` closure,
   SEE's attackers of both colors (`movegen/see.rs`), the sliders' bishops-or-queens and
   rooks-or-queens unions.
5. **One XOR a move.** `make_move` and `unmake_move` move a piece with `move_piece`, Stockfish's
   `from | to`, instead of `remove_piece` then `place_piece`.

If step 3 loses to step 2, the plan stops at step 2 with its own callers' gains, and the twelve
stay.

## Checks

- **Perft:** the whole suite after every step, counts unchanged.
- **The same tree:** the bench's node count unchanged after every step. A board rewrite changes no
  move, no evaluation, no hash: a different count is a bug.
- **Consistency:** a `debug_assert!` after `place_piece` and `remove_piece` (and `move_piece`) that
  the stored sets equal the sets computed from scratch, in tests and debug builds only.
- **`cargo test`:** the board's own tests, and the Zobrist keys, which hash pieces and squares, not
  bitboards, and so must not change.

## Measuring

The bench of TODO.md (`network_bench --search 12` on the release's network), on one idle machine,
plugged in, both sides of a comparison on the same machine, three runs each. Kept only if faster.

## Rules

- **License:** Stockfish is GPLv3, which may be combined with Fattorini's AGPLv3. Code taken from it,
  or closely following it, cites the engine and the tag in a comment (`Stockfish sf_19`).
- **No reference to this document from the code:** the why goes into the comments themselves.

## Open questions

- **`Scratch`:** does the threat walk keep its own copy of the bitboards, or read the board's?
  Decided at step 1 by measurement.
- **`bitboard(piece)` in hot paths:** `search.rs` and `see.rs` call it often. At step 3 the profile
  says whether the extra AND shows.
