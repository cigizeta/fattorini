//! The pieces a move changes on the board, what the accumulator's update starts from: at most four
//! (a capture, the mover off its square, the mover or its promotion on its new one, and a castling
//! rook off and on). A null move changes none.

use crate::board::chess_move::{Move, MoveKind};
use crate::board::color::Color;
use crate::board::make_move::castling_rook_squares;
use crate::board::piece::Piece;
use crate::board::piece_type::PieceType;
use crate::board::square::Square;
use crate::board::Board;

/// A move's piece changes, each `(piece, square, added)`, removals and additions in the order the
/// move makes them. On the stack: an update allocates nothing.
#[derive(Clone, Copy, Debug)]
pub struct PieceChanges {
    entries: [(Piece, Square, bool); 4],
    count: usize,
}

impl PieceChanges {
    /// No change: a null move's.
    pub fn none() -> PieceChanges {
        PieceChanges { entries: [(Piece::new(Color::White, PieceType::Pawn), Square::A1, false); 4], count: 0 }
    }

    /// `mv`'s changes, `parent` the board it is played on.
    pub fn of_move(parent: &Board, mv: Move) -> PieceChanges {
        let mut changes = PieceChanges::none();
        let moving = parent.piece_at(mv.from()).expect("a move's from square holds the piece it moves");
        let captured_square = match mv.kind() {
            MoveKind::EnPassantCapture => Square::new(mv.to().file(), mv.from().rank()),
            _ => mv.to(),
        };
        if let Some(captured) = parent.piece_at(captured_square) {
            changes.push(captured, captured_square, false);
        }
        changes.push(moving, mv.from(), false);
        let placed = mv.promotion().map_or(moving, |promotion| Piece::new(moving.color(), promotion));
        changes.push(placed, mv.to(), true);
        if mv.kind() == MoveKind::Castle {
            let (rook_from, rook_to) = castling_rook_squares(moving.color(), mv.to());
            let rook = Piece::new(moving.color(), PieceType::Rook);
            changes.push(rook, rook_from, false);
            changes.push(rook, rook_to, true);
        }
        changes
    }

    fn push(&mut self, piece: Piece, square: Square, added: bool) {
        self.entries[self.count] = (piece, square, added);
        self.count += 1;
    }

    pub fn entries(&self) -> &[(Piece, Square, bool)] {
        &self.entries[..self.count]
    }
}
