//! A `.nnue` file of the simplified engine: the header (`header`), then the weights as little-endian
//! `f32`, in the order the architecture fixes:
//!
//! 1. the transform's bias, `[embedding_dim]`;
//! 2. the transform, `[engine rows][embedding_dim]`, a row after another (training's factors already
//!    folded in: the file holds the engine's rows alone);
//! 3. for each head set (`Architecture::head_sets`), each hidden layer then the output: its weight
//!    `[out][in]`, then its bias `[out]`.
//!
//! Floats, as the trainer leaves them: the engine quantizes when it loads.

use super::header;
use super::spec::Architecture;

/// One dense layer: `outputs` rows of `inputs` weights, then `outputs` biases.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub inputs: usize,
    pub outputs: usize,
    /// `[outputs][inputs]`, row-major.
    pub weight: Vec<f32>,
    /// `[outputs]`.
    pub bias: Vec<f32>,
}

/// A network's weights, as a file holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub architecture: Architecture,
    /// The transform's bias, `[embedding_dim]`.
    pub bias: Vec<f32>,
    /// The transform, `[engine rows][embedding_dim]`, row-major.
    pub table: Vec<f32>,
    /// For each head set, its hidden layers then its output.
    pub head: Vec<Vec<Layer>>,
}

impl Network {
    /// The shape of every layer of one head set: `(inputs, outputs)`, the hidden layers then the
    /// output.
    pub fn layer_shapes(architecture: &Architecture) -> Vec<(usize, usize)> {
        let mut inputs = architecture.head_inputs();
        let mut shapes = Vec::new();
        for &width in architecture.head.hidden.iter().chain(&[1]) {
            shapes.push((inputs, width));
            inputs = width;
        }
        shapes
    }

    /// The `embedding_dim` weights of engine row `row`.
    pub fn row(&self, row: usize) -> &[f32] {
        let width = self.architecture.embedding_dim;
        &self.table[row * width..(row + 1) * width]
    }

    /// Whether every block has the length the architecture implies: what `write` requires and `read`
    /// guarantees.
    fn check(&self) -> Result<(), String> {
        let architecture = &self.architecture;
        let width = architecture.embedding_dim;
        let expect = |what: &str, got: usize, want: usize| {
            if got == want { Ok(()) } else { Err(format!("{what} holds {got} values, the architecture's {want}")) }
        };
        expect("the transform's bias", self.bias.len(), width)?;
        expect("the transform", self.table.len(), architecture.rows().engine_rows() * width)?;
        expect("the head's sets", self.head.len(), architecture.head_sets())?;
        let shapes = Network::layer_shapes(architecture);
        for (set, layers) in self.head.iter().enumerate() {
            expect(&format!("head set {set}'s layers"), layers.len(), shapes.len())?;
            for (index, (layer, &(inputs, outputs))) in layers.iter().zip(&shapes).enumerate() {
                if (layer.inputs, layer.outputs) != (inputs, outputs) {
                    return Err(format!("head set {set} layer {index} is {}x{}, the architecture's {inputs}x{outputs}", layer.inputs, layer.outputs));
                }
                expect(&format!("head set {set} layer {index}'s weight"), layer.weight.len(), inputs * outputs)?;
                expect(&format!("head set {set} layer {index}'s bias"), layer.bias.len(), outputs)?;
            }
        }
        Ok(())
    }
}

/// `network` as the bytes of a `.nnue` file. Panics if its blocks are not the architecture's
/// lengths: a writer's bug, never a file's.
pub fn write(network: &Network) -> Vec<u8> {
    network.check().unwrap_or_else(|error| panic!("{error}"));
    let mut bytes = header::write(&network.architecture);
    let mut floats = |values: &[f32]| values.iter().for_each(|value| bytes.extend_from_slice(&value.to_le_bytes()));
    floats(&network.bias);
    floats(&network.table);
    for layers in &network.head {
        for layer in layers {
            floats(&layer.weight);
            floats(&layer.bias);
        }
    }
    bytes
}

