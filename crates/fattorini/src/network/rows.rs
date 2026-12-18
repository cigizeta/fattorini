//! A position's rows, for the engine and for training, and the single rows the engine's incremental
//! update reads: one set of functions, so a refresh, an update and the trainer cannot disagree.
//!
//! Every row is a perspective's (`Architecture::rows` gives the blocks): its pieces, oriented for it
//! and, for halfk, in its own king's bucket and mirror (`king_view`, the one place mirroring is
//! decided); its castling rights and en passant file; its typed threats (`features::full_threats`).
//! The trainer adds the factors' rows (`push_training_rows`). A `Board` in, `u32` rows out: the
//! trainer builds its board from its record (`features::board_from_canonical`).

use crate::board::castling_rights::CastlingRights;
use crate::board::color::Color;
use crate::board::piece::Piece;
use crate::board::piece_type::PieceType;
use crate::board::square::Square;
use crate::board::Board;
use crate::features::{full_threats, halfk, oriented_square};

use super::spec::{Architecture, Core, PIECE_COUNT_SETS};

/// What a perspective's own king decides: its bucket (always 0 for psq) and whether its view is
/// mirrored left-right (never for psq; for halfk, the king on files e to h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KingView {
    pub bucket: usize,
    pub mirrored: bool,
}

/// `perspective`'s `KingView` of `board`.
pub fn king_view(architecture: &Architecture, board: &Board, perspective: Color) -> KingView {
    match architecture.core {
        Core::Psq => KingView { bucket: 0, mirrored: false },
        Core::Halfk(layout) => {
            let king = board.bitboard(Piece::new(perspective, PieceType::King)).squares().next().expect("a position has its king");
            let (bucket, mirrored) = layout.king_bucket(oriented_square(king, perspective));
            KingView { bucket, mirrored }
        }
    }
}

/// The row of `piece` on `square`, seen from `perspective` with `view`. Psq's: its plane
/// `2 * type + opponent`, its square oriented, the release network's layout; halfk's:
/// `features::halfk::piece_row`, the champion's, unchanged.
pub fn piece_row(architecture: &Architecture, view: KingView, perspective: Color, piece: Piece, square: Square) -> usize {
    let oriented = oriented_square(square, perspective);
    let is_own = piece.color() == perspective;
    match architecture.core {
        Core::Psq => (piece.piece_type() as usize * 2 + usize::from(!is_own)) * 64 + oriented as usize,
        Core::Halfk(_) => halfk::piece_row(view.bucket, view.mirrored, piece.piece_type(), is_own, oriented),
    }
}

/// Pushes `perspective`'s castling and en passant rows: its four rights (own kingside, own
/// queenside, opponent kingside, opponent queenside), then the en passant file, mirrored with the
/// view as every square is. Kingside means the king's rook's side, whatever the mirror.
pub fn push_state_rows(
    architecture: &Architecture, rights: CastlingRights, en_passant_file: Option<u8>, perspective: Color, view: KingView, rows: &mut Vec<u32>,
) {
    let base = architecture.rows().state_row();
    let opponent = perspective.opposite();
    let castling = [rights.kingside(perspective), rights.queenside(perspective), rights.kingside(opponent), rights.queenside(opponent)];
    for (index, active) in castling.into_iter().enumerate() {
        if active {
            rows.push((base + index) as u32);
        }
    }
    if let Some(file) = en_passant_file {
        let file = file as usize ^ if view.mirrored { 7 } else { 0 };
        rows.push((base + 4 + file) as u32);
    }
}

/// Pushes every row of `perspective`'s view of `board` the engine sums: its pieces (kings
/// included), its state, and its typed threats if the network has them. What a refresh adds.
pub fn push_engine_rows(architecture: &Architecture, board: &Board, perspective: Color, rows: &mut Vec<u32>) {
    let view = king_view(architecture, board, perspective);
    for color in [Color::White, Color::Black] {
        for piece_type in PieceType::ALL {
            let piece = Piece::new(color, piece_type);
            for square in board.bitboard(piece).squares() {
                rows.push(piece_row(architecture, view, perspective, piece, square) as u32);
            }
        }
    }
    let en_passant_file = board.en_passant_square().map(|square| square.file() as u8);
    push_state_rows(architecture, board.castling_rights(), en_passant_file, perspective, view, rows);
    if architecture.threats {
        full_threats::push_rows_from(board, perspective, architecture.rows().threat_row(), view.mirrored, rows);
    }
}

