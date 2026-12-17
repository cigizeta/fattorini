# Typed threats in the engine: design

**Superseded (2026-12-17): Stockfish's threat set replaced typed threats, see stockfish-threats.md.**

Status: proposed 2026-12-02, for the developer to review; no plan yet. Follows full-threats.md (the
trainer side) and threat-table-bench.md (the cost model); typed-threats-roadmap.md's step 3. Written
while `lc0-halfk-full-threats-screlu-hidden-512-8-budget` attempt 1 trains, ahead of its verdict,
accepting the work is lost if typed threats are dropped (the developer, 2026-12-02).

## Why

The engine cannot load a typed-threats network: smithy refuses to export one
(`candidates.rs`, `FeatureSet::HalfKav2HmFull`). The network is

```
(100,124[~55] +> 512) * 2 -> 16 -> 32 -> 1
```

about 32 piece rows, up to 5 state rows and about 21 typed threat rows active a perspective. The
bench put summing the threat rows from scratch at about 519 ns an evaluation over the champion's,
past the 400 ns line: incremental threat deltas from the move are a prerequisite for playing on the
clock, not an option.

## Two stages

1. **Correct (stage A):** the engine loads, quantizes and evaluates the network, finding and summing
   its typed rows from scratch at every evaluation, as the champion does with its untyped ones today.
   Slow, but it plays: the agreement tests, the overflow count and **a depth-9 duel against the
   champion** (equal nodes, so speed does not matter) can run before any speed work. If the network
   is not better at equal nodes, stage B is not worth writing.
2. **Fast (stage B):** the typed rows in the accumulator, updated from the move. Exact against stage
   A to the bit, so its only test is equality and speed. Then nodes/s and the 10+0.1 duel.

**Decided (the developer, 2026-12-02): both stages written before any duel,** then depth 9 and
10+0.1 back to back. Stage A stays the reference stage B is tested against.

## The features: one function, so agreement by construction

The trainer and the engine already share `fattorini::features::full_threats::push_rows_from`
(smithy's `batch.rs` calls it through `halfk::expand_with_full_threats`). The engine calls the same
function with the engine layout's base (`Layout::full_threat_row`), mirrored with the perspective's
king, as `push_threat_rows` does for the untyped rows. No second implementation exists to drift.

The agreement tests are those of every network:

- **Float:** on test records, the engine's `PsqNetwork::evaluate_pawns` against smithy's forward on
  the same checkpoint, to float tolerance. Catches the export (the factor folded, rows in the
  engine's order).
- **Quantized:** `QuantizedPsqNetwork` against `PsqNetwork` on the same positions, the drift in cp,
  mean and p99, against the champion's own drift as the reference.

## The file

- **Tags 44, 45, 46** (decided, the developer, 2026-12-02): `halfk_full_threats_screlu_hidden` at 32, 8 and 10 king buckets, a ninth row
  of `HALFK_TAGS`. Only 45 (8 buckets) is built; 44 and 46 refused at load by name, as full-threats.md
  decided for the trainer.
- **Shape:** `layout.rows_with_full_threats()` rows (100,124 at 8 buckets), head input 2, the head
  screlu-hidden's: the champion's head code unchanged.
- **The row layout stays the trainer's** (decided, the developer, 2026-12-02): the 4,096 untyped threat rows remain, never active,
  exported as zeros (4 MB, 4% of the table). Dropping them would shift the typed rows' base between
  trainer and engine, for a gain too small to matter now.
- **Export:** `export::halfk_full_network_from` in smithy, the typed rows each plus its factor row
  (`full_threats::factor_row`), as the halfk piece factor is folded today; the training-only rows
  dropped. `QuantizedPsqNetwork::quantize` first, so a network that does not fit is refused by
  smithy, never at load.
- **`PsqNetwork`:** today `defence: bool` beside `threats` and `halfk`. A third flag would make four
  combinations of which three are legal. **Decided (the developer, 2026-12-02):** a `Threats` enum
  (`None`, `Untyped`, `Defence`, `Typed`), replacing both flags, `validate` matching on it. A
  mechanical change across `nnue.rs`.
- **Row indices `u32`** in the engine's paths that carry typed rows (`push_threat_rows`,
  `ChangedRows`, the refresh cache's lists, `update_i16_avx2`'s slices), as full-threats.md decided.
  Piece and state rows stay below `u16::MAX`; the change is to the containers' type.

## The table's memory

100,124 x 512 `i16` is 102.5 MB, against the champion's 10.7 MB. Kept `i16` for both stages:

- **`i8` bought 25 ns** in the bench (line D against C): a cold row costs one miss whether 512 or
  1,024 bytes. It also needs its own scale for the threat rows and adds drift. Deferred until real
  games' access pattern is measured (stage B's counters).
- **Large pages:** not now (a Windows privilege, a separate decision; threat-table-bench.md).
- **Release size:** the network is embedded in the `.exe`, so a release of this kind is about
  100 MB. Not a concern for testing; weighed only if it ships.

## Overflow

