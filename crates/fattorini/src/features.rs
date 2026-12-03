//! A position as the trainer stores it (`CanonicalPosition`), and the two row encodings the network
//! builds on: halfk's piece rows (`halfk`) and the typed threats (`full_threats`). Which rows a
//! network sums, and where each block sits, is `network::rows`' and `network::spec`'s.

use crate::board::castling_rights::CastlingRights;
use crate::board::color::Color;
use crate::board::piece::Piece;
use crate::board::piece_type::PieceType;
use crate::board::square::Square;
use crate::board::Board;

/// One position's canonical, perspective-agnostic snapshot: everything `extract_canonical` reads
/// off a `Board` once, cheap enough to store on disk directly (`cache.rs`). Deliberately *not*
/// oriented, mirrored, or split by perspective: every network's rows are built from it, through the
/// board it rebuilds (`board_from_canonical`). `side_to_move` says which king's perspective is
/// "own". A frozen test set stores positions once and training only ever reads back what got
/// written to disk, so anything a network needs has to be a field here, not synthesized later from
/// a `Board` that no longer exists by training time.
#[derive(Clone)]
pub struct CanonicalPosition {
    pub side_to_move: Color,
    /// Every non-king piece on the board, packed via `pack_canonical_piece` -- at most 30 (a
    /// legal position starts with exactly 32 pieces, 2 of them kings, and only loses pieces to
    /// captures, never gains beyond that).
    pub pieces: Vec<u16>,
    pub white_king: Square,
    pub black_king: Square,
    /// Absolute (White/Black), never reoriented here.
    pub castling_rights: CastlingRights,
    /// The en passant target square's *file* only (0..7) -- its rank is never free information
    /// (always rank 3 or 6, already fully determined by `side_to_move`). `None` when no en passant
    /// capture is available.
    pub en_passant_file: Option<u8>,
}

/// Packs one canonical (on-disk, unmirrored) piece into a single `u16`: its absolute `square`
/// (`0..64`) and its own type-and-color identity (`0..10` -- 5 non-king types x White/Black, not
/// own/opponent, since a canonical snapshot has no perspective yet to be relative to) never
/// collide and comfortably fit (`63*10 + 9 = 639`).
pub fn pack_canonical_piece(square: Square, piece_type: PieceType, color: Color) -> u16 {
    let type_and_color = piece_type as u16 * 2 + color as u16;
    square as u16 * 10 + type_and_color
}

/// The exact inverse of `pack_canonical_piece`.
pub fn unpack_canonical_piece(packed: u16) -> (Square, PieceType, Color) {
    let type_and_color = packed % 10;
    let square = Square::try_from((packed / 10) as u8).expect("packed canonical square out of range");
    let piece_type = PieceType::try_from((type_and_color / 2) as u8).expect("packed canonical piece type out of range");
    let color = Color::try_from((type_and_color % 2) as u8).expect("packed canonical color out of range");
    (square, piece_type, color)
}

/// Mirrors `square` vertically (rank flipped, file unchanged: `square XOR 56`, exact under LERF
/// numbering since rank occupies bits 3-5 and file occupies bits 0-2) when `color` is `Black`,
/// leaving it unchanged for `White`. Stockfish's convention (HalfKA mirrors rather than rotates:
/// rotation swaps kingside and queenside, losing the asymmetry castling rights introduce): each
/// color's own perspective is expressed in a common coordinate frame so the same weights serve
/// both. `transformer_vocab.rs` reuses the same rule for its own vocabulary.
pub fn oriented_square(square: Square, color: Color) -> Square {
    match color {
        Color::White => square,
        Color::Black => Square::try_from(square as u8 ^ 56).unwrap(),
    }
}

/// Scans `board` once for everything a `CanonicalPosition` needs: side to move, every non-king
/// occupied square (paired with its own type and color, absolute, never mirrored), both kings' own
/// absolute squares, castling rights, and the en passant target file.
pub fn extract_canonical(board: &Board) -> CanonicalPosition {
    let mut pieces = Vec::with_capacity(30);
    for color in [Color::White, Color::Black] {
        for piece_type in PieceType::ALL {
            if piece_type == PieceType::King {
                continue;
            }
            for square in board.bitboard(Piece::new(color, piece_type)).squares() {
                pieces.push(pack_canonical_piece(square, piece_type, color));
            }
        }
    }

    let white_king = king_square(board, Color::White);
    let black_king = king_square(board, Color::Black);
    let en_passant_file = board.en_passant_square().map(|square| square.file() as u8);

    CanonicalPosition {
        side_to_move: board.side_to_move(),
        pieces,
        white_king,
        black_king,
        castling_rights: board.castling_rights(),
        en_passant_file,
    }
}

/// The exact inverse of `extract_canonical`, up to the halfmove clock, which a record does not
/// store: the board a training record was written from. The attacks come from the engine's own
/// attack generation, which reads a `Board`, so the record goes back to one rather than the attacks
/// being rebuilt a second way.
pub fn board_from_canonical(canonical: &CanonicalPosition) -> Board {
    let mut placement: Vec<(Square, Piece)> = canonical
        .pieces
        .iter()
        .map(|&packed| {
            let (square, piece_type, color) = unpack_canonical_piece(packed);
            (square, Piece::new(color, piece_type))
        })
        .collect();
    placement.push((canonical.white_king, Piece::new(Color::White, PieceType::King)));
    placement.push((canonical.black_king, Piece::new(Color::Black, PieceType::King)));
    // The en passant square is on the rank the pawn skipped: the sixth for White to move, the third
    // for Black.
    let en_passant_square = canonical.en_passant_file.map(|file| {
        let rank = match canonical.side_to_move {
            Color::White => 5,
            Color::Black => 2,
        };
        Square::try_from(rank * 8 + file).expect("an en passant file is 0 to 7")
    });
    Board::from_placement(&placement, canonical.side_to_move, canonical.castling_rights, en_passant_square)
}

