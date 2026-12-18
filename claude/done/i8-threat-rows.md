# `i8` threat rows, the design

**Done 2026-12-04, kept: +1.8% nodes a second, exact** (i8-threat-rows-implementation.md's
status). **Status: decided 2026-12-03 (the developer): "we fix clipping in training. Do not mind if we have
to restart training from scratch."** The trainer bounds the engine's threat rows (each threat row
plus its folded factor, as exported) to `i8` at the engine's scale, 127/255 in float, so the engine
stores them in `i8` with `k = 0`: no new drift, exact, judged by node counts. halfk v1 restarts from
scratch with the bound (its round 40 run is not resumed). **The trainer's design decided
2026-12-04** ("The trainer's bound", below); the `k = 2` speed check dropped, it measured a scheme
not taken. Plan: i8-threat-rows-implementation.md.

Started 2026-12-03 (the developer: "Start the design"). Open: the measurement below,
then the choice of scale. The measurement written (the developer: "Yes"), not yet compiled:
`network_bench --weights <.nnue>`, which also counts the threat rows' share of a perspective's
active rows (a proxy for their share of an update's rows, the expectation's assumption).

## Why

The samply profile of halfk v1's round 40 network (`--search 12`, 2026-12-03, inverted, self):
the apply step about a third of the search (`add_epi16` 15%, `sub_epi16` 12%, nearly all through
`Evaluator::push` and `update_i16_blocks`, and part of `copy_nonoverlapping`'s 5.8%, its loads);
the first hidden layer (`dpbusd`) 4.1%. node-stats on the same network: 17.99 rows an updated
perspective. The table, `(96,028 +> 512) * 2 -> 16 -> 32 -> 1`, is 96,028 rows of 512 `i16`, 1 KiB
a row, about 94 MiB: no cache holds it, so a push loads about 36 KiB from scattered rows, and the
adds stand in the profile for the loads they wait on. Most rows of an update are threat rows
(the piece rows are a few per move, the threats change by the dozen). Stored in `i8`, a threat
row is half the bytes: about half the misses and half the arithmetic of most of the apply step.
Stockfish keeps its threat weights in `i8` for this reason.

**Expected:** if the apply step is a third of the search and threat rows most of its rows, up to
about 15%; the profile after it says how much the misses were.

## The engine side

- `Quantized` keeps the piece and state rows in `table: Vec<i16>` as today, and the threat rows
  in a new `threat_table: Vec<i8>`, at `RowMap::threat_row()` on.
- The apply step gets an `i8` twin of `update_i16_blocks`: load 16 `i8`, widen with
  `cvtepi8_epi16`, shift if the threats have their own scale (below), add or subtract. The
  accumulator stays `i16`; the evaluation is unchanged.
- The refresh and the scalar reference (`evaluate::evaluate`, the oracle of every exactness test)
  read the same `i8` rows, so the engine stays exact against its own reference; only the network's
  values change, against the float network.
- The `.nnue` file is unchanged: weights stay `f32` there, quantized at load as today.

## The open question: the scale

One shift today: every weight times `HALF_ONE << shift` (255 at shift 0), the largest shift at
which every lane's worst case and every weight fit `i16`. A threat weight fits `i8` at that scale
only if it is under about 127 / (255 << shift) in float. Three ways:

1. **Same scale, clipped:** threat weights beyond `i8` clipped at load. Exact for every weight
   that fits; wrong for the rest.
2. **Own scale, `k` bits coarser:** threat weights quantized at `(HALF_ONE << shift) >> k`, the
   smallest `k` at which all fit `i8`, and added as `q << k`. Nothing clipped; the threats lose
   their `k` lowest bits (rounding). The widening costs one shift an add.
3. **Trained within range** (Stockfish's way): the trainer clips threat weights to the `i8` range
   at the engine's scale. Exact at load, but the scale must be fixed before training, and the
   current attempts were not trained so: for a later generation, not for v1.

Which one rests on numbers this network gives:

## The measurement first

A hidden `--weights` mode in `network_bench` (no search): for a `.nnue`, the shift chosen, then
for the threat rows' weights at that scale: the largest `|q|`, the share beyond 127, and the `k`
option 2 would need; and the mean absolute change of a lane's threat sum from option 1's clipping
and option 2's rounding over the bench positions, in the units of the accumulator's 1.0 (how far
an activation moves). One command on the round 40 network decides:

- nearly all threat weights within 127 at the current scale, the clipping's change negligible:
  option 1;
- otherwise option 2, if its `k` is 1 or 2;
- otherwise the question goes to training (option 3).

## The measurement's result (2026-12-03, halfk v1's round 40 network)

`network_bench --weights`: shift 0 (a lane's 1.0 is 255); the largest weight 765 in both the piece
and the threat rows, 3.0 in float (the trainer's clip, it seems). Threat `|weight|` percentiles:
50% 34, 90% 91, 99% 166, 99.9% 262, 99.99% 385; 3.19% beyond 127. Threat rows 21.2 of a
perspective's 37.7 active rows (56.1%). The evaluation's drift over the 1,901 bench positions, the
network rebuilt with each `k` (coarser by `k` bits, then clipped to `i8`):

| k | clipped | mean drift | largest |
|---|---|---|---|
| 0 (option 1) | 3.192% | 33.23 cp | 578 cp |
| 1 | 0.115% | 10.34 cp | 298 cp |
| 2 | 0.001% | 3.46 cp | 108 cp |
| 3 (option 2) | 0 | 6.04 cp | 130 cp |

**`k = 2` is the best:** 3.46 cp mean, against the 1.3 cp accepted for the `i8` first hidden layer.
Its drift is rounding, not clipping (0.001% clipped), so clipping in training (option 3) would not
help it: only training aware of the rounding would.

## The trainer's bound (decided 2026-12-04)

The two open questions, answered by looking at both trainers' code (nnue-pytorch's `model/model.py`
and `quantize.py`, Stockfish's `nnue_feature_transformer.h`, Bullet's `examples/advanced/main.rs`,
`optimiser/clip.rs`, `model/weights.rs`):

- **A row plus its factor: Bullet's way (the developer: "follow Bullet").** nnue-pytorch clamps
  the sum (the real weight within `[min - v, max - v]`, confirmed for its first dense layer).
  Bullet clamps each stored tensor on its own (`l0/fac` and `l0/psqt` each within ±0.99) and folds
  the factor in only when saving; its `i8` transform weights (pawn-pawn) are not factorised and
  clipped to `i8::MAX / 255`. Here: the threat factor rows within ±b1 and the threat rows within
  ±b2, `b1 + b2 = 127/255`, so every exported threat weight is within 127/255 by construction.
  **An even split, b1 = b2 = 127/510** (about 0.249; the developer: Claude's recommendation): no
  measurement of how round 40's weights divide between factor and row, Bullet's own choice of one
  clip for both. Round 40's exported threat weights (median 0.13, 90% under 0.36) say the bound binds
  mostly on the tail. The other rows keep ±1.5.
- **The shift: fixed, as both trainers.** Stockfish and Bullet quantize the transform at one
  constant (Bullet `Q0 = 255`; nnue-pytorch 256, its ceiling 255), never chosen per network, and add
  weights unshifted. Here the threat rows are quantized at 255 always, `i8`, and added as
  `q << shift`, so they never depend on the piece rows' shift (still chosen per network, a question
  `i8` does not raise).
- **Out of range is refused, never clipped**, as Bullet's `quantise` errors: smithy refuses to write a
  `.nnue` whose threat rows reach past 127 at 255, so a bug shows at round 1's export, not at the
  end of a run; the engine refuses at load as a last guard. A correct run cannot fail at load: each
  exported weight is at most b1 + b2 = 127/255, and float error (127.00002 at worst) rounds to 127.
- **`i8` only:** no older network to load (the developer, 2026-12-04), so no `i16` fallback for
  threat rows.

## How it is judged

With the bound (decided 2026-12-04), exact: on a bounded network the `i8` table holds the values
the `i16` table would, so node counts are unchanged and no duel is needed; `network_bench --search`
for the speed (three runs a side, idle machine). The earlier text here judged `k = 2`, not taken.
