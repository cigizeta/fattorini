---
title: Time management
---

A game is played on a clock, and the engine must spread its time over moves it has not seen yet. A move searched too briefly is weak; a move searched too long steals time from the moves after it. Iterative deepening, from an earlier chapter, lets the search stop after any iteration and still play a move. Time management decides when to stop.

## Two limits

Before every move, the engine is given its time left and its increment, the time added after each move. From them it computes two limits:

- **The soft limit** is the time the engine means to spend. It is checked between iterations, before the engine starts a new one.
- **The hard limit** is the time the engine must never exceed. It is checked during an iteration: once it has passed, the search stops at once and plays the best move of the last iteration that finished.

Both limits are a share of the time left plus a share of the increment:

```python
soft = SOFT_SHARE * time_left + INCREMENT_SHARE * increment
hard = HARD_SHARE * time_left + INCREMENT_SHARE * increment
```

`SOFT_SHARE` is small, a few percent: the engine expects many more moves, and gives each one a small part of its time. `HARD_SHARE` is large, often three quarters: the hard limit only guards against a search that runs away, and must leave enough time for the moves after it. `INCREMENT_SHARE` is most of the increment, often three quarters, since the increment returns after every move. Neither limit may exceed the time left. Engines often let `SOFT_SHARE` grow with the number of moves played: early in the game, many moves remain, and each gets a smaller share.

Once the soft limit has passed, the engine starts no new iteration and plays the best move of the last one. An iteration started just before the soft limit may run well past it, since each iteration costs several times the one before; the hard limit stops it if it runs too long, and its work is thrown away.

## Refinements

Engines refine the soft limit after every iteration, by multiplying it by a factor read from the search. Two signals carry most of the idea:

- **Move stability:** when the best move does not change from one iteration to the next, the engine allocates less time.
- **Score stability:** when the evaluation changes little from one iteration to the next, the engine allocates less time.

In both cases more search would hardly change the decision, and the time saved goes to later moves. When the best move or the evaluation keeps changing, the factor rises, and the engine searches longer. Engines read further signals, and weigh them differently. The hard limit is never refined: it stays the line the engine must not cross.

The following snippet extends the iterative deepening of an earlier chapter with both limits, computed by the formulas above from the time left and the increment. `clock()` returns the current time. `search_root` returns the evaluation and the best move, as before, and now takes a deadline, raising `Timeout` once it has passed. `results` lists the evaluation and the best move of every completed iteration, and `factor(results)` compares the last ones to compute the factor. Depth 1 still runs with no deadline, so that there is always a move to play:

```python
def iterative_deepening(position, time_left, increment):
    soft = SOFT_SHARE * time_left + INCREMENT_SHARE * increment
    hard = HARD_SHARE * time_left + INCREMENT_SHARE * increment
    soft = min(soft, time_left)
    hard = min(hard, time_left)
    start = clock()
    deadline = start + hard
    depth = 1
    v, m = search_root(position, depth)
    results = [(v, m)]
    try:
        while True:
            elapsed = clock() - start
            if elapsed >= soft * factor(results):
                break
            depth += 1
            v, m = search_root(position, depth, deadline)
            results.append((v, m))
    except Timeout:
        pass
    v, best_move = results[-1]
    return best_move
```
