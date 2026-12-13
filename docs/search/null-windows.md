---
title: Null windows
---

Alpha-beta searches a position to learn what it is worth, but most of its searches need much less: only whether a move is better than the best move found so far. A null window asks exactly that question. It is a window with no room inside, from alpha to alpha + 1, and a search with it cannot return an exact evaluation, only a bound: the position is worth at most alpha, or at least alpha + 1. Such a search skips far more of the tree than a search with a wide window.

## A window with no room inside

Evaluations are whole numbers in centipawns, so no evaluation lies strictly between alpha and alpha + 1, and the search of a move with this window always fails, low or high:

- **A fail-low** proves the move no better than the best so far, and the search moves on to the next move.
- **A fail-high** proves the move better than the best so far, but not by how much. To learn its evaluation, the search must search the move again, with a wider window.

A narrower window, with beta equal to alpha, would break the search: every node would cut after its first move, whatever that move is worth, and never search the others.

A null window is the narrowest a search can use, and so it skips the most: with beta at alpha + 1, almost any good move cuts the node, and almost any good reply of the opponent cuts the node below. The search no longer asks by how much a move wins or loses, only whether the position is worth more than alpha.

## Principal variation search

Principal variation search (PVS) is alpha-beta that searches the first move of every node with the full window, from alpha to beta, and every later move with a null window around alpha. Its name comes from a bet, not from what it computes: the first move searched is expected to lie on the principal variation, the line both sides are expected to play. With good move ordering, the bet usually holds. The first move's search learns its evaluation, and every later move needs only to be shown worse than the best so far.

When the null-window search returns a result at or below alpha, the move is no better than the best so far, and the search proceeds to the next move.

When it returns a result at or above alpha + 1, the move is better, but we do not know by how much. At or above beta, it cuts the node, as it would with any window. Below beta, the move is searched again, with the window from alpha to beta, to learn its evaluation.

The following snippet is the alpha-beta of the chapter on move ordering, with the moves after the first searched with a null window. Only the loop changes, and the code that stores the killers, the counter move, and the move histories is left out:

```python
    first = True
    for move in ordered_moves(position, tt_move, killers[ply], counter_move):
        child = position.play(move)
        if first:
            v, line = alpha_beta(child, depth - 1, ply + 1, -beta, -alpha, move)
            v = -v
        else:
            v, line = alpha_beta(child, depth - 1, ply + 1, -alpha - 1, -alpha, move)
            v = -v
            if alpha < v < beta:
                v, line = alpha_beta(child, depth - 1, ply + 1, -beta, -alpha, move)
                v = -v
        first = False
        if v > best:
            best, best_line = v, [move] + line
        alpha = max(alpha, v)
        if alpha >= beta:
            break
```

A re-search costs a second search of the same move, so the scheme pays only while the first move is usually the best. Good move ordering makes it so, and a result between alpha and beta is rare enough that the null windows save far more than the re-searches cost.
