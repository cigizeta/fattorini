---
title: Static exchange evaluation
---

A capture is not worth its victim: a queen that takes a pawn defended by another pawn wins the pawn and loses the queen. Alpha-beta learns this only by searching the capture, and it searches a losing capture as fully as a winning one. The search would rather know, before it searches a capture, whether the capture wins material. Only a search of the capture answers that exactly, at the very cost the search wants to save. [Static exchange evaluation](https://www.chessprogramming.org/Static_Exchange_Evaluation) (SEE) answers approximately, without searching: it plays out every capture and recapture on the move's target square, each side taking with its cheapest piece, and counts the material the move wins or loses. Three later chapters use SEE: quiescence search skips captures that lose too much material, move ordering searches them late, and pruning skips any move that loses too much.

## An exchange on one square

White's knight on c3 takes a pawn on d5. Black's rook on d8 can take the knight, but White's bishop on g2 would then take the rook, and Black has nothing left to recapture with. Counted naively, White wins a pawn and a rook and loses a knight. Black, though, sees the bishop and does not recapture: the knight keeps the pawn, and White wins only 100 centipawns.

SEE models that choice. Each side may stop the exchange instead of continuing it, and does so whenever continuing would lose. The answer is therefore not the sum of every capture on the square, but the result of an exchange in which either side may stop.

## The swap list

SEE first plays the exchange forward and records, in a list called the swap list, what each capture would win: the victim of the move itself, then the piece that made the previous capture, for as long as the side to recapture has an attacker. It always recaptures with the least valuable attacker, since a side that must give up a piece gives up the cheapest. SEE never makes these captures on the board: it tracks only the piece on the target square and the squares the capturers have left. The squares still holding a piece are `remaining`, and `position.least_valuable_attacker(square, side, remaining)` returns the square of the least valuable piece of `side` that stands on a square in `remaining` and attacks `square`, with every square outside `remaining` treated as empty, or `None` if there is no such piece.

The list is then resolved backward. The last capture keeps what it won, since no reply follows. Every earlier capture wins its victim, less what the reply wins, but a reply worth less than 0 is never played, so it counts as 0:

```python
def see(position, move):
    square = move.target
    remaining = position.occupied - {move.origin}
    swap_list = [value(position.piece_at(square))]
    on_square = position.piece_at(move.origin)
    side = position.opponent
    while (origin := position.least_valuable_attacker(
            square, side, remaining)) is not None:
        swap_list.append(value(on_square))
        on_square = position.piece_at(origin)
        remaining -= {origin}
        side = side.opponent
    gain = 0
    for victim in reversed(swap_list):
        gain = victim - max(0, gain)
    return gain
```

On the knight's capture, the list is 100, 300, 500: the pawn, then the knight the rook would take, then the rook the bishop would take. Backward, the bishop's capture keeps 500; the rook's capture wins 300 less 500, which is -200, so Black declines it; the knight's capture wins 100.

A move that captures nothing starts its list with 0. SEE then measures whether the moved piece survives on its new square, which makes it as useful for quiet moves as for captures. An en passant capture removes a pawn from a square other than the target, and a promotion puts on the square a piece more valuable than the pawn that moved; both change only how the exchange starts.
