//! The network as the engine plays with it.
//!
//! - `Network`: a version 4 file quantized at load (`Quantized`), its pawn measured against PeSTO's
//!   (`pawn_percent`, what the search scales its margins by), its search tuning read from beside the
//!   file. Shared by every search thread.
//! - `Evaluator`: a search thread's own state, the per-ply accumulators, the update's scratch, the
//!   refresh cache and the evaluation's buffers, for the `Network` each call names. Ply 0 is
//!   refreshed at the root; each searched move records ply + 1 (`push`), and an evaluation applies
//!   the recorded plies it needs (`compute`), so a push no evaluation reads costs no update;
//!   nothing happens on unmake.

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
    /// What each ply's update needs, recorded by `push`, applied by `compute`: beside `stack`, one
    /// for each of its slots.
    recorded: Vec<Recorded>,
    scratch: Scratch,
    cache: RefreshCache,
    buffers: Buffers,
}

/// A ply as `push` recorded it. The parent's board is the previous ply's.
#[derive(Clone, Copy)]
struct Recorded {
    /// The position at this ply: `update` reads the parent's and the child's (king views, castling
    /// and en passant rows, the typed threats' changes).
    board: Board,
    /// The move's pieces into this ply, `PieceChanges::none()` for a null move.
    changes: PieceChanges,
    /// Whether `stack`'s slot holds this ply's sums. Ply 0's always does (refreshed at `new`); a push
    /// clears its slot's, so a slot left from an abandoned line is never read.
    computed: bool,
}

impl Evaluator {
    /// State for `network`, `plies` accumulators deep, ply 0 refreshed from `root`.
    pub fn new(network: &Network, plies: usize, root: &Board) -> Evaluator {
        let quantized = network.quantized();
        let stack = (0..plies).map(|_| Accumulator::new(quantized)).collect();
        let mut recorded = vec![Recorded { board: *root, changes: PieceChanges::none(), computed: false }; plies];
        recorded[0].computed = true;
        let (cache, buffers) = (RefreshCache::new(quantized), Buffers::new(quantized));
        let mut evaluator = Evaluator { stack, recorded, scratch: Scratch::default(), cache, buffers };
        evaluator.stack[0].refresh(quantized, root, &mut evaluator.cache);
        evaluator
    }

    /// The plies it holds.
    pub fn plies(&self) -> usize {
        self.stack.len()
    }

    /// Ply + 1 reached from ply: `child_board` the board after the move, `changes` the move's pieces
    /// (`PieceChanges::none()` for a null move). Recorded only: the update runs when an evaluation
    /// at that ply or deeper needs it (`compute`). 7.3% of a search's pushes were never read by an
    /// evaluation (2026-12-03), a child cut off by the table, by a repetition or by a stop.
    pub fn push(&mut self, ply: usize, child_board: &Board, changes: &PieceChanges) {
        self.recorded[ply + 1] = Recorded { board: *child_board, changes: *changes, computed: false };
    }

    /// Makes ply `ply`'s sums current: back to the nearest computed ply (ply 0 always is), then each
    /// recorded ply's update from its parent, forward. The same `update` from the same sums and
    /// boards as an eager push would have run, so the same integers, only later.
    pub fn compute(&mut self, network: &Network, ply: usize) {
        let Evaluator { stack, recorded, scratch, cache, .. } = self;
        let mut start = ply;
        while !recorded[start].computed {
            start -= 1;
        }
        for child in start + 1..=ply {
            let (parents, children) = stack.split_at_mut(child);
            let (parent_board, now) = (&recorded[child - 1].board, &recorded[child]);
            update(network.quantized(), &parents[child - 1], &mut children[0], parent_board, &now.board, &now.changes, scratch, cache);
            recorded[child].computed = true;
            #[cfg(feature = "node-stats")]
            crate::node_stats::updated(child);
        }
    }

