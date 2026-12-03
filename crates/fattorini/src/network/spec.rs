//! A network's specification: the keys a config's `architecture:` writes and a `.nnue` header
//! carries, and everything derived from them. No row count is written anywhere by hand: each follows
//! from the keys here, for the trainer, the engine and the file alike.

use crate::features::{full_threats, halfk};

/// The piece rows a perspective sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Core {
    /// 12 planes, the 6 piece types own and the opponent's, of 64 squares oriented for the
    /// perspective (Black's flipped by rank), with no king buckets and never mirrored left-right:
    /// mirroring is how halfk halves its buckets, and psq has none to halve.
    Psq,
    /// Stockfish's HalfKAv2_hm: 11 planes (both kings on one, which only the bucket tells apart), in
    /// the perspective's own king's bucket, mirrored left-right when that king stands on files e to h.
    /// Never fewer than 8 buckets: with one, the shared king plane could not tell the kings apart.
    Halfk(halfk::Layout),
}

impl Core {
    /// Halfk in `buckets` king buckets: 8, 10 or 32 (`halfk::Layout`), anything else refused.
    pub fn halfk(buckets: usize) -> Result<Core, String> {
        halfk::Layout::of_buckets(buckets)
            .map(Core::Halfk)
            .ok_or_else(|| format!("halfk has 8, 10 or 32 king buckets, not {buckets}"))
    }

    /// The piece rows: psq's 12 planes, or halfk's 11 in every bucket.
    pub fn piece_rows(self) -> usize {
        match self {
            Core::Psq => PSQ_PLANES * 64,
            Core::Halfk(layout) => layout.halfk_rows(),
        }
    }

    /// The training factor's rows: halfk's 11 planes shared by every bucket, folded into each at
    /// export; none for psq, whose single set of rows needs no sharing.
    pub fn piece_factor_rows(self) -> usize {
        match self {
            Core::Psq => 0,
            Core::Halfk(_) => halfk::FACTOR_ROWS,
        }
    }
}

/// Psq's planes, own and opponent interleaved by type: own pawn, opponent pawn, own knight, ...,
/// opponent king (`2 * type + opponent`), as the release network's psq (`features::psq`).
pub const PSQ_PLANES: usize = 12;

/// How each perspective's accumulator becomes the head's input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformOutput {
    /// Every lane clipped to `[0, 1]` and squared: the head reads `2 * embedding_dim` values.
    Screlu,
    /// Every lane clipped, then the two halves multiplied lane by lane: the head reads
    /// `embedding_dim` values.
    Pairwise,
}

/// The layers after the transform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    /// The hidden layers' widths, each clipped to `[0, 1]`, then one output; empty for the output
    /// layer alone.
    pub hidden: Vec<usize>,
    /// The whole head, every hidden layer and the output, in `PIECE_COUNT_SETS` independent copies,
    /// one picked a position by its piece count. The same rule with or without hidden layers.
    pub piece_counts: bool,
}

/// The head's copies under `piece_counts`, by `(pieces - 1) / 4`, kings counted.
pub const PIECE_COUNT_SETS: usize = 8;

/// The rows the castling rights and the en passant file take: four rights, eight files. In every
/// network: future MCTS work needs them.
pub const STATE_ROWS: usize = halfk::STATE_ROWS;

/// A network's specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Architecture {
    pub core: Core,
    /// Typed threats (`features::full_threats`): every attack on the board, by either colour on
    /// either colour, by attacker and target type. `false` for a baseline without threats.
    pub threats: bool,
    /// The accumulator's width, a perspective.
    pub embedding_dim: usize,
    pub transform_output: TransformOutput,
    pub head: Head,
}

/// A perspective's rows, in their one order: the piece rows, the state rows, the typed threat rows
/// (the engine's), then the training factors, the piece factor's and the threats'. The engine's rows
/// are the training rows' prefix, so an export folds the factors in and drops them, reordering
/// nothing. Each block's size, from which every first row follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowMap {
    pub pieces: usize,
    pub state: usize,
    pub threats: usize,
    pub piece_factor: usize,
    pub threat_factor: usize,
}

