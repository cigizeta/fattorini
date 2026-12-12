---
title: Move ordering
---

Alpha-beta skips the most when it searches the best move first, but the best move is known only after the search. Move ordering tries to guess which move is best. Before searching a position, it ranks the moves by hints that cost almost nothing, such as a move the search found before, a capture of a valuable piece, or a move that refuted a neighboring position.

## Why every move is ranked

The move tried first is often not the best one. Every move searched before the best one costs a whole subtree, so the second move tried matters almost as much as the first, and so does the third. Move ordering therefore ranks every move, not just the first.

## The transposition-table move

The transposition table holds the best move found the last time a position was searched. That move comes first: the best move of a shallower search is very often the best of a deeper one. When it refutes the opponent's move, the node ends without generating any other move.

## Captures

Captures come next. A capture changes the material at once, and a move that wins material is the likeliest to refute the opponent's move. Among captures, MVV-LVA orders by most valuable victim, then by least valuable attacker: pawn-takes-queen comes first, queen-takes-pawn comes last. Taking the most valuable piece wins the most if the capture stands, and taking with the cheapest piece loses the least if it does not. A promotion counts as a capture of the promoted piece's value, less the pawn that turns into it.

## Killer moves

A killer move is a quiet move that made a position fail high, remembered so that the search tries it early in the next position at the same ply. A quiet move that refuted one position often refutes its siblings too, the other positions at the same ply, reached by another move of the opponent. A threat to mate, or to win a piece, rarely depends on which move the opponent wasted.

The [killer heuristic](https://en.wikipedia.org/wiki/Killer_heuristic) keeps two killers for each ply. When a quiet move makes a position fail high, it becomes the first killer at that ply, the old first killer becomes the second, and the old second is forgotten. Captures never become killers, since MVV-LVA already orders them. The search tries the killers right after the captures. They last for the whole search, from one iteration of iterative deepening to the next.

## The other moves

The remaining quiet moves come last. In what order is the subject of the next chapter, on move history.

## Generating in stages

Generating every move of a position takes time, which is wasted when the first move tried ends the search of the position. The search therefore generates its moves in stages, each only when the search reaches it. The transposition-table move needs no generation. The captures are generated and sorted next, the killers are taken from their table, and the quiet moves are generated last. A position whose search ends on the transposition-table move generates nothing at all.

## The search with move ordering

The following snippet is the alpha-beta of the chapter on the transposition table, with its moves taken from `ordered_moves` and its killers stored. In it, `ordered_moves` yields the moves of a position in this chapter's order and in stages, `killers` lists the two killers of each ply, and `position.is_quiet(move)` tells whether a move neither captures nor promotes.

```python
def alpha_beta(position, depth, ply, alpha, beta):
    if depth == 0 or position.is_terminal():
        return evaluate(position)
    entry = lookup(position.key)
    if entry is not None and entry.depth >= depth:
        v = from_table(entry.evaluation, ply)
        if entry.bound == EXACT:
            return v
        if entry.bound == LOWER and v >= beta:
            return v
        if entry.bound == UPPER and v <= alpha:
            return v
    tt_move = entry.move if entry is not None else None
    original_alpha = alpha
    best = -inf
    for move in ordered_moves(position, tt_move, killers[ply]):
        v = -alpha_beta(position.play(move), depth - 1, ply + 1, -beta, -alpha)
        if v > best:
            best, best_move = v, move
        alpha = max(alpha, v)
        if alpha >= beta:
            if position.is_quiet(move) and move != killers[ply][0]:
                killers[ply] = [move, killers[ply][0]]
            break
    if best <= original_alpha:
        bound = UPPER
    elif best >= beta:
        bound = LOWER
    else:
        bound = EXACT
    store(position.key, best_move, depth, to_table(best, ply), bound)
    return best
```

Two places change. The loop takes its moves from `ordered_moves`, which now puts the table's move first, in place of the lines that moved it to the front of the list.

The killers are stored when a move fails high. A capture is not stored, since MVV-LVA already tries the captures early. A quiet move is compared with the first killer of its ply. If it is the first killer, the table already holds it, and nothing changes. If it is not, it becomes the first killer, the old first killer becomes the second, and the old second is dropped.

## Limits

MVV-LVA judges a capture by its victim and its attacker alone. A queen that takes a pawn defended by another pawn loses the queen, yet it comes before every quiet move. A later chapter shows how the search recognizes such a capture and moves it to the back.

Every hint is a guess. The transposition-table move may come from a search too shallow to trust, and a killer from a sibling where the position differed in the way that mattered. A bad guess costs mostly time: alpha-beta alone returns the same evaluation in any order, after searching more of the tree. The transposition table, and the pruning of later chapters, make the result depend on the order as well.
