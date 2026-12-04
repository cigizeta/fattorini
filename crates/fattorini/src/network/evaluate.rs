//! The quantized network's evaluation, step by step in integers as the engine computes it: a
//! perspective's sums, the products the head reads, the head. Scalar here, so each step can be read
//! and checked against `reference`; the accumulator's incremental update and the SIMD kernels compute
//! the same integers.

use crate::board::color::Color;
use crate::board::Board;

use super::quantized::{Head, Quantized, HALF_ONE};
use super::rows::{piece_count_set, push_engine_rows};
use super::spec::TransformOutput;

/// `perspective`'s lane sums from scratch: the bias plus every engine row, wrapping. Wrapping is
/// exact whenever the true sum fits `i16`, whatever the order (`quantized`'s module doc).
pub fn sums(quantized: &Quantized, board: &Board, perspective: Color) -> Vec<i16> {
    let mut rows = Vec::new();
    push_engine_rows(&quantized.architecture, board, perspective, &mut rows);
    let mut sums = quantized.bias.clone();
    for row in rows {
        for (sum, weight) in sums.iter_mut().zip(quantized.row(row as usize)) {
            *sum = sum.wrapping_add(weight);
        }
    }
    sums
}

/// A lane's activation, `0..=255`: clipped to the transform's 1.0, `HALF_ONE << shift`, then
/// brought back by the shift, rounding to nearest.
pub fn activation(sum: i16, shift: u32) -> i32 {
    let clipped = i32::from(sum).clamp(0, HALF_ONE << shift);
    let half = (1 << shift) >> 1;
    (clipped + half) >> shift
}

/// Two activations multiplied and brought back to a head input, `0..=127`, by Stockfish's divisor,
/// 512, rounding to nearest: at most `(65025 + 256) >> 9 = 127`.
pub fn product(a: i32, b: i32) -> u8 {
    ((a * b + 256) >> 9) as u8
}

/// The head's inputs from the side to move's sums, `ours`, and the other side's, `theirs`, ours
/// first: screlu squares each lane; pairwise multiplies each first-half lane by its second-half lane.
pub fn products(quantized: &Quantized, ours: &[i16], theirs: &[i16]) -> Vec<u8> {
    let shift = quantized.shift;
    let mut inputs = Vec::with_capacity(2 * ours.len());
    for sums in [ours, theirs] {
        let lanes: Vec<i32> = sums.iter().map(|&sum| activation(sum, shift)).collect();
        match quantized.architecture.transform_output {
            TransformOutput::Screlu => inputs.extend(lanes.iter().map(|&lane| product(lane, lane))),
            TransformOutput::Pairwise => {
                let (first, second) = lanes.split_at(lanes.len() / 2);
                inputs.extend(first.iter().zip(second).map(|(&a, &b)| product(a, b)));
            }
        }
    }
    inputs
}

/// Head set `set` on `inputs`: the evaluation in pawns.
pub fn head(quantized: &Quantized, set: usize, inputs: &[u8]) -> f32 {
    let dot = |weights: &mut dyn Iterator<Item = i32>| -> i32 { weights.zip(inputs).map(|(weight, &input)| weight * i32::from(input)).sum() };
    match &quantized.head[set] {
        Head::Output { weights, denominator, bias } => bias + dot(&mut weights.iter().map(|&w| i32::from(w))) as f32 / denominator,
        Head::Hidden { first, rest, .. } => {
            let mut values: Vec<f32> = first
                .weights
                .chunks_exact(first.inputs)
                .zip(first.denominators.iter().zip(&first.bias))
                .map(|(row, (denominator, bias))| (bias + dot(&mut row.iter().map(|&w| i32::from(w))) as f32 / denominator).clamp(0.0, 1.0))
                .collect();
            let (output, hidden) = rest.split_last().expect("a head has its output");
            for layer in hidden {
                values = dense(layer, &values).into_iter().map(|value| value.clamp(0.0, 1.0)).collect();
            }
            dense(output, &values)[0]
        }
    }
}

/// `layer` applied to `x` in `f32`: the scalar expression `dense_f32_avx2` equals bit for bit.
fn dense(layer: &super::file::Layer, x: &[f32]) -> Vec<f32> {
    layer
        .weight
        .chunks_exact(layer.inputs)
        .zip(&layer.bias)
        .map(|(row, bias)| bias + row.iter().zip(x).map(|(w, v)| w * v).sum::<f32>())
        .collect()
}

