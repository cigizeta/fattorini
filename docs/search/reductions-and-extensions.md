---
title: Reductions and extensions
---

Alpha-beta searches every move it does not prune to the same depth. Moves differ, however: a late quiet move in a well-ordered node rarely matters, and a check or a forced reply often decides the game. Pruning answers the first kind with a hard choice, to search a move or skip it. Reductions and extensions answer more softly: they change how deep a move is searched. A reduction searches a move fewer plies deep, on the guess that the move is bad; an extension searches a move more plies deep, on the guess that the move is critical. A reduced move is still searched, so a wrong guess can still be caught: when the shallow search shows the move to be good after all, the move is searched again at full depth.

The chapter covers reductions first, by what they reduce: a whole node, then one move. Extensions follow, the singular extension last.

## Internal iterative reductions

The transposition-table move is the first move a node tries, and the move most likely to fail high. A node with no transposition-table move has lost its best guess. Such a node orders its moves worse, and searches more of them.

[Internal iterative reductions](https://www.chessprogramming.org/Internal_Iterative_Reductions) search such a node 1 ply shallower. The shallower search costs less, and it still stores a move for the position. At the next iteration, iterative deepening returns to the position with that move to try first, at the full depth. Like the node tests of the previous chapter, internal iterative reductions run only below the root, and only from a minimum depth, usually 4 plies, where a poorly ordered search costs enough to matter:

```python
    if ply > 0 and tt_move is None and depth >= IIR_DEPTH:
        depth -= 1
```

## Late move reductions

Move ordering puts the moves most likely to fail high first, and in a node that fails high, the first move usually does. The later moves are mostly searched only to prove them worse, and a null window already makes that proof cheap. [Late move reductions](https://www.chessprogramming.org/Late_Move_Reductions) (LMR) make it cheaper still: a late quiet move is searched with the null window and a reduced depth. A fail-low proves the move worse at the reduced depth, and the search trusts that proof and moves on. A fail-high means the guess was wrong, and the move is searched again at full depth.

Late-move pruning, in the previous chapter, skips the latest quiet moves outright. Late move reductions act on the moves before them, which are not bad enough to skip, and they lose less when they guess wrong, since a re-search can still find a good move.

### How much to reduce

The reduction grows with the depth and with the number of moves already tried, both slowly. Engines take the product of their logarithms: a move tried late at a large depth loses several plies, while an early move near the leaves loses one or none. In the following snippet, `depth` is the depth of the node, and `i` the index of the move among those the node has tried:

```python
def reduction(depth, i):
    return int(math.log(depth) * math.log(i) / LMR_DIVISOR)
```

Engines refine this formula, reducing a move less or more on further evidence, such as its entry in the quiet history; this chapter skips those refinements.

The search caps the reduction so that a reduced move keeps at least 1 ply: when calling recursively for the reduced search of the move, the search passes `max(1, depth - 1 - reduction(depth, i))` as the depth.

### Which moves are not reduced

Late move reductions spare the moves whose effect is hardest to guess:

- **The first move of a node,** which the ordering trusts most, and which principal variation search gives the full window.
- **Captures and promotions,** whose change in material the search must see in full. Strong engines reduce late captures too, but less than quiet moves.
- **A move that gives check,** which the next section extends instead; a move cannot be reduced and extended at once.
- **Every move of a side in check,** whose few legal moves are all answers to the threat.
- **A node at a small depth,** usually below 3 plies, where a reduction would leave nothing to search.

Unlike pruning, late move reductions may apply at the root: a reduced move is still searched, and a re-search restores its depth if it proves good.

### Reduced search and re-search

Late move reductions fit into principal variation search, from the chapter on null windows. A reduced move is searched up to three times, each search only if the one before it fails high:

1. **The reduced search,** with the null window, at the reduced depth.
2. **The full-depth search,** with the null window, at depth - 1.
3. **The full-window search,** at depth - 1, only when the full-depth search returns a result strictly between alpha and beta.

Most late moves fail low on the reduced search, and never pay for the other two.

## Check extensions

A move that gives check forces a reply, and often starts a sequence of forced moves that decides the game: a mating attack, or a combination that wins material. The static evaluation misjudges such a sequence, and a search that ends in the middle of it misjudges it too. A [check extension](https://www.chessprogramming.org/Check_Extensions) searches a move that gives check 1 ply deeper, so that the sequence ends, or the threat proves empty, before the depth runs out.

A check costs the opponent little to answer, since the replies to a check are few, and the extension therefore costs little. Some engines extend not the move that gives check but every node in check, where the side to move has only those few replies; the effect is the same.

An extension can grow the search without limit: a side that can give check after check would extend at every ply. Engines bound the total, for example by stopping extensions once the ply is twice the depth of the iteration.

## Singular extensions

A check is one sign that a move is critical. A [singular extension](https://www.chessprogramming.org/Singular_Extensions) looks for a stronger sign: a move much better than every alternative, so that the node depends on that one move alone. Such a move is singular, and a mistake in its search costs the whole node, so the search gives it 1 more ply.

Proving a move singular takes a search, and engines test only the transposition-table move, the likeliest candidate. The transposition table already holds a lower bound on that move, from an earlier search at nearly the same depth. The test computes the singular beta as the table's evaluation of the move minus a margin, the margin growing with the depth, and searches the node itself once more: at half the depth, with the null window at the singular beta, and without the transposition-table move. That one search asks whether any of the remaining moves is at least the singular beta:

- **If the result is below the singular beta,** no other move comes close to the transposition-table move: the move is singular, and the search extends it.
- **If the result is at least the singular beta and at least the node's beta,** another move is at least the node's beta, and the transposition-table move, the best move of an earlier search, probably is too. A node with two moves at least beta will almost surely fail high, and the search returns the result without searching further. This cut is called [multi-cut](https://www.chessprogramming.org/Multi-Cut).
- **If the result is at least the singular beta but below the node's beta,** the transposition-table move has rivals close to it, none of them shown to be at least the node's beta, and the search goes on without an extension.

Some engines refine these outcomes: they extend a move by 2 or 3 plies when the result falls far below the singular beta, and reduce the transposition-table move, a negative extension, when the test finds it rivals. This chapter skips those refinements.

The test runs only when the table's evidence is sound: the entry holds a lower bound or an exact evaluation, it was stored at a depth at most a few plies below the node's, and its evaluation is not a proven win, which no shallow search can confirm. The test also runs only from a minimum depth, and not at the root, which searches every move anyway, nor inside its own search, where the excluded move is already in question.

In the following snippet, `tt_move`, `tt_value`, `tt_depth`, and `tt_bound` are the transposition-table entry of the position, `LOWER` marks a lower bound and `EXACT` an exact evaluation, `is_proven(v)` tells whether `v` is a proven win for the side to move, and `excluded` is a move to leave out. The snippet assumes a version of `alpha_beta`, not written here, that takes `excluded` as one more argument and skips that move in its move loop; `excluded` is `None` when the search leaves out no move:

```python
    singular = False
    if (ply > 0 and excluded is None and depth >= SINGULAR_DEPTH
            and tt_bound in (LOWER, EXACT) and tt_depth >= depth - 3
            and not is_proven(tt_value)):
        singular_beta = tt_value - SINGULAR_MARGIN * depth
        v, _ = alpha_beta(position, (depth - 1) // 2, ply,
                          singular_beta - 1, singular_beta,
                          prev_move, excluded=tt_move)
        if v < singular_beta:
            singular = True
        elif v >= beta:
            return v, []
```

The search without the transposition-table move does not search a child: it runs on the node's own position, at the same ply, and with no `v = -v`, since the side to move is the same. In the move loop, the transposition-table move then gets 1 more ply when `singular` is true.