impl RowMap {
    pub fn state_row(self) -> usize {
        self.pieces
    }

    pub fn threat_row(self) -> usize {
        self.state_row() + self.state
    }

    /// The rows the engine sums, and every row of a `.nnue` file's transform.
    pub fn engine_rows(self) -> usize {
        self.threat_row() + self.threats
    }

    pub fn piece_factor_row(self) -> usize {
        self.engine_rows()
    }

    pub fn threat_factor_row(self) -> usize {
        self.piece_factor_row() + self.piece_factor
    }

    /// The rows the trainer's transform holds.
    pub fn training_rows(self) -> usize {
        self.threat_factor_row() + self.threat_factor
    }
}

impl Architecture {
    /// Everything the keys cannot rule out by their types: a positive width, even for pairwise,
    /// which halves it; every hidden width positive. Halfk's buckets are checked where they are read
    /// (`Core::halfk`). Constraints of the engine's kernels (widths a multiple of their lanes) are
    /// the engine's, not the specification's.
    pub fn validate(&self) -> Result<(), String> {
        if self.embedding_dim == 0 {
            return Err("embedding_dim must be positive".to_string());
        }
        if self.transform_output == TransformOutput::Pairwise && !self.embedding_dim.is_multiple_of(2) {
            return Err(format!("pairwise multiplies the accumulator's two halves, so embedding_dim must be even, not {}", self.embedding_dim));
        }
        if let Some(position) = self.head.hidden.iter().position(|&width| width == 0) {
            return Err(format!("hidden layer {} has width 0", position + 1));
        }
        Ok(())
    }

    /// The row map these keys imply.
    pub fn rows(&self) -> RowMap {
        RowMap {
            pieces: self.core.piece_rows(),
            state: STATE_ROWS,
            threats: if self.threats { full_threats::ROWS } else { 0 },
            piece_factor: self.core.piece_factor_rows(),
            threat_factor: if self.threats { full_threats::FACTOR_ROWS } else { 0 },
        }
    }

    /// The values the head's first layer reads from both perspectives together.
    pub fn head_inputs(&self) -> usize {
        match self.transform_output {
            TransformOutput::Screlu => 2 * self.embedding_dim,
            TransformOutput::Pairwise => self.embedding_dim,
        }
    }

    /// The head's weight sets: `PIECE_COUNT_SETS` with piece counts, else one.
    pub fn head_sets(&self) -> usize {
        if self.head.piece_counts {
            PIECE_COUNT_SETS
        } else {
            1
        }
    }

    /// The network in the project's notation, then its transform output and piece counts in words:
    /// `(96,028 +> 512) * 2 -> 16 -> 32 -> 1, screlu`. `+>` the sparse first layer, its rows summed;
    /// `* 2` the same table for each perspective; `->` a dense layer.
    pub fn notation(&self) -> String {
        let mut text = format!("({} +> {}) * 2", thousands(self.rows().engine_rows()), self.embedding_dim);
        for width in self.head.hidden.iter().chain(std::iter::once(&1)) {
            text.push_str(&format!(" -> {width}"));
        }
        text.push_str(match self.transform_output {
            TransformOutput::Screlu => ", screlu",
            TransformOutput::Pairwise => ", pairwise",
        });
        if self.head.piece_counts {
            text.push_str(&format!(", {PIECE_COUNT_SETS} heads by piece count"));
        }
        text
    }
}

