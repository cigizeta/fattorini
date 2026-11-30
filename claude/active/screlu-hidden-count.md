# Screlu-hidden with piece-count buckets: design

Status: closed, a draw (the developer, 2026-11-30): run log below. The piece-count buckets of TODO.md (2026-11-23, "the
mainstream way, on the best network"), put on screlu-hidden at 512, with the castling and en passant
rows every network must have. Its implementation plan follows this design, once decided.

## Why this base (2026-11-29)

screlu-understood.md's run log: pairwise-hidden at 768 beat screlu-hidden at 512 on test loss
(0.613454 against 0.614117) but drew it at 10+0.1 (trial 36, 49.1%), about a quarter ply shallower
for the same time: 550 ns an evaluation against 480. At 512, pairwise drew it too (trial 35,
48.6%). The dual heads lost on the clock. So screlu-hidden at 512 is still the halfk line's best at
equal time, and the base the developer chooses for the buckets, which should improve it.

## The network

screlu-hidden-512's, the head in 8 copies, one picked per position by the number of pieces on the
board, kings included, `(count - 1) / 4` (`stack_buckets::count_bucket`, the key the batches
already carry), as pairwise-dual-count.md:

```
(rows with state -> 512) x 2, each lane clipped to [0, 1] and squared: 1024 squares, shared
bucket b = (pieces - 1) / 4, 0 to 7
1024 -> 16 (bucket b's), clipped
  16 -> 32 (bucket b's), clipped
  32 -> 1  (bucket b's)
```

- **The castling and en passant rows** (`HalfKav2HmState`), which screlu-hidden (tag 21) lacks:
  TODO.md, 2026-11-23, every network encodes them. The rule of screlu-dual-implementation.md, "a
  halfk network has them if it is pairwise or has a dual head", widens to cover this kind too.
- **8 independent heads, the mainstream way** (pairwise-dual-count.md's decisions 1 and 2): each
  bucket's weights trained only by its positions, all 8 starting as one draw, copied.
- **Speed:** one head computed an evaluation, so screlu-hidden's speed; the transform gains 12
  rows, a negligible cost.
- **A new kind** with its own tags (one per king-bucket layout, as the others), its config
  `lc0-halfk-threats-screlu-hidden-count-512-8-budget`, screlu-hidden-512-8-budget's config in
  everything else.

## How it is judged

Against `lc0-halfk-threats-screlu-hidden-512-8-budget-g1-a1`, both `@untuned`: test loss round by
round, then a duel at 10+0.1 from the smithy's trials page.

Two changes at once, the buckets and the state rows, so a win is not split between them. Accepted:
the rows are required anyway, and they are expected to weigh little next to the buckets.

## Decided (the developer, 2026-11-29)

1. **`unit: elo`,** as TODO.md's rule of 2026-11-25 says. A third change against an `lc0`
   champion, accepted: correction-grain.md found the units search alike since the grain fix.
2. **The count buckets a property of any halfk head** (two-hidden or dual, screlu or pairwise), one
   path for all, not one more kind beside pairwise dual count: its tags 32 to 34 read through the
   same path. The plan: screlu-hidden-count-implementation.md.

## Run log

- **2026-11-30, attempt 1, generation 1:** test loss below screlu-hidden-512-8-budget's at every
  quarter epoch by a nearly constant 0.00023 to 0.00028 (epoch 4.0: 0.613870 against 0.614130).
  The round robin's winner epoch 3.5 (step 2,121,728, 0.613952); its gate passed, 89.3% of 46.
- **2026-11-30, trial 37, 10+0.1, both `@untuned`:** champion `lc0-halfk-threats-screlu-hidden-512-8-budget-g1-a1`
  against challenger `lc0-halfk-threats-screlu-hidden-count-512-8-budget-g1-a1`: 750 games, the
  champion 201 - 189 - 360 (50.8%), a draw. The buckets, the state rows and `unit: elo` together
  worth nothing measurable.

## Conclusion (the developer, 2026-11-30)

Trials 35 to 37: every change to the halfk head (pairwise at 512 and 768, the dual heads, the count
buckets) landed within about 15 Elo of screlu-hidden-512, the resolution that matters at
Fattorini's level; 800 games are enough, and a smaller difference means nothing. screlu-hidden-512
stays the champion, not by beating them but by none beating it. Test-loss gains of this size (up to
0.0007) do not reach 15 Elo. A different search would not change these verdicts: it serves both
sides alike, and depth tends to shrink evaluation differences. The next lever is the inputs: defence
in the threats (TODO.md, "Evaluation").
