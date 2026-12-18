---
title: Sliding attacks
---

Bishops, rooks, and queens attack along their lines, up to and including the first piece in the way, whatever its side, and nothing beyond. This chapter answers, for these pieces, the two questions of the chapter on attacks:

> **Given a piece on a square, which squares does it attack?**

> **Given pieces of one kind on a set of squares, which squares does any of them attack?**

Both answers now depend on a third input: the occupied squares, since a piece of either side blocks a line. This chapter starts from the steps of the chapter on attacks, repeated, which define the answer and compute it, slowly. Engines need it mostly for single pieces, so the chapter then explains how they made that answer fast: rays, and then tables read through the PEXT instruction.

The code uses the steps of the chapter on attacks: given a bitboard b, `up(b)`, `down(b)`, `left(b)`, and `right(b)` are the squares one step away from those of b, in each direction.

## Repeated steps

Let b be the bitboard of the squares the rooks stand on, and `occupied` the bitboard of every occupied square. Then `rook_attacks_slow(b, occupied)` is the bitboard of every square any of the rooks attacks.

A rook attacks upward by taking the step up again and again. After each step, the squares reached are attacked; those that are empty let the line go on, while an occupied square is attacked but stops it. Seven steps cross the whole board.

The function `slide` does this in any direction: its argument `step` is a step function, such as `up`, `down`, `left`, or `right`, and `empty` holds the empty squares, the complement `~occupied`. `rook_attacks_slow` computes the set of empty squares once, then calls `slide` for each of the four directions:

```python
def slide(b, step, empty):
    attacks = 0
    for _ in range(7):
        b = step(b)
        attacks = attacks | b  # the squares reached are attacked
        b = b & empty  # only the empty ones go on
    return attacks

def rook_attacks_slow(b, occupied):
    empty = ~occupied
    return (slide(b, up, empty) | slide(b, down, empty)
            | slide(b, left, empty) | slide(b, right, empty))
```

`bishop_attacks_slow` is the same, with the four diagonal steps as `step`, such as one that gives `up(left(b))`. A step off the board adds nothing, as in the chapter on attacks, so each line ends at the edge with no special case.

Like the steps it repeats, `rook_attacks_slow` takes a set of squares, so it answers the general question. It is slow, though: up to seven rounds in each of four directions, about a hundred operations. Engines do not use it during the search. They ask about sliders mostly one piece at a time, and answer from tables; when they need a whole set, such as every square the enemy rooks attack, they take the union of the single answers. Repeated steps serve to define the attacks, and to fill those tables, later in the chapter.

## Rays

A ray is the line a piece sees from its square in one direction, on an empty board: from a1 upward, the ray is a2 to a8. An engine computes the rays once, eight for each square, with the slide of the previous section and no piece on the board.

Given a square, a direction, and the occupied squares, `ray_attacks` gives the squares a piece on that square attacks in that direction. The pieces on the ray are its blockers, and only the nearest one to the square matters. Along the four directions that go up the board or to the right, the square numbers grow, so the nearest blocker is the lowest of them, the count of trailing zeros. Along the four others, the square numbers fall, so it is the highest: 63 less the count of leading zeros, the 0 bits above the highest 1 bit. The attacks are then the ray, less the ray seen from the nearest blocker:

```python
def ray_attacks(square, direction, occupied):
    ray = RAYS[direction][square]
    blockers = ray & occupied
    if blockers == 0:
        return ray
    if direction in UP_OR_RIGHT:  # up, right, and the two diagonals up
        nearest = trailing_zeros(blockers)
    else:
        nearest = 63 - leading_zeros(blockers)
    return ray & ~RAYS[direction][nearest]
```

The nearest blocker stays in the result, since the ray from it starts one square beyond. A rook's attacks are the union over its four directions, a bishop's over its four diagonals. This method, often called the classical approach, takes a few operations and a branch for each direction, still four rounds for each piece.

## One table for every occupancy

The chapter on attacks answered the first question with a table: a knight's attacks depend on its square alone, so 64 entries hold them all. A rook's attacks depend on its square and on the occupied squares, and a table indexed by both would hold one entry for each of the 2 ** 64 ways to occupy the board, more than any memory holds.