fn king_square(board: &Board, color: Color) -> Square {
    board
        .bitboard(Piece::new(color, PieceType::King))
        .squares()
        .next()
        .expect("a legal position always has exactly one king per side")
}

/// Typed threats: each perspective sees every attack on the board by a piece of either colour on a
/// piece of either colour, one row per (attacker colour, attacker type, attacker square, target
/// colour, target type, target square). Colours are relative to the perspective (0 its own, 1 the
/// opponent's), both squares oriented for it and mirrored with its king, as halfk's. A slider stops
/// at the first piece of either colour, no x-rays, pins ignored, the king attacks as any piece, en
/// passant not an attack, attacks on kings included.
///
/// Why typed: an untyped row, (attacker square, target square), adds one vector whatever the two
/// pieces are, a pawn defending a knight and a king defending a queen alike. Typed rows make the
/// pieces' conjunction an input instead of something the activations must learn.
///
/// Indexed densely over the pairs an attack can reach on an empty board: per attacker colour,
/// knight 336, bishop 560, rook 896, queen 1,456, king 420, pawn 98 (from every square, one
/// direction), 3,766 pairs, each times 12 target identities. 90,384 rows, past `u16`, so this
/// module's rows are `u32`.
///
/// Training adds `FACTOR_ROWS`, one per (attacker colour, target colour, attacker square, target
/// square) whatever the types. Each typed row is about 12 times rarer than its factor, which
/// teaches it from every position until its own data moves it, as halfk's piece factor does for a
/// rare king bucket.
pub mod full_threats {
    use std::sync::OnceLock;

    use crate::board::bitboard::Bitboard;
    use crate::board::color::Color;
    use crate::board::piece::Piece;
    use crate::board::piece_type::PieceType;
    use crate::board::square::Square;
    use crate::board::Board;
    use crate::movegen::bishop::bishop_attacks;
    use crate::movegen::king::king_attacks;
    use crate::movegen::knight::knight_attacks;
    use crate::movegen::pawn::pawn_attacks;
    use crate::movegen::queen::queen_attacks;
    use crate::movegen::rook::rook_attacks;

    /// The (attacker type, attacker square, target square) pairs an attacker colour can reach on an
    /// empty board.
    pub const PAIRS: usize = 3_766;

    /// The typed rows a perspective: both attacker colours' pairs, times 12 target identities.
    pub const ROWS: usize = 2 * PAIRS * 12;

    /// The training factor's rows: (attacker colour, target colour, attacker square, target square).
    pub const FACTOR_ROWS: usize = 4 * 64 * 64;

    struct Tables {
        /// Each pair's (from, to), both colours' in order: `factor_row`'s inverse lookup.
        squares: Vec<(u8, u8)>,
    }

    fn attacks_of(piece_type: PieceType, square: Square, color: Color, occupancy: Bitboard) -> Bitboard {
        match piece_type {
            PieceType::Pawn => pawn_attacks(square, color),
            PieceType::Knight => knight_attacks(square),
            PieceType::Bishop => bishop_attacks(square, occupancy),
            PieceType::Rook => rook_attacks(square, occupancy),
            PieceType::Queen => queen_attacks(square, occupancy),
            PieceType::King => king_attacks(square),
        }
    }

