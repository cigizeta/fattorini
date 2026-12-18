---
title: The null move
---

Many nodes of a search are lost causes for one side: the side to move is so far ahead that almost any move it plays fails high. Alpha-beta still searches such a node in full, until it finds the move that proves it. The [null move](https://en.wikipedia.org/wiki/Null-move_heuristic) proves it more cheaply. When the static evaluation of a node is already at least beta, the side to move passes, letting the opponent move twice in a row, and a shallow search asks whether the position still fails high. If it does, a real move would almost surely fail high too, and the search returns without searching a single real move.

## The procedure

At each node, before its move loop, the search:

1. Computes the static evaluation of the position. If it is below beta, the search skips the null move.
2. Measures the surplus, the static evaluation less beta, in centipawns.
3. Chooses the reduction, the number of plies the null search loses: a base, plus more the deeper the node, plus more the larger the surplus.
4. Passes, and searches the position with the opponent to move, at the depth less the reduction, with the null window from beta - 1 to beta.
5. Returns the result of that search if it is at least beta, and searches the real moves otherwise.

In the following snippet, `position.pass_move()` is the position with the opponent to move, `NULL` marks the null move as `previous`, `reduction(depth, surplus)` is the reduction in plies, null move included, and `allowed` holds the conditions of the section below on when the null move is tried:

```python
    static = evaluate(position)
    if allowed and static >= beta:
        plies = reduction(depth, static - beta)
        v, _ = alpha_beta(position.pass_move(), depth - plies, ply + 1,
                          -beta, -beta + 1, NULL)
        v = -v
        if v >= beta:
            return (beta if is_proven(v) else v), []
```

`is_proven(v)` tells whether `v` is a proven result, a mate or a tablebase win. Such a result found after a pass may exist only because the opponent moved twice, so the search returns beta instead.

## Passing as a lower bound

The procedure rests on an observation that holds in almost every position: having the move is an advantage, since some move improves the position of the side to move. A pass is then a lower bound on what the side to move can do. When the opponent, given a free move, still cannot bring the position below beta, a real move would almost surely keep it at least beta too. Where the observation fails, in [zugzwang](https://en.wikipedia.org/wiki/Zugzwang), the null move fails with it, and the last section shows how engines guard against it.

The same observation explains the gate of step 1. A pass almost always lowers the evaluation, so when the static evaluation is already below beta, the pass starts below the bar and rarely ends above it, and the null search would be wasted.

## The reduction

The null search needs to show only that the position is far above beta, not by how much, and a shallow search shows that when the surplus is large. A null window, as the chapter on null windows shows, answers this yes-or-no question at the lowest cost.

The first engines to use the null move reduced by a fixed 2 plies, on top of the null move's own ply. Modern engines add two terms. The first grows with the depth: a deep node can afford to lose more plies and still see far. The second converts the surplus into plies, one ply for each so many centipawns, up to a cap: a large surplus needs less depth to confirm. The total is capped so that the null search keeps at least one ply.

## When the null move is tried

A pass is a lower bound only when passing would not help the side to move, and the search tries the null move only where that is likely:

- **Not at the root.** The root must return a real move to play.
- **Not in check.** A side in check must answer it; passing would leave its king capturable.
- **Not after a null move.** Two passes in a row hand the position back unchanged, two plies shallower, and prove nothing.
- **Not at a shallow depth.** The reduced search would have nothing left to search.
- **Not when the side to move has only pawns besides its king.** In zugzwang, every move worsens the position of the side to move, and passing, were it legal, would be its best move; the null move then proves a result that no real move keeps. The search cannot tell zugzwang without searching, so engines skip the null move where it is common: in endgames where the side to move has only pawns and its king, and therefore no piece but its king to waste a [tempo](https://en.wikipedia.org/wiki/Tempo_(chess)) with.
