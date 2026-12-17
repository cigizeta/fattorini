---
title: Making and unmaking moves
---

A search walks a tree of positions, one move at a time. It plays a move to go down to a child, and goes back up to the parent to try the next move. Engines go back up in one of two ways:

- **Make and unmake:** the engine holds a single position for the whole walk. `position.make_move(move)` plays a move on it, and `position.unmake_move(move)` takes the move back, restoring the position exactly as it was.
- **Copy-make:** the engine never takes a move back. It copies the position and plays the move on the copy; to go back up, it drops the copy and goes back to the parent, which nothing changed. The copies form a stack, explicit, as an array indexed by ply, or implicit, as one local variable in each call of a recursive search.

Both are common, and neither is better everywhere: the chapter explains each, and then what each costs. Either way, making a move runs once for every node of the search, millions of times a second, so it must be fast. It must also be exact: a position that comes out slightly wrong corrupts every node searched after it.

The chapter uses the names of the chapter on move generation, and a few more:

- `position.castling_rights` is the set of castling rights that remain, `position.en_passant` the en passant square or `None`, `position.halfmove_clock` the halfmove clock, and `position.fullmove_number` the fullmove number.
- `position.put_piece(piece, square)` places a piece on an empty square, and `position.remove_piece(square)` removes the piece on a square and returns it. Both update the mailbox and every bitboard together, as the chapter on board representation requires.
- `Piece(color, piece_type)` builds a piece, and `opposite(color)` is the other color.

## What a move destroys

The move and the position after it tell where the moving piece came from, but not what it captured: after e4d5, d5 holds the white pawn, and nothing says whether it captured a knight, a bishop, or nothing. A move destroys four facts:

- **The captured piece.**
- **The castling rights:** a lost right cannot be told from one that was never there.
- **The en passant square:** each move replaces it, or clears it.
- **The halfmove clock:** a capture or a pawn move resets it to 0, and 0 does not tell what it was before.

Making a move saves these four facts before it destroys them, and unmaking the move restores them. The engine keeps the saves on a stack, `position.undo_stack`, with one entry for each move made and not yet taken back. The stack matches the search: going down a ply pushes an entry, and going back up pops it. The fullmove number and the side to move need no save, since unmaking a move can always compute them back.

## Making a move

Making a move takes three steps: remove the captured piece, if any; move the piece on the origin to the destination; and update the rest of the position. Three special moves change the first two steps:

- **En passant** captures a pawn that does not stand on the destination, but one rank behind it, on the square the capturing pawn passes.
- **A promotion** puts a new piece on the destination, not the pawn that left.
- **Castling** moves a rook as well as the king. `ROOK_SQUARES` gives the squares of that rook, indexed by the destination of the king: for g1, the rook moves from h1 to f1.

The rest of the position follows. A pawn's double step sets the en passant square to the square it crossed; any other move clears it. A capture or a pawn move resets the halfmove clock, and any other move adds 1 to it. The castling rights lose those the move takes away. A move by Black adds 1 to the fullmove number. Last, the side to move swaps.

The castling rights take one line, with no test of which piece moved. `RIGHTS_LOST` gives, for each square, the rights lost by any move with that square as its origin or its destination: for e1, both of White's; for h1, `WHITE_KINGSIDE`; for a8, `BLACK_QUEENSIDE`; for most squares, none. A move from e1 is a king move, and loses both of White's rights. A move to h1 can only capture the rook there, or reach a square the rook has already left, and either way the right is gone. The table therefore handles the king, a rook that moves, a rook that is captured, and castling itself, all at once:

```python
def make_move(position, move):
    side = position.side_to_move
    captured_square = move.to_square
    if move.en_passant:  # the captured pawn is one rank behind to_square
        captured_square += -8 if side == WHITE else 8
    captured = position.piece_on(captured_square)
    position.undo_stack.append(Undo(captured, position.castling_rights,
                                    position.en_passant,
                                    position.halfmove_clock))
    if captured is not None:
        position.remove_piece(captured_square)
    piece = position.remove_piece(move.from_square)
    if move.promotion is not None:
        position.put_piece(Piece(side, move.promotion), move.to_square)
    else:
        position.put_piece(piece, move.to_square)
    if move.castles:
        rook_from, rook_to = ROOK_SQUARES[move.to_square]
        position.put_piece(position.remove_piece(rook_from), rook_to)
    double_step = (piece.piece_type == PAWN
                   and abs(move.to_square - move.from_square) == 16)
    position.en_passant = ((move.from_square + move.to_square) // 2
                           if double_step else None)
    if piece.piece_type == PAWN or captured is not None:
        position.halfmove_clock = 0
    else:
        position.halfmove_clock += 1
    position.castling_rights -= (RIGHTS_LOST[move.from_square]
                                 | RIGHTS_LOST[move.to_square])
    if side == BLACK:
        position.fullmove_number += 1
    position.side_to_move = opposite(side)
```

## Unmaking a move

Unmaking a move does the same steps backward, in reverse order. It swaps the side to move back first, so that `side` names the side that made the move, as it did in `make_move`:

```python
def unmake_move(position, move):
    undo = position.undo_stack.pop()
    side = opposite(position.side_to_move)
    position.side_to_move = side
    if side == BLACK:
        position.fullmove_number -= 1
    position.castling_rights = undo.castling_rights
    position.en_passant = undo.en_passant
    position.halfmove_clock = undo.halfmove_clock
    if move.castles:
        rook_from, rook_to = ROOK_SQUARES[move.to_square]
        position.put_piece(position.remove_piece(rook_to), rook_from)
    piece = position.remove_piece(move.to_square)
    if move.promotion is not None:
        piece = Piece(side, PAWN)  # the promoted piece becomes a pawn again
    position.put_piece(piece, move.from_square)
    if undo.captured is not None:
        captured_square = move.to_square
        if move.en_passant:
            captured_square += -8 if side == WHITE else 8
        position.put_piece(undo.captured, captured_square)
```

The order matters where two pieces could meet on one square. The moving piece leaves the destination before the captured piece returns to it; in `make_move`, the captured piece left that square before the moving piece arrived.

Unmaking needs the same move that was made, with its flags: the move alone tells that the piece on the destination was once a pawn, or that a rook moved beside the king. The search has it at hand, since it unmakes the move it has just searched.

## What else a move updates

The engine keeps more than the placement and the five facts. It keeps a hash key of the position, and a network evaluation keeps its accumulator, and both depend on where the pieces stand. Recomputing either from scratch after every move would cost more than the move itself. Engines update them instead, a piece at a time, inside `put_piece` and `remove_piece`, which every change to the placement goes through. The chapters on Zobrist hashing and on the accumulator explain the two updates. Either value is saved on the undo stack too, when restoring it is cheaper than updating it backward.

## Copy-make

[Copy-make](https://www.chessprogramming.org/Copy-Make) uses the same `make_move`, less the undo stack, on a copy of the position:

```python
def search_child(position, move):
    child = copy(position)  # the parent stays as it was
    child.make_move(move)
    return search(child)  # returning drops the child
```

Copy-make needs no unmake function, and no undo stack: the stack of copies keeps every fact a move destroys. A bug in unmaking, a position that comes back slightly wrong, cannot happen.

The price is the copy. A position of bitboards, a mailbox, and a few facts takes a few hundred bytes, and copying it at every node costs memory traffic that make-unmake avoids. Which way is faster depends on the size of the position and on the machine, and engines have used both. The two differ in how much they copy: make and unmake copies only the four facts a move destroys, onto the undo stack, while copy-make copies the whole position.
