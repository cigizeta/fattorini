---
title: Alpha-beta
---

Alpha-beta search is one of the two main paradigms used by modern chess engines, the other being Monte Carlo tree search. Alpha-beta search is an optimization of minimax: it finds the same evaluation, and the same best move, while skipping every branch that cannot change them.

## Minimax

Minimax searches the game tree to a fixed depth. At a leaf, the evaluation function judges the position from White's point of view, positive when White stands better. At every other node, the side to move picks its best child: White the largest evaluation, Black the smallest.

```python
def minimax(position, depth):
    if depth == 0 or position.is_terminal():
        return evaluate(position)
    evaluations = [minimax(child, depth - 1) for child in position.children()]
    return max(evaluations) if position.white_to_move() else min(evaluations)
```

The evaluation that reaches the root is the one both sides can force: neither can do better against the other's best play, within the depth searched.

## Negamax

Chess is a zero-sum game: what is good for one side is equally bad for the other, so an evaluation from the point of view of one side is the opposite of the evaluation from the point of view of the other side. [Negamax](https://en.wikipedia.org/wiki/Negamax) reads every evaluation from the point of view of the side to move, positive when it stands better. It changes the evaluation's sign at every ply, as the side to move changes. Both sides then maximize, and the two branches of minimax become one:

```python
def negamax(position, depth):
    if depth == 0 or position.is_terminal():
        return evaluate(position)
    return max(-negamax(child, depth - 1) for child in position.children())
```

Negamax returns the same evaluation as minimax, up to its sign: it is the same algorithm, written once instead of twice.

## Alpha-beta

Minimax visits every node to the depth searched, and many of them cannot matter. Suppose White's first move turns out to be worth +1.00, and the second allows Black a reply that leaves White at -0.50. White's second move is now known to be worse than the first, whatever Black's other replies are worth, so they need not be searched.

Alpha-beta keeps that knowledge in two bounds, a window from alpha to beta, both from the point of view of the side to move:

- **Alpha** is what the side to move is already sure of: as far as the search has seen, the side to move can force at least this bound.
- **Beta** is what the opponent already allows: as far as the search has seen, the opponent will never let the side to move exceed this bound.

Like every evaluation in negamax, the window changes its point of view at every ply: what one side is sure of is what the other side allows, so the two bounds change their sign and swap places:

```python
def alpha_beta(position, depth, alpha, beta):
    if depth == 0 or position.is_terminal():
        return evaluate(position)
    for child in position.children():
        v = -alpha_beta(child, depth - 1, -beta, -alpha)
        if v >= beta:
            return beta
        alpha = max(alpha, v)
    return alpha
```

The root is searched with the widest window, from -infinity to infinity, and gets the same evaluation as minimax. Every position below returns one of three things:

- **An exact evaluation,** when it lies inside the window.
- **Beta, a lower bound,** when a move reached beta: a fail high, or a cutoff. The position is worth at least beta, so the opponent will avoid it, and the remaining moves need not be searched.
- **Alpha, an upper bound,** when no move exceeded alpha: a fail low. The position is worth at most alpha, and the side to move already has something as good elsewhere.

This version keeps every result inside the window, and is called fail-hard.

### Fail-soft

A fail-hard search throws information away: a move that reaches beta may be worth much more than beta, and a position that fails low may be worth much less than alpha. A fail-soft search keeps the best evaluation found, and returns it even when it falls outside the window:

```python
def alpha_beta(position, depth, alpha, beta):
    if depth == 0 or position.is_terminal():
        return evaluate(position)
    best = -inf
    for child in position.children():
        v = -alpha_beta(child, depth - 1, -beta, -alpha)
        best = max(best, v)
        alpha = max(alpha, v)
        if alpha >= beta:
            break
    return best
```

Both versions give the same result at the root, and search the same positions, but the bounds of fail-soft are tighter. In both, a position returns an exact evaluation when it lands inside the window, a lower bound when it fails high, and an upper bound when it fails low.

## Move order

Alpha-beta's saving depends on the order in which the moves are searched. If the best move at every node is searched first, every other move is refuted as quickly as possible, and a tree with b moves at every node, d plies deep, needs about `b ** (d / 2)` leaves instead of minimax's `b ** d`: in the same time, the search goes about twice as deep. If the worst move comes first everywhere, alpha-beta skips nothing, and searches as much as minimax.