/// `push_engine_rows`, then the training factors' rows: each halfk piece row's factor (its plane and
/// square, whatever the bucket) and each typed threat row's (its colours and squares, whatever the
/// types), offset into their blocks. Psq's pieces have no factor.
pub fn push_training_rows(architecture: &Architecture, board: &Board, perspective: Color, rows: &mut Vec<u32>) {
    let start = rows.len();
    push_engine_rows(architecture, board, perspective, rows);
    let factors: Vec<u32> = rows[start..].iter().filter_map(|&row| factor_row(architecture, row as usize).map(|factor| factor as u32)).collect();
    rows.extend(factors);
}

/// The training row whose weights an engine row shares, if it has one: a halfk piece row's factor
/// (its plane and square, whatever the bucket), a typed threat row's (its colours and squares,
/// whatever the types). Training sums the two; the export folds the factor into the engine row.
pub fn factor_row(architecture: &Architecture, engine_row: usize) -> Option<usize> {
    let map = architecture.rows();
    if engine_row < map.pieces {
        (map.piece_factor > 0).then(|| map.piece_factor_row() + halfk::factor_row(engine_row))
    } else if architecture.threats && engine_row >= map.threat_row() {
        full_threats::factor_row(engine_row - map.threat_row()).map(|factor| map.threat_factor_row() + factor)
    } else {
        None
    }
}

