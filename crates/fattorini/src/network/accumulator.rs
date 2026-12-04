//! Both perspectives' lane sums, kept from ply to ply: a refresh computes them from the board, an
//! update from the parent's and the move's changes. Every row comes from `rows.rs`, so a refresh, an
//! update and the trainer cannot disagree; every sum wraps, exact whenever the true sum fits `i16`
//! (`quantized`'s module doc).
//!
//! An update, a perspective at a time:
//!
//! 1. **The king's view changed** (halfk's bucket or mirror): a refresh through the cache, done.
//! 2. **Pieces:** each changed piece's row, added or removed.
//! 3. **State:** the parent's castling and en passant rows against the child's.
//! 4. **Typed threats:** each attack the move makes or breaks (`full_threats::for_each_move_change`).
//! 5. **Apply:** the child is the parent plus the added rows minus the removed ones, in one pass.

use crate::board::bitboard::Bitboard;
use crate::board::color::Color;
use crate::board::piece::Piece;
use crate::board::piece_type::PieceType;
use crate::board::Board;
use crate::features::full_threats;
use crate::simd::{update_avx2, RowChanges};

use super::changes::PieceChanges;
use super::quantized::Quantized;
use super::rows::{king_view, piece_row, push_engine_rows, push_state_rows, KingView};
use super::spec::Core;

/// The most rows one perspective can gain and lose in one update: 256 typed threat changes (the old
/// engine's bound, never reached) and 16 piece and state rows (castling loses at most 8). More is a
/// bug, and panics naming it.
pub const MAX_ROWS: usize = 256 + 16;

/// Both perspectives' lane sums, indexed by colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Accumulator {
    pub sums: [Vec<i16>; 2],
}

impl Accumulator {
    /// Zeros, `quantized`'s width: a slot of the search's stack before it is written.
    pub fn new(quantized: &Quantized) -> Accumulator {
        let width = quantized.architecture.embedding_dim;
        Accumulator { sums: [vec![0; width], vec![0; width]] }
    }

    /// Both perspectives refreshed from `board`, through `cache`.
    pub fn refresh(&mut self, quantized: &Quantized, board: &Board, cache: &mut RefreshCache) {
        for perspective in [Color::White, Color::Black] {
            cache.refresh(quantized, board, perspective, &mut self.sums[perspective as usize]);
        }
    }
}

/// `perspective`'s sums from scratch, `board`'s every engine row on the bias: the oracle every other
/// path equals.
pub fn refresh_from_scratch(quantized: &Quantized, board: &Board, perspective: Color, sums: &mut [i16]) {
    let mut rows = Vec::new();
    push_engine_rows(&quantized.architecture, board, perspective, &mut rows);
    sums.copy_from_slice(&quantized.bias);
    for row in rows {
        add_row(quantized, sums, row as usize);
    }
}

fn add_row(quantized: &Quantized, sums: &mut [i16], row: usize) {
    for (sum, weight) in sums.iter_mut().zip(quantized.row(row)) {
        *sum = sum.wrapping_add(weight);
    }
}

/// The rows one update adds and removes, a perspective: fixed arrays, reused, owned by the search
/// thread.
pub struct Scratch {
    added: [[usize; MAX_ROWS]; 2],
    removed: [[usize; MAX_ROWS]; 2],
    /// `[perspective][0 added, 1 removed]`.
    counts: [[usize; 2]; 2],
    /// A perspective's state rows, the parent's then the child's.
    state: [Vec<u32>; 2],
    /// The most rows one perspective changed in an update, for the tests' census.
    pub most: usize,
}

impl Default for Scratch {
    fn default() -> Scratch {
        Scratch { added: [[0; MAX_ROWS]; 2], removed: [[0; MAX_ROWS]; 2], counts: [[0; 2]; 2], state: [Vec::new(), Vec::new()], most: 0 }
    }
}

impl Scratch {
    fn push(&mut self, perspective: usize, added: bool, row: usize) {
        let side = usize::from(!added);
        let count = &mut self.counts[perspective][side];
        assert!(*count < MAX_ROWS, "an update changed more than {MAX_ROWS} rows of one perspective");
        if added {
            self.added[perspective][*count] = row;
        } else {
            self.removed[perspective][*count] = row;
        }
        *count += 1;
    }
}

