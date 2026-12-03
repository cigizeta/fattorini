use crate::board::castling_rights::CastlingRights;
use crate::board::color::Color;
use crate::board::piece::Piece;
use crate::board::piece_type::PieceType;
use crate::board::square::Square;
use crate::board::Board;

/// One position's canonical, perspective-agnostic snapshot: everything `extract_canonical` reads
/// off a `Board` once, cheap enough to store on disk directly (`cache.rs`), and everything
/// `psq::active_rows` and `psq_threats::expand` need to reconstruct both training
/// perspectives from, under whichever feature set the network trains on -- deliberately *not*
/// oriented, mirrored, or split by perspective, since it's shared by every feature set rather than
/// committed to one. `own_pieces`/`opponent_pieces` used to be two independently stored,
/// already-mirrored copies of the same physical board, but one is always a pure, deterministic
/// function of the other (mirror the squares, flip who's "own"), so storing both was storing the
/// same information twice. `side_to_move` is the one piece of information that used to be implicit
/// (baked into which physical color's list got written into which field at build time) and now has
/// to be explicit, since there's no longer a build-time "own" list to bake it into -- `expand`
/// needs it to know which king's perspective is "own" versus "opponent". `castling_rights` and
/// `en_passant_file` exist only for the psq feature set's sake (its castling and en passant rows)
/// but live here rather
/// than psq-locally: a frozen test set stores positions once and every feature set's `expand` only
/// ever reads back what got written to disk, so anything any feature set needs has to be a
/// `CanonicalPosition` field, not synthesized later from a `Board` that no longer exists by training
/// time.
#[derive(Clone)]
pub struct CanonicalPosition {
    pub side_to_move: Color,
    /// Every non-king piece on the board, packed via `pack_canonical_piece` -- at most 30 (a
    /// legal position starts with exactly 32 pieces, 2 of them kings, and only loses pieces to
    /// captures, never gains beyond that).
    pub pieces: Vec<u16>,
    pub white_king: Square,
    pub black_king: Square,
    /// Absolute (White/Black), never reoriented here -- reorienting into own/opponent kingside/
    /// queenside is each feature set's own `expand`'s job, same split `pieces` already uses.
    pub castling_rights: CastlingRights,
    /// The en passant target square's *file* only (0..7) -- its rank is never free information
    /// (always rank 3 or 6, already fully determined by `side_to_move`), and a vertical mirror
    /// only ever flips rank, never file, so this needs no reorientation at any `expand` site,
    /// unlike `pieces` or `castling_rights`. `None` when no en passant capture is available.
    pub en_passant_file: Option<u8>,
}

/// Packs one canonical (on-disk, unmirrored) piece into a single `u16`: its absolute `square`
/// (`0..64`) and its own type-and-color identity (`0..10` -- 5 non-king types x White/Black, not
/// own/opponent, since a canonical snapshot has no perspective yet to be relative to) never
/// collide and comfortably fit (`63*10 + 9 = 639`). Deliberately a different packing from either
/// feature set's own per-perspective `pack_piece`: this one describes the raw board every
/// perspective is derived from, not an already-computed perspective.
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
/// leaving it unchanged for `White`. Matches real Stockfish NNUE's own current convention (HalfKA,
/// mirroring rather than the older, castling-incorrect full-rotation HalfKP -- rotation swaps
/// kingside and queenside, which loses the real asymmetry castling rights introduce between them,
/// confirmed directly against Stockfish's own GitHub issue history rather than assumed): each
/// color's own perspective is expressed in a common coordinate frame so the same weights serve
/// both, never a raw absolute square. Shared by every feature set's own `expand`.
/// `pub` rather than private: `transformer_vocab.rs` reuses this exact same rule (own forward
/// always increasing rank) for its own, differently-shaped vocabulary, rather than reimplementing
/// an identical mirror -- and now that this module lives in the library rather than inside each
/// training binary, that reuse crosses a crate boundary, so `pub(crate)` no longer reaches it.
pub fn oriented_square(square: Square, color: Color) -> Square {
    match color {
        Color::White => square,
        Color::Black => Square::try_from(square as u8 ^ 56).unwrap(),
    }
}

/// One color's own king square out of `canonical`'s own two stored kings -- `white_king`/
/// `black_king` are both already absolute (never mirrored); orienting either for a specific
/// perspective is each feature set's own `expand`'s job, not this lookup's.
fn king_square_of(canonical: &CanonicalPosition, color: Color) -> Square {
    match color {
        Color::White => canonical.white_king,
        Color::Black => canonical.black_king,
    }
}

/// Scans `board` once for everything a `CanonicalPosition` needs: side to move, every non-king
/// occupied square (paired with its own type and color, absolute, never mirrored), both kings' own
/// absolute squares, castling rights, and the en passant target file. The only place this project
/// ever walks the board to build training features -- iterates `PieceType::ALL` x both colors
/// rather than all 64 squares, since a real position has at most 30 non-king occupied squares out
/// of 64. Feature-set-agnostic: one `prepare`d cache built from this works for training under any
/// feature set.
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
/// store: the board a training record was written from. psq_threats' attacks come from the engine's
/// own attack generation, which reads a `Board`, so the record goes back to one rather than the
/// attacks being rebuilt a second way.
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

/// Fattorini psq's own feature encoding: plain piece-square, the input elsewhere called "768" or
/// bullet's `Chess768`, plus castling rights and the en passant file -- 780 rows per perspective.
///
/// Two perspectives, each oriented for its own color (mirrored vertically for Black) with every
/// identity own/opponent relative to that color. They go through one shared transform, so the
/// weights are 780 rows, not 1560. Two perspectives rather than one side-to-move-oriented view are
/// what make an incremental accumulator possible: each perspective belongs to a fixed color, so a
/// move changes only the few rows it touches, where a single side-to-move-oriented view would
/// reorient every feature at every move.
///
/// A row is never shared by two pieces (a square holds one piece), so every active row is exactly
/// 1.
pub mod psq {
    use crate::board::color::Color;
    use crate::board::piece_type::PieceType;
    use crate::board::square::Square;

    use super::{king_square_of, oriented_square, unpack_canonical_piece, CanonicalPosition};

    /// Both perspectives' active rows. `own` is the side to move's, `opponent` the other side's,
    /// the order the network concatenates them in.
    pub struct PositionFeatures {
        pub own: Vec<u16>,
        pub opponent: Vec<u16>,
    }

    /// 6 piece types (king included) x 2 relative colors.
    const IDENTITY_COUNT: usize = 12;

    /// The first of the four castling rows, right after the `12 * 64 = 768` piece rows.
    pub const CASTLING_ROW: usize = IDENTITY_COUNT * 64;

    /// The first of the eight en passant file rows, right after the castling ones.
    pub const EN_PASSANT_ROW: usize = CASTLING_ROW + 4;

    /// The transform's row count per perspective, `780`.
    pub const ROWS: usize = EN_PASSANT_ROW + 8;

    /// The row of one piece seen from one perspective: `is_own` is whether the piece belongs to
    /// the perspective's color, `oriented` its square already oriented for that color. Public
    /// because the engine's incremental update computes single rows without a
    /// `CanonicalPosition`, and must agree with `active_rows` exactly.
    pub fn piece_row(piece_type: PieceType, is_own: bool, oriented: Square) -> usize {
        let identity = piece_type as usize * 2 + if is_own { 0 } else { 1 };
        identity * 64 + oriented as usize
    }

