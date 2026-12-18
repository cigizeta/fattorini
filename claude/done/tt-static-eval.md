# The static evaluation in the transposition table (3d's option D)

**Status:** done 2026-12-03, exact and 2% faster on a real network (the run log). Decided 2026-12-03 (the developer: "keep our current design. Use our free bits to store
the static evaluation, and maintain the power of two property"); written the same day, not yet
compiled.

## Why

A table hit that does not end the node still needs the node's static evaluation (reverse futility,
razoring, null move, futility, improving), and today the network computes it again although the
position was evaluated when the entry was stored. Stockfish stores it (`TTEntry::eval16`). 10.7% of
evaluations were of a position the table held (2026-10-07, an older network), so the gain is at most
that share of an evaluation, about 20 ns a node on halfk v1: small, and larger with lazy updates
(option B), which would skip the push under the hit too.

## The format

The entry stays two 64-bit words, 16 bytes: the table's size and its power-of-two mask unchanged.
The data word used 49 bits (`generation(8) | bound(2) | depth(8) | score(16) | move(15)`); the
evaluation takes 15 of the 15 free bits, at bit 49:

- **The field is `eval + 16384`**, so `-16383..=16383` maps to `1..=32767`, and **0 means no
  evaluation**: a cleared slot (all zero) reads as none with no special case.
- **The range:** the network's evaluation is clamped to `CEILING_PAWNS`, 128 pawns, 12,800 cp, inside
  it. An evaluation outside it (PeSTO's, in an absurd position, if ever) is stored as none, never
  clamped: a clamped value would differ from the evaluation and change the tree.
- **What is stored is the raw evaluation**, before the correction history, which changes during the
  search and is added after reading, as for a computed evaluation.
- One atomic word, as now: a reader sees the evaluation with the rest of its entry, never torn from
  it.

## The search

- **`alpha_beta`:** `raw_eval` is the hit's evaluation when it has one, else `evaluate`; stored with
  the node's entry (none in check, none where it was not computed, as at the root above futility's
  depth).
- **`quiescence_from`:** today handed the corrected evaluation; now handed the raw and the corrected
  together, since the null-move search between the parent's evaluation and the leaf may have moved
  the correction history, so recomputing the correction inside would not be exact. Its stand pat:
  handed, else the hit's, else `evaluate`, then corrected. Stored with its entry (none in check).
- **The tablebase stores:** none.
- **No new stores:** an evaluation is stored only where an entry is stored today, so the replacement
  decisions, and the tree, stay as they are.

## The oracle

The stored evaluation is the evaluation of the same position (the full 64-bit key, and the hash
covers castling and en passant, which the network reads), and an evaluation depends on the board
alone. So with one thread the tree is unchanged: **node counts and best moves equal before and
after**, on `bin/fattorini bench` (PeSTO) and `network_bench --search` (random v1 networks). Unit
tests: the field round-trips at both ends of the range and as none; out of range stores none; a
cleared slot reads none; store then probe returns the evaluation.

## Run log

**2026-12-03, the oracle on PeSTO** (the developer, `bin/fattorini bench`, the training machine
while it trained): 2,889,959 nodes with and without the change, so exact. Nodes a second 3,901,253
against 3,743,647, not a reading (the machine was busy, and PeSTO's evaluation is cheap). The
network's oracle and the speed: `network_bench --search` on an idle machine, still to run.

**2026-12-03, measured on halfk v1's round 40 network, kept** (`network_bench --search 10` on the
exported `.nnue`, the training machine idle, its run paused; B, lazy updates, already reverted, so
the branch is D alone). **Exact:** 2,738,598 nodes before and after. Before D (its parent,
b3efecb): 1,113,949, 1,130,516, 1,116,180, median 1,116,180. With D: 1,139,116, 1,144,519,
1,127,164, median 1,139,116; six earlier runs of the same build gave 1,133,727 to 1,168,843,
median about 1,138,000. **+2%**, inside the 2% to 3% expected, every run with D but one above
every run without. Under `node-stats`, evaluations with a table entry fell to 0.0%.

## Measured by

`network_bench --search` nodes a second, three runs a side, medians, on an idle machine (as 3d's
steps), and `node-stats`' share of evaluations at a table hit before and after (it should fall to
the hits without an evaluation).
