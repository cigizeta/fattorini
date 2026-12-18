---
title: Move ordering
---

Alpha-beta skips the most when it searches the best move first, but the best move is known only after the search. Move ordering tries to guess which move is best. Before searching a position, it ranks the moves by hints that cost almost nothing, such as a move the search found before, a capture of a valuable piece, or a move that refuted a neighboring position.

## Why every move is ranked

The move tried first is often not the best one. Every move searched before the best one costs a whole subtree, so the second move tried matters almost as much as the first, and so does the third. Move ordering therefore ranks every move, not just the first.

Every hint is a guess. The transposition-table move may come from a search too shallow to trust, and a killer from a sibling where the position differed in the way that mattered. A bad guess costs mostly time: alpha-beta alone returns the same evaluation in any order, after searching more of the tree. The transposition table, and the pruning of later chapters, make the result depend on the order as well.

## The order

Move ordering searches the moves of a position in this order:

1. The transposition-table move.
2. The good captures.
3. The killer moves.
4. The counter move.
5. The other quiet moves.
6. The bad captures.

### The transposition-table move

The transposition table holds the best move found the last time a position was searched. The best move of a shallower search is very often the best of a deeper one. When it refutes the opponent's move, the node ends without generating any other move.

### The good captures

A capture changes the material at once, and a move that wins material is the likeliest to refute the opponent's move. Among captures, MVV-LVA orders by most valuable victim, then by least valuable attacker: pawn-takes-queen comes first, queen-takes-pawn comes last. Taking the most valuable piece wins the most if the capture stands, and taking with the cheapest piece loses the least if it does not. A promotion counts as a capture of the promoted piece's value, less the pawn that turns into it.

MVV-LVA judges a capture by its victim and its attacker alone. A queen that takes a pawn defended by another pawn loses the queen, yet MVV-LVA would put it before every quiet move. Static exchange evaluation sees the recapture, so move ordering first splits the captures by SEE. A good capture loses at most a margin: it is searched here, in MVV-LVA order. A bad capture loses more, and waits until after the quiet moves. The margin allows for SEE's approximation: a slightly losing capture may still be the best move, for a reason SEE cannot see. Engines tune the margin, and some widen it for a capture that ranks higher.

### The killer moves

A killer move is a quiet move that made a position fail high, remembered so that the search tries it early in the next position at the same ply. A quiet move that refuted one position often refutes its siblings too, the other positions at the same ply, reached by another move of the opponent. A threat to mate, or to win a piece, rarely depends on which move the opponent wasted.

