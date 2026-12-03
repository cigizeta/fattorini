//! What the network's tests share: a random network of realistic magnitudes.

use super::file::{Layer, Network};
use super::spec::Architecture;

/// A random network of `architecture`, drawn from `seed`: transform within ±0.05 (threat rows
/// ±0.02), its bias 0 to 0.3 so that lanes are often active, head weights within ±0.5, its biases
/// within ±0.1. Every weight drawn, so a wrong row or a wrong set shows.
pub fn random(architecture: Architecture, seed: u64) -> Network {
    let mut state = seed;
    let mut uniform = |low: f32, high: f32| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((state >> 40) as f32 / (1u64 << 24) as f32)
    };
    let width = architecture.embedding_dim;
    let rows = architecture.rows();
    let bias = (0..width).map(|_| uniform(0.0, 0.3)).collect();
    let table = (0..rows.engine_rows() * width)
        .map(|index| if index / width >= rows.threat_row() { uniform(-0.02, 0.02) } else { uniform(-0.05, 0.05) })
        .collect();
    let head = (0..architecture.head_sets())
        .map(|_| {
            Network::layer_shapes(&architecture)
                .into_iter()
                .map(|(inputs, outputs)| Layer {
                    inputs,
                    outputs,
                    weight: (0..inputs * outputs).map(|_| uniform(-0.5, 0.5)).collect(),
                    bias: (0..outputs).map(|_| uniform(-0.1, 0.1)).collect(),
                })
                .collect()
        })
        .collect();
    Network { architecture, bias, table, head }
}