/// `child`'s sums from `parent`'s: `parent_board` the board before the move, `child_board` after it,
/// `changes` the move's pieces (`PieceChanges::none()` for a null move).
#[allow(clippy::too_many_arguments)]
pub fn update(
    quantized: &Quantized, parent: &Accumulator, child: &mut Accumulator, parent_board: &Board, child_board: &Board, changes: &PieceChanges,
    scratch: &mut Scratch, cache: &mut RefreshCache,
) {
    let architecture = &quantized.architecture;
    let rows = architecture.rows();
    scratch.counts = [[0; 2]; 2];
    let mut views = [KingView { bucket: 0, mirrored: false }; 2];
    let mut refreshed = [false; 2];
    for perspective in [Color::White, Color::Black] {
        let index = perspective as usize;
        let view = king_view(architecture, child_board, perspective);
        views[index] = view;
        let parent_view = king_view(architecture, parent_board, perspective);
        if view != parent_view {
            let _rows = cache.refresh(quantized, child_board, perspective, &mut child.sums[index]);
            refreshed[index] = true;
            #[cfg(feature = "node-stats")]
            crate::node_stats::refreshed(view.mirrored != parent_view.mirrored, _rows.0, _rows.1);
            continue;
        }
        for &(piece, square, added) in changes.entries() {
            scratch.push(index, added, piece_row(architecture, view, perspective, piece, square));
        }
        for (side, board) in [parent_board, child_board].into_iter().enumerate() {
            scratch.state[side].clear();
            let en_passant = board.en_passant_square().map(|square| square.file() as u8);
            push_state_rows(architecture, board.castling_rights(), en_passant, perspective, view, &mut scratch.state[side]);
        }
        // At most 5 state rows a board (4 rights, 1 file), copied out so the scratch can take pushes.
        let copied = |rows: &Vec<u32>| {
            let mut copy = [u32::MAX; 5];
            copy[..rows.len()].copy_from_slice(rows);
            copy
        };
        let (before, after) = (copied(&scratch.state[0]), copied(&scratch.state[1]));
        for &row in before.iter().filter(|&&row| row != u32::MAX && !after.contains(&row)) {
            scratch.push(index, false, row as usize);
        }
        for &row in after.iter().filter(|&&row| row != u32::MAX && !before.contains(&row)) {
            scratch.push(index, true, row as usize);
        }
    }
    // Every piece and state row is pushed before any threat row: each list's threat rows, `i8`, start here.
    let wide_counts = scratch.counts;
    if architecture.threats && refreshed != [true, true] {
        let first = rows.threat_row();
        full_threats::for_each_move_change(parent_board, changes.entries(), |change| {
            for perspective in [Color::White, Color::Black] {
                let index = perspective as usize;
                if !refreshed[index] {
                    let mirrored = views[index].mirrored;
                    if let Some(row) = full_threats::row_of(perspective, mirrored, change.attacker, change.from, change.target, change.to) {
                        scratch.push(index, change.added, first + row);
                    }
                }
            }
        });
    }
    for (index, &was_refreshed) in refreshed.iter().enumerate() {
        if was_refreshed {
            continue;
        }
        let [added, removed] = scratch.counts[index];
        scratch.most = scratch.most.max(added + removed);
        #[cfg(feature = "node-stats")]
        crate::node_stats::update_rows(&scratch.added[index][..added], &scratch.removed[index][..removed]);
        let [wide_added, wide_removed] = wide_counts[index];
        let (added, removed) = (&scratch.added[index][..added], &scratch.removed[index][..removed]);
        update_avx2(
            &mut child.sums[index],
            &parent.sums[index],
            quantized.tables(),
            RowChanges { added: &added[..wide_added], removed: &removed[..wide_removed] },
            RowChanges { added: &added[wide_added..], removed: &removed[wide_removed..] },
        );
    }
}

/// One cached refresh: the bias and the piece rows of `pieces`, a perspective's in one bucket and
/// mirror.
#[derive(Clone)]
struct Entry {
    sums: Vec<i16>,
    pieces: [Bitboard; 12],
}

/// The sums of a perspective's pieces in each of its king's views, kept so that a refresh applies
/// only the pieces that differ from the last board seen in that view (the Finny table). Owned by the
/// search thread, made for one network: a new network, a new cache.
pub struct RefreshCache {
    entries: Vec<Entry>,
    /// The rows a refresh adds after the pieces: the state and the typed threats.
    rows: Vec<u32>,
    /// The rows a refresh's pass adds and removes, reused.
    added: Vec<usize>,
    removed: Vec<usize>,
}

