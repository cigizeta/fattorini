//! The network as the engine plays with it.
//!
//! - `Network`: a version 4 file quantized at load (`Quantized`), its pawn measured against PeSTO's
//!   (`pawn_percent`, what the search scales its margins by), its search tuning read from beside the
//!   file. Shared by every search thread.
//! - `Evaluator`: a search thread's own state, the per-ply accumulators, the update's scratch, the
//!   refresh cache and the evaluation's buffers, for the `Network` each call names. Ply 0 is
//!   refreshed at the root; each searched move writes ply + 1 from ply (`push`); nothing happens on
//!   unmake.

use crate::board::Board;
use crate::labels::CEILING_PAWNS;

use super::accumulator::{update, Accumulator, RefreshCache, Scratch};
use super::changes::PieceChanges;
use super::evaluate::{self, evaluate_sums, vectorizable, Buffers};
use super::file;
use super::pawn_scale::measure_label_percent;
use super::quantized::Quantized;
use super::rows::piece_count_set;
use super::tuning::{read_tuning_beside, Tuning};

/// A loaded network.
pub struct Network {
    quantized: Quantized,
    vectorized: bool,
    pawn_percent: i32,
    tuning: Tuning,
}

impl Network {
    /// The network a `.nnue` file's `bytes` hold, `name` standing for the file in every error,
    /// untuned (no file sits beside bytes). Any other format version is refused by the header's
    /// message.
    pub fn from_bytes(bytes: &[u8], name: &str) -> Result<Network, String> {
        let weights = file::read(bytes).map_err(|error| format!("{name}: {error}"))?;
        let quantized = Quantized::from(&weights).map_err(|error| format!("{name}: {error}"))?;
        let vectorized = vectorizable(&quantized);
        let mut network = Network { quantized, vectorized, pawn_percent: 100, tuning: Tuning::Untuned };
        network.pawn_percent = measure_label_percent(|board| network.evaluate(board));
        Ok(network)
    }

    /// The network in the file at `path`, with the search tuning beside it.
    pub fn load(path: &str) -> Result<Network, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        let mut network = Network::from_bytes(&bytes, path)?;
        network.tuning = read_tuning_beside(path)?;
        Ok(network)
    }

    /// `board`'s evaluation in centipawns from the side to move's view, from scratch.
    pub fn evaluate(&self, board: &Board) -> i32 {
        centipawns(evaluate::evaluate(&self.quantized, board))
    }

    /// This network's pawn against `piece_value`'s, in percent, as measured when it loaded.
    pub fn pawn_percent(&self) -> i32 {
        self.pawn_percent
    }

    /// What this network's search was tuned to.
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// The network's architecture in the project's notation: what `about` prints.
    pub fn description(&self) -> String {
        self.quantized.architecture.notation()
    }

    pub fn quantized(&self) -> &Quantized {
        &self.quantized
    }
}

/// Pawns as the search's centipawns, clamped to the network's ceiling so that no evaluation is
/// mistaken for a proven result.
fn centipawns(pawns: f32) -> i32 {
    let ceiling = CEILING_PAWNS as f32;
    (100.0 * pawns.clamp(-ceiling, ceiling)).round() as i32
}

/// A search thread's network state, for one `Network`, which every call names: the state is the
/// thread's, the network shared.
pub struct Evaluator {
    stack: Vec<Accumulator>,
    scratch: Scratch,
    cache: RefreshCache,
    buffers: Buffers,
}

impl Evaluator {
    /// State for `network`, `plies` accumulators deep, ply 0 refreshed from `root`.
    pub fn new(network: &Network, plies: usize, root: &Board) -> Evaluator {
        let quantized = network.quantized();
        let stack = (0..plies).map(|_| Accumulator::new(quantized)).collect();
        let (cache, buffers) = (RefreshCache::new(quantized), Buffers::new(quantized));
        let mut evaluator = Evaluator { stack, scratch: Scratch::default(), cache, buffers };
        evaluator.stack[0].refresh(quantized, root, &mut evaluator.cache);
        evaluator
    }

    /// The plies it holds.
    pub fn plies(&self) -> usize {
        self.stack.len()
    }

