---
title: Board representation
---

An engine must hold a position in memory before it can do anything with it. The way it holds it, its board representation, decides how fast it can answer the questions move generation, search, and evaluation ask millions of times a second: which pieces stand where, which squares a piece attacks, and what stands on a given square. The simplest representation, an array of the pieces by square, answers all of them, some slowly; most modern engines add [bitboards](https://en.wikipedia.org/wiki/Bitboard) for speed, and keep both.

## What a position holds

The pieces alone do not make a position. Two boards with the same pieces on the same squares can still differ in what moves are legal, and the rules of chess need five more facts to decide:

- **The side to move.**
- **The castling rights:** whether each side may still [castle](https://en.wikipedia.org/wiki/Castling) kingside and queenside. A right is lost for good once the king or that rook moves, even if it returns to its square.
- **The en passant square:** after a pawn advances two squares, the square it passed over, where an enemy pawn may capture it [en passant](https://en.wikipedia.org/wiki/En_passant) on the very next move, and only then. The position records the square only when such a capture is legal, and otherwise records none; the rest of the book assumes it.
- **The halfmove clock:** the plies since the last capture or pawn move. Under the [fifty-move rule](https://en.wikipedia.org/wiki/Fifty-move_rule), a game is drawn once fifty moves by each side, 100 plies, pass with neither.
- **The fullmove number:** the move number of the game, which starts at 1 and grows after each move by Black. It changes no legal move and no evaluation, and only text formats carry it.

[Repetitions](https://en.wikipedia.org/wiki/Threefold_repetition) need one fact more: the positions that came before. A position cannot tell whether it has occurred before, so the engine keeps that history beside it, as the chapter on terminal positions requires.

## Squares

An engine numbers the 64 squares from 0 to 63. The most common order runs along each rank, from a1 = 0, b1 = 1, through h1 = 7, then a2 = 8, up to h8 = 63. The file and the rank of a square then come out of its number with one operation each:

```python
def file_of(square):
    return square % 8  # 0 for the a-file, 7 for the h-file

def rank_of(square):
    return square // 8  # 0 for the first rank, 7 for the eighth

def square_of(file, rank):
    return rank * 8 + file
```

## The mailbox

The simplest representation is a [mailbox](https://www.chessprogramming.org/Mailbox): an array of 64 entries, indexed by square, each holding the piece on that square or nothing.

```python
piece = mailbox[square]  # None if the square is empty
```

The mailbox holds the whole placement, and with the five facts above, the whole position: an engine built on it alone plays correct chess. Making a move reads it every time, to learn which piece leaves the origin square and which, if any, it captures on the destination.

The mailbox is slow at questions about sets of squares. Where are the white knights? Which squares are occupied? Is the white king attacked? A mailbox answers each only by visiting squares one at a time, and an engine asks such questions millions of times a second.

## Bitboards

A bitboard answers a question about a set of squares at once. It is a 64-bit integer, one bit for each square: bit s is set when square s belongs to the set the bitboard stands for. Throughout this book, the code reads as Python but treats a bitboard as a compiled language does, as a 64-bit unsigned integer, not as one of Python's integers of unlimited width. An engine keeps the pieces in several bitboards, such as one for the white pawns. The starting position puts the white pawns on a2 to h2, squares 8 to 15, so their bitboard has bits 8 to 15 set and every other bit clear. Written in binary, with its highest bits first as every number is written, and one group of eight bits on each line, it reads:

```
rank 8  00000000
rank 7  00000000
rank 6  00000000
rank 5  00000000
rank 4  00000000
rank 3  00000000
rank 2  11111111
rank 1  00000000
```

Each line is one rank, the eighth on top and the first at the bottom, as on a board seen from White's side. Within a line, though, the order runs backward: the rightmost bit of a rank is its a-file square, and the leftmost its h-file square. A pawn on b2 alone would be the second 1 from the right on the rank 2 line, bit 9.

Sixty-four binary digits are too many to write, so engines write bitboards in hexadecimal, where one digit stands for four bits, from 0 for 0000 to F for 1111, and two digits stand for a rank. Without its leading zeros, the bitboard of the white pawns is:

```python
white_pawns = 0xFF00  # rank 2 all set (FF), rank 1 all clear (00)
```

Every bitboard constant reads the same way, two digits a rank, from the eighth rank on the left to the first on the right.

Bitboards pay off because one operation of the processor acts on all 64 squares at once. The bitwise operators of the language become operations on sets:

| Operation    | Python       | Meaning                    |
|--------------|--------------|----------------------------|
| Union        | `a \| b`     | squares in a or in b       |
| Intersection | `a & b`      | squares in both a and b    |
| Difference   | `a & ~b`     | squares in a but not in b  |
| Complement   | `~a`         | squares not in a           |

An engine commonly keeps 12 bitboards, one for each piece of each color: the white pawns, the white knights, and so on, up to the black king. Some keep 8 instead, one for each piece type, both colors together, and one for the pieces of each side; the white knights are then the intersection `knights & white`. Either way, the bitboards hold the whole placement, and every other set the engine needs can be computed from them. With 12 bitboards, the pieces of a side are the union of its six bitboards, and the occupied squares the union of both sides:

```python
white = (white_pawns | white_knights | white_bishops
         | white_rooks | white_queens | white_king)
occupied = white | black
empty = ~occupied
```

An engine may also store a computed set, such as the pieces of a side or the occupied squares, beside the bitboards it keeps. Storing a set makes reading it faster and making a move slower: the engine reads the stored set without an operation, but must update it on every move that changes it. The occupied squares are the usual example, read by nearly every part of move generation. An engine reads its sets far more often than it makes moves, so storing the ones it reads most usually pays, but only a measurement tells which.

Two more operations are frequent enough that processors carry an instruction for each: the [population count](https://en.wikipedia.org/wiki/Hamming_weight), `popcount` in the code, and the [count of trailing zeros](https://en.wikipedia.org/wiki/Find_first_set), `trailing_zeros`.

The population count of an integer is the number of its 1 bits. On a bitboard, each 1 bit is a square of the set, so the count is the number of squares in it:

```python
white_count = popcount(white)  # how many pieces White has
```

The count of trailing zeros of an integer is the number of 0 bits below its lowest 1 bit. On a bitboard, bit s is square s, so the count is the number of the lowest square in the set. With it, an engine walks through a set one square at a time:

```python
def squares(bitboard):
    while bitboard:
        square = trailing_zeros(bitboard)  # the lowest square in the set
        yield square
        bitboard = bitboard & ~(1 << square)  # that square removed
```

The left shift `1 << square` moves the single 1 bit of the integer 1 up by `square` places, to bit `square`: the result is the set holding that square alone. The difference then removes that square from the set, so that the next pass finds the next square. Move generation walks through the pieces of a side, and then through the squares each attacks, in this way.

## Mailbox and bitboards together

Bitboards answer questions about sets at once, but "what stands on e4?" only by testing every bitboard in turn, while the mailbox answers it with one read. Engines therefore keep both. The two hold the same placement, so every change to the position must update both, or they disagree: placing and removing a piece go through two functions that update the two together, and nothing else writes to either.

## FEN

[Forsyth-Edwards Notation](https://en.wikipedia.org/wiki/Forsyth%E2%80%93Edwards_Notation), FEN for short, writes a position as one line of text. The starting position reads:

```
rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
```

Its six fields, separated by spaces, are the six parts of a position:

1. **The pieces,** rank by rank from the eighth down to the first, each rank from the a-file to the h-file, ranks separated by slashes. A letter is a piece, uppercase for White and lowercase for Black: K, Q, R, B, N, and P for the king, the queen, the rook, the bishop, the knight, and the pawn. A digit stands for that many consecutive empty squares: 8 is a whole empty rank, as on the third to sixth ranks of the starting position, and 4P3 is a rank whose only piece is a white pawn on the e-file.
2. **The side to move:** w or b.
3. **The castling rights:** K and Q for White's kingside and queenside, k and q for Black's, or - for none.
4. **The en passant square,** such as e3, or - for none. FEN records it after every double step, whether or not an enemy pawn can capture there; the rules of chess, which decide when two positions are the same, care only when a legal capture can be made. An engine that reads a FEN therefore drops an en passant square that no legal capture can use.
5. **The halfmove clock.**
6. **The fullmove number.**

FEN is how positions travel between programs: test suites list positions in it, and the UCI protocol, below, sends a position to an engine as a FEN followed by the moves played since. An engine reads FEN into its board representation, and writes it back to report or record a position.

## PGN

FEN writes a position; [Portable Game Notation](https://en.wikipedia.org/wiki/Portable_Game_Notation), PGN for short, writes a whole game. A game in PGN is a few tags, such as the players, the date, and the result, then the moves as a player writes them, Nf3 or exd5. A game that does not start from the starting position carries its first position as a FEN, in a tag of its own. Collections of games, opening books, and the games engines play against each other are kept in PGN.

## UCI

The [Universal Chess Interface](https://en.wikipedia.org/wiki/Universal_Chess_Interface), UCI for short, is how an engine talks to the program that keeps the game: that program sends the position and asks for a move, and the engine answers with it. UCI writes a move by its squares, g1f3 or e7e8q, as engines store it. The chapter on UCI explains the protocol.