Most of the occupied squares do not matter. A rook's attacks depend only on the squares of its own rays, and not even on the last square of each ray, at the edge: whatever stands there, the rook attacks it, and there is nothing beyond it to block. The squares that matter form the relevant mask of a square:

A rook mask for a square s is the set of squares that may stop a horizontal or vertical ray departing from square s, minus the last square of each ray.

A bishop mask for a square s is the set of squares that may stop a diagonal ray departing from square s, minus the last square of each ray.

For a1, the rook mask holds 12 squares, b1 to g1 and a2 to a7, and the bishop mask 6, b2 to g7. A rook mask holds at most 12 squares, a bishop mask at most 9.

An engine computes the masks once, with the slow method on an empty board. A rook's attacks on an empty board are its four rays; the mask is those rays less the edge squares where they end. Those are the squares of rank 1 and rank 8, unless the rook stands on that rank, and of the a-file and h-file, unless it stands on that file. `RANK_1` is 0xFF and `RANK_8` is 0xFF00000000000000, like the files of the chapter on attacks; `rank_squares(square)` and `file_squares(square)` are the bitboards of a square's rank and file:

```python
def rook_mask(square):
    b = 1 << square
    edges = (((RANK_1 | RANK_8) & ~rank_squares(square))
             | ((A_FILE | H_FILE) & ~file_squares(square)))
    return rook_attacks_slow(b, 0) & ~edges

ROOK_MASK = [rook_mask(s) for s in range(64)]
```

For a rook on a1, the rays are a2 to a8 and b1 to h1, and `edges` holds h1 and a8, among others off the rays: the 12 squares above remain. A diagonal never runs along an edge, so a bishop's mask is simpler, its attacks on an empty board less every edge square:

```python
def bishop_mask(square):
    b = 1 << square
    edges = RANK_1 | RANK_8 | A_FILE | H_FILE
    return bishop_attacks_slow(b, 0) & ~edges

BISHOP_MASK = [bishop_mask(s) for s in range(64)]
```

A table indexed by the square and the relevant squares alone is therefore small enough: at most 2 ** 12 = 4096 entries for a rook's square. The intersection `occupied & mask` holds the right bits, but scattered over the 64, while a table needs an index from 0 to 2 ** n - 1, with n the number of relevant squares. Gathering the scattered bits into a small index is the problem. Engines first solved it with [rotated bitboards](https://www.chessprogramming.org/Rotated_Bitboards), in the 1990s, then with [magic bitboards](https://www.chessprogramming.org/Magic_Bitboards), from the mid-2000s; this book leaves both to those pages. Processors now solve it with one instruction.

## PEXT

