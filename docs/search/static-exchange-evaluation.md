---
title: Static exchange evaluation
---

A search wants to know, before it searches a capture, whether the capture wins material. Only a search of the capture answers that exactly, at the highest cost. [Static exchange evaluation](https://www.chessprogramming.org/Static_Exchange_Evaluation) (SEE) answers without searching: it plays out every capture and recapture on the move's target square, each side taking with its cheapest piece, and counts the material that changes hands.

## An exchange on one square

White's knight on c3 takes a pawn on d5. Black's rook on d8 can take the knight, but White's bishop on g2 would then take the rook, and Black has nothing left to recapture with. Counted naively, White wins a pawn and a rook and loses a knight. Black, though, sees the bishop and does not recapture: the knight keeps the pawn, and White wins 100 centipawns.

SEE models that choice. Each side may stop the exchange instead of continuing it, and does so whenever continuing would lose. The answer is therefore not the sum of every capture on the square, but the result of an exchange in which either side may stop.

## The swap list

SEE first plays the exchange forward, recording what each capture would win: the victim of the move itself, then the piece that made the previous capture, for as long as the side to recapture has an attacker. It always recaptures with the least valuable attacker, since a side that must give up a piece gives up the cheapest. Each capturer leaves its square, and a slider behind it, such as a rook behind a rook, joins the exchange: an x-ray attacker.

The list is then resolved backward. The last capture keeps what it won, since no reply follows. Every earlier capture wins its victim, less what the reply wins, but a reply worth less than 0 is never played, so it counts as 0:

```python
def see(position, move):
    square = move.target
    occupied = position.occupied - {move.origin}
    won = [value(position.piece_at(square))]
    on_square = position.piece_at(move.origin)
    side = position.opponent
    while (origin := position.least_valuable_attacker(square, side, occupied)) is not None:
        won.append(value(on_square))
        on_square = position.piece_at(origin)
        occupied -= {origin}
        side = side.opponent
    gain = 0
    for victim in reversed(won):
        gain = victim - max(0, gain)
    return gain
```

On the knight's capture, the list is 100, 500, 300: the pawn, then the knight the rook would take, then the rook the bishop would take. Backward, the bishop's capture keeps 500; the rook's capture wins 300 less 500, which is -200, so Black declines it; the knight's capture wins 100.

A move that captures nothing starts its list with 0. SEE then measures whether the moved piece survives on its new square, which makes it as useful for quiet moves as for captures. An en passant capture removes a pawn from a square other than the target, and a promotion puts on the square a piece more valuable than the pawn that moved; both change only how the exchange starts.

SEE looks at a single square and counts material alone. A pinned piece still recaptures, though the recapture would be illegal. A capture that gives check, wins a tempo, or overloads a defender is judged only by the material on that square. A recapture that promotes is counted as a pawn's. A king recaptures as any other piece, even into a defended square. Its values, too, are fixed, one for each piece type, whatever the position, and the evaluation function may disagree: a knight on an outpost can be worth more than a rook on the back rank.

## A threshold, not a number

A search rarely needs the exact result. It asks a yes-or-no question: does this move win at least a given threshold? The threshold form walks the exchange forward and stops as soon as the answer is decided, often before it looks up the next attacker. It must agree exactly with the full computation, or the search would order and prune moves differently depending on which form it called.

## Where the search uses it

- **Move ordering:** a capture that SEE judges winning or even is searched early, among the good captures; one that loses material waits until after the quiet moves most likely to cause a cutoff.
- **Quiescence search:** a capture that loses material is skipped outright, outside of check. A losing capture is the one move whose result the stand pat already covers: the side to move could have stood pat instead.
- **Pruning in the main search:** a move, quiet or not, whose exchange loses more than a margin is pruned. The margin grows with the remaining depth, since a deeper search has more plies in which to find compensation.

In each use, SEE trades accuracy for speed, and the search corrects it where it matters, by searching the moves SEE did not prune.