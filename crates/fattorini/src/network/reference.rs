//! The simplified network's evaluation, plainly: `f32`, no incremental update, no SIMD, no
//! quantization. Slow and exact, it is the oracle: the trainer's forward pass is tested against it
//! through a written file, and so is the engine's evaluation, so the two agree by way of it.

use crate::board::Board;

use super::file::{Layer, Network};
use super::rows::{piece_count_set, push_engine_rows};
use super::spec::TransformOutput;

/// `board`'s evaluation by `network`, in pawns, from the side to move's view.
pub fn evaluate(network: &Network, board: &Board) -> f32 {
    let architecture = &network.architecture;
    // Transform: each side's rows summed onto the bias, clipped to [0, 1]; then its output.
    let side = |perspective| {
        let mut rows = Vec::new();
        push_engine_rows(architecture, board, perspective, &mut rows);
        let mut sums = network.bias.clone();
        for row in rows {
            for (sum, weight) in sums.iter_mut().zip(network.row(row as usize)) {
                *sum += weight;
            }
        }
        let clipped: Vec<f32> = sums.iter().map(|sum| sum.clamp(0.0, 1.0)).collect();
        match architecture.transform_output {
            TransformOutput::Screlu => clipped.iter().map(|value| value * value).collect::<Vec<f32>>(),
            TransformOutput::Pairwise => {
                let (first, second) = clipped.split_at(clipped.len() / 2);
                first.iter().zip(second).map(|(a, b)| a * b).collect()
            }
        }
    };
    let us = board.side_to_move();
    let mut x = side(us);
    x.extend(side(us.opposite()));

    // Head: the position's set, each hidden layer clipped to [0, 1], then the output.
    let set = if architecture.head.piece_counts { piece_count_set(board) } else { 0 };
    let layers = &network.head[set];
    let (output, hidden) = layers.split_last().expect("a head has its output");
    for layer in hidden {
        x = dense(layer, &x).into_iter().map(|value| value.clamp(0.0, 1.0)).collect();
    }
    dense(output, &x)[0]
}

/// `layer` applied to `x`: each output its weights' dot product with `x`, plus its bias.
fn dense(layer: &Layer, x: &[f32]) -> Vec<f32> {
    assert_eq!(x.len(), layer.inputs, "a layer's input width");
    layer
        .weight
        .chunks_exact(layer.inputs)
        .zip(&layer.bias)
        .map(|(weights, bias)| bias + weights.iter().zip(x).map(|(w, v)| w * v).sum::<f32>())
        .collect()
}
