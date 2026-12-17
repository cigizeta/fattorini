# Full threats: design

**Superseded (2026-12-17): Stockfish's threat set replaced this line of work, see stockfish-threats.md.**

Status: designed (the developer, 2026-11-30); plan in full-threats-implementation.md. Follows
threat-defence.md, whose attempt is stopped for this one.

## Why

Defence's attempt (threat-defence.md) led the champion's test loss by only about 0.00045 from round
140 to round 165, steady, the count network (same state rows and unit) within 0.0001 of the
champion: the gain is defence's, and smaller than hoped. No bug was found by reading the plumbing
(the rows' loop, both layouts' offsets, the trainer's bases, the transform bound, the rounds 22%
slower). Two readings remain: our untyped rows are too simplified, or something else is wrong.

An untyped row, (attacker square, target square), adds the same vector to the accumulator whatever
the two pieces are: a pawn defending a knight and a king defending a queen are one row. The
geometry tells some attacker types (a knight's jump), never the target's. The conjunction with the
piece types is left to the clipped, squared lanes after the sum, a weak way to learn it. Stockfish,
Reckless and Gaia type their threat inputs, so the conjunction is the input.

The test (the developer, 2026-11-30): typed threats in full, a new attempt, its test loss round by
round against defence's and the champion's. Loss first; speed and duels after, if loss justifies it.

## The inputs

Each perspective sees **every attack on the board by a piece on another piece**, both colours'
attackers, both colours' targets (the developer, 2026-11-30: both colours, Stockfish's way). One
row per (attacker colour, attacker type, attacker square, target colour, target type, target
square), colours relative to the perspective, both squares oriented for it and mirrored with its
king, as halfk's. This replaces the untyped threat rows and the defence rows: a network of this
kind has neither.

- **Attack rules unchanged:** a slider stops at the first piece of either colour, no x-rays, pins
  ignored, the king attacks as any piece, en passant not an attack, attacks on kings included.
- **Dense index:** only pairs an attack can reach on an empty board. Per attacker colour: knight
  336, bishop 560, rook 896, queen 1,456, king 420, pawn 98 (from every square, one direction):
  3,766 pairs. Times 12 target identities, times 2 attacker colours: **90,384 rows.** The opponent's
  pawns attack downward once oriented, so the pawn table is per attacker colour; the others are
  symmetric. Mirroring flips files, which every attack geometry survives.
- **Row index:** `full_threat_row + 12 * (3,766 * a + offset[a][type][from] +
  popcount(empty_attacks[a][type][from] & below(to))) + 6 * t + target_type`, `a` and `t` the
  attacker's and target's colours (0 own, 1 opponent). Two tables of 2 x 6 x 64, built once.
- **Active rows:** about 21 a perspective (threats 1.8 and defences 8.8 a side, measured on trial
  37's positions, for both colours), twice the defence network's.

## The row layout (8 king buckets only)

Engine: piece rows (5,632), the 4,096 untyped threat rows (kept in the transform so every layout
offset stays where it is; never active, exported as zeros), the 12 state rows, then the 90,384 full
threat rows from `rows_with_state()`: **100,124 rows.** Past `u16`: **row indices become `u32`
throughout** engine and trainer (the developer, 2026-11-30), a mechanical change.

**Only 8 king buckets are built** (the developer, 2026-11-30): the kind's tags reserve all three
layouts for the tag table's shape, the other two refused with a clear message.

The transform is about 100 MB at 512 lanes (`i16`), against the champion's 10 MB. Fine for an
experiment; a release of this kind would need it weighed.

## The factor (training only)

A typed row is about 12 times rarer than an untyped one, so it would learn slowly early on and the
first rounds would mix typing's value with its slower start (the developer, 2026-11-30: factor).
Each typed row trains as its own weights plus a shared factor row keyed by **(attacker colour,
target colour, attacker square, target square)**, 4 x 4,096 = 16,384 factor rows, folded into the
typed rows at export as halfk's piece factor is. The four factor blocks are exactly today's untyped
threats (own on opponent), defences (own on own), and their opponent twins, so the network starts
with at least defence's information.

Trainer rows: `training_rows_with_state()` (10,444), the 90,384 typed rows, then the 16,384 factor
rows: 117,212. The halfk piece factor stays as today.

## The network trained

Defence's in everything but the inputs: screlu-hidden-512, 8 king buckets, the state rows,
`unit: elo`, the budget schedule. Kind `halfk_full_threats_screlu_hidden`, config
`lc0-halfk-full-threats-screlu-hidden-512-8-budget`.

## How it is judged

- **Test loss by round** against defence's (to its round 165), the champion's and the count
  network's. Stated before the run: if typing is what was missing, the lead over the champion should
  pass defence's clearly and keep growing, at least 0.0002 more than defence's by round 80. A curve
  on defence's, or under it, says typing is not the answer and something else is going on.
- **Then, only if loss justifies it:** the overflow count (`--threat-overflow`, folded weights and
  twice the rows make it likelier than for defence), the speed bench, and the duels (depth 9 first:
  about 21 rows a side will cost more on the clock than defence's 9).

## Decided (the developer, 2026-11-30)

- Both colours' attackers in each perspective; the factor; 8 king buckets only; `u32` rows.
- The defence attempt is stopped by the developer once this one is ready to start.
