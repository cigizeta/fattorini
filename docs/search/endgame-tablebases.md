---
title: Endgame tablebases
---

An endgame with few pieces can be solved outright. An [endgame tablebase](https://en.wikipedia.org/wiki/Endgame_tablebase) holds the result of every position with up to a few pieces, computed once by an exhaustive analysis, so a search that reaches such a position knows its result without searching it. To the search, a tablebase position is like a terminal position: its result is a fact, not an evaluation.

## How a tablebase is built

A tablebase is built backward from the end of the game, by retrograde analysis. Every checkmate with the given pieces is a loss for the side mated. A position from which some move leads to such a loss is a win for the side to move; a position from which every move leads to a win for the opponent is a loss. The analysis repeats these two steps until no position changes, and every position left undecided is a draw.

The tables grow fast with the pieces: every added piece multiplies the positions by the squares it may stand on. The tables of up to 7 pieces, kings included, were completed in 2018: they cover about 424 trillion positions in 16.7 TiB, under half a bit per position. No complete set of 8 pieces exists. Only some 8-piece endings have been computed, and the full set would take up to an estimated 2 PiB. Engines often use the tables of up to 5 or 6 pieces, which fit on an ordinary disk.

## What a tablebase stores

The tables most engines use, the [Syzygy tablebases](https://www.chessprogramming.org/Syzygy_Bases), come in two kinds:

- **WDL** (win, draw, loss) tables give the result of a position under best play, and nothing else. They are small and fast to read, and the search reads them.
- **DTZ** (distance to zeroing) tables give, for a won or lost position, the number of plies to the next capture or pawn move under best play: the next move that zeroes the fifty-move counter. They are larger, and only the root reads them.

The fifty-move rule makes the two needed. Some endings are won only in more than 50 moves without a capture or a pawn move; the rule draws them first. WDL marks such a position a cursed win, and its mirror a blessed loss, and a search that plays under the rule scores both as draws. A table of the distance to mate would ignore the rule, and would win only some of the positions it calls won.

## Probing in the search

The root ranks its moves with WDL or DTZ, depending on the move; nodes below the root probe WDL only, when the counter is 0, and never DTZ.

### At the root

The root must return a move, and a WDL result alone would not choose one: every move that keeps the win looks the same, and a search that picks among them freely may shuffle until the fifty-move rule draws the game. Before the search starts, the root therefore ranks each legal move by the result it keeps under the fifty-move rule. For each legal move, the root looks at the position after the move and picks one table:

- **The move mates, stalemates, or draws by repetition or the fifty-move rule:** no table.
- **The move is a capture or a pawn move:** WDL of the position after it.
- **Any other move:** DTZ of the position after it.

The choice is made move by move, by what kind of move it is, and neither table is a fallback for the other. What counts is the DTZ plus the counter the root already has: a win 70 plies from zeroing is drawn when the counter already stands at 40. The search then considers only the moves of the best rank. A won ending keeps its win within the rule, and a drawn one is held.

### Below the root

Nodes below the root never probe DTZ. They probe WDL only, and only under conditions: no more pieces than the tables cover, and a counter of 0, which means the move that led there was a capture or a pawn move. Otherwise they probe nothing and are searched normally. A WDL result holds for a counter of 0 only: after some quiet moves, the counter may turn a win into a draw before the win is reached, and only DTZ would tell.

The probe comes on entering the node, with the checks for repetition and insufficient material: it needs no moves, and its answer ends the node. A position in the tables whose counter is not 0 is searched normally until a capture or a pawn move zeroes the counter and allows a probe again. This costs little: a position enters the tables by a capture, so the search probes it as soon as it enters, and in most lines a capture or a pawn move follows within a few plies.

## Scoring a tablebase result

A drawn position scores 0, as every draw. A won position scores high, but below every mate:

T - p

where T lies just below the lowest mate score the search can find, M less the deepest ply it can reach, and p is the ply of the node. A lost position scores -(T - p).

A tablebase win proves that the position wins, but not in how many moves, since WDL gives no distance. A mate the search has found is more: a forced line to the end of the game. Scoring every tablebase win below every mate lets the search prefer a mate it has found, and lets the engine report a tablebase win in centipawns, not as a mate it cannot count. Counting the plies, as for mates, prefers the win the search enters soonest.

Both bands, the mates and the tablebase results, are proven results, and later chapters treat them alike: wherever a technique handles a mate score with care, it handles a tablebase result the same way.
