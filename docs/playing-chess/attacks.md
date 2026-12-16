---
title: Attacks
---

A piece attacks a square if it could capture an opponent's piece standing there. The capture is imagined: the target square may be empty, or hold a piece of the attacker's own side, and it is attacked all the same. The rules about check do not count either: a pinned piece still attacks, and so does a king next to a defended piece. Only the piece's pattern counts: a knight's jump, a king's step in any direction, a pawn's step diagonally forward, and the lines of a bishop, a rook, or a queen, up to and including the first piece in the way.

This chapter answers one question:

> **Given a piece on a square, which squares does it attack?**

A more general question is:

> **Given pieces of one kind on a set of squares, which squares does any of them attack?**

The first question is the case of a set holding exactly one square, so the chapter answers the second, and with it the first.

Engines ask these questions more often than almost any other: move generation starts from the attacks of each piece, a king is in check when an enemy piece attacks its square, and evaluation looks at which pieces are attacked and defended. The answer is a bitboard, the set of squares attacked.

The pieces fall into two kinds. Pawns, knights, and kings attack the same squares from a given square, whatever else stands on the board. Bishops, rooks, and queens slide along their lines until a piece blocks them, so their attacks depend on the other pieces as well. This chapter answers both questions for the first kind; the next chapter, on sliding attacks, answers them for the second.

## Attacks and moves

Attacks are not moves. For instance, a rook on a1 attacks a pawn of the same side on a2, but it may not move to a2. Move generation, in its own chapter, turns attacks into moves.

## One step

Let b be the bitboard of the squares the pieces stand on. The engine builds the answer from one operation: a step, which gives the squares one step away from those of b. There are four steps: up or down a rank, keeping the file, and left or right a file, keeping the rank.

A bitboard takes a step with a shift. A shift moves every bit of an integer by the same number of places: `b << n` moves each bit n places toward the high end, and `b >> n` moves it the same distance toward the low end. Bits pushed past either end are lost, and zeros fill the places left empty. Since bit s is square s, the shifted bitboard is a new set: each square of b, displaced by the same step, all of them at once. No piece moves; the engine only learns which squares lie one step away.

## Up and down a rank

Given a bitboard b, `up(b)` is another bitboard: the squares one rank above those of b. A square of b on the eighth rank has none above it, and adds nothing. `down(b)` likewise holds the squares one rank below, and a square on the first rank adds nothing. Squares are numbered along the ranks, from a1 = 0 to h8 = 63, so a rank is 8 squares, and a shift by 8 computes both:

```python
def up(b):
    return b << 8  # one rank up

def down(b):
    return b >> 8  # one rank down
```

From the set {e4, h8}, `up` gives {e5}: e4, square 28, becomes square 36, e5, while h8 has no square above it.

## Left and right a file

In the same way, `right(b)` holds the squares one file to the right of those of b, a square on the h-file adding nothing, and `left(b)` the squares one file to the left, a square on the a-file adding nothing. A shift by 1 changes the file and keeps the rank, but not on the edge files. From the h-file, `<< 1` wraps: h1, square 7, becomes square 8, which is a2, on the far side of the board. From the a-file, `>> 1` wraps the same way, a2 to h1. A step to the right must therefore first clear the h-file, whose squares have no square to their right, and a step to the left the a-file:

```python
A_FILE = 0x0101_0101_0101_0101  # a1, a2, ..., a8
H_FILE = 0x8080_8080_8080_8080  # h1, h2, ..., h8

def right(b):
    return (b & ~H_FILE) << 1  # one file right

def left(b):
    return (b & ~A_FILE) >> 1  # one file left
```

## Off the board

A square whose step leaves the board drops out of the result, and no code checks for the edge. Up from the eighth rank, its bit passes the end of the 64 bits and is lost; down from the first rank, it falls below bit 0. Right from the h-file and left from the a-file, the mask clears it before the shift. When every square of b leaves the board, the result is the empty bitboard 0, and any further step from 0 stays 0.

## Steps combined

Every other step is made of these four. A diagonal step is a rank step and a file step: `up(right(b))` gives the squares diagonally up and to the right of those of b, and the file step brings its mask along, so the diagonal wraps no more than the file step does. A step of two files is two file steps, `right(right(b))`, and each clears its edge file in turn.

## Kings, knights, and pawns

A king attacks the eight squares around it: the four steps, and the four diagonals. Given the squares of one or more kings, `king_attacks` gives every square any of them attacks. A step off the board adds nothing, so a king on a1 attacks b1, a2, and b2 alone, with no special case for the corner:

```python
def king_attacks(b):
    return (up(b) | down(b) | left(b) | right(b)
            | up(left(b)) | up(right(b))
            | down(left(b)) | down(right(b)))
```

A knight attacks the squares two ranks and one file away, or two files and one rank:

```python
def knight_attacks(b):
    return (up(up(left(b))) | up(up(right(b)))
            | down(down(left(b))) | down(down(right(b)))
            | left(left(up(b))) | left(left(down(b)))
            | right(right(up(b))) | right(right(down(b))))
```

A white pawn attacks the two squares diagonally ahead of it, and a black pawn the two diagonally below:

```python
def white_pawn_attacks(b):
    return up(left(b)) | up(right(b))

def black_pawn_attacks(b):
    return down(left(b)) | down(right(b))
```

Given all the pawns of a side, these functions give every square any of them attacks, with the same few operations whatever the number of pawns. The result does not say which pawn attacks which square, but many questions need only the set, such as which squares the enemy pawns guard:

```python
guarded = white_pawn_attacks(white_pawns)  # every square a white pawn attacks
```

## Tables

The first question, a single piece, is the case of a set holding exactly one square, and its answer depends on that square alone. For speed, an engine therefore precomputes the answer for each of the 64 squares and keeps it in a table:

```python
KNIGHT_ATTACKS = [knight_attacks(1 << s) for s in range(64)]
```

During the search, the attacks of a knight on a square are then one read, `KNIGHT_ATTACKS[square]`, where the function takes about forty operations. The king has its table built the same way, and a pawn one for each color. Each table holds 64 bitboards, 512 bytes, small enough to stay in the processor's fastest cache.

Engines use the tables for a single piece, and the functions for a whole set.
