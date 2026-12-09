---
title: Piece-square inputs
---

The simplest inputs an NNUE can read are the board itself: which piece stands on which square. Every richer set of inputs starts from them.

## Pieces on squares

There are six types of piece, each of two colors, on 64 squares: 6 × 2 × 64 = 768 features, one for each piece on each square. A position activates one feature for each piece on the board, at most 32.

The colors are not white and black but own and opponent. Each perspective reads the board as if its own side were at the bottom: White reads it as it is, Black reads it flipped top to bottom, so that its own pawns also start on the second rank. A white knight on f3 is to White what a black knight on f6 is to Black: the same feature, own knight on f3. The accumulator can then learn one row for an idea, such as a knight in the center, instead of a separate row for each color.

## Castling and en passant

The pieces alone do not say everything about a position. Two positions with the same pieces on the same squares can differ in what the players may do: whether a king may still castle, and whether a pawn may capture [en passant](https://en.wikipedia.org/wiki/En_passant). Fattorini adds 12 features for this state: four for the castling rights (own kingside, own queenside, opponent kingside, opponent queenside), and eight for the file of the en passant square, if any.

The accumulator therefore has 768 + 12 = 780 rows, and is written

```
(780 +> D) * 2
```

## What the inputs cannot see

Piece-square inputs have one limit: a feature sees only one piece on one square, never how two pieces interact. The next sections describe richer inputs that let the accumulator see some of these interactions, at the cost of more rows. King-relative inputs capture where each piece stands relative to the king of the side reading the board. Threat inputs capture pairs of pieces attacking or defending each other.