/// `count` with a comma every three digits: `96,028`.
fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `configs/lc0-psq-v1.yaml`'s architecture.
    fn psq_v1() -> Architecture {
        Architecture {
            core: Core::Psq,
            threats: true,
            embedding_dim: 256,
            transform_output: TransformOutput::Screlu,
            head: Head { hidden: Vec::new(), piece_counts: false },
        }
    }

    /// `configs/lc0-halfk-v1.yaml`'s architecture.
    fn halfk_v1() -> Architecture {
        Architecture {
            core: Core::halfk(8).unwrap(),
            threats: true,
            embedding_dim: 512,
            transform_output: TransformOutput::Screlu,
            head: Head { hidden: vec![16, 32], piece_counts: false },
        }
    }

    #[test]
    fn the_two_first_networks_rows_follow_from_their_keys() {
        // psq: 768 piece rows, 12 state rows, 90,384 typed threat rows; in training the threats'
        // 16,384 factor rows besides, and no piece factor.
        let psq = psq_v1().rows();
        assert_eq!((psq.pieces, psq.state, psq.threats, psq.piece_factor, psq.threat_factor), (768, 12, 90_384, 0, 16_384));
        assert_eq!((psq.state_row(), psq.threat_row(), psq.engine_rows(), psq.training_rows()), (768, 780, 91_164, 107_548));
        // halfk, 8 buckets: 8 x 704 piece rows, then as psq, with the piece factor's 704 in training.
        let halfk = halfk_v1().rows();
        assert_eq!((halfk.pieces, halfk.piece_factor), (5_632, 704));
        assert_eq!((halfk.threat_row(), halfk.engine_rows(), halfk.training_rows()), (5_644, 96_028, 113_116));
        assert_eq!((halfk.piece_factor_row(), halfk.threat_factor_row()), (96_028, 96_732), "the factors after every engine row");
    }

    #[test]
    fn the_notation_is_the_project_s_derived_from_the_keys() {
        assert_eq!(psq_v1().notation(), "(91,164 +> 256) * 2 -> 1, screlu");
        assert_eq!(halfk_v1().notation(), "(96,028 +> 512) * 2 -> 16 -> 32 -> 1, screlu");
        let mut variant = halfk_v1();
        (variant.transform_output, variant.head.piece_counts) = (TransformOutput::Pairwise, true);
        assert_eq!(variant.notation(), "(96,028 +> 512) * 2 -> 16 -> 32 -> 1, pairwise, 8 heads by piece count");
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(113_116), "113,116");
    }

    #[test]
    fn without_threats_both_threat_blocks_go() {
        let mut baseline = halfk_v1();
        baseline.threats = false;
        let rows = baseline.rows();
        assert_eq!((rows.threats, rows.threat_factor), (0, 0));
        assert_eq!((rows.engine_rows(), rows.training_rows()), (5_644, 6_348));
    }

    #[test]
    fn the_head_reads_by_its_transform_output_and_has_a_set_a_piece_count_bucket() {
        let mut network = halfk_v1();
        assert_eq!((network.head_inputs(), network.head_sets()), (1_024, 1));
        (network.transform_output, network.head.piece_counts) = (TransformOutput::Pairwise, true);
        assert_eq!((network.head_inputs(), network.head_sets()), (512, 8));
    }

    #[test]
    fn halfk_takes_8_10_or_32_buckets_and_nothing_else() {
        for buckets in [8, 10, 32] {
            assert_eq!(Core::halfk(buckets).unwrap().piece_rows(), buckets * 704);
        }
        for buckets in [0, 1, 2, 16, 64] {
            let error = Core::halfk(buckets).unwrap_err();
            assert!(error.contains(&buckets.to_string()), "{error}");
        }
    }

    #[test]
    fn validation_refuses_what_the_types_allow_but_the_network_cannot_be() {
        assert_eq!(psq_v1().validate(), Ok(()));
        assert_eq!(halfk_v1().validate(), Ok(()));
        let mut zero = psq_v1();
        zero.embedding_dim = 0;
        assert!(zero.validate().unwrap_err().contains("positive"));
        let mut odd = psq_v1();
        (odd.embedding_dim, odd.transform_output) = (255, TransformOutput::Pairwise);
        assert!(odd.validate().unwrap_err().contains("even"));
        odd.transform_output = TransformOutput::Screlu;
        assert_eq!(odd.validate(), Ok(()), "an odd width is fine for screlu");
        let mut hollow = halfk_v1();
        hollow.head.hidden = vec![16, 0];
        assert!(hollow.validate().unwrap_err().contains("hidden layer 2"));
    }
}