    /// Every active row of `perspective`'s view of `canonical`: one per piece (kings included),
    /// then its castling rights (own kingside, own queenside, opponent kingside, opponent
    /// queenside, relative to `perspective`), then the en passant file. The file needs no
    /// orientation: a vertical mirror keeps files.
    pub fn active_rows(canonical: &CanonicalPosition, perspective: Color) -> Vec<u16> {
        let opponent = perspective.opposite();
        let mut rows = Vec::with_capacity(canonical.pieces.len() + 2 + 4 + 1);

        for &packed in &canonical.pieces {
            let (square, piece_type, color) = unpack_canonical_piece(packed);
            rows.push(piece_row(piece_type, color == perspective, oriented_square(square, perspective)) as u16);
        }
        for (color, is_own) in [(perspective, true), (opponent, false)] {
            let king = oriented_square(king_square_of(canonical, color), perspective);
            rows.push(piece_row(PieceType::King, is_own, king) as u16);
        }

        let rights = canonical.castling_rights;
        let castling = [
            rights.kingside(perspective),
            rights.queenside(perspective),
            rights.kingside(opponent),
            rights.queenside(opponent),
        ];
        for (index, &active) in castling.iter().enumerate() {
            if active {
                rows.push((CASTLING_ROW + index) as u16);
            }
        }
        if let Some(file) = canonical.en_passant_file {
            rows.push((EN_PASSANT_ROW + file as usize) as u16);
        }
        rows
    }