    /// Ply + 1 from ply: `parent_board` the board at `ply`, `child_board` after the move, `changes`
    /// the move's pieces (`PieceChanges::none()` for a null move).
    pub fn push(&mut self, network: &Network, ply: usize, parent_board: &Board, child_board: &Board, changes: &PieceChanges) {
        let Evaluator { stack, scratch, cache, .. } = self;
        let (parents, children) = stack.split_at_mut(ply + 1);
        update(network.quantized(), &parents[ply], &mut children[0], parent_board, child_board, changes, scratch, cache);
    }

    /// `board`'s evaluation in centipawns from the side to move's view, `board` the position at `ply`.
    pub fn evaluate(&mut self, network: &Network, ply: usize, board: &Board) -> i32 {
        let quantized = network.quantized();
        let us = board.side_to_move() as usize;
        let sums = &self.stack[ply].sums;
        let (ours, theirs) = (&sums[us], &sums[1 - us]);
        let set = if quantized.architecture.head.piece_counts { piece_count_set(board) } else { 0 };
        let pawns = if network.vectorized {
            evaluate_sums(quantized, ours, theirs, set, &mut self.buffers)
        } else {
            evaluate::head(quantized, set, &evaluate::products(quantized, ours, theirs))
        };
        centipawns(pawns)
    }

    /// Whether ply `ply` equals a refresh of `board` from scratch, no cache: what a test compares an
    /// update against.
    #[cfg(test)]
    fn matches_scratch(&self, network: &Network, ply: usize, board: &Board) -> bool {
        use super::accumulator::refresh_from_scratch;
        use crate::board::color::Color;
        [Color::White, Color::Black].iter().all(|&perspective| {
            let mut sums = vec![0; network.quantized().architecture.embedding_dim];
            refresh_from_scratch(network.quantized(), board, perspective, &mut sums);
            sums == self.stack[ply].sums[perspective as usize]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::legal::legal_moves;
    use crate::network::spec::{Architecture, Core, Head, TransformOutput};
    use crate::network::testing::random;

    fn network() -> Network {
        let architecture = Architecture {
            core: Core::halfk(8).unwrap(),
            threats: true,
            embedding_dim: 64,
            transform_output: TransformOutput::Screlu,
            head: Head { hidden: vec![16, 32], piece_counts: true },
        };
        Network::from_bytes(&file::write(&random(architecture, 7)), "random").unwrap()
    }

    #[test]
    fn the_evaluator_at_every_ply_equals_the_network_from_scratch() {
        let network = network();
        assert!((25..=200).contains(&network.pawn_percent()), "{}", network.pawn_percent());
        let mut seed = 0x51_7CC1_B727_220Au64;
        for fen in ["rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"] {
            let mut board = Board::from_fen(fen).unwrap().0;
            let mut evaluator = Evaluator::new(&network, 64, &board);
            for ply in 0..60 {
                assert_eq!(evaluator.evaluate(&network, ply, &board), network.evaluate(&board), "{fen}, ply {ply}");
                let moves = legal_moves(&board, board.side_to_move());
                if moves.is_empty() {
                    break;
                }
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let mv = moves[(seed >> 33) as usize % moves.len()];
                let parent = board;
                let changes = PieceChanges::of_move(&board, mv);
                board.make_move(mv);
                evaluator.push(&network, ply, &parent, &board, &changes);
                assert!(evaluator.matches_scratch(&network, ply + 1, &board), "{fen}, ply {}", ply + 1);
            }
        }
    }

    #[test]
    fn an_older_file_is_refused_by_its_version() {
        let mut bytes = file::write(&random(
            Architecture {
                core: Core::Psq,
                threats: false,
                embedding_dim: 32,
                transform_output: TransformOutput::Screlu,
                head: Head { hidden: Vec::new(), piece_counts: false },
            },
            1,
        ));
        bytes[4..8].copy_from_slice(&3u32.to_le_bytes());
        let error = Network::from_bytes(&bytes, "old.nnue").err().expect("refused");
        assert!(error.contains("old.nnue: format version 3, written by an older Fattorini"), "{error}");
    }
}
