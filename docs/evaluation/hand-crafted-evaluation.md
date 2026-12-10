---
title: Hand-crafted evaluation
---

A hand-crafted evaluation evaluates a position with terms that people write from chess knowledge. Each term measures one aspect of the position and carries weights, and the evaluation is mostly their sum. Five terms recur in almost every engine: material, piece-square tables, mobility, pawn structure, and king safety. All but king safety are linear: a count or a lookup, times a weight.

The weights are first set from chess understanding: a queen 900, a rook 500, a bishop or a knight 300, a pawn 100. Set by hand, though, they are never quite consistent with each other, and the engine plays the mistakes they imply, such as giving up a piece for pawns too readily. Engines therefore tune them on large sets of positions, most often by [Texel tuning](https://www.chessprogramming.org/Texel%27s_Tuning_Method).

## Tapered evaluation

A piece is not worth the same in every stage of the game: the king hides in the middlegame and must come out in the endgame, and a passed pawn grows in value as the pieces come off. So most terms come in two versions, one for the middlegame and one for the endgame, and a tapered evaluation blends them by the game phase. The phase is a number between 0 and 1 computed from the material still on the board: closer to 1 in the middlegame, and closer to 0 in the endgame. The final weight of a term is therefore a linear combination of two values, one for the middlegame and the other for the endgame.

## Material

Each piece type has a value. The king has none, since losing it loses the game.

## Piece-square tables

A piece is worth more on some squares than on others: a knight in the center more than one on the rim, a pawn on the seventh rank more than one on its starting square. A piece-square table holds, for each piece type and each of the 64 squares, a bonus or a penalty added to the piece's material value. Black reads White's tables mirrored.

## Mobility

Each piece counts the moves it can make, and the count indexes a table, one for each piece type, whose entry is added to the evaluation. Engines often leave out moves to squares attacked by enemy pawns, counting only the safe ones.

## Pawn structure

The evaluation looks for known pawn patterns and gives each a bonus or a penalty: bonuses for passed pawns and connected pawns; penalties for isolated, doubled, and backward pawns. Since pawns move rarely, engines often keep these terms in a pawn hash table and reuse them.

## King safety

King safety is the most complex term, and the one that is not a plain sum. It usually combines three ideas:

- **Pawn shield:** how well the pawns in front of the king protect it.
- **Pawn storm:** how dangerous the opponent's pawns are as they advance toward the king.
- **King danger:** how many enemy pieces attack the squares around the king, and with what. The attackers' weights are added up, and the total indexes a table that grows faster than linearly, since two attackers are far more than twice as dangerous as one.

A simpler alternative to king danger, king tropism, counts the distance of each enemy piece from the king. The details vary from engine to engine and are out of scope here.

## PeSTO

Fattorini does not evaluate with a hand-crafted function when it plays, but it carries one: [PeSTO](https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function) ("Piece-Square Tables Only"), the evaluation Ronald Friederich tuned in his engine RofChade. PeSTO has only two of the five terms, tapered material and piece-square tables, with no mobility, pawn structure, or king safety. Since it was tuned with nothing beside them, its tables absorb some of what the missing terms would say. Its values, such as a middlegame pawn of 82 and knight of 337, are clearly the output of a tuner, not of a person.

Its phase counts knights and bishops 1, rooks 2, and queens 4, so 24 at the start of the game and 0 with kings and pawns only, capped at 24 after an early promotion. Divided by 24, that is the phase between 0 and 1 above.

Fattorini uses PeSTO as a sanity check: every trained network must beat it. A future version will use it to bootstrap a network through self-play, instead of starting from random weights.