/// `board`'s evaluation in pawns, from the side to move's view, from scratch.
pub fn evaluate(quantized: &Quantized, board: &Board) -> f32 {
    let us = board.side_to_move();
    let ours = sums(quantized, board, us);
    let theirs = sums(quantized, board, us.opposite());
    let set = if quantized.architecture.head.piece_counts { piece_count_set(board) } else { 0 };
    head(quantized, set, &products(quantized, &ours, &theirs))
}

/// What the vectorized evaluation writes on its way, reused: owned by the search thread.
pub struct Buffers {
    /// The head's inputs, `0..=127`, as `i16`.
    inputs: Vec<i16>,
    /// The same, packed to `u8` for the `i8` layer.
    packed: Vec<u8>,
    dots: Vec<i32>,
    values: Vec<f32>,
    /// The later layers' values, alternately read and written, each as wide as the widest layer.
    layers: [Vec<f32>; 2],
}

impl Buffers {
    pub fn new(quantized: &Quantized) -> Buffers {
        let inputs = quantized.architecture.head_inputs();
        let hidden = &quantized.architecture.head.hidden;
        let outputs = hidden.first().copied().unwrap_or(0);
        let widest = hidden.iter().copied().max().unwrap_or(0).max(1);
        Buffers {
            inputs: vec![0; inputs],
            packed: vec![0; inputs],
            dots: vec![0; outputs],
            values: vec![0.0; outputs],
            layers: [vec![0.0; widest], vec![0.0; widest]],
        }
    }
}

/// Whether `quantized`'s widths suit the kernels: lanes in blocks of 16 (a pairwise half too), the
/// head's inputs in blocks of 32 for the `u8` packing, a first hidden layer's outputs in eights.
/// Every network this project trains does; one that does not is evaluated by the scalar path.
pub fn vectorizable(quantized: &Quantized) -> bool {
    let architecture = &quantized.architecture;
    let lanes = match architecture.transform_output {
        TransformOutput::Screlu => architecture.embedding_dim,
        TransformOutput::Pairwise => architecture.embedding_dim / 2,
    };
    let first = architecture.head.hidden.first().copied().unwrap_or(8);
    lanes.is_multiple_of(16) && architecture.head_inputs().is_multiple_of(32) && first.is_multiple_of(8)
}

