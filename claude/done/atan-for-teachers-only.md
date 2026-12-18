# The atan scale reads teachers only

Approved by the developer, 2026-12-09.

## Why

Every network's output is read through the logistic at Elo's S (`labels::LOGISTIC`, see
elo-scale.md). The atan `Scale` survives only to read teachers' centipawns into labels: Lc0's
curve (`LC0`), the frozen `LC0_FILES`, and scales fitted to self-play. Yet `labels.rs` still holds
`NETWORK`, an atan scale (one pawn at 1/2, ceiling 128), with `score` and `pawns_from_score`, and
its comments say it reads every network's output in the loss and serves the engine. Nothing
outside tests uses any of them: the comments are wrong and the code is dead.

## Changes (no behaviour change)

1. Delete `NETWORK`, `score`, `pawns_from_score`, and `Scale::half_at_one_pawn` (used only by
   `NETWORK` and two tests).
2. Tests in `labels.rs` and `game_labels.rs` use an explicit teacher,
   `Scale::with_one_pawn(0.5, CEILING_PAWNS)`, in place of `NETWORK`. The literals of `LC0_FILES`
   are checked against `with_one_pawn(0.5, 32.0)` and their closed forms (`4 / sqrt(15)`,
   `acos(1 / 31)`). The test of the 32-to-128 ceiling move goes: it described `NETWORK`'s history.
3. `CEILING_PAWNS`: the clamp on a network's evaluation (`network/engine.rs`), far below the
   tablebase band; the comment no longer calls it a curve's ceiling.
4. The `Scale` doc comment: atan scales read teachers; networks are read through `LOGISTIC`.

## Tests

```
cargo test -p fattorini labels
```

```
cargo test -p smithy game_labels
```
