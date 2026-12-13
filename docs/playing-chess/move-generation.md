---
title: Move generation
---

<!-- To cover, from the chapter on terminal positions (2026-12-11): whether a legal move exists,
asked apart from generating them all and answered at the first one found, which decides checkmate
and stalemate; and generating captures alone, which quiescence search will use (anticipated
here, without explaining quiescence). The book's first links to Checkmate
(https://en.wikipedia.org/wiki/Checkmate), Stalemate (https://en.wikipedia.org/wiki/Stalemate),
and a dead position (https://en.wikipedia.org/wiki/Rules_of_chess#Dead_position, the target of
Wikipedia's "Insufficient material" redirect being "Draw (chess)", with no anchor) go here. -->

TO BE FILLED

## What a move is

<!-- A first draft (2026-12-13), to be completed with the rest of the chapter. -->

Move generation produces moves, and every later chapter stores, compares, and plays them. Each engine [encodes a move](https://www.chessprogramming.org/Encoding_Moves) in its own format, but most formats share a backbone: the square the move leaves and the square it reaches, plus a few flags. The flags name what the two squares cannot say: the piece a pawn promotes to, and whether the move castles or captures en passant. Some engines also flag a capture or a pawn's double step, which the position could tell but a flag tells faster. Many engines fit the whole move in 16 bits: 6 for each square, 4 for the flags.

A move rarely records the piece that moves, or the side that moves it. The position supplies both: the piece is the one on the square the move leaves, and the side is the side to move. A move is thus what UCI writes, g1f3 or e7e8q, and not what a player writes, Nf3: it names squares, not pieces.

A move therefore means something only in a position. The same g1f3 moves a knight in one position, a queen in another, and is illegal in a third, where g1 is empty. A move generated in a position is legal there; a move carried from another position, as the search does when it remembers a move, must be checked before it is played.
