---
title: Terminal positions
---

A position is terminal when the rules of chess end the game there: by checkmate, by stalemate, or by a draw the rules declare. Such a position needs no evaluation, since its result is known. Every search recognizes them before anything else, and every later technique in this part relies on it.

## Moves and plies

A move is what a side plays, such as Nf3. A ply is a unit of measure: one side's step down the game or the tree, so that one move by White and the reply by Black are two plies. The search counts in plies. A search of depth 9 looks nine plies ahead. A node's distance from the root (the position the search starts from) is also counted in plies.

## Checkmate and stalemate

A side with no legal move has either lost or drawn. In check, it is checkmated and loses. Not in check, it is stalemated, and the game is drawn. The search learns this only when it generates the moves of a node and finds none.

## Draws the rules declare

A search scores a repetition as a draw the first time a position recurs, not the third: had the line been worth repeating once, it would be worth repeating again, and searching it a second time would only find, at a shallower depth, what the first visit already found.

When the fifty-move rule applies, the search scores a checkmate as a loss for the side mated, and anything else as a draw. When the side to move is not in check, there is no need to generate moves.

A dead position is drawn with everything below it, so the search stops there without looking further.

## Scoring terminal positions

A draw scores 0 centipawns: neither side is better.

The search works in centipawns, but a mate is not an advantage of any size: it is the end of the game. Engines give it a number M far above any evaluation, less the plies from the root to the mate. A side checkmated at ply p scores -(M - p), and the side delivering the mate scores M - p.

Counting the plies has three effects:

- **A shorter mate scores higher.** Without it, a search that has found a mate in two plies and a mate in ten would see no difference between them, and might keep choosing the longer one without ever delivering it.
- **A longer defense scores higher.** A side that cannot avoid mate prefers to be mated as late as possible, which gives the opponent the most chances to go wrong.
- **The distance can be read back.** This is useful for reporting the score in the UCI protocol, where a mate in p plies is reported as a mate in p / 2 moves, rounded up.

M must stay out of reach of every evaluation, so that no evaluation is mistaken for a mate. As the chapter on expected score explains, evaluations are clamped well below the scores of forced mates.

## Detecting terminal positions

Each terminal position is detected as early as it can be, at little cost:

1. **On entering a node:** repetition and insufficient material, which need no moves.
2. **Before generating moves, when not in check:** the fifty-move rule.
3. **After generating moves:** checkmate and stalemate, and the fifty-move rule in check.

The root position is an exception: it is never considered terminal if there is at least one legal move.
