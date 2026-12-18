---
title: Correction history
---

An evaluation function errs, and the search can measure its error. At a node, it knows the static evaluation of the position before it searches the moves; once it has searched them, it has the search's result, which may be exact or only a bound. The difference between the two is the error of the static evaluation. [Correction history](https://www.chessprogramming.org/Static_Evaluation_Correction_History) stores that error.

In its simplest form, correction history is a single number: a moving average of the errors the search measures. When the search of a node ends, it updates the average, unless the node gives no measure of the error. When the search evaluates a position, it adds the average to the static evaluation.

## Which errors count

Not every node measures the error of the static evaluation. The search skips a node when:

- **its result is a bound on the wrong side:** a fail-high proves only that the node is worth at least its result, so it counts only when the result lies above the static evaluation; a fail-low counts only when its result lies below it;
- **it is in check:** it has no static evaluation;
- **its best move is a capture:** the result counts material the static evaluation cannot see;
- **its result is a mate or comes from a tablebase,** a win, a loss, or a draw: such a result is a fact, not an evaluation.

The search also bounds every error it keeps to a few pawns: a larger one is a tactic, not a bias of the evaluation.

## Aspects

A single average corrects only an error that every position shares. Engines therefore do not keep correction history as a single number, but as a table with one average for each binary feature, each feature belonging to an aspect of the position. Possible aspects are:

- the pawns;
- the knights and bishops;
- one side's pieces other than pawns, one aspect for each side;
- the last moves played, as in continuation history.

For each aspect, the engine computes a hash of the position seen through the aspect: for the pawns, the Zobrist hash of the pawns alone, computed as the transposition table computes it for the whole position. Each aspect has N binary features, and the hash modulo N picks one of them. For each position and each aspect, exactly one of the N features is true.

Once a node is searched, the search updates the averages of the position's true features, one for each aspect, with the error. When it evaluates a position, it reads the averages of its true features and adds their mean to the static evaluation.

## Updating and correcting

An update moves each average toward the new error by a weight that grows with the depth of the search, up to a cap, since a deeper search sees more. The correction is bounded, so that it may fix a bias of the evaluation but never outweighs a piece.

In the following snippet, `table[a][f]` is the average of feature `f` of aspect `a`, `hash(position, a)` is the position's hash for aspect `a`, `static_eval` is `evaluate(position)` before any correction, `MAX_ERROR` and `MAX_CORRECTION` bound the error and the correction, `DEPTH_CAP` and `DIVISOR` set how fast an average moves, and `clamp(x, lo, hi)` bounds `x` between `lo` and `hi`:

```python
def update_correction(position, depth, static_eval, result, bound):
    error = result - static_eval
    if bound == LOWER and error <= 0 or bound == UPPER and error >= 0:
        return
    error = clamp(error, -MAX_ERROR, MAX_ERROR)
    weight = min(depth, DEPTH_CAP) / DIVISOR
    for a in ASPECTS:
        f = hash(position, a) % N
        table[a][f] = (1 - weight) * table[a][f] + weight * error

def corrected_eval(position):
    values = [table[a][hash(position, a) % N] for a in ASPECTS]
    c = sum(values) / len(values)
    c = clamp(c, -MAX_CORRECTION, MAX_CORRECTION)
    return evaluate(position) + c
```

The search calls `update_correction` once a node is searched, unless the node is in check, its best move is a capture, or its result is a mate or comes from a tablebase.

Unlike the move histories, correction history holds averages, not sums of bonuses, and needs no gravity: an average forgets its old samples as new ones arrive. Some engines update it as they update the move histories instead, with a bonus and gravity. Between moves of the game, it is kept, cleared, or scaled down, as the move histories are.