/// The head's weight set a position reads when the head has piece counts: `(pieces - 1) / 4`, kings
/// counted, from 0 (two or three pieces) to 7 (thirty to thirty-two).
pub fn piece_count_set(board: &Board) -> usize {
    ((board.all_occupancy().count() as usize - 1) / 4).min(PIECE_COUNT_SETS - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::legal::legal_moves;
    use crate::movegen::see::attackers_to;
    use crate::network::spec::{Head, TransformOutput};

    const POSITIONS: [&str; 7] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "4k3/8/8/3Pp3/8/8/8/4K3 w - e6 0 2",
        "r3k2r/8/8/8/8/8/8/R3K2R b Kq - 0 1",
        "6k1/5ppp/8/8/8/8/5PPP/1R4K1 w - - 0 1",
    ];

    fn board(fen: &str) -> Board {
        Board::from_fen(fen).unwrap().0
    }

    fn architecture(core: Core, threats: bool) -> Architecture {
        Architecture { core, threats, embedding_dim: 8, transform_output: TransformOutput::Screlu, head: Head { hidden: Vec::new(), piece_counts: false } }
    }

    fn psq_v1() -> Architecture {
        architecture(Core::Psq, true)
    }

    fn halfk_v1() -> Architecture {
        architecture(Core::halfk(8).unwrap(), true)
    }

    /// The positions, each with a few random plies after it, so captures, castling, en passant,
    /// promotions and king moves across buckets and mirrors come up.
    fn boards() -> Vec<Board> {
        let mut seed = 0x243F6A8885A308D3u64;
        let mut boards = Vec::new();
        for fen in POSITIONS {
            let mut board = board(fen);
            for _ in 0..40 {
                boards.push(board);
                let moves = legal_moves(&board, board.side_to_move());
                if moves.is_empty() {
                    break;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                board.make_move(moves[(seed >> 32) as usize % moves.len()]);
            }
        }
        boards
    }

    fn engine_rows(architecture: &Architecture, board: &Board, perspective: Color) -> Vec<u32> {
        let mut rows = Vec::new();
        push_engine_rows(architecture, board, perspective, &mut rows);
        rows
    }

    fn sorted(mut rows: Vec<u32>) -> Vec<u32> {
        rows.sort_unstable();
        rows
    }

    #[test]
    fn rows_by_hand_psq_and_halfk_unmirrored_and_mirrored() {
        // White: king a1, knight c3. Black: king e8. No rights, no en passant, no threats.
        let board = board("4k3/8/8/8/8/2N5/8/K7 w - - 0 1");
        // Psq: plane `2 * type + opponent`, the square oriented. White's own knight (plane 2) on c3
        // (18), its own king (plane 10) on a1 (0), the opponent's king (plane 11) on e8 (60).
        let psq = architecture(Core::Psq, false);
        assert_eq!(sorted(engine_rows(&psq, &board, Color::White)), vec![2 * 64 + 18, 10 * 64, 11 * 64 + 60]);

        // Halfk, one bucket a square: White's king a1, bucket 0, unmirrored.
        let halfk = architecture(Core::halfk(32).unwrap(), false);
        let white = sorted(engine_rows(&halfk, &board, Color::White));
        // Own knight (identity 1) on c3 (18); both kings in identity 10: a1 (0) and e8 (60).
        assert_eq!(white, vec![64 + 18, 10 * 64, 10 * 64 + 60]);
        // Black's king e8, oriented e1, mirrored d1: bucket 3. The opponent knight (identity 6) on
        // c3, oriented c6 (42), mirrored f6 (45); White's king a1, oriented a8 (56), mirrored h8 (63);
        // Black's own king e1 (4), mirrored d1 (3).
        let black = sorted(engine_rows(&halfk, &board, Color::Black));
        let bucket = 3 * 11 * 64;
        assert_eq!(black, sorted(vec![bucket + 6 * 64 + 45, bucket + 10 * 64 + 63, bucket + 10 * 64 + 3]));
    }

    #[test]
    fn the_state_rows_are_relative_to_the_perspective_and_the_file_mirrors_with_its_king() {
        let network = halfk_v1();
        let base = network.rows().state_row() as u32;
        let state = |board: &Board, perspective: Color| -> Vec<u32> {
            sorted(engine_rows(&network, board, perspective).into_iter().filter(|&row| (base..base + 12).contains(&row)).collect())
        };
        // White kept only kingside, Black only queenside.
        let rights = board("r3k2r/8/8/8/8/8/8/R3K2R w Kq - 0 1");
        assert_eq!(state(&rights, Color::White), vec![base, base + 3], "own kingside, opponent queenside");
        assert_eq!(state(&rights, Color::Black), vec![base + 1, base + 2], "own queenside, opponent kingside");
        // An f-file target: White's king on g1 mirrors its view (f becomes c); Black's on b8 does not.
        let en_passant = board("1k6/8/8/4Pp2/8/8/8/6K1 w - f6 0 2");
        assert_eq!(state(&en_passant, Color::White), vec![base + 4 + 2]);
        assert_eq!(state(&en_passant, Color::Black), vec![base + 4 + 5]);
    }

    #[test]
    fn a_position_s_rows_are_its_pieces_its_state_and_its_attacks_each_once_inside_the_map() {
        // Counted independently of the row code: the pieces, the rights and the file, and every
        // attack by `attackers_to` over every occupied square that Stockfish's set keeps: the
        // target's type among the attacker's, and of a same-type pair, which always attack each
        // other, one direction only, so those count half.
        fn targets(attacker: PieceType) -> &'static [PieceType] {
            use PieceType::*;
            match attacker {
                Pawn => &[Knight, Rook],
                Knight | Queen => &[Pawn, Knight, Bishop, Rook, Queen],
                Bishop | Rook => &[Pawn, Knight, Bishop, Rook],
                King => &[],
            }
        }
        for network in [psq_v1(), halfk_v1()] {
            let map = network.rows();
            for board in boards() {
                let occupancy = board.all_occupancy();
                let (mut distinct, mut same) = (0u32, 0u32);
                for to in occupancy.squares() {
                    let victim = board.piece_at(to).unwrap().piece_type();
                    for from in attackers_to(&board, to, occupancy).squares() {
                        let attacker = board.piece_at(from).unwrap().piece_type();
                        if targets(attacker).contains(&victim) {
                            if attacker == victim { same += 1 } else { distinct += 1 }
                        }
                    }
                }
                assert_eq!(same % 2, 0, "same-type attacks come in pairs");
                let attacks = distinct + same / 2;
                let rights = board.castling_rights();
                let state = [Color::White, Color::Black].into_iter().map(|color| usize::from(rights.kingside(color)) + usize::from(rights.queenside(color))).sum::<usize>()
                    + usize::from(board.en_passant_square().is_some());
                for perspective in [Color::White, Color::Black] {
                    let rows = engine_rows(&network, &board, perspective);
                    assert_eq!(rows.len(), occupancy.count() as usize + state + attacks as usize);
                    assert!(rows.iter().all(|&row| (row as usize) < map.engine_rows()));
                    let unique = sorted(rows.clone());
                    assert!(unique.windows(2).all(|pair| pair[0] != pair[1]), "a row twice");
                }
            }
        }
    }

    #[test]
    fn a_colour_swapped_position_gives_the_swapped_perspective_the_same_rows() {
        let original = board("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
        let swapped = board("r3k2r/pppbbppp/2n2q1P/1P2p3/3pn3/BN2PNP1/P1PPQPB1/R3K2R b KQkq - 0 1");
        for network in [psq_v1(), halfk_v1()] {
            for perspective in [Color::White, Color::Black] {
                assert_eq!(sorted(engine_rows(&network, &original, perspective)), sorted(engine_rows(&network, &swapped, perspective.opposite())));
            }
        }
    }

    #[test]
    fn halfk_sees_a_left_right_reflection_as_the_same_position_and_psq_does_not() {
        // No castling rights, which a reflection would put on the wrong side.
        let original = board("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1");
        let reflected = board("8/5p2/4p3/r5PK/k1p3R1/8/1P1P4/8 w - - 0 1");
        for perspective in [Color::White, Color::Black] {
            let halfk = halfk_v1();
            assert_eq!(sorted(engine_rows(&halfk, &original, perspective)), sorted(engine_rows(&halfk, &reflected, perspective)));
            let psq = psq_v1();
            assert_ne!(sorted(engine_rows(&psq, &original, perspective)), sorted(engine_rows(&psq, &reflected, perspective)), "psq never mirrors");
        }
    }

    #[test]
    fn training_rows_are_the_engine_s_then_each_one_s_factor_inside_its_block() {
        for network in [psq_v1(), halfk_v1()] {
            let map = network.rows();
            for board in boards() {
                for perspective in [Color::White, Color::Black] {
                    let engine = engine_rows(&network, &board, perspective);
                    let mut training = Vec::new();
                    push_training_rows(&network, &board, perspective, &mut training);
                    assert_eq!(training[..engine.len()], engine[..], "the engine's rows first, as they are");
                    let pieces = engine.iter().filter(|&&row| (row as usize) < map.pieces).count();
                    let threats = engine.iter().filter(|&&row| (row as usize) >= map.threat_row()).count();
                    let factored = if map.piece_factor > 0 { pieces } else { 0 } + threats;
                    assert_eq!(training.len(), engine.len() + factored);
                    for &row in &training[engine.len()..] {
                        let row = row as usize;
                        assert!((map.piece_factor_row()..map.training_rows()).contains(&row), "{row} outside the factors");
                    }
                }
            }
        }
    }

    #[test]
    fn the_piece_count_set_is_pieces_less_one_over_four() {
        assert_eq!(piece_count_set(&board(POSITIONS[0])), 7, "32 pieces");
        assert_eq!(piece_count_set(&board("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1")), 0, "3 pieces");
        assert_eq!(piece_count_set(&board("4k3/8/8/8/8/8/3PP3/3QK3 w - - 0 1")), 1, "5 pieces");
    }
}
