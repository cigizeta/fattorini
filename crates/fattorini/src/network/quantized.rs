//! A network's weights as the engine computes with them, quantized at load from the file's `f32`
//! (`file::Network`): the transform's piece and state rows and its bias in `i16`, its typed threat
//! rows in `i8`, the head's first hidden layer in `i8`, the rest in `f32`.
//!
//! **The transform.** Every piece and state weight and the bias scaled by the transform's 1.0,
//! `HALF_ONE << shift`: a lane's activation is `0..=255`, one bit more than a head input, since lanes
//! are only ever multiplied (`evaluate::product`). The shift is the largest at which every lane's
//! worst case and every such weight still fit `i16`. A lane's worst case is its bias plus its
//! `MAX_PIECE_ROWS` largest piece and state rows (halfk's bucket by bucket: a perspective's pieces
//! all lie in its own king's bucket). Typed threats are left out of it: summed wrapping, which is
//! exact whenever the true sum fits `i16`, whatever the order. Counting up to 128 threat rows at their
//! largest refused a network no real position came near (2026-10-16), while no lane of a threats
//! network left `i16` over 94,565 positions of a duel (2026-11-30): the fit is measured, not bounded.
//!
//! **The threat rows** are `i8` at a fixed `HALF_ONE`, whatever the shift, and added as
//! `i16::from(q) << shift`: half the bytes of an update's most numerous rows, which no cache holds
//! (samply, 2026-12-03: the apply step a third of a halfk search). The trainer keeps each exported
//! threat weight within 127/255 by construction (each row and its factor row within 127/510, as
//! Bullet bounds its parts), as Stockfish and Bullet quantize their transforms at one fixed scale; a
//! weight past `i8` is refused, never clipped.
//!
//! **The head.** With hidden layers, each set's first layer `i8`, a scale a row, its largest weight
//! at 127: on halfk at width 512 the first layer was 44% of an evaluation, and `i8` made it about
//! 1.5x faster for 1.3 cp mean drift from `i16` (2026-11-26). Its later layers and the output stay
//! `f32`. Without a hidden layer, the output reads the products directly, `i16` on one scale.

use super::file::{self, Network};
use super::spec::{Architecture, Core};
use crate::simd::Tables;

/// A transform lane's 1.0 before the shift, its activation's top: 255, as Stockfish's, so that the
/// `f32` network's clamp to `[0, 1]` is exactly the integer one.
pub const HALF_ONE: i32 = 255;

/// A head input's 1.0, the product of two lanes at `HALF_ONE` brought back by 512
/// (`evaluate::product`): `255 * 255 / 512`, about 127.002. The head divides by it in `f32`.
pub const PRODUCT_ONE: f32 = (HALF_ONE * HALF_ONE) as f32 / 512.0;

/// The most piece and state rows a perspective has active at once: 32 pieces, kings included, 4
/// castling rights and 1 en passant file. What bounds a lane, threats aside.
const MAX_PIECE_ROWS: usize = 37;

/// The most outputs a first hidden layer may have, as the old engine's head held.
pub const MAX_HIDDEN_OUTPUTS: usize = 64;

/// The largest shift tried: `255 << 7` is the last that fits `i16`.
const MAX_SHIFT: u32 = 7;

/// A first hidden layer in `i8`: row `r` scaled by `scales[r]`, so that its value is
/// `bias[r] + dot / denominators[r]`, `denominators[r] = PRODUCT_ONE * scales[r]`, computed once
/// here so that every path divides by the same `f32`.
#[derive(Clone, Debug, PartialEq)]
pub struct I8Rows {
    pub inputs: usize,
    pub outputs: usize,
    /// `[outputs][inputs]`, row-major.
    pub weights: Vec<i8>,
    pub denominators: Vec<f32>,
    pub bias: Vec<f32>,
}

/// One head set.
#[derive(Clone, Debug, PartialEq)]
pub enum Head {
    /// No hidden layer: the output's value is `bias + dot / denominator`, `PRODUCT_ONE` times the
    /// weights' scale.
    Output { weights: Vec<i16>, denominator: f32, bias: f32 },
    /// The first hidden layer in `i8`; the later layers and the output in `f32`, each also
    /// `transposed` (`[inputs][outputs]`), so that the vectorized evaluation loads eight
    /// outputs' weights of one input at once.
    Hidden { first: I8Rows, rest: Vec<file::Layer>, transposed: Vec<Vec<f32>> },
}

/// A network ready for the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Quantized {
    pub architecture: Architecture,
    /// The transform's 1.0 is `HALF_ONE << shift`.
    pub shift: u32,
    /// `[embedding_dim]`.
    pub bias: Vec<i16>,
    /// The piece and state rows, `[threat_row()][embedding_dim]`, row-major.
    pub table: Vec<i16>,
    /// The typed threat rows at `HALF_ONE`, `[threats][embedding_dim]`, row-major; engine row
    /// `threat_row() + t` is row `t` here.
    pub threat_table: Vec<i8>,
    /// One a head set.
    pub head: Vec<Head>,
}

