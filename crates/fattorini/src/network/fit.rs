//! Whether a network's accumulator sums fit `i16`, measured. The quantization bounds the piece and
//! state rows, but not the typed threats: their sums wrap in the accumulator, which is exact only
//! while every true sum fits. So the fit is measured on positions, each lane summed in `i32` from
//! scratch, before a network plays.

use crate::board::color::Color;
use crate::board::Board;
use crate::movegen::legal::legal_moves;

use super::quantized::Quantized;
use super::rows::push_engine_rows;

/// What `measure` found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    /// Positions measured, each from both perspectives.
    pub positions: usize,
    /// The largest true lane, in absolute value.
    pub largest: i32,
    /// Lanes past `i16`, over every position and perspective.
    pub overflowing: usize,
}

/// `board`'s true sums for `perspective`, in `i32`: the bias and every engine row.
pub fn true_sums(quantized: &Quantized, board: &Board, perspective: Color) -> Vec<i32> {
    let mut sums: Vec<i32> = quantized.bias.iter().map(|&bias| bias as i32).collect();
    let mut rows = Vec::new();
    push_engine_rows(&quantized.architecture, board, perspective, &mut rows);
    for row in rows {
        for (sum, &weight) in sums.iter_mut().zip(quantized.row(row as usize)) {
            *sum += weight as i32;
        }
    }
    sums
}

/// The fit over `boards`, both perspectives each.
pub fn measure<'a>(quantized: &Quantized, boards: impl IntoIterator<Item = &'a Board>) -> Fit {
    let mut fit = Fit { positions: 0, largest: 0, overflowing: 0 };
    for board in boards {
        fit.positions += 1;
        for perspective in [Color::White, Color::Black] {
            for sum in true_sums(quantized, board, perspective) {
                fit.largest = fit.largest.max(sum.abs());
                fit.overflowing += usize::from(i16::try_from(sum).is_err());
            }
        }
    }
    fit
}

/// Each of `starts`, then `plies` random legal plies from it, from a fixed seed: positions a game
/// reaches and some it rarely does, so the largest sums are found if anything finds them.
pub fn walk(starts: &[Board], plies: usize) -> Vec<Board> {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut boards = Vec::with_capacity(starts.len() * (plies + 1));
    for &start in starts {
        let mut board = start;
        boards.push(board);
        for _ in 0..plies {
            let moves = legal_moves(&board, board.side_to_move());
            if moves.is_empty() {
                break;
            }
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            board.make_move(moves[(seed >> 32) as usize % moves.len()]);
            boards.push(board);
        }
    }
    boards
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::accumulator::refresh_from_scratch;
    use crate::network::spec::{Architecture, Core, Head, TransformOutput};
    use crate::network::testing::random;

    #[test]
    fn a_fitting_network_s_true_sums_are_its_wrapped_ones() {
        let architecture = Architecture {
            core: Core::halfk(8).unwrap(),
            threats: true,
            embedding_dim: 32,
            transform_output: TransformOutput::Screlu,
            head: Head { hidden: Vec::new(), piece_counts: false },
        };
        let quantized = Quantized::from(&random(architecture, 3)).unwrap();
        let start = Board::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1").unwrap().0;
        let boards = walk(&[start], 30);
        assert_eq!(boards.len(), 31);
        let fit = measure(&quantized, &boards);
        assert_eq!(fit.positions, 31);
        assert!(fit.largest > 0);
        for board in &boards {
            for perspective in [Color::White, Color::Black] {
                let mut wrapped = vec![0i16; 32];
                refresh_from_scratch(&quantized, board, perspective, &mut wrapped);
                let expected: Vec<i16> = true_sums(&quantized, board, perspective).iter().map(|&sum| sum as i16).collect();
                assert_eq!(wrapped, expected, "the accumulator is the true sum, wrapped");
            }
        }
    }
}
