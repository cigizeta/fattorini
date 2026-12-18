# Defence in the threats: design

**Superseded (2026-12-17): Stockfish's threat set replaced this line of work, see stockfish-threats.md.**

Status: designed (the developer, 2026-11-30), the incremental rows before the duel; plan in
threat-defence-implementation.md. TODO.md's "Defence in the threats", next after the
piece-count buckets (screlu-hidden-count.md, closed a draw). The plan (the developer, 2026-11-30):
implement defence, train it, check it, then pause and think before typed threats.

## Why

Trials 35 to 37 changed how the halfk network combines what it sees (pairwise, dual heads, count
buckets), and every one landed within 15 Elo of screlu-hidden-512 (screlu-hidden-count.md,
"Conclusion"). Defence changes what it sees: a new kind of input, the lever left.

Stockfish, Reckless and Gaia all have defence among their threat inputs (TODO.md, read in their
sources 2026-11-29); their inputs are typed, ours stay untyped by design, as today's threats.

## The inputs

Today's threat rows (`psq_threats::push_threat_rows_from`), per perspective: every attack by the
perspective's pieces on an opponent's piece, one row per (attacker square, target square), 64 x 64,
both squares oriented for the perspective and mirrored with its king, as halfk's. Piece types stay
out: the piece rows carry them, and the shared transform can learn the conjunction.

Defence adds, per perspective, **every attack by the perspective's pieces on one of its own
pieces**: the same loop, the same attack rules (a slider stops at the first piece of either colour,
no x-rays, pins ignored, the king defends as any piece, en passant not a defence), the targets the
perspective's own occupancy instead of the opponent's. Another 64 x 64 untyped rows, oriented and
mirrored as the threats are. Only queen- or knight-move pairs can ever be set, as for threats.

The opponent's defences reach the network as today's opponent threats do: through the other
perspective's accumulator.

- **Where the rows go:** after every row today's halfk networks have, so their tags, files and
  trainer rows stay untouched. In the engine: piece rows, threat rows, state rows, then the 4,096
  defence rows (`rows_with_state() + 4,096`, 30,732 at 32 buckets, under `u16`'s 65,536). In the
  trainer: after the trainer's state rows, the factor rows staying at `rows()` as today.
- **No factor for them,** as for threats: they sit outside the king buckets.
- **A property, not a kind:** as the count buckets became (screlu-hidden-count.md, decision 2), one
  flag on any halfk network, its own tags per king-bucket layout, read through one path. The
  engine, the export, the batches and the cache key read it.
- **Quantization:** the threat rows' i16 treatment and saturation, unchanged, applied to the
  defence rows alike.

## The network trained

**The base (the developer, 2026-11-30): screlu-hidden-512,** the champion (not the older
single-layer `halfk_threats_screlu`), with the castling and en
passant rows every new network must have, and `unit: elo` (TODO.md, 2026-11-25), no count buckets:

```
(piece rows, threat rows, state rows, defence rows -> 512) x 2, each lane clipped to [0, 1] and squared
1024 -> 16, clipped
  16 -> 32, clipped
  32 -> 1
```

Its config `lc0-halfk-threats-defence-screlu-hidden-512-8-budget`, screlu-hidden-512-8-budget's
in everything else.

Against the champion this changes three things: defence, the state rows and `unit: elo`. Accepted:
trial 37 changed the last two (with the buckets) and drew, so a clear win is defence's.

## The cost, measured before training

Threats are recomputed from scratch every evaluation (incremental threats closed, speed-profile.md):
finding them was 16.5% of an evaluation. They are not in the incremental accumulator: each
evaluation adds them on top of it in `i32` and packs to `i16` with saturation (fused-threats.md,
"Today's path"). Closed because they are sparse, about 1.6 rows a perspective; **defence is not**:
measured 2026-11-30 on trial 37's positions, 8.8 a perspective on average (largest 35) against the
threats' 1.8, about five times, costing an evaluation 260 ns of its 737
(threat-defence-implementation.md, run log). The case speed-profile.md reopens incremental threats for ("only with richer threats").

1. **Before training,** `nnue_bench --threat-parts` on a random network with defence, against
   today's: the cost of finding the rows, and of adding them to the accumulator, apart.
2. **An incremental implementation is considered with defence (the developer, 2026-11-30).** The
   training goes ahead either way, since the network is the same; only the engine's evaluation
   changes. Two levels, chosen by step 1's split:
   - **Rows incremental, finding from scratch:** each evaluation still finds every threat and
     defence row with bitboards, but a separate threat accumulator, kept beside the piece one, only
     subtracts the rows that disappeared since the parent and adds those that appeared, the
     difference of two short sorted lists. It removes most adds, the part that grows with
     defence's 15 or more rows a side at 512 lanes each. A king-bucket change or mirror refreshes
     it, as for pieces. **Exactness:** fused-threats.md's objection to an incremental `i16`
     accumulator holds (it saturates differently from today's `i32` sum), so the threat
     accumulator is kept in `i32`, and the evaluation adds it to the piece accumulator and packs
     with saturation exactly as today: the same integers, the same result.
   - **Finding incremental too:** only the rows touching the moved and captured pieces' squares,
     and the sliders whose rays cross them, recomputed, as Stockfish does. Much more code and more
     ways to be wrong, and paid at every make and unmake, also at nodes never evaluated
     (fused-threats.md, "B"); only if finding dominates after the first level.

   The first level is the expected one; step 1 decides. An exactness test against the from-scratch
   evaluation along random games, as the existing incremental tests do.

## How it is judged

- **Test loss** round by round against screlu-hidden-512-8-budget's and screlu-hidden-count's
  (which has the state rows and `unit: elo`): the second comparison isolates defence best on loss.
- **Its gate,** then **a duel at 10+0.1** from the smithy's trials page: champion
  `lc0-halfk-threats-screlu-hidden-512-8-budget-g1-a1`, challenger the new winner, both
  `@untuned`. 15 Elo is the resolution that matters; a draw closes it as the buckets were.
- **Then pause and think** (the developer, 2026-11-30), before typed threats. Typed threats test a
  hypothesis of the developer's (TODO.md): the champion may be strong partly because its simplified
  threats are fast. Defence keeps them simplified, so it measures more information at a small
  cost; typed threats then measure the simplification itself.

## Decided (the developer, 2026-11-30)

- The config `lc0-halfk-threats-defence-screlu-hidden-512-8-budget`.
- The incremental rows go in before the duel, so the challenger plays at its real speed; the
  champion, which has threats too, gains from them in the same binary. **Measured and reverted the
  same day:** the incremental sums made the champion 20% slower and the defence network 12% slower
  (threat-defence-implementation.md, run log). Both play from scratch; defence pays its own cost
  on the clock, which the duel then includes.
- **Replaced the same day** by threats in the piece accumulator, for defence networks only
  (threat-shared-accumulator.md): `i16`, wrapping, updated per move. The defence network's search
  is 5% faster, and the champion's is unchanged in path and 1.7% faster. Before the duel, the
  trained network's overflow count (`nnue_bench --threat-overflow`) must also be zero.
