---
title: Move generation
---

Given a position, which moves are legal? Move generation answers in two stages. It first lists the pseudo-legal moves: each piece's moves by its pattern, the same patterns as its attacks, with no regard for check. It then removes the moves that leave the side's own king in check. What remains are the legal moves.

The chapter builds on the two previous ones: a piece's moves start from its attacks. In the code, `position` names the parts of a position:

- `position.side_to_move` is the side to move.
- `position.own` is the bitboard of the pieces of the side to move.
- `position.enemies` is the bitboard of the pieces of its opponent.
- `position.occupied` is the bitboard of the pieces of both sides.
- `position.own_pieces(piece_type)` is the bitboard of the pieces of one type of the side to move.
- `position.enemy_pieces(piece_type)` is the bitboard of the opponent's pieces of one type.
- `position.piece_on(square)` is the piece on a square, from the mailbox, or `None`. A piece has a color, `piece.color`, and a type, `piece.piece_type`: one of `PAWN`, `KNIGHT`, `BISHOP`, `ROOK`, `QUEEN`, `KING`.

A move has five fields:

- `move.from_square` is the square the move leaves.
- `move.to_square` is the square the move reaches.
- `move.promotion` is the piece type a pawn promotes to, or `None` if the move does not promote.
- `move.castles` is `True` if the move castles, `False` otherwise.
- `move.en_passant` is `True` if the move captures en passant, `False` otherwise.

`Move(from_square, to_square)` builds a move with no promotion, no castling, and no en passant. A move that has any one of them names it: `Move(E7, E8, promotion=QUEEN)`.

## What a move is

