//! One batch of the simplified network (`fattorini::network`): each position's training rows, for
//! the side to move and then the other side, and the head's piece-count set. Built beside the older
//! `batch.rs` until the trainer switches to it, which then removes the older one.
//!
//! **Packing.** The rows of a bag (one perspective of one position) are written as plain row numbers
//! (`u32`), with the bag's length beside them; never as one flat index `row * width + feature`,
//! whose product passes `i32::MAX` once a batch is large and a table wide (halfk with 32 buckets and
//! threats is 130,012 training rows: past about 16,500 positions a batch).
//!
//! On the device this is what `embedding_bag` reads: `features`, every bag's rows one after the
//! other, the side to move's bags first, then the other side's; and `offsets`, where each bag starts.
//! Every active row's value is 1: a position never holds one row twice (each square holds one
//! piece, and two typed threats of one position never share a factor).

#![cfg_attr(not(test), allow(dead_code))]

use tch::{Device, Kind, Tensor};

use super::cache::CacheRecord;
use fattorini::features::board_from_canonical;
use fattorini::network::rows::{piece_count_set, push_training_rows};
use fattorini::network::spec::Architecture;

/// A batch's plain host-side vectors, before any tensor exists: all the CPU work, done off the main
/// thread by the pipeline's workers, then made into tensors on the main thread (`upload`).
pub struct HostBatch {
    /// The positions in the batch.
    pub positions: usize,
    /// Every bag's rows, one bag after the other: each position's side to move, in order, then each
    /// position's other side.
    pub features: Vec<u32>,
    /// Each bag's row count, `2 * positions` of them, in `features`' order.
    pub lengths: Vec<u32>,
    /// Each position's label, a signed advantage in `[-1, 1]`.
    pub labels: Vec<f32>,
    /// Each position's piece-count set (`rows::piece_count_set`), read only by a head with piece counts.
    pub sets: Vec<u8>,
}

impl HostBatch {
    /// The bytes its vectors hold, what keeping it costs (`test_cache.rs`).
    pub fn bytes(&self) -> usize {
        (self.features.len() + self.lengths.len()) * std::mem::size_of::<u32>()
            + self.labels.len() * std::mem::size_of::<f32>()
            + self.sets.len()
    }
}

/// `records`' host-side vectors under `architecture`: each record's board, then its training rows
/// from both sides.
pub fn host_batch(records: &[CacheRecord], architecture: &Architecture) -> HostBatch {
    let positions = records.len();
    let boards: Vec<_> = records.iter().map(|record| board_from_canonical(&record.canonical)).collect();
    let mut features = Vec::new();
    let mut lengths = Vec::with_capacity(2 * positions);
    for other_side in [false, true] {
        for board in &boards {
            let perspective = if other_side { board.side_to_move().opposite() } else { board.side_to_move() };
            let start = features.len();
            push_training_rows(architecture, board, perspective, &mut features);
            lengths.push((features.len() - start) as u32);
        }
    }
    HostBatch {
        positions,
        features,
        lengths,
        labels: records.iter().map(CacheRecord::label).collect(),
        sets: boards.iter().map(|board| piece_count_set(board) as u8).collect(),
    }
}

/// A batch's tensors on the device, what the network's forward pass reads.
pub struct Batch {
    positions: i64,
    /// `Int64 [active rows]`: every bag's rows, as `HostBatch::features`.
    features: Tensor,
    /// `Int64 [2 * positions]`: where each bag starts in `features`.
    offsets: Tensor,
    /// `Float [positions, 1]`: each position's label.
    pub labels: Tensor,
    /// `Int64 [positions]`: each position's piece-count set.
    sets: Tensor,
}

impl Batch {
    pub fn positions(&self) -> i64 {
        self.positions
    }

    pub fn features(&self) -> &Tensor {
        &self.features
    }

    pub fn offsets(&self) -> &Tensor {
        &self.offsets
    }

    pub fn sets(&self) -> &Tensor {
        &self.sets
    }

    /// Both sides' rows as dense 0/1 tables `[positions, width]`, the side to move's first: what a
    /// dense transform multiplies, the reference the sparse one is tested against. Tests only.
    #[cfg(test)]
    pub fn dense(&self, width: i64) -> (Tensor, Tensor) {
        let device = self.features.device();
        let bags = 2 * self.positions;
        let ends = Tensor::cat(&[self.offsets.narrow(0, 1, bags - 1), Tensor::from_slice(&[self.features.size()[0]]).to_device(device)], 0);
        let lengths = &ends - &self.offsets;
        let bag_of = Tensor::arange(bags, (Kind::Int64, device)).repeat_interleave_self_tensor(&lengths, 0, None::<i64>);
        let flat = bag_of * width + &self.features;
        let both = Tensor::zeros([bags * width], (Kind::Float, device)).index_fill(0, &flat, 1.0).view([2, self.positions, width]);
        (both.get(0), both.get(1))
    }
}

