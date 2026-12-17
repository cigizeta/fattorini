# Typed threats' update, its CPU side made cheaper

**Superseded (2026-12-17): Stockfish's threat set replaced typed threats, see stockfish-threats.md.**

**Status:** proposed 2026-12-03. Decided the same day (the developer): option 1 first, counted
before anything cancels, its threshold decided on the count (typed-update-speed-implementation.md). Follows the graft's
readings (typed-threats-graft.md; the run log of typed-threats-engine-implementation.md).

## Where it stands

On the graft, which searches the champion's own tree, typed threats keep 71% of the champion's
speed at depth 16 (1.13M nodes/s against 1.59M, about 256 ns more a node). The graft's profile
(samply, depth 16, 1.03M nodes/s) splits its time roughly as:

- **Summing rows, about 25%:** `_mm256_add_epi16`, `_mm256_sub_epi16`, their loads and
  `update_i16_blocks`. About 12 typed rows a move a perspective (`node-stats`: 11.67 attacks made or
  broken a move), each 1 KB read from a 100 MB table, beside the 2 to 4 piece rows. The champion
  pays part of this too; how much waits for its profile, rerun on an idle machine.
- **Finding and mapping the changes, about 15%:** none of it is the champion's. `Vec` pushes and
  writes about 5%, `full_threats::row` 2.4%, `update_typed`'s closure 1.5%, `Scratch::of` 1.1%,
  `row_of`, `oriented_square`, `attacks_of`, the sliding lookups, `Piece::piece_type`, part of the
  bitboard iteration.

This document is about the second part, about 135 ns of the 256, which no change to the network
touches. The first part (an `i8` table, fewer rows) is a later decision, after the champion's
profile.

## The options, in the order proposed

Each one alone, then `bin/fattorini bench-network` on both files at depth 16 on an idle machine,
the node count unchanged (the graft's exactness kept as the check), its nodes/s against 1.13M.
Kept only if faster, as every speed change here.

### 1. Cancel the pairs within a move (also saves memory)

An attack broken and made again within one move appears twice, once each way, and both rows are
fetched and summed for nothing. It happens whenever a piece attacks both the square a piece leaves
and the square it reaches (a defender of both), and whenever a slider's ray is uncovered by the
removal and blocked again by the put (a piece moving along a line another slider watches). The
changes a move are few (about 12), so an O(n^2) pass over them, on the absolute
`(attacker, from, target, to)` before any row is computed, finds the pairs at about the cost of a
few dozen compares, against 2 KB of reads a perspective for each pair removed.

**First measured:** a `node-stats` count of the pairs cancelled, beside `typed_changes`. If under
about one a move, dropped before any speed run.

### 2. No `Vec`: fixed buffers, and no `ThreatChange` at all

Today the changes go into a `Vec<ThreatChange>`, then each perspective's rows into two `Vec<usize>`
beside its piece rows, all with capacity checks on every push. Instead:

- `push_move_changes` takes a sink, `impl FnMut(Piece, Square, Piece, Square, bool)`, inlined; the
  engine's sink writes each perspective's row straight into fixed arrays, `[[u32; 288]; 2]` added
  and removed (256 typed, `MAX_TYPED_CHANGES`, plus `MAX_CHANGED_ROWS` piece rows and margin),
  with a count each, on the stack.
- Option 1's cancellation then works on the rows of one perspective (equal rows cancel exactly as
  equal attacks do, since `row_of` is one to one within a perspective and mirror), or on a small
  fixed buffer of attacks before the sink: decided by which is simpler once 1 is measured.
- The tests keep collecting `ThreatChange`s, through a sink of their own: the multiset test of step
  6 is unchanged in substance.

### 3. The row from a table, once per square

`full_threats::row` today: three nested table lookups, a mask and a popcount for each change and
perspective, after `row_of` orients and mirrors both squares. Instead, a table of the pair index
`[attacker relative colour][type][from][to] -> u16`, 2 x 6 x 64 x 64 x 2 bytes = 96 KB, built once
(`OnceLock`, as `Tables`), most of it never read; the hot part, the pairs actually reached, is far
smaller. Measured against the popcount, which may well win: a lookup in a 96 KB table can miss L1,
the popcount never does. Kept only if faster.

Independently of the table: each square's orientation and mirror per perspective computed once per
attacker, not once per change and perspective, as `push_rows_from` already does for `from`.

### 4. `Scratch` without the copy

`Scratch::of` copies the twelve bitboards and the 64-square mailbox at every update (1.1%). The
mailbox can stay the parent's, read through the at most four squares the move changes (a small
overlay checked first); the bitboards and occupancy, 104 bytes, stay copied. The smallest gain of
the four, last.

## Not proposed

- **Lazy updates** (7.3% of updates never read): at most 7.3% of the update's cost, and the search
  would have to keep the move and the parent board per ply; not before the four above.
- **Line tables for the slider beyond the square:** the two attack lookups are about 1% together.
- **A different row layout:** fixed by the trainer and the `.nnue` (typed-threats-engine.md).

## Expected

If the 15% went entirely, about 135 ns a node: from 884 ns to about 750, 1.33M nodes/s, 84% of
the champion's. Options 2 to 4 cut part of it, a guess of half; option 1 may also cut part of the
25%, by how many pairs it finds.
