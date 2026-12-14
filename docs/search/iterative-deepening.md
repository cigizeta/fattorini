---
title: Iterative deepening
---

Alpha-beta search requires the caller to set the depth of the search in advance, but this depth is hard to choose, since the time a search takes is not known until it ends. If the depth is too low, the chosen move is weak because it is based on a shallow search. If the depth is too high, the engine might wait forever or just lose on time.

Iterative deepening searches the root position to depth 1, then to depth 2, then to depth 3, and so on, until time runs out. Each iteration is a complete search of its own, and the move played is the best move of the last iteration that finished: a move is always ready.

## Why deepen one ply at a time

The earlier iterations cost little. Each iteration costs several times the one before, so all the earlier iterations together cost a fraction of the last one.

The earlier iterations also pay for themselves. Alpha-beta skips the most when the best move comes first, and the best move of the previous iteration is very often the best move of the next one. The search tries that move first, and each iteration costs less than a search to the same depth from scratch. The same holds deeper in the tree: later chapters show how the engine remembers, from one iteration to the next, which moves were best in the positions it searched.

In the following snippet, `search_root` searches `position` to `depth` plies and returns the evaluation and the best move found, or raises `Timeout` when time runs out before the search finishes. Depth 1 is always searched to the end, whatever the clock says, so that there is always a move to play:

```python
def iterative_deepening(position):
    depth = 1
    v, best_move = search_root(position, depth)
    try:
        while True:
            depth += 1
            v, best_move = search_root(position, depth)
    except Timeout:
        return best_move
```

An iteration stopped halfway is thrown away: its evaluation and its best move are known only for the moves it reached, so neither can be trusted. It is not wasted, though: the engine keeps what it learned, and uses that knowledge again when it searches for its next moves in the game. Since an iteration costs several times the one before, an iteration that would not finish should not even start: deciding when to start one is the subject of time management.

## Aspiration windows

The evaluation of one iteration is usually close to that of the next. An aspiration window bets on it: instead of searching the root with the full window, from -infinity to infinity, it searches with a narrow window around the previous iteration's evaluation `previous`, from `previous - delta` to `previous + delta`. The narrower the window, the more alpha-beta skips. A node cuts as soon as one move's result is at or above beta, and the lower beta lies, the sooner a move fails high. At the node below, the window is mirrored, and the higher alpha lies, the sooner the opponent finds a reply that keeps the evaluation at or below it.

If the evaluation lands strictly between alpha and beta, the bet is won: the evaluation is exact, found at a lower cost. If the search fails low or high, the evaluation is only a bound, and the search is repeated with a wider window, on the side where it failed, until the evaluation lands strictly between its bounds.

In the following snippet, `search_root` searches `position` to `depth` plies with the window from `alpha` to `beta`, using the fail-soft alpha-beta of the previous chapter, and returns the evaluation and the best move found. The first iterations, too shallow for their evaluations to be stable, search with the full window. Every later iteration searches as follows:

```python
def aspiration_search_root(position, depth, previous, delta):
    alpha, beta = previous - delta, previous + delta
    while True:
        v, best_move = search_root(position, depth, alpha, beta)
        if v <= alpha:
            beta = alpha
            alpha = v - delta
        elif v >= beta:
            alpha = beta
            beta = v + delta
        else:
            return v, best_move
        delta *= 2
```

After a fail-low, the evaluation is at most `v`, and the new window is between `v - delta` and the old `alpha`. A fail-high is the mirror image. Doubling `delta` at every failure keeps the repetitions few: with a constant `delta`, an evaluation far from the previous one would take very many, while doubling reaches any evaluation in a handful.