impl RefreshCache {
    pub fn new(quantized: &Quantized) -> RefreshCache {
        let buckets = match quantized.architecture.core {
            Core::Psq => 1,
            Core::Halfk(layout) => layout.buckets(),
        };
        let entry = Entry { sums: quantized.bias.clone(), pieces: [Bitboard::EMPTY; 12] };
        RefreshCache { entries: vec![entry; 2 * buckets * 2], rows: Vec::new(), added: Vec::new(), removed: Vec::new() }
    }

    /// `perspective`'s sums of `board`, into `sums`: the cached entry of its view brought to the
    /// board's pieces, then the state and typed threat rows, which depend on more than the bucket.
    /// Returns the piece rows the cache applied (added plus removed) and the threat rows added, for
    /// node-stats.
    pub fn refresh(&mut self, quantized: &Quantized, board: &Board, perspective: Color, sums: &mut [i16]) -> (usize, usize) {
        let architecture = &quantized.architecture;
        let view = king_view(architecture, board, perspective);
        let buckets = self.entries.len() / 4;
        let entry = &mut self.entries[((perspective as usize) * buckets + view.bucket) * 2 + usize::from(view.mirrored)];
        // Every row goes through the update's own vectorized kernel, in two passes: the entry
        // brought to the board's pieces (into `sums`, then copied back to the entry, since the
        // kernel's child and parent are distinct), then the state and threat rows on top. A
        // scalar loop a row here was about 9% of a halfk search (samply, 2026-12-03).
        self.added.clear();
        self.removed.clear();
        let mut index = 0;
        for color in [Color::White, Color::Black] {
            for piece_type in PieceType::ALL {
                let piece = Piece::new(color, piece_type);
                let (before, now) = (entry.pieces[index], board.bitboard(piece));
                for square in (before & !now).squares() {
                    self.removed.push(piece_row(architecture, view, perspective, piece, square));
                }
                for square in (now & !before).squares() {
                    self.added.push(piece_row(architecture, view, perspective, piece, square));
                }
                entry.pieces[index] = now;
                index += 1;
            }
        }
        let tables = quantized.tables();
        update_avx2(sums, &entry.sums, tables, RowChanges { added: &self.added, removed: &self.removed }, RowChanges::NONE);
        let piece_rows = self.added.len() + self.removed.len();
        entry.sums.copy_from_slice(sums);
        self.rows.clear();
        let en_passant = board.en_passant_square().map(|square| square.file() as u8);
        push_state_rows(architecture, board.castling_rights(), en_passant, perspective, view, &mut self.rows);
        // The state rows, `i16`, then the threat rows, `i8`.
        let state = self.rows.len();
        if architecture.threats {
            full_threats::push_rows_from(board, perspective, architecture.rows().threat_row(), view.mirrored, &mut self.rows);
        }
        self.added.clear();
        self.added.extend(self.rows.iter().map(|&row| row as usize));
        let (wide, narrow) = self.added.split_at(state);
        update_avx2(sums, &entry.sums, tables, RowChanges { added: wide, removed: &[] }, RowChanges { added: narrow, removed: &[] });
        (piece_rows, narrow.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::attacks::is_in_check;
    use crate::movegen::legal::legal_moves;
    use crate::network::file::{Layer, Network};
    use crate::network::spec::{Architecture, Head, TransformOutput};

    const POSITIONS: [&str; 6] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        "8/2P5/8/8/8/k7/5p2/K7 w - - 0 1",
        "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
        "8/8/4k3/8/2P5/8/4K3/8 b - - 0 1",
    ];

    /// A network of `architecture` with every weight drawn, so a wrong row shows.
    fn network(architecture: Architecture) -> Quantized {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut uniform = |low: f32, high: f32| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            low + (high - low) * ((state >> 40) as f32 / (1u64 << 24) as f32)
        };
        let width = architecture.embedding_dim;
        let bias = (0..width).map(|_| uniform(0.0, 0.3)).collect();
        let table = (0..architecture.rows().engine_rows() * width).map(|_| uniform(-0.05, 0.05)).collect();
        let head = (0..architecture.head_sets())
            .map(|_| {
                Network::layer_shapes(&architecture)
                    .into_iter()
                    .map(|(inputs, outputs)| Layer { inputs, outputs, weight: vec![0.1; inputs * outputs], bias: vec![0.0; outputs] })
                    .collect()
            })
            .collect();
        Quantized::from(&Network { architecture, bias, table, head }).unwrap()
    }