/// Makes `host`'s tensors on `device`. Borrows `host`, so a kept test batch is uploaded again every
/// round (`test_cache.rs`). The rows cross as `i32`, half `Int64`'s bytes, and are widened on the
/// device, as `embedding_bag` takes `Int64`; a row number is below any table's width, far under
/// `i32::MAX`.
pub fn upload(host: &HostBatch, device: Device) -> Batch {
    let positions = host.positions as i64;
    let to_i32 = |values: &[u32]| values.iter().map(|&value| value as i32).collect::<Vec<i32>>();
    let features = Tensor::from_slice(&to_i32(&host.features)).to_device(device).to_kind(Kind::Int64);
    let lengths = Tensor::from_slice(&to_i32(&host.lengths)).to_device(device).to_kind(Kind::Int64);
    let offsets = lengths.cumsum(0, Kind::Int64) - &lengths;
    let labels = Tensor::from_slice(&host.labels).view([positions, 1]).to_device(device);
    let sets = Tensor::from_slice(&host.sets).to_device(device).to_kind(Kind::Int64);
    Batch { positions, features, offsets, labels, sets }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fattorini::board::Board;
    use fattorini::features::extract_canonical;
    use fattorini::network::spec::{Core, Head, TransformOutput};

    /// Positions with both sides to move, castling rights, en passant, threats, and few and many pieces.
    const POSITIONS: [&str; 5] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
        "8/8/4k3/8/2P5/8/4K3/8 b - - 0 1",
    ];

    fn records() -> Vec<CacheRecord> {
        POSITIONS
            .iter()
            .enumerate()
            .map(|(index, fen)| CacheRecord::new(extract_canonical(&Board::from_fen(fen).unwrap().0), index as f32 / 10.0))
            .collect()
    }

    fn architecture(core: Core, threats: bool) -> Architecture {
        Architecture { core, threats, embedding_dim: 8, transform_output: TransformOutput::Screlu, head: Head { hidden: Vec::new(), piece_counts: true } }
    }

    /// psq_v1's and halfk_v1's row sets, and halfk with 10 buckets and no threats.
    fn architectures() -> Vec<Architecture> {
        vec![
            architecture(Core::Psq, true),
            architecture(Core::halfk(8).unwrap(), true),
            architecture(Core::halfk(10).unwrap(), false),
        ]
    }

    #[test]
    fn each_bag_holds_exactly_its_sides_training_rows_the_side_to_move_first() {
        let records = records();
        for architecture in architectures() {
            let batch = upload(&host_batch(&records, &architecture), Device::Cpu);
            let features: Vec<i64> = Vec::try_from(batch.features()).unwrap();
            let offsets: Vec<i64> = Vec::try_from(batch.offsets()).unwrap();
            assert_eq!(offsets.len(), 2 * records.len());
            assert_eq!(offsets[0], 0);
            for other_side in [false, true] {
                for (index, record) in records.iter().enumerate() {
                    let board = board_from_canonical(&record.canonical);
                    let perspective = if other_side { board.side_to_move().opposite() } else { board.side_to_move() };
                    let mut expected = Vec::new();
                    push_training_rows(&architecture, &board, perspective, &mut expected);
                    let bag = usize::from(other_side) * records.len() + index;
                    let end = offsets.get(bag + 1).map_or(features.len(), |&end| end as usize);
                    let got: Vec<u32> = features[offsets[bag] as usize..end].iter().map(|&row| row as u32).collect();
                    assert_eq!(got, expected, "{} bag {bag}", architecture.notation());
                }
            }
            let width = architecture.rows().training_rows() as i64;
            assert!(features.iter().all(|&row| row < width), "{}", architecture.notation());
        }
    }

    #[test]
    fn the_labels_and_piece_count_sets_follow_the_positions() {
        let records = records();
        let host = host_batch(&records, &architectures()[0]);
        assert_eq!(host.sets, vec![7, 7, 7, 7, 0], "32 pieces four times (set 7), then 3 (set 0)");
        let batch = upload(&host, Device::Cpu);
        let labels: Vec<f32> = batch.labels.view([-1]).try_into().unwrap();
        assert_eq!(labels, vec![0.0, 0.1, 0.2, 0.3, 0.4]);
        let sets: Vec<i64> = Vec::try_from(batch.sets()).unwrap();
        assert_eq!(sets, vec![7, 7, 7, 7, 0]);
        assert_eq!(host.bytes(), (host.features.len() + 10) * 4 + 5 * 4 + 5);
    }

    #[test]
    fn the_dense_view_has_a_one_on_every_active_row_and_nowhere_else() {
        let records = records();
        let architecture = &architectures()[1];
        let host = host_batch(&records, architecture);
        let width = architecture.rows().training_rows() as i64;
        let (own, other) = upload(&host, Device::Cpu).dense(width);
        assert_eq!(own.size(), [records.len() as i64, width]);
        let ones = own.sum(Kind::Float).double_value(&[]) + other.sum(Kind::Float).double_value(&[]);
        assert_eq!(ones as usize, host.features.len(), "no row twice in one bag");
    }

    #[test]
    fn a_large_batch_on_the_widest_table_builds_where_flat_indices_would_overflow() {
        // Halfk with 32 buckets and threats is 130,012 training rows: flat indices pass i32::MAX
        // from about 16,500 positions, so 32,768 is past it.
        let architecture = architecture(Core::halfk(32).unwrap(), true);
        let width = architecture.rows().training_rows();
        let records: Vec<CacheRecord> = records().into_iter().cycle().take(32_768).collect();
        assert!(records.len() * width > i32::MAX as usize, "the test's premise");
        let batch = upload(&host_batch(&records, &architecture), Device::Cpu);
        assert_eq!(batch.positions(), 32_768);
        assert!(batch.features().max().int64_value(&[]) < width as i64);
    }
}
