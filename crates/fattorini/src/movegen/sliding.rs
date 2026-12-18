use crate::board::bitboard::Bitboard;
use crate::board::square::Square;

/// The rook's attack patterns, every square's together: `2^mask.count()` a square.
pub const ROOK_PATTERNS: usize = 102_400;

/// The bishop's, as `ROOK_PATTERNS`.
pub const BISHOP_PATTERNS: usize = 5_248;

/// Precomputed PEXT-based sliding-attack data for one piece type (bishop or rook), `N` its
/// patterns -- built at compile time from a list of ray directions, then looked up via PEXT at
/// runtime. Bishop and rook need identical machinery, differing only in which 4 directions they
/// ray-cast along, so it lives here once rather than duplicated per piece.
///
/// Built by a `const fn` into a plain `static`, read with no check that it was initialised: as a
/// `LazyLock`, every lookup (move generation, SEE, check detection, the network's threat changes)
/// paid one, part of `Once::is_completed` and `atomic_load` in a psq search's profile (samply,
/// 2026-12-03), as the step tables had (`Bitboard::step_attack_table`).
pub struct SlidingAttackTable<const N: usize> {
    /// Per square, its relevant occupancy mask (see `relevant_mask`) and where its patterns start
    /// in `attacks`: side by side, so a lookup reads one entry, then one slot of `attacks`.
    squares: [SquareEntry; 64],
    /// Every square's precomputed attack bitboards, one per masked-occupancy pattern, square after
    /// square in one flat array (Stockfish's layout): a lookup is one dependent load.
    attacks: [Bitboard; N],
}

#[derive(Clone, Copy)]
struct SquareEntry {
    mask: Bitboard,
    offset: usize,
}

impl<const N: usize> SlidingAttackTable<N> {
    /// The full table for a piece that rays out along `directions`, at compile time: each
    /// square's mask, then each subset of it in PEXT's order and the rays it leaves.
    pub const fn build(directions: [(i8, i8); 4]) -> SlidingAttackTable<N> {
        let mut squares = [SquareEntry { mask: Bitboard::EMPTY, offset: 0 }; 64];
        let mut attacks = [Bitboard::EMPTY; N];
        let mut next = 0;
        let mut square = 0;
        while square < 64 {
            let mask = relevant_mask(square, &directions);
            squares[square] = SquareEntry { mask: Bitboard::from_bits(mask), offset: next };
            // Every subset of the mask in the order PEXT indexes them, `pdep(mask, 0)`, `pdep(mask,
            // 1)`, ...: the carry-rippler `(subset - mask) & mask` walks exactly that order, with no
            // PDEP a pattern (compile time, see `ROOK_ATTACK_TABLE`).
            let mut subset = 0u64;
            loop {
                attacks[next] = Bitboard::from_bits(ray_attacks(square, &directions, subset));
                next += 1;
                subset = subset.wrapping_sub(mask) & mask;
                if subset == 0 {
                    break;
                }
            }
            square += 1;
        }
        assert!(next == N, "a sliding table's pattern count is not its N");
        SlidingAttackTable { squares, attacks }
    }

    /// The attack set for a piece on `square`, given the actual board `occupancy`.
    pub fn attacks(&self, square: Square, occupancy: Bitboard) -> Bitboard {
        let entry = self.squares[square as usize];
        let index = entry.offset + entry.mask.pext(occupancy) as usize;
        // In range by construction: square `s`'s patterns are `offset..offset + 2^mask.count()`, and
        // PEXT of a mask with `n` bits set is below `2^n`.
        unsafe { *self.attacks.get_unchecked(index) }
    }
}

/// One square's bit at (`file`, `rank`), or none off the board.
const fn bit(file: i8, rank: i8) -> u64 {
    if file >= 0 && file < 8 && rank >= 0 && rank < 8 { 1u64 << (rank * 8 + file) } else { 0 }
}

