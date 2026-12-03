//! What tests share, this crate's and the arena's and the smithy's: a random network of realistic
//! magnitudes, and one written as a file.

/// A small random network of every key's commonest value (psq, typed threats, 32 wide, screlu, no
/// hidden layer), written to `path`: a file for a test that needs one to load, whatever its values.
pub fn write_sample(path: &str) -> Result<(), String> {
    let architecture = Architecture {
        core: super::spec::Core::Psq,
        threats: true,
        embedding_dim: 32,
        transform_output: super::spec::TransformOutput::Screlu,
        head: super::spec::Head { hidden: Vec::new(), piece_counts: false },
    };
    std::fs::write(path, super::file::write(&random(architecture, 1))).map_err(|error| format!("{path}: {error}"))
}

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