    /// A rook moving between two rooks (a3 to a5, rooks a1 and a8): leaving a3 uncovers a1 on a8
    /// and a8 on a1, landing on a5 blocks both again, two pairs a perspective; a lone king step
    /// cancels nothing.
    #[cfg(feature = "node-stats")]
    #[test]
    fn the_update_counts_the_rows_it_adds_and_removes_alike() {
        use crate::board::square::Square;
        use crate::node_stats::take;

        let quantized = network(Architecture {
            core: Core::Psq,
            threats: true,
            embedding_dim: 16,
            transform_output: TransformOutput::Screlu,
            head: Head { hidden: Vec::new(), piece_counts: false },
        });
        let mut cache = RefreshCache::new(&quantized);
        let mut scratch = Scratch::default();
        let mut pairs = |fen: &str, from: Square, to: Square| -> (u64, u64) {
            let parent_board = Board::from_fen(fen).unwrap().0;
            let mv = *legal_moves(&parent_board, parent_board.side_to_move())
                .iter()
                .find(|mv| mv.from() == from && mv.to() == to)
                .expect("a legal move");
            let mut child_board = parent_board;
            child_board.make_move(mv);
            let mut parent = Accumulator::new(&quantized);
            parent.refresh(&quantized, &parent_board, &mut cache);
            let mut child = Accumulator::new(&quantized);
            let _ = take();
            update(&quantized, &parent, &mut child, &parent_board, &child_board, &PieceChanges::of_move(&parent_board, mv), &mut scratch, &mut cache);
            let stats = take();
            (stats.updated_perspectives, stats.cancelled_pairs)
        };
        assert_eq!(pairs("r6k/8/8/8/8/R7/8/R6K w - - 0 1", Square::A3, Square::A5), (2, 4));
        assert_eq!(pairs("4k3/8/8/8/8/8/8/4K3 w - - 0 1", Square::E1, Square::D1), (2, 0));
    }

    fn variants() -> Vec<Architecture> {
        let architecture = |core, threats| Architecture {
            core,
            threats,
            embedding_dim: 48,
            transform_output: TransformOutput::Screlu,
            head: Head { hidden: Vec::new(), piece_counts: false },
        };
        vec![
            architecture(Core::Psq, true),
            architecture(Core::Psq, false),
            architecture(Core::halfk(8).unwrap(), true),
            architecture(Core::halfk(10).unwrap(), false),
            architecture(Core::halfk(32).unwrap(), true),
        ]
    }

    fn scratch_sums(quantized: &Quantized, board: &Board) -> [Vec<i16>; 2] {
        [Color::White, Color::Black].map(|perspective| {
            let mut sums = vec![0; quantized.architecture.embedding_dim];
            refresh_from_scratch(quantized, board, perspective, &mut sums);
            sums
        })
    }

    #[test]
    fn every_update_equals_a_refresh_and_the_cache_equals_scratch() {
        for architecture in variants() {
            let quantized = network(architecture);
            let mut cache = RefreshCache::new(&quantized);
            let mut scratch = Scratch::default();
            let mut seed = 0x9E37_79B9_7F4A_7C15u64;
            let mut plies = 0;
            for fen in POSITIONS {
                for _game in 0..4 {
                    let mut board = Board::from_fen(fen).unwrap().0;
                    let mut parent = Accumulator::new(&quantized);
                    parent.refresh(&quantized, &board, &mut cache);
                    assert_eq!(parent.sums, scratch_sums(&quantized, &board), "{fen}: the cached root");
                    for ply in 0..60 {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        let parent_board = board;
                        let changes = if ply % 9 == 8 && !is_in_check(&board, board.side_to_move()) {
                            board.make_null_move();
                            PieceChanges::none()
                        } else {
                            let moves = legal_moves(&board, board.side_to_move());
                            if moves.is_empty() {
                                break;
                            }
                            let mv = moves[(seed >> 33) as usize % moves.len()];
                            let changes = PieceChanges::of_move(&board, mv);
                            board.make_move(mv);
                            changes
                        };
                        let mut child = Accumulator::new(&quantized);
                        update(&quantized, &parent, &mut child, &parent_board, &board, &changes, &mut scratch, &mut cache);
                        assert_eq!(child.sums, scratch_sums(&quantized, &board), "{}: {fen}, ply {ply}", quantized.architecture.notation());
                        parent = child;
                        plies += 1;
                    }
                }
            }
            println!("{}: {plies} plies, at most {} rows a perspective in one update", quantized.architecture.notation(), scratch.most);
        }
    }
}