    /// `board`'s evaluation in centipawns from the side to move's view, `board` the position at `ply`.
    pub fn evaluate(&mut self, network: &Network, ply: usize, board: &Board) -> i32 {
        self.compute(network, ply);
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

    /// Whether ply `ply`, computed, equals a refresh of `board` from scratch, no cache: what a test
    /// compares an update against.
    #[cfg(test)]
    fn matches_scratch(&mut self, network: &Network, ply: usize, board: &Board) -> bool {
        use super::accumulator::refresh_from_scratch;
        use crate::board::color::Color;
        self.compute(network, ply);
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
                let changes = PieceChanges::of_move(&board, mv);
                board.make_move(mv);
                evaluator.push(ply, &board, &changes);
                assert!(evaluator.matches_scratch(&network, ply + 1, &board), "{fen}, ply {}", ply + 1);
            }
        }
    }

    /// The next of a small LCG's values, as the test above draws its moves.
    fn next(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *seed >> 33
    }

    #[test]
    fn evaluations_at_a_random_few_plies_equal_the_network_from_scratch() {
        // Pushes recorded but evaluated only now and then, several plies in a row skipped (a king
        // move among them, so a refresh is applied late), and null moves: each evaluated ply equal
        // to scratch, as if every push had updated at once.
        let network = network();
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        for fen in ["rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"] {
            let mut board = Board::from_fen(fen).unwrap().0;
            let mut evaluator = Evaluator::new(&network, 64, &board);
            for ply in 0..60 {
                if next(&mut seed).is_multiple_of(4) {
                    assert_eq!(evaluator.evaluate(&network, ply, &board), network.evaluate(&board), "{fen}, ply {ply}");
                    assert!(evaluator.matches_scratch(&network, ply, &board), "{fen}, ply {ply}");
                }
                let moves = legal_moves(&board, board.side_to_move());
                if moves.is_empty() {
                    break;
                }
                if next(&mut seed).is_multiple_of(10) &&!crate::movegen::attacks::is_in_check(&board, board.side_to_move()) {
                    let _ = board.make_null_move();
                    evaluator.push(ply, &board, &PieceChanges::none());
                } else {
                    let mv = moves[next(&mut seed) as usize % moves.len()];
                    let changes = PieceChanges::of_move(&board, mv);
                    board.make_move(mv);
                    evaluator.push(ply, &board, &changes);
                }
            }
        }
    }

    #[test]
    fn a_slot_left_from_an_abandoned_line_is_never_read() {
        // Down one line to ply 6, ply 6 evaluated (computed), back to ply 2 as the search returns,
        // down another line: every ply of the second line equals scratch, never the first line's.
        let network = network();
        let root = Board::from_fen("r3k2r/pppq1ppp/2n2n2/3pp3/3PP3/2N2N2/PPPQ1PPP/R3K2R w KQkq - 0 1").unwrap().0;
        let mut evaluator = Evaluator::new(&network, 64, &root);
        let walk = |evaluator: &mut Evaluator, from: &Board, from_ply: usize, plies: usize, pick: usize| {
            let mut board = *from;
            for ply in from_ply..from_ply + plies {
                let moves = legal_moves(&board, board.side_to_move());
                let mv = moves[pick % moves.len()];
                let changes = PieceChanges::of_move(&board, mv);
                board.make_move(mv);
                evaluator.push(ply, &board, &changes);
            }
            board
        };
        let at_two = walk(&mut evaluator, &root, 0, 2, 3);
        let first_end = walk(&mut evaluator, &at_two, 2, 4, 5);
        assert!(evaluator.matches_scratch(&network, 6, &first_end), "the first line's end");
        let mut board = at_two;
        for ply in 2..7 {
            board = walk(&mut evaluator, &board, ply, 1, 11);
            assert_eq!(evaluator.evaluate(&network, ply + 1, &board), network.evaluate(&board), "the second line, ply {}", ply + 1);
            assert!(evaluator.matches_scratch(&network, ply + 1, &board), "the second line, ply {}", ply + 1);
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