    pub fn expand(canonical: &CanonicalPosition) -> PositionFeatures {
        let side_to_move = canonical.side_to_move;
        PositionFeatures {
            own: active_rows(canonical, side_to_move),
            opponent: active_rows(canonical, side_to_move.opposite()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use super::super::extract_canonical;
        use crate::board::Board;

        const STARTING_POSITION_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

        fn sorted(mut rows: Vec<u16>) -> Vec<u16> {
            rows.sort_unstable();
            rows
        }

        #[test]
        fn the_starting_position_has_32_piece_rows_and_4_castling_rows_per_perspective() {
            let (board, _) = Board::from_fen(STARTING_POSITION_FEN).unwrap();
            let features = expand(&extract_canonical(&board));
            for rows in [&features.own, &features.opponent] {
                assert_eq!(rows.len(), 36);
                assert_eq!(rows.iter().filter(|&&row| (row as usize) < CASTLING_ROW).count(), 32);
                assert_eq!(rows.iter().filter(|&&row| (CASTLING_ROW..EN_PASSANT_ROW).contains(&(row as usize))).count(), 4);
            }
        }

        #[test]
        fn rows_are_in_range_and_never_repeat() {
            let fens = [
                STARTING_POSITION_FEN,
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 10",
                "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
                "8/8/8/4k3/8/4K3/8/8 w - - 0 1",
            ];
            for fen in fens {
                let (board, _) = Board::from_fen(fen).unwrap();
                let features = expand(&extract_canonical(&board));
                for rows in [features.own, features.opponent] {
                    assert!(rows.iter().all(|&row| (row as usize) < ROWS), "{fen}: row out of range");
                    let mut unique = sorted(rows.clone());
                    unique.dedup();
                    assert_eq!(unique.len(), rows.len(), "{fen}: a row repeats");
                }
            }
        }

        #[test]
        fn a_color_symmetric_position_gives_both_perspectives_the_same_rows() {
            // The starting position is its own mirror with colors swapped, so White's view and
            // Black's view must coincide: orientation and own/opponent identities cancel color out.
            let (board, _) = Board::from_fen(STARTING_POSITION_FEN).unwrap();
            let features = expand(&extract_canonical(&board));
            assert_eq!(sorted(features.own), sorted(features.opponent));
        }

        #[test]
        fn a_position_and_its_color_swapped_mirror_give_the_same_features() {
            // The side to move's view is what `own` holds, so mirroring the board and swapping
            // colors and the side to move must leave both lists unchanged.
            let (white_to_move, _) = Board::from_fen("4k3/8/8/8/8/8/4P3/R3K3 w Q - 0 1").unwrap();
            let (black_to_move, _) = Board::from_fen("r3k3/4p3/8/8/8/8/8/4K3 b q - 0 1").unwrap();
            let white = expand(&extract_canonical(&white_to_move));
            let black = expand(&extract_canonical(&black_to_move));
            assert_eq!(sorted(white.own), sorted(black.own));
            assert_eq!(sorted(white.opponent), sorted(black.opponent));
        }

        #[test]
        fn castling_rights_are_relative_to_the_perspective() {
            // White keeps only kingside, Black only queenside.
            let (board, _) = Board::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w Kq - 0 1").unwrap();
            let canonical = extract_canonical(&board);
            let white = active_rows(&canonical, Color::White);
            let black = active_rows(&canonical, Color::Black);

            assert!(white.contains(&(CASTLING_ROW as u16)), "White: own kingside");
            assert!(white.contains(&(CASTLING_ROW as u16 + 3)), "White: opponent queenside");
            assert!(black.contains(&(CASTLING_ROW as u16 + 1)), "Black: own queenside");
            assert!(black.contains(&(CASTLING_ROW as u16 + 2)), "Black: opponent kingside");
            assert_eq!(white.iter().filter(|&&row| (CASTLING_ROW..EN_PASSANT_ROW).contains(&(row as usize))).count(), 2);
            assert_eq!(black.iter().filter(|&&row| (CASTLING_ROW..EN_PASSANT_ROW).contains(&(row as usize))).count(), 2);
        }

        #[test]
        fn the_en_passant_file_reaches_both_perspectives_unmirrored() {
            // After 1. e4 the target is on the e-file, index 4, for both perspectives.
            let (board, _) = Board::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1").unwrap();
            let features = expand(&extract_canonical(&board));
            assert!(features.own.contains(&(EN_PASSANT_ROW as u16 + 4)));
            assert!(features.opponent.contains(&(EN_PASSANT_ROW as u16 + 4)));
        }

        #[test]
        fn a_piece_row_matches_its_square_and_identity() {
            // White's own knight on c3 seen by White, and the same knight seen by Black: an
            // opponent knight on the mirrored square c6.
            let (board, _) = Board::from_fen("4k3/8/8/8/8/2N5/8/4K3 w - - 0 1").unwrap();
            let canonical = extract_canonical(&board);
            assert!(active_rows(&canonical, Color::White).contains(&(piece_row(PieceType::Knight, true, Square::C3) as u16)));
            assert!(active_rows(&canonical, Color::Black).contains(&(piece_row(PieceType::Knight, false, Square::C6) as u16)));
        }
    }
}

/// PSQ plus threats: psq's 780 rows, then one row for every square pair `(i, j)` where the
/// perspective's own piece on `i` attacks an opponent piece on `j` -- 4,876 rows per perspective.
///
/// A perspective holds its own threats only; the other perspective holds the opponent's, so both
/// directions are seen and a threat row means the same thing in both. Both squares are oriented as
/// psq's are (mirrored vertically for Black), so a position and its color-swapped mirror give the
/// same rows. A threat row does not say which pieces attack and are attacked: the piece-square rows
/// do, and since both go through one shared transform, added before the activation, a neuron can
/// learn their conjunction.
///
/// "Attacks" are the engine's plain attack sets: a slider stops at the first piece of either color,
/// pins are ignored, no x-rays, en passant is not a threat, the king attacks as any piece. Only pairs
/// a queen or knight move apart can ever be set; the rest of the 64 x 64 rows are never active.
pub mod psq_threats {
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

    use super::{board_from_canonical, psq, oriented_square, CanonicalPosition};

    /// Both perspectives' active rows. `own` is the side to move's, `opponent` the other side's,
    /// the order the network concatenates them in.
    pub struct PositionFeatures {
        pub own: Vec<u16>,
        pub opponent: Vec<u16>,
    }

    /// The first threat row, right after psq's.
    pub const THREAT_ROW: usize = psq::ROWS;

    /// The transform's row count per perspective, `4876`.
    pub const ROWS: usize = THREAT_ROW + 64 * 64;

    /// The row of the threat from `attacker` to `target`, both already oriented for the perspective.
    /// Public because the engine computes threat rows from a `Board`, and must agree exactly.
    pub fn threat_row(attacker: Square, target: Square) -> usize {
        THREAT_ROW + 64 * attacker as usize + target as usize
    }

    /// Pushes onto `rows` the threat row of every attack by `perspective`'s pieces on an opponent
    /// piece in `board`. Rows as `u16` (the trainer's) or `u32` (the engine's, whose typed threat
    /// rows pass `u16`), the same values: every untyped row fits `u16`.
    pub fn push_threat_rows<R: From<u16>>(board: &Board, perspective: Color, rows: &mut Vec<R>) {
        push_threat_rows_from(board, perspective, THREAT_ROW, false, rows);
    }

    /// `push_threat_rows` with the threat rows starting at `first_row`, both squares of every
    /// threat mirrored left-right when `mirror` (`halfk`'s, decided by the perspective's king).
    pub fn push_threat_rows_from<R: From<u16>>(board: &Board, perspective: Color, first_row: usize, mirror: bool, rows: &mut Vec<R>) {
        push_attack_rows_from(board, perspective, board.occupancy(perspective.opposite()), first_row, mirror, rows);
    }

    /// Pushes onto `rows` the defence row of every attack by `perspective`'s pieces on another of
    /// its own pieces, from `first_row`, mirrored as `push_threat_rows_from`'s: a threat row's form
    /// and attack rules, the targets the perspective's own pieces. A halfk network's with defence
    /// (`halfk::Layout::defence_row`).
    pub fn push_defence_rows_from<R: From<u16>>(board: &Board, perspective: Color, first_row: usize, mirror: bool, rows: &mut Vec<R>) {
        push_attack_rows_from(board, perspective, board.occupancy(perspective), first_row, mirror, rows);
    }

    /// The row `first_row + 64 * attacker + target` of every attack by `perspective`'s pieces on a
    /// piece of `targets`, both squares oriented for the perspective and mirrored when `mirror`.
    /// The one loop behind the threat and the defence rows, so the two share every attack rule.
    fn push_attack_rows_from<R: From<u16>>(board: &Board, perspective: Color, targets: Bitboard, first_row: usize, mirror: bool, rows: &mut Vec<R>) {
        let flip = if mirror { 7 } else { 0 };
        let oriented = |square: Square| oriented_square(square, perspective) as usize ^ flip;
        let occupancy = board.all_occupancy();
        for piece_type in PieceType::ALL {
            for square in board.bitboard(Piece::new(perspective, piece_type)).squares() {
                let attacks = match piece_type {
                    PieceType::Pawn => pawn_attacks(square, perspective),
                    PieceType::Knight => knight_attacks(square),
                    PieceType::Bishop => bishop_attacks(square, occupancy),
                    PieceType::Rook => rook_attacks(square, occupancy),
                    PieceType::Queen => queen_attacks(square, occupancy),
                    PieceType::King => king_attacks(square),
                };
                let attacker = oriented(square);
                for target in (attacks & targets).squares() {
                    rows.push(R::from((first_row + 64 * attacker + oriented(target)) as u16));
                }
            }
        }
    }

    /// Every active row of `perspective`'s view: psq's rows of `canonical`, then the threat rows
    /// of `board`, the same position rebuilt.
    fn active_rows(canonical: &CanonicalPosition, board: &Board, perspective: Color) -> Vec<u16> {
        let mut rows = psq::active_rows(canonical, perspective);
        push_threat_rows(board, perspective, &mut rows);
        rows
    }

    /// Both perspectives' rows. The attacks need a `Board`, so the record is rebuilt into one
    /// (`board_from_canonical`), once for both.
    pub fn expand(canonical: &CanonicalPosition) -> PositionFeatures {
        let board = board_from_canonical(canonical);
        let side_to_move = canonical.side_to_move;
        PositionFeatures {
            own: active_rows(canonical, &board, side_to_move),
            opponent: active_rows(canonical, &board, side_to_move.opposite()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use super::super::extract_canonical;
        use crate::board::bitboard::Bitboard;
        use crate::movegen::see::attackers_to;

        const STARTING_POSITION_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

        fn sorted(mut rows: Vec<u16>) -> Vec<u16> {
            rows.sort_unstable();
            rows
        }

        fn threats(rows: &[u16]) -> Vec<u16> {
            sorted(rows.iter().copied().filter(|&row| row as usize >= THREAT_ROW).collect())
        }

        fn features(fen: &str) -> PositionFeatures {
            let (board, _) = Board::from_fen(fen).unwrap();
            expand(&extract_canonical(&board))
        }

        /// `fen` mirrored vertically with colors and the side to move swapped. Castling and en
        /// passant are dropped, so callers pass positions with neither.
        fn color_swapped_mirror(fen: &str) -> String {
            let fields: Vec<&str> = fen.split_whitespace().collect();
            let placement: Vec<String> = fields[0]
                .split('/')
                .rev()
                .map(|rank| {
                    rank.chars()
                        .map(|c| if c.is_ascii_uppercase() { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() })
                        .collect()
                })
                .collect();
            let side = if fields[1] == "w" { "b" } else { "w" };
            format!("{} {side} - - 0 1", placement.join("/"))
        }

        #[test]
        fn the_starting_position_has_no_threats() {
            let features = features(STARTING_POSITION_FEN);
            assert!(threats(&features.own).is_empty());
            assert!(threats(&features.opponent).is_empty());
        }

        #[test]
        fn the_psq_rows_come_first_unchanged() {
            let (board, _) = Board::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 10").unwrap();
            let canonical = extract_canonical(&board);
            let features = expand(&canonical);
            let psq = psq::expand(&canonical);
            assert_eq!(features.own[..psq.own.len()], psq.own[..]);
            assert_eq!(features.opponent[..psq.opponent.len()], psq.opponent[..]);
        }

        #[test]
        fn a_pawn_attacking_a_knight_is_a_threat_of_its_own_side_only() {
            // White's pawn on e4 attacks Black's knight on d5; the knight attacks nothing.
            let features = features("4k3/8/8/3n4/4P3/8/8/4K3 w - - 0 1");
            assert_eq!(threats(&features.own), vec![threat_row(Square::E4, Square::D5) as u16]);
            assert!(threats(&features.opponent).is_empty());
        }

        #[test]
        fn black_threats_are_oriented_for_black() {
            // Black's pawn on e5 attacks White's knight on d4: from Black's mirrored view, e4 to d5.
            let features = features("4k3/8/8/4p3/3N4/8/8/4K3 b - - 0 1");
            assert_eq!(threats(&features.own), vec![threat_row(Square::E4, Square::D5) as u16]);
        }

        #[test]
        fn a_slider_attacks_the_first_piece_on_its_line_only() {
            // White's rook on a1 sees Black's knight on a3, not the queen behind it on a6.
            let features = features("4k3/8/q7/8/8/n7/8/R3K3 w - - 0 1");
            let own = threats(&features.own);
            assert!(own.contains(&(threat_row(Square::A1, Square::A3) as u16)));
            assert!(!own.contains(&(threat_row(Square::A1, Square::A6) as u16)));
        }

        #[test]
        fn a_king_attacks_as_any_piece() {
            // White's king on d1 attacks Black's pawn on d2.
            let features = features("8/8/8/8/8/3k4/3p4/3K4 w - - 0 1");
            assert!(threats(&features.own).contains(&(threat_row(Square::D1, Square::D2) as u16)));
        }

        #[test]
        fn a_position_and_its_color_swapped_mirror_give_the_same_features() {
            let fens = [
                "4k3/8/8/3n4/4P3/8/8/4K3 w - - 0 1",
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w - - 0 10",
                "2r3k1/1q3ppp/p2p4/1p1Pb3/4P3/1P1Q1N2/P4PPP/2R3K1 b - - 0 1",
            ];
            for fen in fens {
                let original = features(fen);
                let mirrored = features(&color_swapped_mirror(fen));
                assert_eq!(sorted(original.own), sorted(mirrored.own), "{fen}");
                assert_eq!(sorted(original.opponent), sorted(mirrored.opponent), "{fen}");
            }
        }

        #[test]
        fn threats_agree_with_see_attackers_and_stay_within_queen_and_knight_pairs() {
            // Random games: each perspective's threat rows are exactly the (own attacker, opponent
            // target) pairs that SEE's own attacker enumeration finds, and every one is a queen or
            // knight move apart.
            use crate::movegen::legal::legal_moves;
            let mut seed = 0x9E3779B97F4A7C15u64;
            let mut positions = 0;
            for _ in 0..30 {
                let mut board = Board::from_fen(STARTING_POSITION_FEN).unwrap().0;
                for _ in 0..120 {
                    let features = expand(&extract_canonical(&board));
                    for (perspective, rows) in
                        [(board.side_to_move(), &features.own), (board.side_to_move().opposite(), &features.opponent)]
                    {
                        let mut expected = Vec::new();
                        for target in board.occupancy(perspective.opposite()).squares() {
                            let attackers = attackers_to(&board, target, board.all_occupancy()) & board.occupancy(perspective);
                            for attacker in attackers.squares() {
                                expected.push(threat_row(
                                    oriented_square(attacker, perspective),
                                    oriented_square(target, perspective),
                                ) as u16);
                            }
                        }
                        let actual = threats(rows);
                        assert_eq!(actual, sorted(expected), "{}", board.to_fen(1));
                        for row in actual {
                            let pair = row as usize - THREAT_ROW;
                            let attacker = Square::try_from((pair / 64) as u8).unwrap();
                            let target = Bitboard::from_square(Square::try_from((pair % 64) as u8).unwrap());
                            let reachable = queen_attacks(attacker, Bitboard::EMPTY) | knight_attacks(attacker);
                            assert!((reachable & target).count() == 1, "{}: row {row}", board.to_fen(1));
                        }
                        assert!(rows.iter().all(|&row| (row as usize) < ROWS));
                    }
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
            assert!(positions > 1000, "only {positions} positions");
        }

        /// `perspective`'s defence rows of `fen`'s position from row 0, not mirrored, sorted: each
        /// row `64 * defender + defended`, both oriented for the perspective.
        fn defences(fen: &str, perspective: Color) -> Vec<u16> {
            let (board, _) = Board::from_fen(fen).unwrap();
            let mut rows = Vec::new();
            push_defence_rows_from(&board, perspective, 0, false, &mut rows);
            sorted(rows)
        }

        fn pair(defender: Square, defended: Square) -> u16 {
            (64 * defender as usize + defended as usize) as u16
        }

        #[test]
        fn a_pawn_defending_a_knight_is_a_defence_of_its_own_side_only() {
            // White's pawn on e4 defends White's knight on d5; Black's lone king defends nothing.
            let fen = "4k3/8/8/3N4/4P3/8/8/7K w - - 0 1";
            assert_eq!(defences(fen, Color::White), vec![pair(Square::E4, Square::D5)]);
            assert!(defences(fen, Color::Black).is_empty());
        }

        #[test]
        fn black_defences_are_oriented_for_black() {
            // Black's pawn on e5 defends Black's knight on d4: from Black's mirrored view, e4 to d5.
            assert_eq!(defences("7k/8/8/4p3/3n4/8/8/4K3 b - - 0 1", Color::Black), vec![pair(Square::E4, Square::D5)]);
        }

        #[test]
        fn a_defence_never_targets_an_opponent_piece_and_a_threat_never_its_own() {
            // White's rook on a1 defends the knight on a3 and stops there, so Black's queen on a6
            // is not reached; along the first rank it defends its own king on e1 too.
            let fen = "4k3/8/q7/8/8/N7/8/R3K3 w - - 0 1";
            assert_eq!(defences(fen, Color::White), sorted(vec![pair(Square::A1, Square::A3), pair(Square::A1, Square::E1)]));
            let (board, _) = Board::from_fen(fen).unwrap();
            let mut threats = Vec::<u16>::new();
            push_threat_rows_from(&board, Color::White, 0, false, &mut threats);
            assert!(threats.is_empty(), "{threats:?}");
        }

        #[test]
        fn the_starting_position_defends_alike_for_both_colors() {
            let white = defences(STARTING_POSITION_FEN, Color::White);
            assert!(!white.is_empty());
            assert_eq!(white, defences(STARTING_POSITION_FEN, Color::Black));
        }

        #[test]
        fn defences_are_mirrored_with_the_mirror_flag() {
            // White's knight on a1 defends the pawn on c2; mirrored, h1 defends f2.
            let (board, _) = Board::from_fen("4k3/8/8/8/8/8/2P5/N6K w - - 0 1").unwrap();
            let mut rows = Vec::new();
            push_defence_rows_from(&board, Color::White, 0, true, &mut rows);
            assert!(rows.contains(&pair(Square::H1, Square::F2)), "{rows:?}");
            assert!(!rows.contains(&pair(Square::A1, Square::C2)), "{rows:?}");
        }

        #[test]
        fn defences_agree_with_see_attackers_and_a_color_swapped_mirror() {
            // Random games: each color's defence rows are exactly the (own attacker, own target)
            // pairs SEE's attacker enumeration finds, and a position's color-swapped mirror gives
            // the same rows from the swapped side.
            use crate::movegen::legal::legal_moves;
            let mut seed = 0x2545F4914F6CDD1Du64;
            let mut positions = 0;
            for _ in 0..30 {
                let mut board = Board::from_fen(STARTING_POSITION_FEN).unwrap().0;
                for _ in 0..120 {
                    for perspective in [Color::White, Color::Black] {
                        let mut expected = Vec::new();
                        for target in board.occupancy(perspective).squares() {
                            let defenders = attackers_to(&board, target, board.all_occupancy()) & board.occupancy(perspective);
                            for defender in defenders.squares() {
                                expected.push(pair(oriented_square(defender, perspective), oriented_square(target, perspective)));
                            }
                        }
                        let mut actual = Vec::new();
                        push_defence_rows_from(&board, perspective, 0, false, &mut actual);
                        assert_eq!(sorted(actual), sorted(expected), "{}", board.to_fen(1));
                    }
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
            assert!(positions > 1000, "only {positions} positions");
            let fen = "2r3k1/1q3ppp/p2p4/1p1Pb3/4P3/1P1Q1N2/P4PPP/2R3K1 b - - 0 1";
            assert_eq!(defences(fen, Color::Black), defences(&color_swapped_mirror(fen), Color::White));
            assert_eq!(defences(fen, Color::White), defences(&color_swapped_mirror(fen), Color::Black));
        }
    }
}

/// Stockfish's HalfKAv2_hm, called halfk for short, plus psq_threats' threats: each perspective's
/// pieces seen from its own king's square, 22,528 rows, then the 4,096 threat rows -- 26,624 rows per
/// perspective.
///
/// Typed threats, a halfk network's in place of the untyped threat and defence rows: each
/// perspective sees every attack on the board by a piece of either colour on a piece of either
/// colour, one row per (attacker colour, attacker type, attacker square, target colour, target type,
/// target square). Colours are relative to the perspective (0 its own, 1 the opponent's), both
/// squares oriented for it and mirrored with its king, as halfk's. The attack rules are the untyped
/// rows': a slider stops at the first piece of either colour, no x-rays, pins ignored, the king
/// attacks as any piece, en passant not an attack, attacks on kings included.
///
/// Why typed: an untyped row, (attacker square, target square), adds one vector whatever the two
/// pieces are, a pawn defending a knight and a king defending a queen alike. A network with
/// untyped defence rows led the champion's test loss by only about 0.00045 (2026-11-30); typed rows
/// make the pieces' conjunction an input instead of something the activations must learn.
///
/// Indexed densely over the pairs an attack can reach on an empty board: per attacker colour,
/// knight 336, bishop 560, rook 896, queen 1,456, king 420, pawn 98 (from every square, one
/// direction), 3,766 pairs, each times 12 target identities. 90,384 rows, past `u16`, so this
/// module's rows are `u32`.
///
/// Training adds `FACTOR_ROWS`, one per (attacker colour, target colour, attacker square, target
/// square) whatever the types: the untyped threats, defences and their opponent twins. Each typed
/// row is about 12 times rarer than its factor, which teaches it from every position until its
/// own data moves it, as halfk's piece factor does for a rare king bucket.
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
        /// Empty-board attacks on oriented squares, `[attacker colour][type][from]`: a pawn's
        /// upward for the perspective's own, downward for the opponent's.
        attacks: [[[Bitboard; 64]; 6]; 2],
        /// The first pair of `[attacker colour][type][from]` within its colour's `PAIRS`.
        offsets: [[[u16; 64]; 6]; 2],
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
            let mut attacks = [[[Bitboard::EMPTY; 64]; 6]; 2];
            let mut offsets = [[[0u16; 64]; 6]; 2];
            let mut squares = Vec::with_capacity(2 * PAIRS);
            for (attacker, color) in [Color::White, Color::Black].into_iter().enumerate() {
                let mut next = 0usize;
                for piece_type in PieceType::ALL {
                    for from in 0..64u8 {
                        let reach = attacks_of(piece_type, Square::try_from(from).unwrap(), color, Bitboard::EMPTY);
                        attacks[attacker][piece_type as usize][from as usize] = reach;
                        offsets[attacker][piece_type as usize][from as usize] = next as u16;
                        squares.extend(reach.squares().map(|to| (from, to as u8)));
                        next += reach.count() as usize;
                    }
                }
                assert_eq!(next, PAIRS, "attacker colour {attacker}: {next} empty-board pairs, not {PAIRS}");
            }
            Tables { attacks, offsets, squares }
        })
    }

    /// The typed row of one attack, from 0: `attacker` and `target` the colours relative to the
    /// perspective (0 own, 1 opponent), `from` and `to` already oriented and mirrored.
    pub fn row(attacker: usize, attacker_type: PieceType, from: usize, target: usize, target_type: PieceType, to: usize) -> usize {
        let tables = tables();
        let reach = tables.attacks[attacker][attacker_type as usize][from];
        debug_assert!(
            reach & Bitboard::from_square(Square::try_from(to as u8).unwrap()) != Bitboard::EMPTY,
            "{attacker_type:?} on {from} cannot reach {to} on an empty board"
        );
        let below = Bitboard::from_bits((1u64 << to) - 1);
        let pair = attacker * PAIRS + tables.offsets[attacker][attacker_type as usize][from] as usize + (reach & below).count() as usize;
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
    /// (`push_move_changes`) alike, so the two cannot disagree.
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
    pub fn push_rows_from(board: &Board, perspective: Color, first_row: usize, mirror: bool, rows: &mut Vec<u32>) {
        let occupancy = board.all_occupancy();
        let colors = [perspective, perspective.opposite()];
        for attacker_color in colors {
            for attacker_type in PieceType::ALL {
                let attacker = Piece::new(attacker_color, attacker_type);
                for from in board.bitboard(attacker).squares() {
                    let attacks = attacks_of(attacker_type, from, attacker_color, occupancy);
                    if attacks & occupancy == Bitboard::EMPTY {
                        continue;
                    }
                    for target_color in colors {
                        for target_type in PieceType::ALL {
                            let target = Piece::new(target_color, target_type);
                            for to in (attacks & board.bitboard(target)).squares() {
                                rows.push((first_row + row_of(perspective, mirror, attacker, from, target, to)) as u32);
                            }
                        }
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
        fn of(board: &Board) -> Scratch {
            let mut pieces = [Bitboard::EMPTY; 12];
            for color in [Color::White, Color::Black] {
                for piece_type in PieceType::ALL {
                    let piece = Piece::new(color, piece_type);
                    pieces[piece as usize] = board.bitboard(piece);
                }
            }
            let mut mailbox = [None; 64];
            for square in board.all_occupancy().squares() {
                mailbox[square as usize] = board.piece_at(square);
            }
            Scratch { pieces, mailbox, occupancy: board.all_occupancy() }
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

    /// How many attacks among `changes` are both made and broken, each change in at most one pair:
    /// the pairs whose two rows an update would fetch and sum for nothing. Quadratic, for counting
    /// (`node-stats`), not for the search.
    pub fn cancelled_pairs(changes: &[ThreatChange]) -> usize {
        let same = |a: &ThreatChange, b: &ThreatChange| a.attacker == b.attacker && a.from == b.from && a.target == b.target && a.to == b.to;
        let mut paired = vec![false; changes.len()];
        let mut pairs = 0;
        for made in 0..changes.len() {
            if !changes[made].added {
                continue;
            }
            let partner = (0..changes.len()).find(|&broken| !paired[broken] && !changes[broken].added && same(&changes[made], &changes[broken]));
            if let Some(broken) = partner {
                paired[made] = true;
                paired[broken] = true;
                pairs += 1;
            }
        }
        pairs
    }

    /// Pushes onto `changes` every attack a move makes or breaks, `parent` the board before it and
    /// `ops` its pieces taken off (`false`) and put on (`true`), as `PieceChanges::of_move` gives
    /// them. Every removal is applied before any put, whatever their order in `ops`: a square is
    /// emptied before anything lands on it, as castling in Chess960 would need. An attack made and
    /// broken within one move appears twice, once each way; the sum over the changes is exact.
    pub fn push_move_changes(parent: &Board, ops: &[(Piece, Square, bool)], changes: &mut Vec<ThreatChange>) {
        for_each_move_change(parent, ops, |change| changes.push(change));
    }

    /// `push_move_changes` handing each change to `sink` as it is found, with nothing stored: the
    /// engine's update maps each straight to its perspectives' rows (`QuantizedPsqNetwork::update_typed`).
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

        const POSITIONS: [&str; 5] = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "4k3/8/8/3q4/8/8/8/4K2R b K - 0 1",
        ];

        #[test]
        fn every_empty_board_pair_has_one_dense_index_and_its_factor() {
            let mut seen = vec![false; ROWS];
            for attacker in 0..2 {
                for attacker_type in PieceType::ALL {
                    for from in 0..64 {
                        for to in tables().attacks[attacker][attacker_type as usize][from].squares() {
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
                            let start = tables().offsets[attacker][t as usize][from as usize] as usize + attacker * PAIRS;
                            let count = tables().attacks[attacker][t as usize][from as usize].count() as usize;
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
            let mut changes = Vec::new();
            push_move_changes(parent, crate::nnue::PieceChanges::of_move(parent, mv).entries(), &mut changes);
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
        fn a_rook_moving_between_two_rooks_cancels_the_x_rays_it_uncovers_and_blocks_again() {
            // The rook a3 to a5, between the rooks a1 and a8: leaving a3 uncovers a1 on a8 and a8
            // on a1, landing on a5 blocks both again. Its own attacks change squares, so they do
            // not cancel, nor do the rooks' attacks on it (a3, then a5).
            let parent = board("r6k/8/8/8/8/R7/8/R6K w - - 0 1");
            let moves = crate::movegen::legal::legal_moves(&parent, parent.side_to_move());
            let mv = *moves.iter().find(|mv| mv.from() == Square::A3 && mv.to() == Square::A5).expect("a3a5 is legal");
            let mut changes = Vec::new();
            push_move_changes(&parent, crate::nnue::PieceChanges::of_move(&parent, mv).entries(), &mut changes);
            assert_eq!(cancelled_pairs(&changes), 2, "{changes:?}");
            // A king step with nothing behind it cancels nothing.
            let quiet = board("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
            let moves = crate::movegen::legal::legal_moves(&quiet, quiet.side_to_move());
            let mut changes = Vec::new();
            push_move_changes(&quiet, crate::nnue::PieceChanges::of_move(&quiet, moves[0]).entries(), &mut changes);
            assert_eq!(cancelled_pairs(&changes), 0, "{changes:?}");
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

/// A row is (king bucket, identity, square). The perspective is oriented as psq's (mirrored
/// vertically for Black), then mirrored left-right when its own king stands on files e to h, so the
/// king takes one of 32 buckets (4 files x 8 ranks) and every other square is mirrored with it. The
/// identities are 11: own pawn to queen, the opponent's pawn to queen, and one plane both kings share
/// (Stockfish's: the perspective's own king is always in its bucket's plane, so the two never meet
/// on one square). No castling or en passant rows, as Stockfish's.
///
/// The threat rows are psq_threats', shared by every bucket, their squares mirrored with the king.
/// Training adds `FACTOR_ROWS` rows of its own, one per (identity, square) whatever the bucket, which
/// the export folds into every bucket's rows, so that a rarely seen bucket still learns from every
/// position through the shared rows; the engine never
/// sees them.
pub mod halfk {
    use crate::board::color::Color;
    use crate::board::piece_type::PieceType;
    use crate::board::square::Square;
    use crate::board::Board;

    use crate::board::castling_rights::CastlingRights;

    use super::{board_from_canonical, king_square_of, oriented_square, psq_threats, unpack_canonical_piece, CanonicalPosition};

    /// Both perspectives' active rows. `own` is the side to move's, `opponent` the other side's,
    /// the order the network concatenates them in.
    pub struct PositionFeatures {
        pub own: Vec<u16>,
        pub opponent: Vec<u16>,
    }

    /// Which king squares share a bucket, each square of the mirrored half-board (files a to d, the
    /// king on e to h mirrored onto them) mapped to its bucket. `Squares` is one bucket a square, 32,
    /// Stockfish's; `Eight` and `Ten` merge the squares a king rarely stands on, so that each bucket's
    /// rows see more positions (on Lc0's corpus, 2026-11-18, the rarest of the 32, a8, had about 210
    /// times fewer than b1). A network's layout is its tag's (`nnue`), every count of its transform
    /// following it.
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

        /// The layout of `buckets` buckets, the config's `king_buckets`.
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

        /// The first threat row, right after the piece rows.
        pub fn threat_row(self) -> usize {
            self.halfk_rows()
        }

        /// The engine's transform rows a perspective.
        pub fn rows(self) -> usize {
            self.threat_row() + THREAT_ROWS
        }

        /// The trainer's transform: the engine's rows, then the factor's.
        pub fn training_rows(self) -> usize {
            self.rows() + FACTOR_ROWS
        }

        /// The first of the four castling rows in the engine's layout.
        pub fn castling_row(self) -> usize {
            self.rows()
        }

        /// The engine's transform with the state rows.
        pub fn rows_with_state(self) -> usize {
            self.rows() + STATE_ROWS
        }

        /// The trainer's transform with the state rows, after the factor's.
        pub fn training_rows_with_state(self) -> usize {
            self.training_rows() + STATE_ROWS
        }

        /// The first defence row in the engine's layout, right after the state rows: a network
        /// with defence has the state rows too, and every row of the networks without defence
        /// keeps its index.
        pub fn defence_row(self) -> usize {
            self.rows_with_state()
        }

        /// The engine's transform with the state and defence rows.
        pub fn rows_with_defence(self) -> usize {
            self.defence_row() + DEFENCE_ROWS
        }

        /// The first defence row in the trainer's layout, after its state rows.
        pub fn training_defence_row(self) -> usize {
            self.training_rows_with_state()
        }

        /// The trainer's transform with the state and defence rows.
        pub fn training_rows_with_defence(self) -> usize {
            self.training_defence_row() + DEFENCE_ROWS
        }

        /// The first typed threat row (`full_threats`) in the engine's layout, after the state
        /// rows. The untyped threat rows keep their place, never active, so every other offset
        /// stays where it is.
        pub fn full_threat_row(self) -> usize {
            self.rows_with_state()
        }

        /// The engine's transform with the typed threat rows.
        pub fn rows_with_full_threats(self) -> usize {
            self.full_threat_row() + super::full_threats::ROWS
        }

        /// The first typed threat row in the trainer's layout, after its state rows.
        pub fn training_full_threat_row(self) -> usize {
            self.training_rows_with_state()
        }

        /// The first of the typed rows' factor rows (`full_threats::FACTOR_ROWS`), after them.
        pub fn training_full_factor_row(self) -> usize {
            self.training_full_threat_row() + super::full_threats::ROWS
        }

        /// The trainer's transform with the typed threat rows and their factor rows.
        pub fn training_rows_with_full_threats(self) -> usize {
            self.training_full_factor_row() + super::full_threats::FACTOR_ROWS
        }
    }

    /// The defence rows (`psq_threats::push_defence_rows_from`), shared by every bucket as the
    /// threat rows are.
    pub const DEFENCE_ROWS: usize = 64 * 64;

    /// The threat rows, shared by every bucket.
    pub const THREAT_ROWS: usize = 64 * 64;

    /// `Layout::Squares`' buckets, and the counts below marked for tests its: today's 32-bucket
    /// numbers, kept for the tests that pin them. Code reads a network's `Layout` instead.
    #[cfg(test)]
    pub const BUCKETS: usize = 32;

    /// Own pawn to queen, the opponent's pawn to queen, and the kings' shared plane.
    pub const IDENTITIES: usize = 11;

    /// The identity both kings share.
    const KING_IDENTITY: usize = 10;

    /// One bucket's rows, and the factor's row count: 11 x 64 = 704.
    pub const FACTOR_ROWS: usize = IDENTITIES * 64;

    /// The piece rows, `32 * 704 = 22,528`.
    #[cfg(test)]
    pub const HALFK_ROWS: usize = BUCKETS * FACTOR_ROWS;

    /// The first threat row, right after the piece rows.
    #[cfg(test)]
    pub const THREAT_ROW: usize = HALFK_ROWS;

    /// The transform's row count per perspective, `26,624`.
    #[cfg(test)]
    pub const ROWS: usize = THREAT_ROW + THREAT_ROWS;

    /// The trainer's transform: the engine's rows, then the factor's, `27,328`.
    #[cfg(test)]
    pub const TRAINING_ROWS: usize = ROWS + FACTOR_ROWS;

    /// The castling and en passant rows, psq's 12 (`state_rows`), outside the buckets as the threat
    /// rows are: in the engine right after the threats, so a network with them has
    /// `ROWS_WITH_STATE` rows and one without keeps `ROWS`.
    pub const STATE_ROWS: usize = 12;

    /// The first of the four castling rows in the engine's layout.
    #[cfg(test)]
    pub const CASTLING_ROW: usize = ROWS;

    /// The engine's transform with the state rows, `26,636`.
    #[cfg(test)]
    pub const ROWS_WITH_STATE: usize = ROWS + STATE_ROWS;

    /// The trainer's transform with the state rows: `TRAINING_ROWS`, then the 12, `27,340`. After the
    /// factor rows, so that those stay at `ROWS` for every halfk network.
    #[cfg(test)]
    pub const TRAINING_ROWS_WITH_STATE: usize = TRAINING_ROWS + STATE_ROWS;

    /// `perspective`'s castling and en passant rows, from `base` (`CASTLING_ROW` in the engine,
    /// `TRAINING_ROWS` in the trainer): its castling rights as psq's (own kingside, own queenside,
    /// opponent kingside, opponent queenside), not mirrored, kingside meaning the king's rook side
    /// whatever the mirror; then the en passant file, mirrored with the perspective's king as every
    /// halfk square is, since it names a square of the board the rest of the network sees. One
    /// function for the features, the engine's refresh and its update, so the three agree.
    pub fn push_state_rows(rights: CastlingRights, en_passant_file: Option<u8>, perspective: Color, mirrored: bool, base: usize, rows: &mut Vec<u16>) {
        let opponent = perspective.opposite();
        let castling = [rights.kingside(perspective), rights.queenside(perspective), rights.kingside(opponent), rights.queenside(opponent)];
        for (index, &active) in castling.iter().enumerate() {
            if active {
                rows.push((base + index) as u16);
            }
        }
        if let Some(file) = en_passant_file {
            rows.push(en_passant_row(file, mirrored, base) as u16);
        }
    }

    /// The en passant row of `file` from `base`, mirrored with the perspective's king.
    pub fn en_passant_row(file: u8, mirrored: bool, base: usize) -> usize {
        base + 4 + (file as usize ^ if mirrored { 7 } else { 0 })
    }

    /// `Layout::Squares`' bucket of a king already oriented for its perspective, and whether that
    /// perspective is mirrored (`Layout::king_bucket`).
    #[cfg(test)]
    pub fn king_bucket(king: Square) -> (usize, bool) {
        Layout::Squares.king_bucket(king)
    }

    /// The row of one piece seen from one perspective: its king's `bucket` and `mirrored`
    /// (`king_bucket`), `is_own` whether the piece belongs to the perspective's color (ignored for a
    /// king), `oriented` its square oriented for that color, not yet mirrored. Public because the
    /// engine's incremental update computes single rows without a `CanonicalPosition`, and must agree
    /// with `active_rows` exactly.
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

    /// Every active row of `perspective`'s view: its piece rows (`piece_rows`), then the threat rows
    /// of `board`, the same position rebuilt.
    pub fn active_rows(layout: Layout, canonical: &CanonicalPosition, board: &Board, perspective: Color) -> Vec<u16> {
        let (_, mirrored) = layout.king_bucket(oriented_square(king_square_of(canonical, perspective), perspective));
        let mut rows = piece_rows(layout, canonical, perspective);
        psq_threats::push_threat_rows_from(board, perspective, layout.threat_row(), mirrored, &mut rows);
        rows
    }

    /// `perspective`'s piece rows: one per piece, both kings included, in its own king's bucket.
    /// What the engine keeps incrementally; the threats it adds at evaluation.
    pub fn piece_rows(layout: Layout, canonical: &CanonicalPosition, perspective: Color) -> Vec<u16> {
        let (bucket, mirrored) = layout.king_bucket(oriented_square(king_square_of(canonical, perspective), perspective));
        let mut rows = Vec::with_capacity(canonical.pieces.len() + 2 + 32);
        for &packed in &canonical.pieces {
            let (square, piece_type, color) = unpack_canonical_piece(packed);
            let oriented = oriented_square(square, perspective);
            rows.push(piece_row(bucket, mirrored, piece_type, color == perspective, oriented) as u16);
        }
        for color in [perspective, perspective.opposite()] {
            let king = oriented_square(king_square_of(canonical, color), perspective);
            rows.push(piece_row(bucket, mirrored, PieceType::King, color == perspective, king) as u16);
        }
        rows
    }

    /// Both perspectives' rows. The attacks need a `Board`, so the record is rebuilt into one
    /// (`board_from_canonical`), once for both.
    pub fn expand(layout: Layout, canonical: &CanonicalPosition) -> PositionFeatures {
        let board = board_from_canonical(canonical);
        let side_to_move = canonical.side_to_move;
        PositionFeatures {
            own: active_rows(layout, canonical, &board, side_to_move),
            opponent: active_rows(layout, canonical, &board, side_to_move.opposite()),
        }
    }

    /// `expand` for a network with the state rows: each perspective's rows, then its castling and
    /// en passant rows from `base` (`training_rows` in the trainer, `castling_row` in the engine).
    pub fn expand_with_state(layout: Layout, canonical: &CanonicalPosition, base: usize) -> PositionFeatures {
        let mut features = expand(layout, canonical);
        let side_to_move = canonical.side_to_move;
        for (perspective, rows) in [(side_to_move, &mut features.own), (side_to_move.opposite(), &mut features.opponent)] {
            let (_, mirrored) = layout.king_bucket(oriented_square(king_square_of(canonical, perspective), perspective));
            push_state_rows(canonical.castling_rights, canonical.en_passant_file, perspective, mirrored, base, rows);
        }
        features
    }

    /// `expand_with_state` for a network with defence: then each perspective's defence rows from
    /// `defence_base` (`training_defence_row` in the trainer, `defence_row` in the engine).
    pub fn expand_with_defence(layout: Layout, canonical: &CanonicalPosition, state_base: usize, defence_base: usize) -> PositionFeatures {
        let mut features = expand_with_state(layout, canonical, state_base);
        let board = board_from_canonical(canonical);
        let side_to_move = canonical.side_to_move;
        for (perspective, rows) in [(side_to_move, &mut features.own), (side_to_move.opposite(), &mut features.opponent)] {
            let (_, mirrored) = layout.king_bucket(oriented_square(king_square_of(canonical, perspective), perspective));
            psq_threats::push_defence_rows_from(&board, perspective, defence_base, mirrored, rows);
        }
        features
    }

    /// Both perspectives' rows for a network with typed threats, own then opponent, as `u32`: the
    /// piece rows, the castling and en passant rows from `state_base`, then the typed threat rows
    /// from `full_base` (`full_threats`), mirrored with the perspective's king. No untyped threat
    /// or defence rows: the typed ones replace them.
    pub fn expand_with_full_threats(layout: Layout, canonical: &CanonicalPosition, state_base: usize, full_base: usize) -> (Vec<u32>, Vec<u32>) {
        let board = board_from_canonical(canonical);
        let side_to_move = canonical.side_to_move;
        [side_to_move, side_to_move.opposite()]
            .map(|perspective| {
                let (_, mirrored) = layout.king_bucket(oriented_square(king_square_of(canonical, perspective), perspective));
                let mut narrow = piece_rows(layout, canonical, perspective);
                push_state_rows(canonical.castling_rights, canonical.en_passant_file, perspective, mirrored, state_base, &mut narrow);
                let mut rows: Vec<u32> = narrow.into_iter().map(u32::from).collect();
                super::full_threats::push_rows_from(&board, perspective, full_base, mirrored, &mut rows);
                rows
            })
            .into()
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use super::super::extract_canonical;

        const STARTING_POSITION_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

        fn sorted(mut rows: Vec<u16>) -> Vec<u16> {
            rows.sort_unstable();
            rows
        }

        fn features(fen: &str) -> PositionFeatures {
            let (board, _) = Board::from_fen(fen).unwrap();
            expand(Layout::Squares, &extract_canonical(&board))
        }

        fn state(fen: &str) -> PositionFeatures {
            let (board, _) = Board::from_fen(fen).unwrap();
            expand_with_state(Layout::Squares, &extract_canonical(&board), CASTLING_ROW)
        }

        fn state_of(rows: &[u16]) -> Vec<u16> {
            sorted(rows.iter().copied().filter(|&row| row as usize >= CASTLING_ROW).collect())
        }

        #[test]
        fn the_start_has_four_castling_rows_and_no_file() {
            assert_eq!(ROWS_WITH_STATE, 26_636);
            assert_eq!(TRAINING_ROWS_WITH_STATE, 27_340);
            let features = state(STARTING_POSITION_FEN);
            for rows in [&features.own, &features.opponent] {
                let base = CASTLING_ROW as u16;
                assert_eq!(state_of(rows), vec![base, base + 1, base + 2, base + 3]);
            }
        }

        #[test]
        fn rights_are_relative_to_the_perspective_and_never_mirrored() {
            // White kept only kingside, Black only queenside; both kings on e: mirrored views.
            let features = state("r3k2r/8/8/8/8/8/8/R3K2R w Kq - 0 1");
            let base = CASTLING_ROW as u16;
            assert_eq!(state_of(&features.own), vec![base, base + 3], "White: own kingside, opponent queenside");
            assert_eq!(state_of(&features.opponent), vec![base + 1, base + 2], "Black: own queenside, opponent kingside");
        }

        #[test]
        fn the_en_passant_file_mirrors_with_each_kings_side() {
            // An f-file target. White's king on g1 (mirrored): f becomes c; Black's on b8 (not): f.
            let features = state("1k6/8/8/4Pp2/8/8/8/6K1 w - f6 0 2");
            let file_row = |file: usize| (CASTLING_ROW + 4 + file) as u16;
            assert_eq!(state_of(&features.own), vec![file_row(2)], "White mirrored");
            assert_eq!(state_of(&features.opponent), vec![file_row(5)], "Black not mirrored");
        }

        fn pieces(rows: &[u16]) -> Vec<u16> {
            rows.iter().copied().filter(|&row| (row as usize) < THREAT_ROW).collect()
        }

        fn threats(rows: &[u16]) -> Vec<u16> {
            sorted(rows.iter().copied().filter(|&row| row as usize >= THREAT_ROW).collect())
        }

        #[test]
        fn the_sizes_are_stockfishs() {
            assert_eq!(HALFK_ROWS, 22_528);
            assert_eq!(ROWS, 26_624);
            assert_eq!(FACTOR_ROWS, 704);
        }

        #[test]
        fn the_squares_layout_is_todays_counts() {
            let layout = Layout::Squares;
            assert_eq!(
                [layout.buckets(), layout.halfk_rows(), layout.threat_row(), layout.rows(), layout.training_rows()],
                [BUCKETS, HALFK_ROWS, THREAT_ROW, ROWS, TRAINING_ROWS]
            );
            assert_eq!(
                [layout.castling_row(), layout.rows_with_state(), layout.training_rows_with_state()],
                [CASTLING_ROW, ROWS_WITH_STATE, TRAINING_ROWS_WITH_STATE]
            );
            for index in 0u8..64 {
                let square = Square::try_from(index).unwrap();
                let (file, rank) = (square.file() as usize, square.rank() as usize);
                let mirrored = file >= 4;
                let file = if mirrored { 7 - file } else { file };
                assert_eq!(layout.king_bucket(square), (rank * 4 + file, mirrored), "{square:?}");
            }
        }

        #[test]
        fn the_coarse_layouts_counts() {
            assert_eq!(Layout::Eight.rows(), 8 * 704 + 4096);
            assert_eq!(Layout::Ten.rows(), 10 * 704 + 4096);
            assert_eq!(Layout::Ten.training_rows_with_state(), 10 * 704 + 4096 + 704 + 12);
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
        fn every_layouts_rows_are_in_range_and_never_repeat() {
            let fens = [
                STARTING_POSITION_FEN,
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 10",
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
                "8/8/8/4k3/8/4K3/8/8 w - - 0 1",
            ];
            for layout in Layout::ALL {
                for fen in fens {
                    let (board, _) = Board::from_fen(fen).unwrap();
                    let features = expand_with_state(layout, &extract_canonical(&board), layout.castling_row());
                    for rows in [features.own, features.opponent] {
                        assert!(rows.iter().all(|&row| (row as usize) < layout.rows_with_state()), "{layout:?} {fen}: out of range");
                        let mut unique = sorted(rows.clone());
                        unique.dedup();
                        assert_eq!(unique.len(), rows.len(), "{layout:?} {fen}: a row repeats");
                    }
                }
            }
        }

        #[test]
        fn defence_rows_follow_the_state_rows_mirrored_with_their_king_and_never_repeat() {
            assert_eq!(Layout::Squares.defence_row(), 26_636);
            assert_eq!(Layout::Squares.rows_with_defence(), 30_732);
            assert_eq!(Layout::Squares.training_defence_row(), 27_340);
            assert_eq!(Layout::Squares.training_rows_with_defence(), 31_436);
            let fens = [
                STARTING_POSITION_FEN,
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 10",
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            ];
            for layout in Layout::ALL {
                for fen in fens {
                    let (board, _) = Board::from_fen(fen).unwrap();
                    let canonical = extract_canonical(&board);
                    let with_state = expand_with_state(layout, &canonical, layout.castling_row());
                    let features = expand_with_defence(layout, &canonical, layout.castling_row(), layout.defence_row());
                    for (rows, before, perspective) in [
                        (&features.own, &with_state.own, board.side_to_move()),
                        (&features.opponent, &with_state.opponent, board.side_to_move().opposite()),
                    ] {
                        assert_eq!(rows[..before.len()], before[..], "{layout:?} {fen}: the rows before defence unchanged");
                        let (_, mirrored) = layout.king_bucket(oriented_square(king_square_of(&canonical, perspective), perspective));
                        let mut expected = Vec::<u16>::new();
                        psq_threats::push_defence_rows_from(&board, perspective, layout.defence_row(), mirrored, &mut expected);
                        assert_eq!(rows[before.len()..], expected[..], "{layout:?} {fen}");
                        assert!(rows.iter().all(|&row| (row as usize) < layout.rows_with_defence()), "{layout:?} {fen}: out of range");
                        let mut unique = sorted(rows.clone());
                        unique.dedup();
                        assert_eq!(unique.len(), rows.len(), "{layout:?} {fen}: a row repeats");
                    }
                }
            }
        }

        #[test]
        fn the_buckets_cover_32_squares_each_reached_mirrored_and_not() {
            let mut seen = [[false; 2]; BUCKETS];
            for index in 0u8..64 {
                let (bucket, mirrored) = king_bucket(Square::try_from(index).unwrap());
                assert!(bucket < BUCKETS);
                seen[bucket][mirrored as usize] = true;
            }
            assert!(seen.iter().all(|both| both[0] && both[1]), "every bucket from both halves of the board");
            assert_eq!(king_bucket(Square::D1), (3, false));
            assert_eq!(king_bucket(Square::E1), (3, true));
            assert_eq!(king_bucket(Square::A8), (28, false));
            assert_eq!(king_bucket(Square::H8), (28, true));
        }

        #[test]
        fn the_starting_position_has_32_piece_rows_in_its_kings_bucket() {
            let features = features(STARTING_POSITION_FEN);
            for rows in [&features.own, &features.opponent] {
                let pieces = pieces(rows);
                assert_eq!(pieces.len(), 32);
                // Both kings on e1 once oriented: mirrored, bucket 3.
                assert!(pieces.iter().all(|&row| row as usize / FACTOR_ROWS == 3));
                assert!(threats(rows).is_empty());
            }
            assert_eq!(sorted(features.own), sorted(features.opponent), "a color-symmetric position");
        }

        #[test]
        fn rows_are_in_range_and_never_repeat() {
            let fens = [
                STARTING_POSITION_FEN,
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 10",
                "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
                "8/8/8/4k3/8/4K3/8/8 w - - 0 1",
            ];
            for fen in fens {
                let features = features(fen);
                for rows in [features.own, features.opponent] {
                    assert!(rows.iter().all(|&row| (row as usize) < ROWS), "{fen}: row out of range");
                    let mut unique = sorted(rows.clone());
                    unique.dedup();
                    assert_eq!(unique.len(), rows.len(), "{fen}: a row repeats");
                }
            }
        }

        #[test]
        fn rows_by_hand_unmirrored_and_mirrored() {
            // White: king a1 (bucket 0, unmirrored), knight c3. Black: king e8, oriented e1
            // (bucket 3, mirrored).
            let (board, _) = Board::from_fen("4k3/8/8/8/8/2N5/8/K7 w - - 0 1").unwrap();
            let canonical = extract_canonical(&board);
            let white = active_rows(Layout::Squares, &canonical, &board, Color::White);
            let black = active_rows(Layout::Squares, &canonical, &board, Color::Black);

            // White's own knight (identity 1) on c3 (18), bucket 0.
            assert!(white.contains(&(64 + 18)));
            // Both kings in plane 10: White's own on a1 (0), Black's on e8 (60).
            assert!(white.contains(&(10 * 64)));
            assert!(white.contains(&(10 * 64 + 60)));
            assert_eq!(white.len(), 3);

            // Black sees an opponent knight (identity 6): c3, oriented c6 (42), mirrored f6 (45).
            assert!(black.contains(&((3 * 11 + 6) * 64 + 45)));
            // White's king: a1, oriented a8 (56), mirrored h8 (63).
            assert!(black.contains(&((3 * 11 + 10) * 64 + 63)));
            // Black's own king: e1 once oriented, d1 (3) mirrored.
            assert!(black.contains(&((3 * 11 + 10) * 64 + 3)));
            assert_eq!(black.len(), 3);
        }

        #[test]
        fn a_king_on_d1_and_on_e1_share_a_bucket_with_every_piece_flipped() {
            let unmirrored = features("4k3/8/8/8/8/8/1P6/3K4 w - - 0 1");
            // Only White's view: Black's king is elsewhere on its own board, so its view differs.
            // Black's king mirrored too, e8 to d8, so every square is.
            let mirrored = features("3k4/8/8/8/8/8/6P1/4K3 w - - 0 1");
            assert_eq!(sorted(unmirrored.own), sorted(mirrored.own));
        }

        #[test]
        fn a_position_and_its_color_swapped_mirror_give_the_same_features() {
            let white = features("4k3/8/8/3n4/8/2N5/4P3/R3K3 w - - 0 1");
            let black = features("r3k3/4p3/2n5/8/3N4/8/8/4K3 b - - 0 1");
            assert_eq!(sorted(white.own), sorted(black.own));
            assert_eq!(sorted(white.opponent), sorted(black.opponent));
        }

        #[test]
        fn threat_rows_are_mirrored_with_their_king() {
            // White's king on h1 mirrors White's view: the knight on a1 attacking the pawn on c2
            // becomes h1 (7) attacking f2 (13).
            let features = features("4k3/8/8/8/8/8/2p5/N6K w - - 0 1");
            assert_eq!(threats(&features.own), vec![(THREAT_ROW + 64 * 7 + 13) as u16]);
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
