# Stockfish's threat inputs, the design

**Status: started 2026-12-04** (the developer: "let us follow Stockfish on the 59,808 rows count",
first of three: rows, then lazy updates, then Reckless's two accumulators against Stockfish's
carry-over). Both questions decided ("Decided", at the end); the plan next, after Stockfish's index
is read.

## Why

The `i8` profile (samply, 2026-12-04, i8-threat-rows-implementation.md) leaves the apply step about
31% of a halfk search, half of it waiting on threat rows' loads, and the threat enumeration about
10%. Both scale with the threat rows an update changes, about 15 to 18 a perspective, against 2 or
3 piece rows. Our threats count every attack (full-threats.md); Stockfish, Gaia and Reckless drop
classes that change often (read 2026-12-04, TODO.md):

| | rows | king attacker | king target | pawn attacks | same-type pairs |
|---|---|---|---|---|---|
| ours | 90,384 | yes | yes | every type | both directions |
| Stockfish, Gaia | 59,808 | no | no | knights and rooks | one direction |
| Reckless | 66,864 | yes | no | pawns, knights, rooks | one direction |

**Expected:** fewer rows an update and a cheaper enumeration. A king move changes no attack of the
king's own, only the sliders it uncovers or blocks; a pawn move changes far fewer pawn attacks. The
size of the saving is measured, not assumed (below). Whether the evaluation loses anything is
training's and a duel's to say: this is a new network.

## The inputs

Stockfish's `FullThreats` set, exactly (`src/nnue/features/full_threats.cpp` and `.h`, master,
read 2026-12-04, its `map` table): an attack of piece A on piece B is a row when B's type is among
A's targets:

| attacker | targets |
|---|---|
| pawn | knight, rook |
| knight, queen | pawn, knight, bishop, rook, queen |
| bishop, rook | pawn, knight, bishop, rook |
| king | none |

No attack on a king. **Same type, one direction** (`semi_excluded`, any two pieces of one type but
two pawns of one colour, which the table already drops): kept only when the oriented `from` is
above `to`; the reverse attack is the same pair's, as attacks of one type are symmetric.

Stockfish's pawn-on-pawn relations live in a separate feature set (`PP_3Wide`; Gaia's 4,560
"pawn pairs"), **not taken here**: our piece rows already see every pawn, and the 59,808 are the
decision.

The rest as today (full-threats.md): colours relative to the perspective, both squares oriented
and mirrored with its king, sliders stopped at the first piece, no x-rays, no pins, en passant not
an attack, attacks on one's own pieces included.

**The index** is Stockfish's own (`init_threat_luts`, `make_index`): `lut1[attacker][target][from <
to]`, the attacker's block (every attacker identity in turn, each `validTargets x` its type's square
pairs) plus the target's slot, `Dimensions` for an excluded pair; plus `lut2[attacker type][from][to]`,
the pair's rank among its type's empty-board attacks from `from` (pawns: upward attacks counted from
the second to the seventh rank, a lower target read on the downward table). Both colours of a piece
swapped for Black's perspective, squares oriented by the king (`OrientTBL[ksq] ^ 56 * perspective`).
Built at compile time as ours are, and checked by tests: 59,808 rows, of which 53,312 are reachable, and each excluded pair
`>= Dimensions`. (Found 2026-12-04 by the tests: Stockfish's index reserves both directions of a
same-type pair and uses only `from > to`, so 6,496 rows are never active; their weights stay at
their initial values, cost memory only, never an evaluation.)

**The training factor** keeps its shape, (attacker colour, target colour, from, to), 16,384 rows:
the kings' pairs simply never active.

## The engine

- `full_threats::row_of` returns `Option`: `None` for an excluded attack. Every row goes through it,
  as today, so a refresh and an update cannot disagree.
- **The enumeration skips what is excluded before it is found**, not after, as Stockfish's
  `append_active_indices`: kings never enumerated as attackers or as targets; each attacker's attacks
  masked to its target types (a pawn's to knights and rooks, a bishop's and a rook's without queens). In a move's changes
  (`push_changes`), a king put or removed contributes only the sliders it uncovers or blocks. This is
  where the enumeration's 10% shrinks, more than in the rows' filtering.
- The same-type rule filters at `row_of`.
- The kind replaces today's full threats outright: one implementation, no flag, as the network
  simplification has it. A `.nnue` of the old set no longer loads (its row count differs; the file
  header refuses it).

## The trainer

The trainer reads its rows through the engine's `rows.rs`, so it follows unchanged; its table
shrinks by 30,576 rows (about 30 MiB of `f32` at 512 lanes, and the optimizer's two moments as
much again). The `i8` bounds (`THREAT_BOUND`) unchanged.

## Measured by

1. **Before any training, on the bounded round 8 network's positions:** node-stats' rows an updated
   perspective, old set against new (a random network of each set, the rows depend on the moves
   only), and the threat rows' share of a refresh.
2. **Speed:** `network_bench --search 12` on a random network of each set; then on the new attempt's
   first exported round, against `halfk-v1-bounded-r8.nnue` (not exact: different networks, so
   nodes a second with different trees, three runs a side).
3. **Strength:** the new attempt's test loss against the bounded run's at the same rounds, then the
   arena.

## Decided (the developer, 2026-12-04)

1. **The running attempt** (halfk v1, 90,384 rows, bounded) is purged, as on 2026-12-04 before it:
   the loss comparison is against the notes' readings of the unbounded run.
2. **psq v1 switches to the same set:** both v1 networks wait for this change.
