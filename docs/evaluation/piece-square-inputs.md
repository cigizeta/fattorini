---
title: Piece-square inputs
---

The simplest inputs an NNUE can read are the board itself: which piece stands on which square. Every richer set of inputs starts from them.

## Pieces on squares

There are six piece types, two colors, and 64 squares. Each perspective has 6 × 2 × 64 = 768 features, one for each piece on each square. A position activates one feature for each piece on the board, at most 32.

## Castling and en passant

The pieces alone do not say everything about a position. Two positions with the same pieces on the same squares can differ in what the players may do: whether a king may still castle, and whether a pawn may capture [en passant](https://en.wikipedia.org/wiki/En_passant). Fattorini adds 12 features for this state: four for the castling rights, and eight for the file of the en passant square, if any.

The accumulator therefore has 768 + 12 = 780 rows, and is written

```
(780 +> D) * 2
```

## What the inputs cannot see

Piece-square inputs have one limit: each feature describes only one piece on one square, never how two pieces interact. The next sections describe richer inputs that let the accumulator see some of these interactions, at the cost of more rows. King-relative inputs capture where each piece stands relative to the perspective's king. Threat inputs capture pairs of pieces attacking or defending each other.