/// The squares that could block one of a slider's rays from `square`, excluding the
/// square itself and the far edge of each ray -- whether that exact square is occupied
/// never changes the attack set (the ray either already stopped before it, or reaches
/// it regardless of what's on it, since there's nothing beyond it to distinguish), so
/// it's excluded to keep the mask, and therefore the attack table, as small as possible.
const fn relevant_mask(square: usize, directions: &[(i8, i8); 4]) -> u64 {
    let mut mask = 0;
    let mut direction = 0;
    while direction < 4 {
        let (df, dr) = directions[direction];
        let (mut file, mut rank) = ((square % 8) as i8 + df, (square / 8) as i8 + dr);
        // A square counts when the ray goes on past it: the edge square is left out.
        while bit(file + df, rank + dr) != 0 {
            mask |= bit(file, rank);
            file += df;
            rank += dr;
        }
        direction += 1;
    }
    mask
}

/// The actual attack set from `square` along `directions`, given a specific blocker
/// pattern -- walks each ray one step at a time, including (but not going past) the
/// first occupied square in each direction.
const fn ray_attacks(square: usize, directions: &[(i8, i8); 4], occupancy: u64) -> u64 {
    let mut attacks = 0;
    let mut direction = 0;
    while direction < 4 {
        let (df, dr) = directions[direction];
        let (mut file, mut rank) = ((square % 8) as i8 + df, (square / 8) as i8 + dr);
        while bit(file, rank) != 0 {
            attacks |= bit(file, rank);
            if occupancy & bit(file, rank) != 0 {
                break;
            }
            file += df;
            rank += dr;
        }
        direction += 1;
    }
    attacks
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOK_DIRECTIONS: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    const BISHOP_DIRECTIONS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

    /// The attack set by walking `Square`s at run time, independent of the `const fn`s.
    fn walked(square: Square, directions: &[(i8, i8); 4], occupancy: Bitboard) -> Bitboard {
        let mut attacks = Bitboard::EMPTY;
        for &(file_delta, rank_delta) in directions {
            let mut current = square;
            while let Some(next) = current.try_offset(file_delta, rank_delta) {
                attacks = attacks | Bitboard::from_square(next);
                if (occupancy & Bitboard::from_square(next)) != Bitboard::EMPTY {
                    break;
                }
                current = next;
            }
        }
        attacks
    }

    #[test]
    fn relevant_mask_excludes_square_itself_and_ray_edges() {
        // A rook on A1: the mask should be A2-A7 (not A8, the edge) and B1-G1 (not H1).
        let mask = Bitboard::from_bits(relevant_mask(Square::A1 as usize, &ROOK_DIRECTIONS));
        let expected = [Square::A2, Square::A3, Square::A4, Square::A5, Square::A6, Square::A7]
            .into_iter()
            .chain([Square::B1, Square::C1, Square::D1, Square::E1, Square::F1, Square::G1])
            .fold(Bitboard::EMPTY, |mask, square| mask | Bitboard::from_square(square));
        assert_eq!(mask, expected);
    }

    /// Every square, every subset of its mask: the engine's compile-time tables, read through
    /// `rook_attacks` and `bishop_attacks`, equal the run-time walk.
    #[test]
    fn every_pattern_of_both_tables_equals_the_walked_rays() {
        use crate::movegen::bishop::bishop_attacks;
        use crate::movegen::rook::rook_attacks;

        type Lookup = fn(Square, Bitboard) -> Bitboard;
        let mut patterns = [0usize; 2];
        for square in 0..64u8 {
            let square = Square::try_from(square).unwrap();
            let pieces: [(&[(i8, i8); 4], Lookup); 2] =
                [(&ROOK_DIRECTIONS, rook_attacks), (&BISHOP_DIRECTIONS, bishop_attacks)];
            for (piece, (directions, lookup)) in pieces.into_iter().enumerate() {
                let mask = Bitboard::from_bits(relevant_mask(square as usize, directions));
                patterns[piece] += 1 << mask.count();
                for index in 0..1u64 << mask.count() {
                    let occupancy = mask.pdep(index);
                    assert_eq!(lookup(square, occupancy), walked(square, directions, occupancy), "{square:?} {occupancy:?}");
                }
            }
        }
        assert_eq!(patterns, [ROOK_PATTERNS, BISHOP_PATTERNS]);
    }
}
