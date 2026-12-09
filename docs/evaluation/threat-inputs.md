---
title: Threat inputs
---

Threat inputs describe how pieces attack and defend each other: a piece attacking a piece of the other color, or defending one of its own. They give the accumulator what piece-square and king-relative inputs cannot see, a relation between two pieces, as a feature of its own.

## A row for each attack or defense

A threat feature names the color, type, and square of both interacting pieces.

Attacks are read as on the board: a bishop, rook, or queen stops at the first piece in its way. X-rays, pins, and en passant are ignored.

Like every other feature, a threat is read from the perspective: its squares are flipped for Black, and mirrored with the perspective's king.

## Which attacks and which defenses

Not every attack or defense gets a row. Fattorini follows Stockfish's selection:

- A pawn: only on knights and rooks.
- A knight or a queen: on pawns, knights, bishops, rooks, and queens.
- A bishop or a rook: on pawns, knights, bishops, and rooks.
- A king: on nothing. Nothing on a king.

When two pieces of the same type attack each other, only one of the two attacks gets a row, since the other says nothing new.

Stockfish's selection is about speed. Each row a move changes costs the update a load from memory, and king moves and pawn moves change the most threats. The selection leaves 59,808 rows for each perspective.

With the king-relative inputs of the previous chapter, the accumulator has 5,644 + 59,808 = 65,452 rows, and is written

```
(65,452 +> D) * 2
```