/// The evaluation in pawns from the side to move's sums, `ours`, and the other side's, `theirs`,
/// head set `set`: `products` then `head`, vectorized, the same integers and the same `f32`, bit for
/// bit. `vectorizable` must hold.
pub fn evaluate_sums(quantized: &Quantized, ours: &[i16], theirs: &[i16], set: usize, buffers: &mut Buffers) -> f32 {
    use crate::simd::{
        dense_f32_avx2, dot_i16_avx2, dots_i8_8, hidden_values_avx2, pack_u8_avx2, pairwise_activations_i16_avx2, screlu_activations_i16_avx2, Activation,
    };

    let shift = quantized.shift;
    let activation = Activation { one: (HALF_ONE << shift) as i16, rounding: ((1 << shift) >> 1) as i16, shift };
    let half = buffers.inputs.len() / 2;
    let (first_half, second_half) = buffers.inputs.split_at_mut(half);
    match quantized.architecture.transform_output {
        TransformOutput::Screlu => {
            screlu_activations_i16_avx2(first_half, ours, activation);
            screlu_activations_i16_avx2(second_half, theirs, activation);
        }
        TransformOutput::Pairwise => {
            pairwise_activations_i16_avx2(first_half, ours, activation);
            pairwise_activations_i16_avx2(second_half, theirs, activation);
        }
    }
    match &quantized.head[set] {
        Head::Output { weights, denominator, bias } => bias + dot_i16_avx2(weights, &buffers.inputs) as f32 / denominator,
        Head::Hidden { first, rest, transposed } => {
            pack_u8_avx2(&buffers.inputs, &mut buffers.packed);
            #[cfg(feature = "node-stats")]
            crate::node_stats::first_layer_inputs(&buffers.packed);
            let row_length = first.inputs;
            for block in 0..first.outputs / 8 {
                let rows = &first.weights[block * 8 * row_length..(block + 1) * 8 * row_length];
                buffers.dots[block * 8..(block + 1) * 8].copy_from_slice(&dots_i8_8(rows, &buffers.packed));
            }
            hidden_values_avx2(&buffers.dots, &first.denominators, &first.bias, &mut buffers.values);
            let (output, hidden) = rest.split_last().expect("a head has its output");
            let [first_buffer, second_buffer] = &mut buffers.layers;
            let (mut current, mut next) = (first_buffer, second_buffer);
            let mut width = buffers.values.len();
            current[..width].copy_from_slice(&buffers.values);
            for (layer, weights) in hidden.iter().zip(transposed) {
                dense_f32_avx2(weights, &layer.bias, &current[..width], &mut next[..layer.outputs]);
                for value in &mut next[..layer.outputs] {
                    *value = value.clamp(0.0, 1.0);
                }
                std::mem::swap(&mut current, &mut next);
                width = layer.outputs;
            }
            let output_weights = transposed.last().expect("a head has its output");
            dense_f32_avx2(output_weights, &output.bias, &current[..width], &mut next[..1]);
            next[0]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::legal::legal_moves;
    use crate::network::reference;
    use crate::network::testing::random;
    use crate::network::spec::{Architecture, Core, Head as SpecHead};

    const POSITIONS: [&str; 6] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
        "8/2k5/3p4/p2P1p2/P2P1P2/8/3K4/8 w - - 0 1",
        "8/8/4k3/8/2P5/8/4K3/8 b - - 0 1",
    ];

    /// The positions, and up to 40 random plies after each, a fixed seed.
    fn boards() -> Vec<Board> {
        let mut boards = Vec::new();
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        for fen in POSITIONS {
            let mut board = Board::from_fen(fen).unwrap().0;
            boards.push(board);
            for _ in 0..40 {
                let moves = legal_moves(&board, board.side_to_move());
                if moves.is_empty() {
                    break;
                }
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                board.make_move(moves[(seed >> 33) as usize % moves.len()]);
                boards.push(board);
            }
        }
        boards
    }

    fn variants() -> Vec<Architecture> {
        let architecture = |core, threats, embedding_dim, transform_output, hidden, piece_counts| Architecture {
            core,
            threats,
            embedding_dim,
            transform_output,
            head: SpecHead { hidden, piece_counts },
        };
        let halfk = |buckets| Core::halfk(buckets).unwrap();
        vec![
            architecture(Core::Psq, true, 64, TransformOutput::Screlu, Vec::new(), false),
            architecture(halfk(8), true, 64, TransformOutput::Screlu, vec![16, 32], false),
            architecture(halfk(8), true, 64, TransformOutput::Pairwise, vec![16, 32], true),
            architecture(halfk(10), false, 64, TransformOutput::Screlu, vec![16], true),
            architecture(halfk(32), true, 32, TransformOutput::Pairwise, vec![8], false),
            architecture(Core::Psq, false, 64, TransformOutput::Pairwise, Vec::new(), true),
        ]
    }

    /// The tolerance, in pawns, between the quantized evaluation and the reference, on these random
    /// networks: the largest measured over every variant was 0.019 (2026-12-03), then 0.035 once
    /// the threat rows became `i8` at a fixed 255 (2026-12-04: psq at shift 5, its threats 32 times
    /// coarser than at `255 << 5`, by design), so 0.06 keeps a margin of over half.
    const TOLERANCE: f32 = 0.06;

    #[test]
    fn the_quantized_evaluation_follows_the_reference() {
        let boards = boards();
        for (index, architecture) in variants().into_iter().enumerate() {
            let network = random(architecture, 1 + index as u64);
            let quantized = Quantized::from(&network).unwrap();
            let mut largest = 0.0f32;
            for board in &boards {
                let difference = (evaluate(&quantized, board) - reference::evaluate(&network, board)).abs();
                largest = largest.max(difference);
            }
            println!("{}: shift {}, largest difference {largest:.4} pawns", network.architecture.notation(), quantized.shift);
            assert!(largest <= TOLERANCE, "{}: {largest}", network.architecture.notation());
        }
    }

    #[test]
    fn the_vectorized_evaluation_equals_the_scalar_bit_for_bit() {
        let boards = boards();
        for (index, architecture) in variants().into_iter().enumerate() {
            let quantized = Quantized::from(&random(architecture, 1 + index as u64)).unwrap();
            assert!(vectorizable(&quantized), "{}", quantized.architecture.notation());
            let mut buffers = Buffers::new(&quantized);
            for board in &boards {
                let us = board.side_to_move();
                let (ours, theirs) = (sums(&quantized, board, us), sums(&quantized, board, us.opposite()));
                let set = if quantized.architecture.head.piece_counts { piece_count_set(board) } else { 0 };
                let scalar = head(&quantized, set, &products(&quantized, &ours, &theirs));
                let vectorized = evaluate_sums(&quantized, &ours, &theirs, set, &mut buffers);
                assert_eq!(scalar.to_bits(), vectorized.to_bits(), "{}: {scalar} against {vectorized}", quantized.architecture.notation());
            }
        }
    }

    #[test]
    fn a_lane_beyond_i16_at_every_shift_and_a_threat_weight_beyond_i8_are_refused() {
        let mut network = random(variants()[0].clone(), 9);
        network.bias[3] = 200.0;
        assert!(Quantized::from(&network).unwrap_err().contains("lane's pieces can reach"));
        let width = variants()[0].embedding_dim;
        let threat = variants()[0].rows().threat_row() * width;
        // 127.6 / 255 rounds to 128, one past i8; 127.4 / 255 rounds to 127 and loads.
        for (weight, refused) in [(127.4 / 255.0, false), (-127.4 / 255.0, false), (127.6 / 255.0, true), (-200.0, true)] {
            let mut network = random(variants()[0].clone(), 9);
            network.table[threat + width + 2] = weight;
            match Quantized::from(&network) {
                Ok(quantized) => {
                    assert!(!refused, "{weight} loaded");
                    assert_eq!(quantized.threat_table[width + 2], if weight > 0.0 { 127 } else { -127 });
                }
                Err(message) => {
                    assert!(refused, "{weight}: {message}");
                    assert!(message.contains(&format!("threat row {}, lane 2", variants()[0].rows().threat_row() + 1)), "{message}");
                }
            }
        }
    }

    #[test]
    fn threat_rows_are_i8_at_half_one_and_read_shifted_at_every_shift() {
        // Pieces near 1/37 each: shift 6 (`the_shift_is_the_largest_that_fits`), so a threat weight
        // of 100/255 is 100 in the table and reads 100 << 6, its value at the transform's scale.
        let mut network = random(variants()[0].clone(), 5);
        let width = network.architecture.embedding_dim;
        let first = network.architecture.rows().threat_row();
        network.bias.iter_mut().for_each(|bias| *bias = 0.0);
        network.table.iter_mut().enumerate().for_each(|(index, weight)| *weight = if index % width == 0 { 0.027 } else { 0.0 });
        network.table[first * width + 1] = 100.0 / 255.0;
        let quantized = Quantized::from(&network).unwrap();
        assert!(quantized.shift > 0, "a shift to read through");
        assert_eq!(quantized.table.len(), first * width);
        assert_eq!(quantized.threat_table[1], 100);
        assert_eq!(quantized.row(first).nth(1), Some(100 << quantized.shift));
        assert_eq!(quantized.row(0).next(), Some((0.027 * (HALF_ONE << quantized.shift) as f32).round() as i16));
    }

    #[test]
    fn the_shift_is_the_largest_that_fits() {
        // Pieces near 1/37 each and no bias: a lane reaches about 1, so 255 << 7 overflows and the
        // shift is 6 at most; weights of ±0.027 fit at 7, the lanes decide.
        let mut network = random(variants()[0].clone(), 5);
        let width = network.architecture.embedding_dim;
        network.bias.iter_mut().for_each(|bias| *bias = 0.0);
        network.table.iter_mut().enumerate().for_each(|(index, weight)| *weight = if index % width == 0 { 0.027 } else { 0.0 });
        let quantized = Quantized::from(&network).unwrap();
        let worst = 0.027 * 37.0;
        let fits = |shift: u32| (HALF_ONE << shift) as f32 * worst + 19.0 <= i16::MAX as f32;
        assert!(fits(quantized.shift) && (quantized.shift == 7 || !fits(quantized.shift + 1)), "shift {}", quantized.shift);
    }

    #[test]
    fn wrapping_sums_are_exact_when_the_total_fits() {
        let values: [i16; 4] = [30_000, 10_000, -25_000, 3_000];
        let wrapped = values.iter().fold(0i16, |sum, &value| sum.wrapping_add(value));
        assert_eq!(i32::from(wrapped), values.iter().map(|&value| i32::from(value)).sum::<i32>());
    }

    #[test]
    fn activations_and_products_span_their_ranges() {
        for shift in 0..=7 {
            assert_eq!(activation(i16::MIN, shift), 0);
            assert_eq!(activation((HALF_ONE << shift).min(i16::MAX as i32) as i16, shift), 255);
        }
        assert_eq!(product(255, 255), 127);
        assert_eq!(product(0, 255), 0);
    }
}