    fn tables() -> &'static Tables {
        static TABLES: OnceLock<Tables> = OnceLock::new();
        TABLES.get_or_init(|| {
            let mut squares = Vec::with_capacity(2 * PAIRS);
            for attacker in REACH {
                for piece_type in attacker {
                    for (from, reach) in piece_type.into_iter().enumerate() {
                        squares.extend(Bitboard::from_bits(reach).squares().map(|to| (from as u8, to as u8)));
                    }
                }
            }
            Tables { squares }
        })
    }

    /// `Tables`' `attacks` and `offsets` again, computed at compile time, for `row`: read on every
    /// typed row of every update, where `tables()`' `OnceLock` check (`Once::is_completed`, an
    /// atomic load) was about 2% of a psq search (samply, 2026-12-03). Built without the move
    /// generator, by walking each step and ray, and checked against `tables()`, which is.
    static REACH: [[[u64; 64]; 6]; 2] = empty_board().0;
    static OFFSETS: [[[u16; 64]; 6]; 2] = empty_board().1;

    /// One square's bit at (`file`, `rank`), or none off the board.
    const fn bit(file: i8, rank: i8) -> u64 {
        if file >= 0 && file < 8 && rank >= 0 && rank < 8 { 1u64 << (rank * 8 + file) } else { 0 }
    }

    /// Every square one of `steps` reaches from (`file`, `rank`): once each, or along the whole ray
    /// when `slide`, on an empty board.
    const fn walk(file: i8, rank: i8, steps: &[(i8, i8)], slide: bool) -> u64 {
        let mut bits = 0;
        let mut index = 0;
        while index < steps.len() {
            let (df, dr) = steps[index];
            let (mut f, mut r) = (file + df, rank + dr);
            while bit(f, r) != 0 {
                bits |= bit(f, r);
                if !slide {
                    break;
                }
                f += df;
                r += dr;
            }
            index += 1;
        }
        bits
    }

    /// A table by attacker colour, piece type and square, as `REACH` and `OFFSETS` are.
    type ByAttacker<T> = [[[T; 64]; 6]; 2];

    /// `REACH` and `OFFSETS`: `attacker` 0 is White (pawns attack upward), 1 Black; the types in
    /// `PieceType`'s order.
    const fn empty_board() -> (ByAttacker<u64>, ByAttacker<u16>) {
        const KNIGHT: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
        const DIAGONAL: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
        const STRAIGHT: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        const AROUND: [(i8, i8); 8] = [(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (-1, 0), (0, 1), (0, -1)];
        let mut reach = [[[0u64; 64]; 6]; 2];
        let mut offsets = [[[0u16; 64]; 6]; 2];
        let mut attacker = 0;
        while attacker < 2 {
            let up: i8 = if attacker == 0 { 1 } else { -1 };
            let mut next = 0usize;
            let mut piece_type = 0;
            while piece_type < 6 {
                let mut from = 0;
                while from < 64 {
                    let (file, rank) = ((from % 8) as i8, (from / 8) as i8);
                    let bits = match piece_type {
                        0 => walk(file, rank, &[(-1, up), (1, up)], false),
                        1 => walk(file, rank, &KNIGHT, false),
                        2 => walk(file, rank, &DIAGONAL, true),
                        3 => walk(file, rank, &STRAIGHT, true),
                        4 => walk(file, rank, &DIAGONAL, true) | walk(file, rank, &STRAIGHT, true),
                        _ => walk(file, rank, &AROUND, false),
                    };
                    reach[attacker][piece_type][from] = bits;
                    offsets[attacker][piece_type][from] = next as u16;
                    next += bits.count_ones() as usize;
                    from += 1;
                }
                piece_type += 1;
            }
            assert!(next == PAIRS, "an attacker colour's empty-board pairs are not PAIRS");
            attacker += 1;
        }
        (reach, offsets)
    }

    /// The typed row of one attack, from 0: `attacker` and `target` the colours relative to the
    /// perspective (0 own, 1 opponent), `from` and `to` already oriented and mirrored.
    pub fn row(attacker: usize, attacker_type: PieceType, from: usize, target: usize, target_type: PieceType, to: usize) -> usize {
        let reach = REACH[attacker][attacker_type as usize][from];
        debug_assert!(reach & (1u64 << to) != 0, "{attacker_type:?} on {from} cannot reach {to} on an empty board");
        let below = (1u64 << to) - 1;
        let pair = attacker * PAIRS + OFFSETS[attacker][attacker_type as usize][from] as usize + (reach & below).count_ones() as usize;
        12 * pair + 6 * target + target_type as usize
    }

    /// The factor row of a typed row (`row`), from 0: its colours and squares, whatever the types.
    pub fn factor_row(row: usize) -> usize {
        debug_assert!(row < ROWS, "{row} is not a typed row");
        let pair = row / 12;
        let target = (row % 12) / 6;
        let attacker = pair / PAIRS;
        let (from, to) = tables().squares[pair];
        (2 * attacker + target) * 4096 + 64 * from as usize + to as usize
    }

    /// The typed row of one attack on the board, from 0, seen from `perspective`: the colours made
    /// relative to it, both squares oriented, and mirrored left-right when `mirror`. Every typed row
    /// the engine reads goes through it, a whole board's (`push_rows_from`) and a move's changes
    /// (`for_each_move_change`) alike, so the two cannot disagree.
    #[inline]
    pub fn row_of(perspective: Color, mirror: bool, attacker: Piece, from: Square, target: Piece, to: Square) -> usize {
        // `oriented_square` (Black's squares flipped by rank, `^ 56`) then the mirror (`^ 7`), as
        // one XOR on the index: no `Square` built and checked for each square, which samply found
        // (2026-12-03) about 1% of a typed network's search beside `row_of`'s own.
        let flip = (if perspective == Color::Black { 56 } else { 0 }) ^ (if mirror { 7 } else { 0 });
        let oriented = |square: Square| square as usize ^ flip;
        let relative = |piece: Piece| (piece.color() != perspective) as usize;
        row(relative(attacker), attacker.piece_type(), oriented(from), relative(target), target.piece_type(), oriented(to))
    }

    /// Pushes onto `rows` `perspective`'s typed row of every attack on `board`, from `first_row`,
    /// both squares mirrored left-right when `mirror` (decided by the perspective's king).
    ///
    /// Each attacker's attacked pieces in one loop, the target read from the mailbox: a loop over
    /// the 12 target bitboards, most of them empty, was 188 of `Bitboard::next`'s 619 samples, 4.4%
    /// of a halfk search (samply, 2026-12-03). The rows come in another order, which the accumulator's sums,
    /// wrapping additions, do not depend on.
    pub fn push_rows_from(board: &Board, perspective: Color, first_row: usize, mirror: bool, rows: &mut Vec<u32>) {
        let occupancy = board.all_occupancy();
        for attacker_color in [perspective, perspective.opposite()] {
            for attacker_type in PieceType::ALL {
                let attacker = Piece::new(attacker_color, attacker_type);
                for from in board.bitboard(attacker).squares() {
                    for to in (attacks_of(attacker_type, from, attacker_color, occupancy) & occupancy).squares() {
                        let target = board.piece_at(to).expect("an occupied square holds a piece");
                        rows.push((first_row + row_of(perspective, mirror, attacker, from, target, to)) as u32);
                    }
                }
            }
        }
    }

    /// One attack a move makes (`added`) or breaks, in absolute colours and squares: a perspective's
    /// row is `row_of` it.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ThreatChange {
        pub attacker: Piece,
        pub from: Square,
        pub target: Piece,
        pub to: Square,
        pub added: bool,
    }

    /// The pieces of a board as a move's operations change them, one at a time: the parent's copy,
    /// so the parent itself is never touched.
    struct Scratch {
        pieces: [Bitboard; 12],
        mailbox: [Option<Piece>; 64],
        occupancy: Bitboard,
    }

    impl Scratch {
        /// The board's own arrays copied whole: a walk over the occupied squares to rebuild the
        /// mailbox ran on every update, part of `Bitboard::next`'s 3.7% of a halfk search
        /// (samply, 2026-12-03).
        fn of(board: &Board) -> Scratch {
            Scratch { pieces: board.pieces(), mailbox: board.mailbox(), occupancy: board.all_occupancy() }
        }

        fn both(&self, piece_type: PieceType) -> Bitboard {
            self.pieces[Piece::new(Color::White, piece_type) as usize] | self.pieces[Piece::new(Color::Black, piece_type) as usize]
        }

        /// Every piece, both colours, attacking `square` through `occupancy`: `see::attackers_to`
        /// on these pieces.
        fn attackers_to(&self, square: Square, occupancy: Bitboard) -> Bitboard {
            let diagonal = self.both(PieceType::Bishop) | self.both(PieceType::Queen);
            let straight = self.both(PieceType::Rook) | self.both(PieceType::Queen);
            let attackers = (knight_attacks(square) & self.both(PieceType::Knight))
                | (king_attacks(square) & self.both(PieceType::King))
                | (bishop_attacks(square, occupancy) & diagonal)
                | (rook_attacks(square, occupancy) & straight)
                | (pawn_attacks(square, Color::Black) & self.pieces[Piece::new(Color::White, PieceType::Pawn) as usize])
                | (pawn_attacks(square, Color::White) & self.pieces[Piece::new(Color::Black, PieceType::Pawn) as usize]);
            attackers & occupancy
        }

        fn piece_on(&self, square: Square) -> Piece {
            self.mailbox[square as usize].expect("an occupied square holds a piece")
        }

        /// Pushes the attacks that putting `piece` on the empty `square` (`put`), or removing it
        /// from there, makes or breaks, read before the operation is applied:
        ///
        /// - the piece's own attacks on occupied squares;
        /// - every piece attacking the square, which now attacks the piece or no longer does;
        /// - for each slider among them, the first piece beyond the square on its ray, which the
        ///   square now blocks (`put`) or uncovers: the squares its attacks reach with the square
        ///   empty and not with it occupied.
        #[inline(always)]
        fn push_changes(&self, piece: Piece, square: Square, put: bool, sink: &mut impl FnMut(ThreatChange)) {
            let here = Bitboard::from_square(square);
            let (with, without) = (self.occupancy | here, self.occupancy & !here);
            for to in (attacks_of(piece.piece_type(), square, piece.color(), with) & without).squares() {
                sink(ThreatChange { attacker: piece, from: square, target: self.piece_on(to), to, added: put });
            }
            for from in self.attackers_to(square, without).squares() {
                let attacker = self.piece_on(from);
                sink(ThreatChange { attacker, from, target: piece, to: square, added: put });
                let (attacker_type, color) = (attacker.piece_type(), attacker.color());
                if matches!(attacker_type, PieceType::Bishop | PieceType::Rook | PieceType::Queen) {
                    let beyond = attacks_of(attacker_type, from, color, without) & !attacks_of(attacker_type, from, color, with);
                    for to in (beyond & without).squares() {
                        sink(ThreatChange { attacker, from, target: self.piece_on(to), to, added: !put });
                    }
                }
            }
        }

        fn apply(&mut self, piece: Piece, square: Square, put: bool) {
            let here = Bitboard::from_square(square);
            if put {
                self.pieces[piece as usize] = self.pieces[piece as usize] | here;
                self.occupancy = self.occupancy | here;
                self.mailbox[square as usize] = Some(piece);
            } else {
                self.pieces[piece as usize] = self.pieces[piece as usize] & !here;
                self.occupancy = self.occupancy & !here;
                self.mailbox[square as usize] = None;
            }
        }
    }

    /// Hands `sink` every attack a move makes or breaks, as it is found, with nothing stored:
    /// `parent` the board before the move and `ops` its pieces taken off (`false`) and put on
    /// (`true`), as `PieceChanges::of_move` gives them. Every removal is applied before any put,
    /// whatever their order in `ops`: a square is emptied before anything lands on it, as castling
    /// in Chess960 would need. An attack made and broken within one move comes twice, once each
    /// way; the sum over the changes is exact. The engine's update maps each straight to its
    /// perspectives' rows.
    #[inline(always)]
    pub fn for_each_move_change(parent: &Board, ops: &[(Piece, Square, bool)], mut sink: impl FnMut(ThreatChange)) {
        let mut scratch = Scratch::of(parent);
        for put in [false, true] {
            for &(piece, square, added) in ops {
                if added == put {
                    scratch.push_changes(piece, square, put, &mut sink);
                    scratch.apply(piece, square, put);
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::features::oriented_square;
        use crate::movegen::see::attackers_to;

        fn board(fen: &str) -> Board {
            Board::from_fen(fen).unwrap().0
        }

        fn move_changes(parent: &Board, mv: crate::board::chess_move::Move) -> Vec<ThreatChange> {
            let mut changes = Vec::new();
            for_each_move_change(parent, crate::network::changes::PieceChanges::of_move(parent, mv).entries(), |change| changes.push(change));
            changes
        }

        const POSITIONS: [&str; 5] = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "4k3/8/8/3q4/8/8/8/4K2R b K - 0 1",
        ];

        #[test]
        fn the_compile_time_tables_equal_the_move_generators() {
            for (attacker, color) in [Color::White, Color::Black].into_iter().enumerate() {
                let mut next = 0u16;
                for piece_type in PieceType::ALL {
                    for from in 0..64u8 {
                        let reach = attacks_of(piece_type, Square::try_from(from).unwrap(), color, Bitboard::EMPTY);
                        let (t, f) = (piece_type as usize, from as usize);
                        assert_eq!(Bitboard::from_bits(REACH[attacker][t][f]), reach, "{attacker} {piece_type:?} {from}");
                        assert_eq!(OFFSETS[attacker][t][f], next, "{attacker} {piece_type:?} {from}");
                        next += reach.count() as u16;
                    }
                }
                assert_eq!(next as usize, PAIRS);
            }
        }

        #[test]
        fn every_empty_board_pair_has_one_dense_index_and_its_factor() {
            let mut seen = vec![false; ROWS];
            for (attacker, by_type) in REACH.iter().enumerate() {
                for attacker_type in PieceType::ALL {
                    for (from, &reach) in by_type[attacker_type as usize].iter().enumerate() {
                        for to in Bitboard::from_bits(reach).squares() {
                            for target in 0..2 {
                                for target_type in PieceType::ALL {
                                    let index = row(attacker, attacker_type, from, target, target_type, to as usize);
                                    assert!(!seen[index], "{index} twice");
                                    seen[index] = true;
                                    let factor = factor_row(index);
                                    assert_eq!(factor, (2 * attacker + target) * 4096 + 64 * from + to as usize);
                                }
                            }
                        }
                    }
                }
            }
            assert!(seen.iter().all(|&seen| seen), "every row in 0..ROWS is some pair's");
        }

        /// Every attack on the board, seen from `perspective`, as (attacker colour, attacker type,
        /// from, target colour, target type, to), colours relative and squares oriented, from
        /// `attackers_to` rather than the attack loop.
        fn attacks_by_attackers_to(board: &Board, perspective: Color) -> Vec<usize> {
            let colors = [perspective, perspective.opposite()];
            let mut rows = Vec::new();
            for to in board.all_occupancy().squares() {
                let victim = board.piece_at(to).unwrap();
                let target = (victim.color() != perspective) as usize;
                for (attacker, color) in colors.into_iter().enumerate() {
                    for from in (attackers_to(board, to, board.all_occupancy()) & board.occupancy(color)).squares() {
                        let piece = board.piece_at(from).unwrap();
                        let (from, to) = (oriented_square(from, perspective) as usize, oriented_square(to, perspective) as usize);
                        rows.push(row(attacker, piece.piece_type(), from, target, victim.piece_type(), to));
                    }
                }
            }
            rows.sort_unstable();
            rows
        }

        #[test]
        fn the_rows_are_every_attack_on_the_board_typed() {
            for fen in POSITIONS {
                let board = board(fen);
                for perspective in [Color::White, Color::Black] {
                    let mut rows = Vec::new();
                    push_rows_from(&board, perspective, 0, false, &mut rows);
                    let mut rows: Vec<usize> = rows.into_iter().map(|row| row as usize).collect();
                    rows.sort_unstable();
                    assert_eq!(rows, attacks_by_attackers_to(&board, perspective), "{fen}, {perspective:?}");
                }
            }
        }

        #[test]
        fn the_starting_position_has_the_expected_rows() {
            let board = board(POSITIONS[0]);
            let mut rows = Vec::new();
            push_rows_from(&board, Color::White, 0, false, &mut rows);
            // Own: the knight on b1 defends d2, the rook on a1 the knight on b1.
            let own_knight_defends_d2 = row(0, PieceType::Knight, 1, 0, PieceType::Pawn, 11) as u32;
            let own_rook_defends_b1 = row(0, PieceType::Rook, 0, 0, PieceType::Knight, 1) as u32;
            // The opponent's knight b8 defends d7, seen from White: b8 is 57, d7 51.
            let opponent_knight_defends_d7 = row(1, PieceType::Knight, 57, 1, PieceType::Pawn, 51) as u32;
            for expected in [own_knight_defends_d2, own_rook_defends_b1, opponent_knight_defends_d7] {
                assert!(rows.contains(&expected), "{expected} missing");
            }
            // No attack crosses the board yet: every target is the attacker's own colour.
            for &row in &rows {
                let row = row as usize;
                assert_eq!((row / 12) / PAIRS, (row % 12) / 6, "row {row} attacks across");
            }
        }

        #[test]
        fn a_colour_swapped_board_gives_the_swapped_perspective_the_same_rows() {
            // The third position mirrored top to bottom with its colours swapped.
            let (original, swapped) = (board(POSITIONS[2]), board("r3k2r/pppbbppp/2n2q1P/1P2p3/3pn3/BN2PNP1/P1PPQPB1/R3K2R b KQkq - 0 1"));
            for perspective in [Color::White, Color::Black] {
                let (mut a, mut b) = (Vec::new(), Vec::new());
                push_rows_from(&original, perspective, 0, false, &mut a);
                push_rows_from(&swapped, perspective.opposite(), 0, false, &mut b);
                a.sort_unstable();
                b.sort_unstable();
                assert_eq!(a, b, "{perspective:?}");
            }
        }

        #[test]
        fn mirroring_flips_both_squares_of_every_row() {
            for fen in POSITIONS {
                let board = board(fen);
                let (mut plain, mut mirrored) = (Vec::new(), Vec::new());
                push_rows_from(&board, Color::White, 0, false, &mut plain);
                push_rows_from(&board, Color::White, 0, true, &mut mirrored);
                assert_eq!(plain.len(), mirrored.len());
                let flipped = |row: u32| {
                    let row = row as usize;
                    let (pair, identity) = (row / 12, row % 12);
                    let (attacker, (from, to)) = (pair / PAIRS, tables().squares[pair]);
                    let piece_type = PieceType::ALL
                        .into_iter()
                        .find(|&t| {
                            let start = OFFSETS[attacker][t as usize][from as usize] as usize + attacker * PAIRS;
                            let count = REACH[attacker][t as usize][from as usize].count_ones() as usize;
                            (start..start + count).contains(&pair)
                        })
                        .unwrap();
                    let target_type = PieceType::ALL[identity % 6];
                    row_u32(attacker, piece_type, from as usize ^ 7, identity / 6, target_type, to as usize ^ 7)
                };
                let mut expected: Vec<u32> = plain.into_iter().map(flipped).collect();
                expected.sort_unstable();
                mirrored.sort_unstable();
                assert_eq!(mirrored, expected, "{fen}");
            }
        }

        fn row_u32(attacker: usize, attacker_type: PieceType, from: usize, target: usize, target_type: PieceType, to: usize) -> u32 {
            row(attacker, attacker_type, from, target, target_type, to) as u32
        }

        /// Rows counted with a sign, those counted zero dropped: a multiset difference.
        fn signed(rows: impl IntoIterator<Item = (usize, i32)>) -> std::collections::BTreeMap<usize, i32> {
            let mut counts = std::collections::BTreeMap::new();
            for (row, sign) in rows {
                *counts.entry(row).or_insert(0) += sign;
            }
            counts.retain(|_, count| *count != 0);
            counts
        }

        /// The move's changes, for both perspectives and both mirrors, equal the child's rows minus
        /// the parent's, as multisets.
        fn assert_the_changes_agree(parent: &Board, mv: crate::board::chess_move::Move, context: &str) {
            let mut child = *parent;
            child.make_move(mv);
            let changes = move_changes(parent, mv);
            for perspective in [Color::White, Color::Black] {
                for mirror in [false, true] {
                    let (mut before, mut after) = (Vec::new(), Vec::new());
                    push_rows_from(parent, perspective, 0, mirror, &mut before);
                    push_rows_from(&child, perspective, 0, mirror, &mut after);
                    let expected = signed(after.into_iter().map(|row| (row as usize, 1)).chain(before.into_iter().map(|row| (row as usize, -1))));
                    let actual = signed(changes.iter().map(|c| (row_of(perspective, mirror, c.attacker, c.from, c.target, c.to), if c.added { 1 } else { -1 })));
                    assert_eq!(actual, expected, "{context}, {mv:?}, {perspective:?}, mirror {mirror}");
                }
            }
        }

        fn assert_every_move_agrees(board: &Board, context: &str) -> usize {
            let moves = crate::movegen::legal::legal_moves(board, board.side_to_move());
            for &mv in &moves {
                assert_the_changes_agree(board, mv, context);
            }
            moves.len()
        }

        #[test]
        fn every_moves_changes_are_the_childs_rows_minus_the_parents() {
            // Every legal move at every ply of random games, captures, promotions, castling, en
            // passant, checks and king moves among them.
            let mut seed = 0x9E3779B97F4A7C15u64;
            let mut checked = 0;
            for fen in POSITIONS {
                for game in 0..3 {
                    let mut board = board(fen);
                    for ply in 0..60 {
                        let moves = crate::movegen::legal::legal_moves(&board, board.side_to_move());
                        if moves.is_empty() {
                            break;
                        }
                        checked += assert_every_move_agrees(&board, &format!("{fen}, game {game}, ply {ply}"));
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        board.make_move(moves[(seed >> 32) as usize % moves.len()]);
                    }
                }
            }
            assert!(checked > 10_000, "only {checked} moves checked");
        }

        #[test]
        fn the_hand_cases_agree() {
            for fen in [
                // The bishop d1 moving uncovers the rook a1 on the rook g1, and is attacked by it.
                "4k3/8/8/8/8/8/K7/R2B2r1 w - - 0 1",
                // En passant empties d5 and e5: the rook a5 and the queen h5 then attack each other.
                "4k3/8/8/R2pP2q/8/8/8/4K3 w - d6 0 1",
                // Promotions, by a push and by capturing the knight b8.
                "1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
                // A slider capturing along its own ray: the rook a1 takes a4, the rook a8 behind it.
                "r3k3/8/8/8/p7/8/8/R3K3 w Q - 0 1",
                // Both castlings, each rook's new square in the other pieces' lines.
                "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            ] {
                assert_every_move_agrees(&board(fen), fen);
            }
        }
    }
}

/// Stockfish's HalfKAv2_hm, called halfk for short: a perspective's pieces seen from its own king.
/// A row is (king bucket, identity, square). The perspective is oriented (mirrored vertically for
/// Black), then mirrored left-right when its own king stands on files e to h, so the king takes one
/// of 32 squares of the half-board, which a `Layout` groups into buckets, and every other square is
/// mirrored with it. The identities are 11: own pawn to queen, the opponent's pawn to queen, and one
/// plane both kings share (Stockfish's: the perspective's own king is always in its bucket's plane,
/// so the two never meet on one square).
///
/// Training adds `FACTOR_ROWS` rows of its own, one per (identity, square) whatever the bucket,
/// which the export folds into every bucket's rows, so that a rarely seen bucket still learns from
/// every position through the shared rows; the engine never sees them.
pub mod halfk {
    use crate::board::piece_type::PieceType;
    use crate::board::square::Square;

    /// Which king squares share a bucket, each square of the mirrored half-board (files a to d, the
    /// king on e to h mirrored onto them) mapped to its bucket. `Squares` is one bucket a square, 32,
    /// Stockfish's; `Eight` and `Ten` merge the squares a king rarely stands on, so that each bucket's
    /// rows see more positions (on Lc0's corpus, 2026-11-18, the rarest of the 32, a8, had about 210
    /// times fewer than b1).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Layout {
        Squares,
        /// Ranks 1 and 2 split into the wing (a, b) and the center (c, d); ranks 3 and 4 likewise,
        /// together; ranks 5 to 8 likewise, together.
        Eight,
        /// `Eight` with rank 1 split into its four squares: the king in the corner, castled short,
        /// castled long, not castled yet.
        Ten,
    }

    /// The tables, by `rank * 4 + file` of the mirrored square.
    const EIGHT: [u8; 32] = [
        0, 0, 1, 1, //
        2, 2, 3, 3, //
        4, 4, 5, 5, //
        4, 4, 5, 5, //
        6, 6, 7, 7, //
        6, 6, 7, 7, //
        6, 6, 7, 7, //
        6, 6, 7, 7, //
    ];
    const TEN: [u8; 32] = [
        0, 1, 2, 3, //
        4, 4, 5, 5, //
        6, 6, 7, 7, //
        6, 6, 7, 7, //
        8, 8, 9, 9, //
        8, 8, 9, 9, //
        8, 8, 9, 9, //
        8, 8, 9, 9, //
    ];

    impl Layout {
        pub const ALL: [Layout; 3] = [Layout::Squares, Layout::Eight, Layout::Ten];

        /// The layout of `buckets` buckets.
        pub fn of_buckets(buckets: usize) -> Option<Layout> {
            Layout::ALL.into_iter().find(|layout| layout.buckets() == buckets)
        }

        pub fn buckets(self) -> usize {
            match self {
                Layout::Squares => 32,
                Layout::Eight => 8,
                Layout::Ten => 10,
            }
        }

        /// The bucket of a king already oriented for its perspective, and whether that perspective
        /// is mirrored left-right (the king on files e to h).
        pub fn king_bucket(self, king: Square) -> (usize, bool) {
            let (file, rank) = (king.file() as usize, king.rank() as usize);
            let mirrored = file >= 4;
            let file = if mirrored { 7 - file } else { file };
            let square = rank * 4 + file;
            let bucket = match self {
                Layout::Squares => square,
                Layout::Eight => EIGHT[square] as usize,
                Layout::Ten => TEN[square] as usize,
            };
            (bucket, mirrored)
        }

        /// The piece rows, `buckets * 704`.
        pub fn halfk_rows(self) -> usize {
            self.buckets() * FACTOR_ROWS
        }
    }

    /// Own pawn to queen, the opponent's pawn to queen, and the kings' shared plane.
    pub const IDENTITIES: usize = 11;

    /// The identity both kings share.
    const KING_IDENTITY: usize = 10;

    /// One bucket's rows, and the factor's row count: 11 x 64 = 704.
    pub const FACTOR_ROWS: usize = IDENTITIES * 64;

    /// The castling and en passant rows: four rights and eight files.
    pub const STATE_ROWS: usize = 12;

    /// The row of one piece seen from one perspective: its king's `bucket` and `mirrored`
    /// (`Layout::king_bucket`), `is_own` whether the piece belongs to the perspective's color
    /// (ignored for a king), `oriented` its square oriented for that color, not yet mirrored.
    pub fn piece_row(bucket: usize, mirrored: bool, piece_type: PieceType, is_own: bool, oriented: Square) -> usize {
        let identity = match piece_type {
            PieceType::King => KING_IDENTITY,
            _ => piece_type as usize + if is_own { 0 } else { 5 },
        };
        let square = oriented as usize ^ if mirrored { 7 } else { 0 };
        bucket * FACTOR_ROWS + identity * 64 + square
    }

    /// The factor row of a piece row: the same identity and square, whatever the bucket.
    pub fn factor_row(row: usize) -> usize {
        debug_assert!(row < Layout::Squares.halfk_rows(), "row {row} is not a piece row of any layout");
        row % FACTOR_ROWS
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_squares_layout_is_one_bucket_a_square_of_the_half_board() {
            let layout = Layout::Squares;
            assert_eq!(layout.halfk_rows(), 22_528, "Stockfish's");
            for index in 0u8..64 {
                let square = Square::try_from(index).unwrap();
                let (file, rank) = (square.file() as usize, square.rank() as usize);
                let mirrored = file >= 4;
                let file = if mirrored { 7 - file } else { file };
                assert_eq!(layout.king_bucket(square), (rank * 4 + file, mirrored), "{square:?}");
            }
            assert_eq!(layout.king_bucket(Square::D1), (3, false));
            assert_eq!(layout.king_bucket(Square::E1), (3, true));
            assert_eq!(layout.king_bucket(Square::A8), (28, false));
            assert_eq!(layout.king_bucket(Square::H8), (28, true));
        }

        #[test]
        fn the_coarse_layouts_counts() {
            assert_eq!(Layout::Eight.halfk_rows(), 8 * 704);
            assert_eq!(Layout::Ten.halfk_rows(), 10 * 704);
            for layout in Layout::ALL {
                assert_eq!(Layout::of_buckets(layout.buckets()), Some(layout));
            }
            assert_eq!(Layout::of_buckets(7), None);
        }

        /// The design's maps, square by square: rank 1's a, b, c, d first.
        #[test]
        fn the_coarse_layouts_are_the_designs_maps() {
            let eight = [[0, 0, 1, 1], [2, 2, 3, 3], [4, 4, 5, 5], [4, 4, 5, 5], [6, 6, 7, 7], [6, 6, 7, 7], [6, 6, 7, 7], [6, 6, 7, 7]];
            let ten = [[0, 1, 2, 3], [4, 4, 5, 5], [6, 6, 7, 7], [6, 6, 7, 7], [8, 8, 9, 9], [8, 8, 9, 9], [8, 8, 9, 9], [8, 8, 9, 9]];
            for (layout, map) in [(Layout::Eight, eight), (Layout::Ten, ten)] {
                for (rank, files) in map.iter().enumerate() {
                    for (file, &bucket) in files.iter().enumerate() {
                        let square = Square::try_from((rank * 8 + file) as u8).unwrap();
                        let mirror = Square::try_from((rank * 8 + 7 - file) as u8).unwrap();
                        assert_eq!(layout.king_bucket(square), (bucket, false), "{layout:?} {square:?}");
                        assert_eq!(layout.king_bucket(mirror), (bucket, true), "{layout:?} {mirror:?}");
                    }
                }
            }
        }

        #[test]
        fn the_factor_row_drops_the_bucket_alone() {
            for bucket in [0, 3, 31] {
                let row = piece_row(bucket, false, PieceType::Rook, false, Square::B7);
                assert_eq!(factor_row(row), (3 + 5) * 64 + Square::B7 as usize);
                assert!(factor_row(row) < FACTOR_ROWS);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STARTING_POSITION_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn board_from_canonical_rebuilds_the_board_a_record_was_written_from() {
        use crate::movegen::legal::legal_moves;
        let mut seed = 0x2545F4914F6CDD1Du64;
        let mut positions = 0;
        for _ in 0..50 {
            let mut board = Board::from_fen(STARTING_POSITION_FEN).unwrap().0;
            for _ in 0..120 {
                let rebuilt = board_from_canonical(&extract_canonical(&board));
                // The halfmove clock is the one field a record does not keep.
                let fen = |position: &Board| -> String {
                    let fen = position.to_fen(1);
                    let fields: Vec<&str> = fen.split_whitespace().collect();
                    fields[..4].join(" ")
                };
                assert_eq!(fen(&rebuilt), fen(&board));
                assert_eq!(rebuilt.hash(), board.hash(), "{}", fen(&board));
                positions += 1;
                let moves = legal_moves(&board, board.side_to_move());
                if moves.is_empty() {
                    break;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                board.make_move(moves[(seed % moves.len() as u64) as usize]);
            }
        }
        assert!(positions > 2000, "only {positions} positions");
    }

    #[test]
    fn oriented_square_leaves_white_unchanged_and_mirrors_black() {
        assert_eq!(oriented_square(Square::E1, Color::White), Square::E1);
        assert_eq!(oriented_square(Square::E1, Color::Black), Square::E8);
        assert_eq!(oriented_square(Square::A2, Color::Black), Square::A7);
    }

    #[test]
    fn pack_canonical_piece_round_trips_every_square_type_and_color() {
        for square_index in 0u8..64 {
            let square = Square::try_from(square_index).unwrap();
            for piece_type in PieceType::ALL {
                if piece_type == PieceType::King {
                    continue;
                }
                for color in [Color::White, Color::Black] {
                    let packed = pack_canonical_piece(square, piece_type, color);
                    assert_eq!(
                        unpack_canonical_piece(packed),
                        (square, piece_type, color),
                        "square {square_index} piece_type {piece_type:?} color {color:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn starting_position_extracts_30_non_king_pieces() {
        // 32 pieces total, minus the 2 kings, which are never part of `pieces` at all -- they're
        // expressed only via `white_king`/`black_king`.
        let (board, _) = Board::from_fen(STARTING_POSITION_FEN).unwrap();
        let canonical = extract_canonical(&board);
        assert_eq!(canonical.pieces.len(), 30);
    }
}