Processors with the BMI2 instructions, on x86-64 since 2013, carry [PEXT](https://en.wikipedia.org/wiki/X86_Bit_manipulation_instruction_set), parallel bit extract. Given an integer and a mask, PEXT keeps the bits of the integer where the mask has a 1, packs them together, in the same order, into the lowest bits, and fills the bits above them with 0. On 8 bits, with the mask 00110011:

```
integer  a b c d e f g h
mask     0 0 1 1 0 0 1 1
kept         c d     g h
packed           c d g h
result   0 0 0 0 c d g h
```

On 64 bits it works the same. Take a rook on a1, whose relevant mask holds 12 squares: b1 to g1 and a2 to a7. Suppose pieces occupy squares c1, a4, and h1, besides the rook on a1. Below, the bits are written as in the chapter on board representation, one rank to a line, from rank 8 down to rank 1, and within a line from the h-file down to the a-file:

```
        integer   mask      kept      result
rank 8  00000000  00000000            00000000
rank 7  00000000  00000001         0  00000000
rank 6  00000000  00000001         0  00000000
rank 5  00000000  00000001         0  00000000
rank 4  00000001  00000001         1  00000000
rank 3  00000000  00000001         0  00000000
rank 2  00000000  00000001         0  00000001
rank 1  10000101  01111110   000010   00000010
```

In the integer, the 1 of rank 4 is a4, and the three 1s of rank 1 are h1, c1, and a1. The mask holds a2 to a7, the last bit of ranks 2 to 7, and b1 to g1, the six middle bits of rank 1. PEXT keeps the 12 bits of the integer under the mask and drops h1 and a1, which lie outside the mask. Read from the top, the kept bits are 000100 000010; PEXT packs them into the lowest 12 bits of the result, which end at the bottom right. In the result, the lowest bits are b1 to g1, then a2 to a7: c1 lands at bit 1, a4 at bit 8.

The result is 100000010 in binary, 258: the index of this occupancy in the table of a1. Every arrangement of the 12 relevant squares gives its own index, from 0 to 2 ** 12 - 1, and the pieces outside the mask change nothing. Given the occupied squares and a relevant mask of n squares, PEXT thus gives an index from 0 to 2 ** n - 1:

```python
def rook_attacks(square, occupied):
    index = pext(occupied, ROOK_MASK[square])
    return ROOK_ATTACKS[square][index]

def bishop_attacks(square, occupied):
    index = pext(occupied, BISHOP_MASK[square])
    return BISHOP_ATTACKS[square][index]
```

Both take a single square, and answer the first question; the tables they read are filled in the next section.

PEXT packs the bits without gaps, so the tables are as small as they can be: 102,400 entries for the rook's 64 squares together, 800 KiB, and 5,248 for the bishop's, 41 KiB.

Not every processor runs it fast. AMD processors before Zen 3, from 2020, carry PEXT but compute it slowly, in many steps, so that magic bitboards are faster there; engines that care about those processors ship a build of each.

## Filling the tables

The table of a square holds one entry for each subset of its relevant mask: each way the relevant squares can be empty or occupied. PEXT has a twin, PDEP, parallel bit deposit, which does the reverse: it spreads the lowest bits of an integer over the positions of the mask's 1 bits. As i counts from 0 to 2 ** n - 1, `pdep(i, mask)` gives each subset of the mask once, and PEXT of that subset gives back i. Each entry is computed once, with the slow method:

```python
def rook_table(square):
    mask = ROOK_MASK[square]
    table = [0] * 2 ** popcount(mask)
    for i in range(len(table)):
        occupied = pdep(i, mask)  # the i-th subset of the mask
        table[i] = rook_attacks_slow(1 << square, occupied)
    return table

ROOK_ATTACKS = [rook_table(s) for s in range(64)]
```

A bishop's table is filled the same way, with its mask and `bishop_attacks_slow`:

```python
def bishop_table(square):
    mask = BISHOP_MASK[square]
    table = [0] * 2 ** popcount(mask)
    for i in range(len(table)):
        occupied = pdep(i, mask)  # the i-th subset of the mask
        table[i] = bishop_attacks_slow(1 << square, occupied)
    return table

BISHOP_ATTACKS = [bishop_table(s) for s in range(64)]
```

## Queens

A queen attacks along the lines of a rook and of a bishop, so its attacks are their union, with no method or table of its own:

```python
def queen_attacks(square, occupied):
    return rook_attacks(square, occupied) | bishop_attacks(square, occupied)
```

## Attacks to a square

The two chapters have answered which squares a piece attacks. Engines also ask the reverse:

> **Given a square, which pieces attack it?**

A king is in check when an enemy piece attacks its square. An exchange of pieces on a square depends on the attackers of both sides.

The answer turns the question around. A knight attacks a square exactly when a knight on that square would attack the knight's own square, so the knights attacking a square are the knight attacks from that square, intersected with the knights. The same holds for the king and the sliders. A pawn attacks in one direction only, so the white pawns attacking a square stand where a black pawn on that square would attack, and the reverse:

```python
def attackers(position, square, occupied):
    b = 1 << square
    return ((knight_attacks(b) & position.knights)
            | (king_attacks(b) & position.kings)
            | (black_pawn_attacks(b) & position.white_pawns)
            | (white_pawn_attacks(b) & position.black_pawns)
            | (bishop_attacks(square, occupied)
               & (position.bishops | position.queens))
            | (rook_attacks(square, occupied)
               & (position.rooks | position.queens)))
```

Here `position.knights`, `position.kings`, and the others are the bitboards of the pieces of that type of both sides, so the result holds the attackers of both; an intersection with the pieces of a side keeps that side's. `rook_attacks` and `bishop_attacks` are the lookups of the section on PEXT.
