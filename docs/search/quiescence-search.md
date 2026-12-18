---
title: Quiescence search
---

An alpha-beta search that stops at a fixed depth judges every leaf with the evaluation function. A leaf may fall in the middle of an exchange: one side has just taken a piece, and the other will take one back on the next ply. The evaluation function sees a material imbalance that the next ply restores, and misjudges the position. [Quiescence search](https://en.wikipedia.org/wiki/Quiescence_search) extends every leaf with captures alone, until the position is quiet.

## The horizon effect

Suppose the search reaches its depth just after White's queen has taken a knight defended by a pawn. The evaluation function counts material, sees White a knight up, and returns a large evaluation. One ply later, the pawn takes the queen, and White is a queen for a knight down. The search never saw that ply: it lies beyond its horizon.

The error is not random. A search that maximizes over such leaves seeks them out: of all the lines within its depth, it prefers the one that ends in the middle of an exchange, on the ply that flatters it. The same blindness lets a search delay a loss it cannot avoid until the loss falls beyond its horizon, where the search no longer sees it. Both errors are the [horizon effect](https://en.wikipedia.org/wiki/Horizon_effect).

Searching one ply deeper shifts the horizon without removing it. A better search pushes the horizon to quiet positions where the evaluation function can be trusted.

## Searching captures only

At depth 0, alpha-beta does not evaluate the position, but calls quiescence search, which recursively searches only the captures and promotions. Captures run out quickly, since each one takes a piece off the board, so the search ends without a depth to stop it.

Quiet moves are left out because they would make the search as large as the main search, with no depth to stop it. The price is that "quiet" means only "without captures": a position with a quiet threat, a pinned piece, or a pawn about to promote is not quiet in any useful sense, but the evaluation function judges it as if it were.

## Stand pat

A search of captures alone cannot force the side to move to capture: in a real game, it can always play a quiet move instead. Quiescence search models that choice with the stand pat, the position's own static evaluation. The side to move takes the best of the stand pat and every capture that does not lose more than a small margin:

```python
def quiescence(position, alpha, beta):
    if position.in_check():
        best = -inf
        moves = position.legal_moves()
    else:
        stand_pat = evaluate(position)
        if stand_pat >= beta:
            return stand_pat
        best = stand_pat
        alpha = max(alpha, stand_pat)
        good = [m for m in position.captures() if see(position, m) >= -MARGIN]
        moves = sorted(good, key=mvv_lva, reverse=True)
    for move in moves:
        v = -quiescence(position.play(move), -beta, -alpha)
        best = max(best, v)
        alpha = max(alpha, v)
        if alpha >= beta:
            break
    return best
```

The stand pat is a lower bound: the side to move can do at least that well, assuming some quiet move keeps the evaluation. When it is already at least beta, the position fails high before a single capture is searched. When the stand pat is below alpha, alpha keeps its value, but the stand pat still caps the loss: a capture that loses material is never forced on the side to move. Such a capture is therefore rarely worth searching. Move ordering only puts the bad captures last; quiescence search skips them, those that static exchange evaluation judges to lose more than `MARGIN`, the margin of move ordering. The good captures are searched in MVV-LVA order, as in move ordering.

The assumption fails in check. A side in check cannot decline anything: it must answer the check, possibly with a quiet move, and it may have no answer at all. In check, quiescence search drops the stand pat and searches every legal move, quiet or not; with none, it is checkmated, and returns a mate score, as any checkmated position does. The snippet leaves that case out.

Stalemate goes unseen. Outside of check, a quiescence node generates only captures, and a side with no captures may also have no legal moves at all. Detecting that would mean generating every quiet move at every node, the cost quiescence search exists to avoid, so quiescence search returns the stand pat instead of 0.