The threat rows are not in the transform bound. Stage A sums them in `i32` and saturates at
evaluation (`add_rows_saturating_i16_avx2`, the champion's path), exact. Stage B sums them in the
`i16` accumulator with wrapping adds, as defence does and Stockfish, Reckless and Gaia do: exact
modulo 2^16, wrong only for a lane whose true sum leaves `i16`. Before stage B is kept,
`threat_lanes_out_of_i16` on a duel's positions (as defence's 94,565 of 2026-11-30): zero, or a
negligible count, and wrapping stands. Typed rows are folded from two trained rows and about twice
defence's count, so a non-zero count is likelier than for defence; if it is not negligible, the
bound needs its own design (full-threats.md already names `--threat-overflow`).

## Stage B: deltas from the move

### The elementary operations

A move is a short sequence of two elementary operations on the board, each applied with the
occupancy as it stands at that moment:

- **Remove** piece `P` from square `s`.
- **Put** piece `P` on square `s` (empty).

Quiet move: remove from `from`, put on `to`. Capture: remove the victim from `to`, then the mover.
Promotion: the piece put is the promoted one. En passant: the captured pawn's own square. Castling:
king and rook, four operations. A null move changes nothing.

### The threats one operation changes

For **remove `P` from `s`**, with `O` the occupancy before it:

1. `P`'s own attacks: for every piece `T` on `t` in `attacks(P, s, O) & O`, the row `P(s) -> T(t)`
   goes.
2. Attacks on `P`: for every piece `A` on `a` attacking `s` (`attackers_to(s, O)`, both colours),
   the row `A(a) -> P(s)` goes.
3. Discovered attacks: for every slider `A` among those attackers whose ray through `s` continues,
   the first piece `T` beyond `s` on that ray, in `O` without `s`, gains the row `A(a) -> T(t)`.

**Put `P` on `s`** is the mirror: `P`'s attacks with `s` occupied come in; every attacker of `s`
gains `A -> P`; every slider whose ray now stops at `s` loses its row to the first piece beyond.

Each operation's change is exactly the difference between the from-scratch sets before and after
it, so a sequence of them is exactly the move's. No set is diffed, which is what made defence's
incremental attempt slower: it found both sets from scratch and compared them.

The changes are colour-blind facts, (attacker piece, from, target piece, to). Each perspective maps
them to its own rows (orientation, its king's mirror), the same `full_threats::row`. A perspective
whose king changes bucket or mirror is refreshed instead, threats included, as its pieces are today.

### Where they are applied

Into the `i16` piece accumulator, in the pass that already applies the piece rows
(`update_i16_avx2`'s added and removed slices), so threats cost no pass of their own
(threat-shared-accumulator.md, "do what they do"). The per-ply row lists of defence's path
(`threat_rows_by_color`, `diff_sorted_rows`) are not needed. A row removed and added within one move
(possible across a capture's two operations) may be cancelled before the pass, an optimization only:
wrapping makes it exact either way.

The refresh cache holds piece rows; on a refresh, the typed rows are found from scratch and added on
top, as defence's are today.

### How many rows a move

Unmeasured. Each operation touches the moving piece's attacks and its attackers, perhaps 3 to 6
rows, so perhaps 6 to 12 a quiet move, a capture more, against about 21 active. Counted by a debug
counter on the bench positions before any speed claim.

### The prediction, stated before

In the bench's model the deltas remove the count's share (289 ns) and leave the memory's (230 ns,
the new rows' misses), plus the cost of finding the deltas. So roughly 250 ns an evaluation over
the champion, and nodes/s from 1.59M to about 1.1M to 1.2M on the same machine. Pessimistic on
memory (a real game reaches a small part of the table), optimistic on finding the deltas (sliders'
discovered rays). Whether that pays is the 10+0.1 duel's question, not this document's.

## Tests

- **Delta exactness, without a network:** along random games from the bench positions (captures,
  promotions, castling, en passant, checks), each move's delta rows as a multiset equal the
  difference of `push_rows_from` before and after, for both perspectives, both mirrors. The core
  test of stage B, cheap, in `features.rs`.
- **Accumulator exactness:** along the same games, the incremental accumulators equal
  `refresh_by_color` bit for bit, on a sample typed network (`sample_for_tests`).
- **Agreement**, float and quantized, as above.
- **Load:** tags 44 and 46 refused by name; a file of tag 45 round-trips.

## Measured, in order

1. Stage A: the agreement tests; the overflow count; `nnue_bench` and `bench-network` nodes/s
   against the champion, as a baseline.
2. Stage B: the delta rows a move (counter); `nnue_bench`, nodes/s against stage A and the
   champion.
3. Then the duels against the champion, both `@untuned`: depth 9, then 10+0.1. Every speed reading on one idle machine, plugged in, every side on it.

## Not in scope

`i8` threat weights, large pages, a smaller table, the 32- and 10-bucket layouts, the Lc0 10B
corpus, and lazy (at evaluation) accumulator updates. Stockfish's own threat deltas are prior art to
read before the plan, not copied.

## Decided (the developer, 2026-12-02)

Both stages before any duel; a `Threats` enum; the trainer's row layout kept, dead rows included;
tags 44 to 46. The config's comment rewritten in the network notation the same day.