impl Quantized {
    /// `network` quantized, or why it cannot be: a lane whose piece rows reach past `i16` at every
    /// shift, a weight past it, a threat weight past `i8` at `HALF_ONE`, a first hidden layer wider
    /// than `MAX_HIDDEN_OUTPUTS`.
    pub fn from(network: &Network) -> Result<Quantized, String> {
        let architecture = &network.architecture;
        let width = architecture.embedding_dim;
        let rows = architecture.rows();
        // The piece rows' groups: a halfk bucket each, or psq's whole block.
        let (groups, group_rows) = match architecture.core {
            Core::Psq => (1, rows.pieces),
            Core::Halfk(layout) => (layout.buckets(), rows.pieces / layout.buckets()),
        };
        let mut worst = 0.0f32;
        for lane in 0..width {
            for group in 0..groups {
                let pieces = group * group_rows..(group + 1) * group_rows;
                let state = rows.state_row()..rows.state_row() + rows.state;
                let mut column: Vec<f32> = pieces.chain(state).map(|row| network.row(row)[lane].abs()).collect();
                column.sort_by(|a, b| b.total_cmp(a));
                worst = worst.max(network.bias[lane].abs() + column.iter().take(MAX_PIECE_ROWS).sum::<f32>());
            }
        }
        let (wide, threats) = network.table.split_at(rows.threat_row() * width);
        let largest = wide.iter().chain(&network.bias).fold(0.0f32, |most, weight| most.max(weight.abs()));
        let rounding = 0.5 * (MAX_PIECE_ROWS + 1) as f32;
        let one = |shift: u32| (HALF_ONE << shift) as f32;
        let lanes_fit = |shift: u32| one(shift) * worst + rounding <= i16::MAX as f32;
        let weights_fit = |shift: u32| one(shift) * largest + 0.5 <= i16::MAX as f32;
        if !lanes_fit(0) {
            return Err(format!("a transform lane's pieces can reach {worst:.1}, beyond i16 even at scale {HALF_ONE}"));
        }
        if !weights_fit(0) {
            return Err(format!("a transform weight of {largest:.1} is beyond i16 even at scale {HALF_ONE}"));
        }
        let mut shift = 0;
        while shift < MAX_SHIFT && lanes_fit(shift + 1) && weights_fit(shift + 1) {
            shift += 1;
        }
        let mut threat_table = Vec::with_capacity(threats.len());
        for (index, weight) in threats.iter().enumerate() {
            let q = (weight * HALF_ONE as f32).round();
            if q.abs() > i8::MAX as f32 || q.is_nan() {
                let row = rows.threat_row() + index / width;
                return Err(format!(
                    "threat row {row}, lane {}: a weight of {weight} is {q} at scale {HALF_ONE}, beyond i8 (the trainer bounds it within 127/255)",
                    index % width
                ));
            }
            threat_table.push(q as i8);
        }
        let to_i16 = |values: &[f32]| values.iter().map(|value| (value * one(shift)).round() as i16).collect::<Vec<i16>>();
        let head = network.head.iter().map(|layers| quantize_head(layers)).collect::<Result<Vec<_>, _>>()?;
        Ok(Quantized { architecture: architecture.clone(), shift, bias: to_i16(&network.bias), table: to_i16(wide), threat_table, head })
    }

    /// The `embedding_dim` weights of engine row `row`, at the transform's scale: a threat row's
    /// widened and shifted, as the update adds it.
    pub fn row(&self, row: usize) -> impl Iterator<Item = i16> + '_ {
        let width = self.architecture.embedding_dim;
        let first = self.architecture.rows().threat_row();
        let (wide, narrow): (&[i16], &[i8]) = if row < first {
            (&self.table[row * width..(row + 1) * width], &[])
        } else {
            (&[], &self.threat_table[(row - first) * width..(row - first + 1) * width])
        };
        wide.iter().copied().chain(narrow.iter().map(move |&q| i16::from(q) << self.shift))
    }

    /// Both tables, as the update reads them.
    pub(crate) fn tables(&self) -> Tables<'_> {
        Tables { wide: &self.table, narrow: &self.threat_table, narrow_first: self.architecture.rows().threat_row(), shift: self.shift }
    }
}

/// One head set's layers quantized: the first hidden layer `i8`, or the lone output `i16`.
fn quantize_head(layers: &[file::Layer]) -> Result<Head, String> {
    let (first, rest) = layers.split_first().expect("a head has its output");
    if rest.is_empty() {
        let largest = first.weight.iter().fold(0.0f32, |most, weight| most.max(weight.abs()));
        let scale = if largest > 0.0 { i16::MAX as f32 / largest } else { 1.0 };
        let weights = first.weight.iter().map(|weight| (weight * scale).round() as i16).collect();
        return Ok(Head::Output { weights, denominator: PRODUCT_ONE * scale, bias: first.bias[0] });
    }
    if first.outputs > MAX_HIDDEN_OUTPUTS {
        return Err(format!("a first hidden layer of {} outputs, beyond the {MAX_HIDDEN_OUTPUTS} the head holds", first.outputs));
    }
    let mut weights = Vec::with_capacity(first.weight.len());
    let mut denominators = Vec::with_capacity(first.outputs);
    for row in first.weight.chunks_exact(first.inputs) {
        let largest = row.iter().fold(0.0f32, |most, weight| most.max(weight.abs()));
        let scale = if largest > 0.0 { i8::MAX as f32 / largest } else { 1.0 };
        weights.extend(row.iter().map(|weight| (weight * scale).round() as i8));
        denominators.push(PRODUCT_ONE * scale);
    }
    let first = I8Rows { inputs: first.inputs, outputs: first.outputs, weights, denominators, bias: first.bias.clone() };
    let transposed = rest
        .iter()
        .map(|layer| (0..layer.inputs * layer.outputs).map(|index| layer.weight[(index % layer.outputs) * layer.inputs + index / layer.outputs]).collect())
        .collect();
    Ok(Head::Hidden { first, rest: rest.to_vec(), transposed })
}