Move generation produces moves, and every later chapter stores, compares, and plays them. Each engine [encodes a move](https://www.chessprogramming.org/Encoding_Moves) in its own format, but most formats share a backbone: the square the move leaves and the square it reaches, plus a few flags. The flags specify what the two squares cannot say, the piece a pawn promotes to, and what they say only with the position's help: whether the move castles or captures en passant. Some engines also flag a capture or a pawn's double step, which the position could tell but a flag tells faster. Many engines fit the whole move in 16 bits: 6 for each square, 4 for the flags.

A move rarely records the piece that moves, or the side that moves it. The position supplies both: the piece is the one on the square the move leaves, and the side is the side to move. A move is thus what UCI writes, g1f3 or e7e8q, and not what a player writes, Nf3: it names squares, not pieces.

A move therefore means something only in a position. The same g1f3 moves a knight in one position, a queen in another, and is illegal in a third, where g1 is empty. A move generated in a position is legal there; a move carried from another position, as the search does when it remembers a move, must be checked before it is played.

## Knights, bishops, rooks, queens, and kings

These pieces move as they attack. A piece may move to any square it attacks, except one holding a piece of its own side: it attacks that square, but cannot capture there. Its target squares are its attacks less the side's own pieces, and each target makes one move.

`attacks_from` gives the attacks of one piece, from the tables of the two previous chapters. `piece_moves` gives the moves of these pieces onto the squares of `allowed`:

```python
def attacks_from(piece_type, square, occupied):
    if piece_type == KNIGHT:
        return KNIGHT_ATTACKS[square]
    if piece_type == BISHOP:
        return bishop_attacks(square, occupied)
    if piece_type == ROOK:
        return rook_attacks(square, occupied)
    if piece_type == QUEEN:
        return queen_attacks(square, occupied)
    return KING_ATTACKS[square]

def piece_moves(position, allowed):
    moves = []
    for piece_type in (KNIGHT, BISHOP, ROOK, QUEEN, KING):
        for from_square in squares(position.own_pieces(piece_type)):
            attacks = attacks_from(piece_type, from_square, position.occupied)
            for to_square in squares(attacks & allowed):
                moves.append(Move(from_square, to_square))
    return moves
```

The caller chooses the allowed squares, and with them which moves come out:

| Call | Allowed squares | Moves |
|---|---|---|
| `piece_moves(position, ~position.own)` | the empty and the enemy squares | every move |
| `piece_moves(position, position.enemies)` | the enemy squares | the captures |
| `piece_moves(position, ~position.occupied)` | the empty squares | the quiet moves |

The first call gives every move of these pieces, since a piece may move to any square it attacks but one of its own side. The other two give part of the moves, which the search often wants, as a later section explains.

## Pawns

Pawns are the exception: they do not move as they attack. A pawn captures diagonally forward, onto an enemy piece; it moves straight forward, one square, onto an empty square; from its starting rank, it may move two squares, if both are empty; and on the last rank, it promotes to a knight, a bishop, a rook, or a queen, the side's choice, which makes four moves of each.

An engine generates the moves of all the pawns at once, with the steps of the chapter on attacks, as it generates their attacks. For White, four sets hold the squares the pawns reach, one for each way a pawn moves, except en passant:

```python
white_pawns = position.own_pieces(PAWN)
empty = ~position.occupied
single = up(white_pawns) & empty      # one step, onto an empty square
double = up(single & RANK_3) & empty  # a second step, from the third rank
left_captures = up(left(white_pawns)) & position.enemies    # toward the a-file
right_captures = up(right(white_pawns)) & position.enemies  # toward the h-file
```

`single` holds every empty square one step ahead of a pawn. A double step is a single step that lands on the third rank, `RANK_3` being 0xFF0000, taken again onto an empty square: a pawn on its starting rank, the second, lands there after one step. The captures are the diagonal steps onto enemy pieces. En passant is a capture too, but onto an empty square, so these sets miss it; it comes after them.

The sets give the squares the pawns reach, but a move also needs the square each pawn leaves. All the moves of one set cover the same distance, `offset`, between the square a pawn leaves and the square it reaches: a single step adds 8 to the square number, a double step 16, a capture toward the a-file 7, and one toward the h-file 9. The square a pawn leaves is therefore the square it reaches less that offset. `add_pawn_moves` turns a set into moves this way, and makes four moves of each square on the last rank:

```python
def add_pawn_moves(moves, to_squares, offset):
    for to_square in squares(to_squares):  # each square a pawn reaches
        from_square = to_square - offset   # the square that pawn leaves
        if (1 << to_square) & RANK_8:      # onto the last rank: a promotion
            for piece_type in (KNIGHT, BISHOP, ROOK, QUEEN):
                moves.append(Move(from_square, to_square, promotion=piece_type))
        else:
            moves.append(Move(from_square, to_square))

moves = []
add_pawn_moves(moves, single, 8)
add_pawn_moves(moves, double, 16)
add_pawn_moves(moves, left_captures, 7)
add_pawn_moves(moves, right_captures, 9)
```

A pawn that has just made a double step may be captured en passant, on the next move only, as if it had made a single step. For example, after Black plays d7d5, a white pawn on c5 or e5 may capture the black pawn by moving to d6, the square the black pawn crossed. The position records that square, d6 here, as `position.en_passant`, which is `None` when the last move was no double step. The white pawns that may capture en passant stand on the squares a black pawn on d6 would attack, c5 and e5:

```python
if position.en_passant is not None:
    target = 1 << position.en_passant
    for from_square in squares(black_pawn_attacks(target) & white_pawns):
        moves.append(Move(from_square, position.en_passant, en_passant=True))
```

Black's pawns are the mirror image: `black_pawns` for `white_pawns`, `down` for `up`, `RANK_6` for `RANK_3`, `RANK_1` for `RANK_8`, negative offsets, and `white_pawn_attacks` for the en passant square.

## Castling

Castling moves the king two squares toward a rook, and the rook to the square the king crossed. It is legal when four conditions hold:

- **The right:** the side still has the castling right on that side of the board. The position records the rights, as FEN does, in `position.castling_rights`: the set of those among `WHITE_KINGSIDE`, `WHITE_QUEENSIDE`, `BLACK_KINGSIDE`, and `BLACK_QUEENSIDE` that remain. A king move or a rook move loses them.
- **An empty path:** the squares between the king and the rook are empty.
- **No check:** the king is not in check.
- **No attacked square:** the king neither crosses nor lands on a square the opponent attacks.

The last two are about check, so castling, unlike every other move, is checked for check while it is generated. A square is attacked if the attackers of the previous chapter, intersected with the enemy pieces, are not empty. For White on the king's side, the king goes from e1 to g1, crossing f1:

```python
def attacked(position, square, occupied):
    return (attackers(position, square, occupied) & position.enemies) != 0

if (WHITE_KINGSIDE in position.castling_rights      # the right
        and (position.occupied & (F1 | G1)) == 0    # an empty path
        # e1: no check; f1, g1: no attacked square
        and not any(attacked(position, s, position.occupied)
                    for s in (E1, F1, G1))):
    moves.append(Move(E1, G1, castles=True))
```

On the queen's side, the king goes from e1 to c1, crossing d1: b1, c1, and d1 must be empty, for the rook passes b1, but only e1, d1, and c1 must not be attacked. Black's castling is the same on the eighth rank.

## Captures and quiet moves

The search often wants part of the list. The chapter on move ordering generates the captures first, and the other moves, the quiet ones, only if no capture ends the search; quiescence search generates the captures alone. Both parts come from the same code, with other allowed squares:

- **The captures:** `piece_moves(position, position.enemies)`, the pawn captures, en passant, and every promotion, by capture or by a step. A promotion counts with the captures, since it changes the material as a capture does.
- **The quiet moves:** `piece_moves(position, ~position.occupied)`, the pawn steps that do not promote, and castling.

Together the two parts hold every pseudo-legal move exactly once. The quiet moves are never generated in a position whose search ends on a capture.

## Legal moves

A pseudo-legal move is legal if it does not leave the side's own king in check. The simplest test plays the move, asks whether that king is attacked, and takes the move back. `position.make_move(move)` plays a move, and `position.unmake_move(move)` takes it back; the next chapter, on making moves, explains both.

The names `own` and `enemy` follow the side to move, and playing a move changes the side to move. Suppose White moves. Before the move, White's pieces are `position.own`; after it, Black is to move, and the same white pieces are `position.enemies`, White's king `position.enemy_pieces(KING)`. The black pieces, which may now attack that king, are `position.own`. So after the move, the code finds the mover's king among the enemy pieces, and its attackers among the own pieces:

```python
def is_legal(position, move):
    position.make_move(move)  # the side to move swaps
    king = trailing_zeros(position.enemy_pieces(KING))  # the mover's king
    attacked = (attackers(position, king, position.occupied)
                & position.own) != 0  # the new side to move attacks it
    position.unmake_move(move)
    return not attacked
```

Castling passes this test too, although the generator already checked the king's whole path: the test sees only the square the king lands on, and the generator also sees the squares before it. The legal moves are the pseudo-legal moves that pass:

```python
def legal_moves(position):
    return [move for move in pseudo_legal_moves(position)
            if is_legal(position, move)]
```

The test is simple but slow: it plays and takes back every move. Engines use a faster test, which judges each move on the position before it, from the pieces giving check and the pieces pinned to the king. It is more complex, with special cases, and this book leaves it out.

A side with no legal move has either lost or drawn: in check, it is [checkmated](https://en.wikipedia.org/wiki/Checkmate); not in check, [stalemated](https://en.wikipedia.org/wiki/Stalemate). Finding out needs only whether some legal move exists, and the answer comes at the first legal move found, with no need to test the others:

```python
def has_legal_move(position):
    return any(is_legal(position, move)
               for move in pseudo_legal_moves(position))
```

## A move from elsewhere

A move remembered from another position, such as the transposition table's, is checked in two steps before it is played: that it is pseudo-legal here, and then `is_legal`, as every move. The first step asks whether the generator would produce the move, without generating them all: a piece of the side to move stands on its square, and attacks the other, which holds no piece of its side. Pawns and castling have more rules, but a remembered pawn move or castling is rare enough that generating the pawn moves or the castling moves, and looking for it there, serves:

```python
def is_pseudo_legal(position, move):
    piece = position.piece_on(move.from_square)
    if piece is None or piece.color != position.side_to_move:
        return False  # from_square is empty, or holds an enemy piece
    if piece.piece_type == PAWN:
        return move in pawn_moves(position)  # rare: generate and look
    if move.castles:
        return move in castling_moves(position)  # rare: generate and look
    if move.promotion is not None or move.en_passant:
        return False  # pawn moves only, and pawns were handled above
    attacks = attacks_from(piece.piece_type, move.from_square,
                           position.occupied)
    # the piece attacks the square it reaches, which holds no piece of its own
    return (attacks & ~position.own & (1 << move.to_square)) != 0
```

A generator is easy to get subtly wrong, in a rare case such as an en passant that uncovers the king. The chapter on perft shows how engines test it, by counting the moves of every position a few moves deep and comparing the counts with known ones.
