---
title: Zobrist hashing
---

An engine often asks whether it has seen a position before. The transposition table asks it at every node of the search, to reuse what an earlier search of the same position found; the rules of chess ask it too, to detect a repetition. Comparing two whole positions, piece by piece, is too slow for millions of questions a second. The engine instead gives each position a number, its key, and compares keys. [Zobrist hashing](https://en.wikipedia.org/wiki/Zobrist_hashing) computes that number, and updates it with each move at the cost of a few operations.

## What the key covers

Two positions should share a key when the rules treat them as the same position, and only then. Under the rule of threefold repetition, two positions are the same when the same pieces stand on the same squares, the same side is to move, and the same moves are possible. The key therefore covers:

- **The placement:** every piece and its square.
- **The side to move.**
- **The castling rights.**
- **The en passant square.**

The key leaves out the halfmove clock and the fullmove number. Neither changes what moves are possible, and a position that recurs has different counts every time.

The en passant square takes no special care: the position records it only when a legal en passant capture can be made there, as the chapter on board representation says of FEN, so the key counts it only when it changes the possible moves.

## A random number for each fact

Zobrist hashing gives each fact a position may hold a random 64-bit number, chosen once, when the engine starts:

- one for each piece on each square: 12 pieces times 64 squares, 768 numbers;
- one for Black to move;
- one for each of the four castling rights;
- one for each file of the en passant square, 8 numbers: the file alone tells the square, since the side to move tells the rank.

```python
import random

rng = random.Random(42)  # a fixed seed: the same numbers on every run

def random_key():
    return rng.getrandbits(64)

PIECE_KEYS = {(piece, square): random_key()
              for piece in ALL_PIECES for square in range(64)}
BLACK_TO_MOVE_KEY = random_key()
CASTLING_KEYS = {right: random_key()
                 for right in (WHITE_KINGSIDE, WHITE_QUEENSIDE,
                               BLACK_KINGSIDE, BLACK_QUEENSIDE)}
EN_PASSANT_KEYS = [random_key() for file in range(8)]
```

A fixed seed makes the numbers, and so every key, the same on every run. A bug that shows up in one run then shows up in the next.

The key of a position combines the numbers of the facts it holds with [exclusive or](https://en.wikipedia.org/wiki/Exclusive_or), `^`, bit by bit:

```python
def compute_key(position):
    key = BLACK_TO_MOVE_KEY if position.side_to_move == BLACK else 0
    for right in position.castling_rights:
        key ^= CASTLING_KEYS[right]
    if position.en_passant is not None:
        key ^= EN_PASSANT_KEYS[file_of(position.en_passant)]
    for square in range(64):
        piece = position.piece_on(square)
        if piece is not None:
            key ^= PIECE_KEYS[piece, square]
    return key
```

Two properties of exclusive or make the key work. Its result does not depend on the order of its operands, so the key depends only on which facts a position holds, not on the moves that led there: two move orders that reach the same position give it the same key. And a number combined twice cancels out, `key ^ n ^ n == key`, so combining a number again removes it from the key.

## Updating the key move by move

Engines call `compute_key` only when they set up a position, as from a FEN, and never again. During the search, the key changes with each move, and the second property makes that cheap. A move changes a few facts, and the key changes by their numbers alone. The quiet move g1f3 by White removes the knight from g1, puts it on f3, and passes the move to Black:

```python
knight = Piece(WHITE, KNIGHT)
key ^= PIECE_KEYS[knight, G1]  # the knight leaves g1
key ^= PIECE_KEYS[knight, F3]  # the knight reaches f3
key ^= BLACK_TO_MOVE_KEY       # Black to move
```

Three operations replace the 64 squares of `compute_key`, and give the same key. Every other detail a move changes is one more exclusive or: a captured piece, the number of that piece on its square; a lost castling right, the number of that right; an en passant square that goes or comes, the number of its file. The chapter on making moves places these updates in the code.

## Collisions

A key has 64 bits, and positions far outnumber 2 ** 64, so two different positions can share a key. Such a pair is a collision. Random numbers make collisions rare, since a collision needs two positions whose numbers happen to combine to the same 64 bits. Two given positions share a key with odds of 1 in 2 ** 64, about 1 in 1.8 × 10 ** 19.

The search compares far more than two positions, and the odds grow with the count. A transposition table compares the key of each node with a key stored in the same slot, and over billions of lookups a collision does happen now and then: the table then offers a move from another position. The chapter on the transposition table explains why such a move is checked before it is played, and why engines accept the rest of the risk.

A repetition is the other use of the key: a position recurs when its key matches the key of an earlier position. The engine compares only a few dozen keys there, and a collision among so few is rare, but not impossible. A search survives one: a false repetition only misjudges a line. A program that ends games by the rules, such as one that plays engines against each other, cannot: a false repetition would declare a draw the game never reached, so such a program confirms each match by comparing the positions themselves, piece by piece and fact by fact. The chapter on making moves keeps those earlier keys and detects a repetition.

## Other keys

The same idea hashes any part of a position. Some engines keep a second key for the pawns alone, combining only the numbers of the pawns on their squares, and update it whenever a pawn is placed or removed. The key then names the pawn structure, whatever else stands on the board, and tables indexed by it learn about the pawn structure: the chapter on correction history uses such keys.
