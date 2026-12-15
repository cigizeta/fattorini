---
title: The transposition table
---

The same position is often reached by different orders of moves: 1. Nf3 d5 2. d4 and 1. d4 d5 2. Nf3 lead to the same board. Such a transposition is common in the game tree, where every order of the same moves is searched, and alpha-beta searches the position again each time it is reached. A transposition table remembers what the search learned about each position it searched, so that a position reached again costs a lookup instead of a search.

## What an entry holds

The table is a hash table, indexed by the position's Zobrist key. Each entry holds:

- **The key,** or enough of it to tell this position from another that lands in the same slot.
- **The evaluation** the search returned.
- **The bound:** whether that evaluation is exact, a lower bound, or an upper bound.
- **The depth** the position was searched to.
- **The best move,** the move that produced the evaluation, or the one that caused the cutoff.

The bound is needed because alpha-beta rarely returns an exact evaluation. As the chapter on alpha-beta showed, a result strictly between alpha and beta is exact; a result at or above beta fails high, and is a lower bound; a result at or below alpha fails low, and is an upper bound. The entry records which of the three it stored, since each one answers a different question later.

The key forgets how the position was reached. The Zobrist key hashes the pieces, the side to move, the castling rights, and the en passant square, but neither the fifty-move counter nor the positions played before. Two paths to the same board may then differ in what the rules of the game allow next: a repetition that is a draw along one path is not along another, and the fifty-move rule may end the game sooner along one of them. An entry stored along one path is then wrong along the other. Engines accept this error, rare in practice: a key that hashed the counter and the history would almost never match, and leave few positions to share.

## Using an entry

When the search reaches a position, it looks it up before searching. An entry can end the search of the position at once, provided it was searched at least as deep as the search now asks: a shallower entry knows less than the search would find. A deep enough entry ends the search in two cases:

- **A lower bound or an exact evaluation at or above beta** proves a fail-high: the position is worth at least beta, whatever its other moves are worth.
- **An upper bound or an exact evaluation at or below alpha** proves a fail-low: the position is worth at most alpha.

An entry found deeper than the search asked for may end the search with a better evaluation than the depth alone would find. That is welcome, but it makes the search depend on the order in which it visits positions: two searches of the same position may disagree, and results are hard to reproduce.

Otherwise, the entry still holds its best move, and the search tries it first. The best move of a shallower search is very often the best move of a deeper one, and alpha-beta skips the most when the best move comes first. This is how iterative deepening pays for its earlier iterations deep in the tree, and not only at the root: each iteration finds, in the table, the best moves of the iteration before.

The following snippet is the last alpha-beta of the chapter on alpha-beta, with a lookup before the moves and a store after them. In it, `ply` counts the plies from the root. The sections below complete it: `from_table` and `to_table` under mate distances, `lookup` and `store` under replacement.

```python
def alpha_beta(position, depth, ply, alpha, beta):
    if depth == 0 or position.is_terminal():
        return evaluate(position), []
    entry = lookup(position.key)
    if entry is not None and entry.depth >= depth:
        v = from_table(entry.evaluation, ply)
        if entry.bound in (EXACT, LOWER) and v >= beta:
            return v, []
        if entry.bound in (EXACT, UPPER) and v <= alpha:
            return v, []
    moves = position.moves()
    if entry is not None and entry.move in moves:
        moves.remove(entry.move)
        moves.insert(0, entry.move)
    original_alpha = alpha
    best, best_line = -inf, []
    for move in moves:
        v, line = alpha_beta(position.play(move), depth - 1, ply + 1,
                             -beta, -alpha)
        v = -v
        if v > best:
            best, best_line = v, [move] + line
        alpha = max(alpha, v)
        if alpha >= beta:
            break
    if best <= original_alpha:
        bound = UPPER
    elif best >= beta:
        bound = LOWER
    else:
        bound = EXACT
    store(position.key, best_line[0], depth, to_table(best, ply), bound)
    return best, best_line
```

An entry that ends the search returns no line, so the line stops at its position. This never happens on the principal variation: it can be proved that every position on it returns a result strictly between its alpha and beta, and an entry ends the search only with a result at or beyond them.

The table's move goes first only if it is among the legal moves. A move names its squares, not the position it was found in, and an entry from another position that shares the key, or the part of it the entry keeps, holds a move that may be illegal here.

The bound is decided against the window the position was searched with, `original_alpha`, not against `alpha`, which the loop may have increased.

## Why fail-soft bounds are worth more

A stored bound is used later with another window. The position is reached again by another order of moves, or in the next iteration, and its window is rarely the one it was searched with.

A fail-hard search stores beta itself after a fail-high. Reached again, the position ends its search only if the new beta is at or below the old one. A fail-soft search stores the best evaluation it found, which may lie well above beta: a lower bound of +300, rather than a beta of +50, ends the search for every new beta up to +300. The same holds for a fail-low, mirrored. A tighter bound ends more searches, and so the table repays fail-soft more than any other part of the search.

## Mate distances

An evaluation of mate counts the plies from the root to the mate, so that a nearer mate is worth more than a farther one. A position reached at another ply is a different distance from the root, and an evaluation stored as it was would be wrong there. The search therefore stores a mate's distance from the position itself, and converts it back to a distance from the root when it reads the entry. A tablebase result counts its plies from the root too, and is stored the same way. Its entry is stored at the greatest depth, so that every later lookup trusts it: its result does not depend on how deep the search went.

In the following snippet, a mate at a distance `ply` from the root is worth `MATE - ply` to the side that mates, and `ply - MATE` to the side mated, and a tablebase win `T - ply`, as the chapter on endgame tablebases showed; every evaluation beyond `PROVEN_BOUND`, either sign, is a mate or a tablebase result:

```python
def to_table(v, ply):
    if v > PROVEN_BOUND:
        return v + ply
    if v < -PROVEN_BOUND:
        return v - ply
    return v


def from_table(v, ply):
    if v > PROVEN_BOUND:
        return v - ply
    if v < -PROVEN_BOUND:
        return v + ply
    return v
```

## Replacement

The table is far smaller than the tree: it is an array of slots, and a position's key picks its slot. Many positions share each slot, so a new entry must decide whether it replaces the one already there. The decision weighs what each entry is worth:

- **Depth:** a deeper entry cost more to find, and ends more searches.
- **Exactness:** an exact evaluation ends the search on either side of the window, a bound on one side only.
- **Age:** an entry from an earlier search, made for an earlier move of the game, is less likely to be reached again.

Engines tag each entry with the search that wrote it, so that an old entry gives way even to a shallower one. In the following snippet, `table` is a list of slots, each `None` or an entry, and `search` counts the searches of the game, one for each move the engine plays:

```python
def lookup(key):
    entry = table[key % len(table)]
    return entry if entry is not None and entry.key == key else None


def store(key, move, depth, evaluation, bound):
    old = table[key % len(table)]
    if (old is None or old.search != search or bound == EXACT
            or depth >= old.depth):
        table[key % len(table)] = Entry(key, move, depth, evaluation,
                                        bound, search)
```

The entry keeps its key, so that `lookup` can tell its own position from another that shares the slot. Two positions may still share a key, or the part of it the entry keeps. With 64-bit keys, such a collision is rare enough that engines do not guard against it beyond the legality check on the entry's move. Many engines also give each slot several entries, a bucket, and replace the least valuable entry in it.