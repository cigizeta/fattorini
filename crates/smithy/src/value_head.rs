//! The transformer's value head MLP: some number of hidden layers reading its `[CLS]` embedding,
//! ending in a single raw output (see `forward`'s own doc comment for why it is not
//! sigmoid-squashed). The NNUE network's head is its own (`network_model.rs`), every layer a set per
//! piece count.

use tch::nn;
use tch::Tensor;

/// The nonlinearity after each hidden layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Relu,
}

impl Activation {
    pub fn apply(&self, input: &Tensor) -> Tensor {
        match self {
            Activation::Relu => input.relu(),
        }
    }
}

pub struct ValueHead {
    hidden_layers: Vec<nn::Linear>,
    output: nn::Linear,
    activation: Activation,
}

impl ValueHead {
    /// `hidden_dims` is one width per hidden layer, in order -- its own length is this value
    /// head's depth, so there is no separate `depth` field to keep in sync with it (an earlier
    /// version had both, and required every hidden layer to share one width; the list form allows
    /// layers of different widths and removes the redundancy). Empty is allowed: the output layer
    /// then reads `embedding_dim` directly. The tests'; the transformer gives its own `config`.
    #[cfg(test)]
    pub fn new(vs: &nn::Path, embedding_dim: i64, hidden_dims: &[i64], activation: Activation) -> ValueHead {
        Self::with_config(vs, embedding_dim, hidden_dims, activation, Default::default)
    }

    /// `new` with every layer built from `config`: the transformer's, every weight from a normal of
    /// a small spread and every bias 0, where the NNUEs keep libtorch's defaults.
    pub fn with_config(
        vs: &nn::Path, embedding_dim: i64, hidden_dims: &[i64], activation: Activation, config: impl Fn() -> nn::LinearConfig,
    ) -> ValueHead {
        let mut hidden_layers = Vec::with_capacity(hidden_dims.len());
        let mut input_dim = embedding_dim;
        for (i, &hidden_dim) in hidden_dims.iter().enumerate() {
            hidden_layers.push(nn::linear(vs / format!("hidden{i}"), input_dim, hidden_dim, config()));
            input_dim = hidden_dim;
        }
        let output = nn::linear(vs / "output", input_dim, 1, config());
        ValueHead { hidden_layers, output, activation }
    }

    /// `input`: `[batch, embedding_dim]` -- the caller's own accumulator or `[CLS]` row, already
    /// sliced/concatenated out. Returns `[batch, 1]`: a raw, unbounded real value, never squashed
    /// through a sigmoid or any other bounding function anywhere in this network: the evaluation in
    /// pawns, trained with the binary cross entropy of `sigma(pawns / S)` (`network_model::bce_loss`),
    /// which keeps the label a score rather than converting it to pawns, where the outcome blend would
    /// make it a heavy-tailed regression target.
    pub fn forward(&self, input: &Tensor) -> Tensor {
        let mut hidden = input.shallow_clone();
        for layer in &self.hidden_layers {
            hidden = self.activation.apply(&hidden.apply(layer));
        }
        hidden.apply(&self.output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_produces_one_raw_unbounded_value_per_row() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let value_head = ValueHead::new(&vs.root(), 16, &[8, 8], Activation::Relu);

        let input = Tensor::randn([3, 16], (tch::Kind::Float, tch::Device::Cpu));
        let output = value_head.forward(&input);

        assert_eq!(output.size(), [3, 1]);
        let values: Vec<f32> = output.reshape([3]).try_into().unwrap();
        for value in values {
            assert!(value.is_finite(), "expected a finite unbounded value, got {value}");
        }
    }

    #[test]
    fn works_with_a_single_hidden_layer_not_just_deeper() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let value_head = ValueHead::new(&vs.root(), 16, &[8], Activation::Relu);

        let input = Tensor::randn([2, 16], (tch::Kind::Float, tch::Device::Cpu));
        let output = value_head.forward(&input);

        assert_eq!(output.size(), [2, 1]);
    }

    #[test]
    fn works_with_hidden_layers_of_different_widths() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let value_head = ValueHead::new(&vs.root(), 16, &[12, 6, 3], Activation::Relu);

        let input = Tensor::randn([2, 16], (tch::Kind::Float, tch::Device::Cpu));
        let output = value_head.forward(&input);

        assert_eq!(output.size(), [2, 1]);
    }

    #[test]
    fn works_with_no_hidden_layer() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let value_head = ValueHead::new(&vs.root(), 16, &[], Activation::Relu);

        let input = Tensor::randn([2, 16], (tch::Kind::Float, tch::Device::Cpu));
        let output = value_head.forward(&input);

        assert_eq!(output.size(), [2, 1]);
    }
}
