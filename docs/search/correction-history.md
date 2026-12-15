---
title: Correction history
---

An evaluation function errs, and some of its errors repeat. It may overrate a kind of pawn structure, or underrate a placement of pieces, in every position where they occur. The search can see such an error at every node it searches: the node's static evaluation says one thing, and the search of the same node finds another. [Correction history](https://www.chessprogramming.org/Static_Evaluation_Correction_History) remembers the difference, keyed by a feature the position shares with others, and adds it to the static evaluation of the next position with that feature.

## Where the static evaluation decides

The search reads the static evaluation at almost every node, and trusts it. Quiescence search stands pat on it. Null-move pruning, futility pruning, and razoring ask it whether a node is worth searching at all, and reductions ask it whether the side to move is improving. Each of these decisions goes wrong where the evaluation errs, and a corrected evaluation makes them right more often.

The search therefore corrects every static evaluation it reads: `evaluate(position) + correction(position)`. The one node that reads none is a node in check, where pruning is off and quiescence search drops the stand pat.

## Measuring the error

The error of a node is the result of its search, less its static evaluation. The static evaluation here is the raw one, before any correction, so that the table learns the evaluation's own error rather than what is left of it.

Alpha-beta, though, rarely returns an exact result. A node that fails high proves only that it is worth at least its result, and a node that fails low only that it is worth at most its result. A fail-high therefore shows the evaluation too low only when its result lies above the evaluation, and may raise a correction, never lower it; a fail-low may only lower it.

Some results say nothing about the evaluation. When the best move is a capture, the result counts the material it wins, which the static evaluation of the position before it cannot see. A mate is a fact, not an evaluation. The search learns from neither, and it bounds every other error to a few pawns: a larger one is a tactic, not a bias of the evaluation.

## Features

The search stores an error under a feature of the position, not under the position itself, which will rarely come up again. The most common feature is the pawn structure: it changes rarely, an evaluation often misjudges it, and many positions of one search share it. The engine keeps a Zobrist key of the pawns alone, updated move by move as the full key is. Engines add other features beside it, each with its own key: the other pieces of each side, the material on the board, or the last moves, as in continuation history.

Each feature has its own table, indexed by the side to move and the feature's key, modulo the table's size. A position reads one entry in every table, and its correction combines them: a plain average, or weights set by testing. An error updates every one of those entries. Each entry is shared by a different set of positions: the pawn entry by every position with these pawns, whatever the pieces. An error the pawns explain repeats in all of them, and the pawn entry learns it; in the piece entries the same error appears in only some positions, and averages out. Each table thus keeps the part of the error its feature explains.

Two features may also share an entry, by their keys modulo the table's size, and then share their correction. Engines accept this: the correction is bounded, and a shared entry only blurs it.

## Updating and correcting

Each entry is a running average of the errors measured in its positions. An update moves the entry toward the new error by a fraction that grows with the depth of the search, up to a cap, since a deeper search sees more. A position's correction is bounded, so that it may fix a misjudged structure but never outweighs a piece.

In the following snippet, `tables` lists each table with its feature's key, `MAX_ERROR` and `MAX_CORRECTION` bound the error and the correction, and `DEPTH_CAP` and `DIVISOR` set how fast an entry moves:

```python
def entries(position):
    return [(table[position.side], key(position) % SIZE)
            for table, key in tables]

def correction(position):
    total = sum(table[i] for table, i in entries(position))
    return clamp(total / len(tables), -MAX_CORRECTION, MAX_CORRECTION)

def update_correction(position, depth, raw_eval, result, bound):
    error = result - raw_eval
    if bound == LOWER and error <= 0 or bound == UPPER and error >= 0:
        return
    error = clamp(error, -MAX_ERROR, MAX_ERROR)
    weight = min(depth, DEPTH_CAP) / DIVISOR
    for table, i in entries(position):
        table[i] += (error - table[i]) * weight
```

The search calls `update_correction` once a node is searched, unless its best move captured or its result is a mate. With `DEPTH_CAP` half of `DIVISOR`, a search at the cap moves an entry halfway to its error, and a search at depth 1 a fraction of that.

Unlike the move histories, the tables hold an average, not a sum of bonuses, and need no gravity: an average forgets its old samples as new ones arrive. Between moves of the game, they are kept, cleared, or scaled down, as the move histories are.