The [killer heuristic](https://en.wikipedia.org/wiki/Killer_heuristic) keeps two killers for each ply. When a quiet move makes a position fail high, it becomes the first killer at that ply, the old first killer becomes the second, and the old second is forgotten. Captures never become killers, since they have an order of their own. The killers last for the whole search, from one iteration of iterative deepening to the next.

### The counter move

A killer is remembered by the ply where it worked, but whether a quiet move refutes the opponent often depends on what the opponent just played. When the opponent's bishop lands on g5, pinning a knight, the move that breaks the pin works only after that move, at whatever ply it comes.

The [counter-move heuristic](https://www.chessprogramming.org/Countermove_Heuristic) remembers, for each move of the opponent, the quiet move that last made a position fail high right after it. Its table is indexed as `[previous.piece][previous.to]`, the piece the opponent moved and the square it reached, and each entry holds one move. Like a killer, it was found in another position.

### The other quiet moves

Their order is the subject of the next chapter, on move histories.

### The bad captures

Move ordering does not skip the bad captures: SEE only approximates, and a capture it judges bad may still be the best move.

## Generating in stages

Generating every move of a position takes time, which is wasted when the first move tried ends the search of the position. The search therefore generates its moves in stages, each only when the search reaches it. The following snippet yields the moves of a position in this chapter's order and in stages. In it, `position.captures()` lists the captures and promotions, `position.quiet_moves()` the other moves, `mvv_lva` ranks a capture, `see(position, move)` is its static exchange evaluation, `MARGIN` the margin of a good capture, `position.is_quiet(move)` tells whether a move neither captures nor promotes, and `tried` lists the stored moves already yielded.

```python
def ordered_moves(position, tt_move, killers, counter):
    tried = [None]
    if tt_move is not None and position.is_legal(tt_move):
        tried.append(tt_move)
        yield tt_move
    bad = []
    for move in sorted(position.captures(), key=mvv_lva, reverse=True):
        if move in tried:
            continue
        if see(position, move) >= -MARGIN:
            yield move
        else:
            bad.append(move)
    for move in killers + [counter]:
        if (move not in tried and position.is_quiet(move)
                and position.is_legal(move)):
            tried.append(move)
            yield move
    for move in position.quiet_moves():
        if move not in tried:
            yield move
    yield from bad
```

Each stage runs only when the search asks for the next move. A position whose search ends on the transposition-table move generates nothing at all.

The transposition-table move, the killers, and the counter move were found in other positions, and only they are checked: a move names its squares, not its position, and may be illegal here. Engines check such a move in two steps: first that it fits the board, its piece on its square, able to reach the other, its flags matching the position; then that it does not leave the king in check, the test every move passes. `position.is_legal` stands for both.

A killer or a counter move must also be quiet here. It was quiet in the position where it failed high, but the same squares may capture in this one, and the move would then be tried twice: once among the captures, once as a killer or counter move.

The later stages generate the stored moves again, and skip them. Each stored move that is yielded joins `tried`, and a move found in a later stage is compared with `tried`, and not tried twice. The same check skips a counter move that is also a killer.

## The search with move ordering

The following snippet is the alpha-beta of the chapter on the transposition table, with its moves taken from `ordered_moves` and its killers and counter moves stored. In it, `ordered_moves` is the generator above, `killers` lists the two killers of each ply, `counter` is the counter-move table, `previous` is the move that led to the position, or `None` at the root, `position.piece_on(square)` is the piece on a square, and `position.is_quiet(move)` tells whether a move neither captures nor promotes.

```python
def alpha_beta(position, depth, ply, alpha, beta, previous):
    if depth == 0 or position.is_terminal():
        return evaluate(position), []
    entry = lookup(position.key)
    if entry is not None and entry.depth >= depth:
        v = from_table(entry.evaluation, ply)
        if entry.bound in (EXACT, LOWER) and v >= beta:
            return v, []
        if entry.bound in (EXACT, UPPER) and v <= alpha:
            return v, []
    tt_move = entry.move if entry is not None else None
    key = None
    if previous is not None:
        key = (position.piece_on(previous.to), previous.to)
    counter_move = counter[key] if key is not None else None
    original_alpha = alpha
    best, best_line = -inf, []
    for move in ordered_moves(position, tt_move, killers[ply], counter_move):
        v, line = alpha_beta(position.play(move), depth - 1, ply + 1,
                             -beta, -alpha, move)
        v = -v
        if v > best:
            best, best_line = v, [move] + line
        alpha = max(alpha, v)
        if alpha >= beta:
            if position.is_quiet(move):
                if move != killers[ply][0]:
                    killers[ply] = [move, killers[ply][0]]
                if key is not None:
                    counter[key] = move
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

Three places change. The loop takes its moves from `ordered_moves`, which now puts the table's move first, in place of the lines that moved it to the front of the list.

The search passes each move down as `previous`, and each position reads its counter move under the piece the opponent moved, found on the board at `previous.to`, and that square. The root has no previous move, and no counter move.

The killers and the counter move are stored when a move fails high. A capture is not stored, since the captures have an order of their own. A quiet move is compared with the first killer of its ply. If it is the first killer, the table already holds it, and nothing changes. If it is not, it becomes the first killer, the old first killer becomes the second, and the old second is dropped. The same quiet move also replaces the counter move of the previous move, whatever it held.