/// The network a file's `bytes` hold. An error naming what is wrong, never a panic: a file is
/// whatever the caller named. The bytes must end where the weights do.
pub fn read(bytes: &[u8]) -> Result<Network, String> {
    let (architecture, mut at) = header::read(bytes)?;
    let mut floats = |what: &str, count: usize| -> Result<Vec<f32>, String> {
        let end = at + 4 * count;
        let block = bytes.get(at..end).ok_or_else(|| format!("the file ends inside {what}"))?;
        at = end;
        Ok(block.as_chunks::<4>().0.iter().map(|&chunk| f32::from_le_bytes(chunk)).collect())
    };
    let width = architecture.embedding_dim;
    let bias = floats("the transform's bias", width)?;
    let table = floats("the transform", architecture.rows().engine_rows() * width)?;
    let shapes = Network::layer_shapes(&architecture);
    let mut head = Vec::new();
    for set in 0..architecture.head_sets() {
        let mut layers = Vec::new();
        for (index, &(inputs, outputs)) in shapes.iter().enumerate() {
            let weight = floats(&format!("head set {set} layer {index}'s weight"), inputs * outputs)?;
            let bias = floats(&format!("head set {set} layer {index}'s bias"), outputs)?;
            layers.push(Layer { inputs, outputs, weight, bias });
        }
        head.push(layers);
    }
    if at != bytes.len() {
        return Err(format!("{} bytes after the weights: not a file of this architecture", bytes.len() - at));
    }
    Ok(Network { architecture, bias, table, head })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::spec::{Core, Head, TransformOutput};

    /// A network of `architecture` whose every value is distinct, so a block read in the wrong place
    /// cannot pass.
    fn numbered(architecture: Architecture) -> Network {
        let mut next = 0.0f32;
        let mut values = |count: usize| {
            (0..count)
                .map(|_| {
                    next += 1.0;
                    next
                })
                .collect::<Vec<f32>>()
        };
        let width = architecture.embedding_dim;
        let bias = values(width);
        let table = values(architecture.rows().engine_rows() * width);
        let head = (0..architecture.head_sets())
            .map(|_| {
                Network::layer_shapes(&architecture)
                    .into_iter()
                    .map(|(inputs, outputs)| Layer { inputs, outputs, weight: values(inputs * outputs), bias: values(outputs) })
                    .collect()
            })
            .collect();
        Network { architecture, bias, table, head }
    }

    fn variants() -> Vec<Architecture> {
        let architecture = |core, threats, transform_output, hidden, piece_counts| Architecture {
            core,
            threats,
            embedding_dim: 4,
            transform_output,
            head: Head { hidden, piece_counts },
        };
        vec![
            architecture(Core::Psq, true, TransformOutput::Screlu, Vec::new(), false),
            architecture(Core::halfk(8).unwrap(), true, TransformOutput::Screlu, vec![3, 2], false),
            architecture(Core::halfk(10).unwrap(), false, TransformOutput::Pairwise, vec![3], true),
        ]
    }

    #[test]
    fn every_network_reads_back_as_written() {
        for architecture in variants() {
            let network = numbered(architecture);
            assert_eq!(read(&write(&network)), Ok(network.clone()), "{}", network.architecture.notation());
        }
    }

    #[test]
    fn a_short_or_long_file_is_refused() {
        let bytes = write(&numbered(variants()[2].clone()));
        let error = read(&bytes[..bytes.len() - 1]).unwrap_err();
        assert!(error.contains("ends inside head set 7"), "{error}");
        let mut long = bytes.clone();
        long.push(0);
        assert!(read(&long).unwrap_err().contains("1 bytes after the weights"));
    }

    #[test]
    #[should_panic(expected = "the transform holds")]
    fn writing_a_network_of_the_wrong_shape_panics() {
        let mut network = numbered(variants()[0].clone());
        network.table.pop();
        write(&network);
    }
}
