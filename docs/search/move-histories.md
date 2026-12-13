---
title: Move histories
---

The quiet moves come last in the move ordering, after the transposition-table move, the captures, the killers, and the counter move, and they are most of the moves of a position. Nothing in a quiet move itself says whether it is good: it captures nothing, and what it threatens takes a search to see. The search therefore learns their order from its own past. The move histories reward the quiet moves that made positions fail high, anywhere in the tree, and rank the quiet moves of each new position by their rewards.

## Quiet history

The [history heuristic](https://www.chessprogramming.org/History_Heuristic) keeps a table of numbers, the quiet history, with one entry for each kind of move. A quiet move that makes a position fail high earns a bonus in its entry, and the search tries the quiet moves of every position in the order of their entries, the highest first. A killer remembers one move at one ply; the quiet history remembers every quiet move, at every ply, for the whole search.

An entry must stand for a move loosely enough that one position teaches another. The quiet history takes the move's backbone, the square it leaves and the square it reaches, with one table for each side, and is indexed as `[side][from][to]`. g1f3 then shares one entry in every position where White plays it.

A cutoff near the root says more than one deep in the tree: a search at depth 10 refutes a whole subtree, while one at depth 1 looks a single ply ahead. The bonus therefore grows with the depth. The original bonus was the depth squared; modern engines more often use a bonus that grows linearly with the depth up to a cap.

### Penalizing the moves that failed

A cutoff tells the search which quiet move worked, and also which quiet moves did not. Every quiet move searched before the one that failed high was tried and did not refute the opponent. Each of them receives a penalty, often as large as the bonus. A move that is often tried and seldom works then sinks below the moves that have never been tried.

### Gravity

Left alone, bonuses grow without end, and a move that worked early in the search would keep its rank long after it stopped working. Most modern engines therefore shrink each entry toward 0 before adding a bonus to it. In the following snippet, `table[key]` is the entry, `bonus` is positive for a bonus and negative for a penalty, and `ceiling` is the table's own bound:

```python
def update(table, key, bonus, ceiling):
    table[key] += bonus - table[key] * abs(bonus) / ceiling
```

The update scales the entry by `1 - abs(bonus) / ceiling`, then adds the bonus: the larger the bonus or penalty, the more of the old entry it erases. Old cutoffs fade as new ones arrive, and the table follows what the search finds now. The shrinking also bounds the entry: as long as no bonus or penalty exceeds `ceiling` in size, the entry stays between `-ceiling` and `ceiling`.

The quiet history learns only from what the search tried. A quiet move that was never searched, because the search pruned it or failed high before reaching it, earns nothing, and stays at the back of the next position too. Gravity keeps this from lasting: a move at the top loses its rank once it fails, and the moves below it get their turn.

## Continuation history

A quiet history entry averages over every position in which its move was played, and positions differ: a knight to f5 that wins in one position may lose a piece in the next, and the entry cannot tell them apart. Whether a quiet move refutes the opponent often depends on what the opponent just played. Continuation history generalizes the counter move of the previous chapter as the quiet history generalizes the killer: instead of one reply to each move, it scores every reply. Its table is indexed as `[previous.piece][previous.to][piece][to]`, the previous move and the move itself, each as the piece that moves and the square it reaches. The piece, read from the board, says more here than the square a move leaves: a pawn to h6 and a knight to h6 answer a bishop on g5 differently. The piece also carries its color, so the table needs no index for the side. The table takes the same bonuses, penalties, and gravity as the quiet history.

Engines often keep several such tables, conditioned on the moves 1, 2, or more plies back: the move 2 plies back is the side's own previous move, which a plan often continues. Each table has far more entries than the quiet history, so each entry sees fewer cutoffs. The tables narrow the context by a few moves; they do not make an entry a judgment of the position.

## Capture history

The same idea orders captures too. Capture history indexes a capture as `[piece][to][captured]`, the moving piece, its destination, and the piece it takes, and adjusts the order that MVV-LVA gives: a capture that keeps failing sinks among the captures, one that keeps working rises.

## Combining the tables

The search orders the quiet moves by a sum of their entries in the quiet history and every continuation table, often weighted. Where a continuation table has no previous move to condition on, as at the root, it adds nothing to the sum. A capture is sorted by its victim's value, scaled so that it outweighs any entry, plus its entry in the capture history.

The strongest engines have dropped the killers and the counter move: their histories, scored over every move and conditioned on the previous ones, came to rank the same moves first. Other engines keep both.

## Updating the tables

The following snippet rewards a move that made a position fail high, and penalizes the moves tried before it, in the quiet history, one continuation table, and the capture history. A quiet move that fails high is rewarded in the quiet tables, and the quiet moves before it are penalized there; a capture that fails high is rewarded in the capture history. Either way, the captures before it are penalized in the capture history: they were tried first, and failed. In the snippet, `side` is the side to move, `move.frm` and `move.to` are the squares a move leaves and reaches, `move.piece` is the piece it moves, `move.captured` the piece it takes, `previous` is the move that led to the position, or `None` at the root, `quiets` and `captures` list the quiet moves and the captures searched before `move`, `bonus(depth)` is the bonus at that depth, and `update` is the update of the section on gravity.

```python
def update_histories(position, move, quiets, captures, previous, side, depth):
    b = bonus(depth)
    quiet = position.is_quiet(move)
    if quiet:
        for m, sign in [(move, 1)] + [(m, -1) for m in quiets]:
            update(quiet_history[side][m.frm], m.to, sign * b, QUIET_CEILING)
            if previous is not None:
                key = (previous.piece, previous.to, m.piece, m.to)
                update(continuation, key, sign * b, CONTINUATION_CEILING)
    rewarded = [] if quiet else [(move, 1)]
    for m, sign in rewarded + [(m, -1) for m in captures]:
        key = (m.piece, m.to, m.captured)
        update(capture_history, key, sign * b, CAPTURE_CEILING)
```

The search calls `update_histories` whenever a move fails high, where it stores the killers, and keeps `quiets` and `captures` for each position, empty at the start: each move it searches there without a cutoff joins one of them.

Within a search, the tables carry over from one iteration of iterative deepening to the next: what a shallow iteration learned orders the next, deeper one. Between moves of the game, engines choose one of three ways:

- **Clear the tables:** each search starts from zero.
- **Keep them as they are:** gravity alone ages them. Gravity, though, acts only on an entry that is updated, and many entries of the last position are never updated again: a move that ranked high there keeps its rank in the new position on stale evidence. Few engines do this.
- **Keep them, scaled down:** every entry shrinks once, for example by half, before the next search. This is gravity applied to every entry, updated or not. The new search starts from the old ranking, and its own bonuses soon outweigh it.
