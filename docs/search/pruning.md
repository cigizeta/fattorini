---
title: Pruning
---

Alpha-beta prunes only what cannot change the result: a move it skips is proven worse than one already searched. Most of the tree that remains is still made of lines no player would choose, and a search cannot prove that without searching them. The techniques of this chapter skip them on a guess instead. Each trusts something cheap, such as the static evaluation, a count of moves, a history, or a shallow search, to stand in for a search it does not make. The guess is sometimes wrong, and a pruned line may hold the best move. Engines accept the risk because the time saved on bad lines buys more depth on good ones, and depth wins more games than the pruning loses.

One technique is the exception. Mate distance pruning makes no guess: it skips a node only when the distance to a mate already found proves that the node cannot change the result. The chapter opens with mate distance pruning. The other techniques follow by what they skip: a whole node, or one move.

## Mate distance pruning

The chapter on terminal positions scored a mate at ply p as M - p for the side that mates, and -(M - p) for the side mated. That scoring alone bounds what a node at ply p can be worth. At best, the side to move mates on its next move, at ply p + 1, which is worth M - (p + 1). At worst, the side to move is checkmated where it stands, which is worth -(M - p). [Mate distance pruning](https://www.chessprogramming.org/Mate_Distance_Pruning) narrows the window to these bounds, and returns at once if the window closes:

```python
    if ply > 0:
        alpha = max(alpha, -(MATE - ply))
        beta = min(beta, MATE - (ply + 1))
        if alpha >= beta:
            return alpha, []
```

The window closes only after the search has found a mate elsewhere in the tree. Once the search has found a mate in 5 plies, a node at ply 7 cannot mate sooner than ply 8, so nothing below that node can improve on the mate already found. The same holds for the side being mated, once the search has found a longer defense. Like alpha-beta, mate distance pruning never changes the result. Mate distance pruning saves little in ordinary positions, but in a mating attack it keeps the search from exploring longer mates after the search has found a short one.

Mate distance pruning does not run everywhere. The search does not apply it at the root, which must return a real move to play, while a node that returns at once has none. It runs after the checks for a draw, since a drawn position is worth 0 whatever the window. Quiescence search leaves it out: its nodes are the most numerous, and they rarely end in a mate.

## Pruning a node

Three techniques decide, before the move loop, that a node needs no full search. With the null move, they run in order, from the cheapest test to the costliest:

1. **Reverse futility pruning:** the static evaluation is at least beta plus a margin, and the node returns the static evaluation.
2. **Razoring:** the static evaluation is far below alpha, and the node returns the result of a quiescence search.
3. **The null move:** the static evaluation is at least beta, and the node returns if a pass, followed by a reduced search, still fails high.
4. **ProbCut:** for each capture whose static exchange evaluation, added to the static evaluation, is at least beta plus a margin, a shallow search checks whether the capture still fails high against that raised beta, and the node returns at the first that does.
5. **The move loop,** when none of the four has returned.

A node whose static evaluation is at least beta therefore meets reverse futility first, which costs nothing, then the null move, which costs a reduced search, then ProbCut, which costs a shallow search of a few captures, and only then the full search. Reverse futility pruning and razoring exclude each other: no static evaluation is both far above beta and far below alpha.

None of the four tests runs at the root or in check. The root must return a real move to play, and a node pruned whole returns none. A side in check must answer the threat, often with a single move, and its static evaluation ignores that threat.

### Reverse futility pruning

A node whose static evaluation is far above beta will almost surely fail high: the opponent would need to win back the whole surplus, and without a tactic the opponent wins back little in each ply. [Reverse futility pruning](https://www.chessprogramming.org/Reverse_Futility_Pruning) returns the static evaluation when the static evaluation is at least beta plus a margin, and searches no move at all. The margin grows with the depth, about a pawn for each ply, since a deeper search gives the opponent more plies to win the surplus back.

Like the null move, reverse futility pruning bets that the side to move has a move that keeps the position where it is. It bets without a search, and engines therefore use it only at shallow depths, a few plies from the leaves. With more search left, the search can find too much for a static evaluation to stand in for that search, however wide the margin.

### Razoring

[Razoring](https://www.chessprogramming.org/Razoring) asks the opposite question, against alpha. A node whose static evaluation is far below alpha will almost surely fail low: no quiet move wins back that much, and only a capture might. The search then drops to quiescence search, as if the depth were zero, and returns its result. The margin again grows with the depth, about a pawn for each ply that a quiet move could gain, and a little more for the threats that quiescence search cannot see. The margin grows fast enough that razoring needs no depth limit of its own: at a large depth, no static evaluation is that far below alpha.

Razoring stays off when alpha is a proven win, a mate or a tablebase win. Beside such an alpha, any ordinary evaluation looks hopeless, and razoring would hand quiescence search a node whose quiet moves might deliver the mate.

Reverse futility pruning and razoring read the same static evaluation. In the following snippet, `static` is the static evaluation of the position, `in_check` tells whether the side to move is in check, `is_proven(v)` tells whether `v` is a proven win for the side to move, and `quiescence(position, alpha, beta)` is the quiescence search:

```python
    prunable = ply > 0 and not in_check
    static = evaluate(position)
    if (prunable and depth <= SHALLOW
            and static - REVERSE_MARGIN * depth >= beta):
        return static, []
    if (prunable and not is_proven(alpha)
            and static < alpha - RAZOR_MARGIN * depth):
        return quiescence(position, alpha, beta), []
```

### ProbCut

[ProbCut](https://www.chessprogramming.org/ProbCut) trusts a shallow search rather than a static evaluation. ProbCut rests on the observation that the result of a deep search is close to the result of a shallow search of the same position, with an error that rarely exceeds a known margin. If a shallow search fails high against beta plus that margin, the deep search would almost surely fail high against beta, and the node can return without the deep search.

Chess engines search, for this test, only the captures whose static exchange evaluation, added to the static evaluation, is at least the raised beta, each searched with a null window, a few plies shallower than the node. The first that fails high ends the node, so the likeliest are tried first: the transposition-table move, if it is a capture, then the others in MVV-LVA order. ProbCut runs only from a minimum depth, where the shallow search still has plies to search, and not when beta is a proven win, which no shallow search can confirm. In the following snippet, `static` is the static evaluation of the position, `in_check` tells whether the side to move is in check, `is_proven(v)` tells whether `v` is a proven win for the side to move, `tt_move` is the move the transposition table holds for the position, if any, and `see(position, move)` is the static exchange evaluation of the move:

```python
    raised = beta + PROBCUT_MARGIN
    if (ply > 0 and not in_check and depth >= PROBCUT_DEPTH
            and not is_proven(beta)):
        captures = sorted(position.captures(),
                          key=lambda m: (m == tt_move, mvv_lva(m)),
                          reverse=True)
        for move in captures:
            if see(position, move) >= raised - static:
                v, _ = alpha_beta(position.play(move),
                                  depth - PROBCUT_REDUCTION, ply + 1,
                                  -raised, -raised + 1, move)
                v = -v
                if v >= raised:
                    return v, []
```

## Pruning a move

Four techniques skip single moves inside the move loop. Three of them skip only quiet moves, whose effect the static evaluation and the histories can guess; a capture changes the material, which a guess misjudges more often.

All four share four exceptions:

- **The first move of a node.** A node that skips every move has no result to return, so the search always tries the move the ordering trusts most.
- **The root.** The root must return the best move, so it searches every legal move.
- **A side with only pawns and its king.** Such a side has few moves, and the one that saves or wins the game is often a quiet king move, the kind every guess here would skip.
- **A side already facing a proven loss.** When the best result so far is a mate or a tablebase loss against the side to move, a move the ordering disliked may be the one defense left.

### Futility pruning

[Futility pruning](https://www.chessprogramming.org/Futility_Pruning) is reverse futility seen from inside the loop. When the static evaluation plus a margin is still at most alpha, a quiet move would have to gain more than the margin to raise alpha, and few do; the search skips the move. The margin is wider than reverse futility's, although the question mirrors it, because the cost of an error differs: a wrong reverse-futility cut misjudges one node, while a wrongly skipped quiet move may be the best move of the node, lost for good. Like reverse futility, futility pruning acts only at shallow depths, and never in check, where the static evaluation ignores the threat. Futility pruning stays off when alpha is a proven win, as razoring does, since beside such an alpha every quiet move looks futile, the one that delivers the mate included.

### Late-move pruning

Move ordering puts the moves most likely to fail high first. When a node has tried many moves without a cutoff, the quiet moves left are those the ordering liked least, and [late-move pruning](https://www.chessprogramming.org/Futility_Pruning#MoveCountBasedPruning), also called move-count pruning, skips them. The number of moves tried before late-move pruning starts grows with the square of the depth, so that it prunes hard near the leaves and hardly at all where much search is left.

The count also depends on whether the side to move is improving: whether its static evaluation is higher than at its previous turn, two plies earlier. A side whose position is getting better is more likely to find a good late move, and the search tries more of them, often twice as many.

### History pruning

The quiet history ranks every quiet move by how often it has failed high across the whole search, as the chapter on move histories showed. History pruning skips a quiet move whose entry in the quiet history is far below zero: a move that has failed many times elsewhere will probably fail here too. The threshold grows with the depth, as the quiet history's bonus does, so that a move needs a longer record of failures to be skipped where more search is left.

Late-move pruning and history pruning both judge a move by the ordering, but they read different evidence. Late-move pruning reads where the move stands among this node's moves; history pruning reads the move's own record across the search. A move can fail either test, both, or neither.

### SEE pruning

Static exchange evaluation measures the material a move wins or loses on its target square, for a quiet move as much as for a capture. SEE pruning skips a move that loses more material than a margin allows, and, unlike futility, late-move, and history pruning, it skips captures too. The margin grows with the depth, since a deeper search has more plies to find compensation for the material, such as an attack or a passed pawn. SEE counts material exactly, for one square, so it needs no depth limit: a move that hangs a piece near the root is as bad as one that hangs it near the leaves, and only the margin changes.

A move that gives check escapes SEE pruning: the check may win more than the material it gives up, and the search gives such moves more depth, not less, as the next chapter, on reductions and extensions, shows.

In the following snippet, `static` is the static evaluation of the position, `in_check` tells whether the side to move is in check, `best` is the best result the node has found so far, `is_proven(v)` tells whether `v` is a proven win for the side to move, `position.has_pieces()` whether the side to move has a piece besides its pawns and king, `i` counts the moves the node has tried, `improving` tells whether the side to move is improving, `late_moves(depth, improving)` is the count of moves late-move pruning allows, and `history(position, move)` is the move's entry in the quiet history:

```python
    prunable = ply > 0 and position.has_pieces() and not is_proven(-best)
    for i, move in enumerate(ordered_moves(position)):
        if prunable and i > 0:
            quiet = position.is_quiet(move)
            if (quiet and not in_check and depth <= SHALLOW
                    and not is_proven(alpha)
                    and static + FUTILITY_MARGIN * depth <= alpha):
                continue
            if quiet and i >= late_moves(depth, improving):
                continue
            if quiet and history(position, move) < -HISTORY_LIMIT * depth ** 2:
                continue
            if (not position.gives_check(move)
                    and see(position, move) < -SEE_MARGIN * depth):
                continue
```
