//! The NNUE network training steps (`training.rs`), and the parameters a checkpoint is loaded into
//! and exported from. Some of it, as the dense transform, is the tests' reference alone.
#![cfg_attr(not(test), allow(dead_code))]

use tch::nn;
use tch::Tensor;

use super::batch::{DenseBatch, DenseBatchPsq};
use super::feature_set::FeatureSet;
use super::net_config::Architecture;
use fattorini::features::{full_threats, halfk, psq, psq_threats};
use fattorini::labels::S_PAWNS;
use fattorini::stack_buckets::TAPER_SETS;
pub use super::stack_head::HeadShape;
use super::stack_head::{
    bucketed_forward, bucketed_linear, dual_input, hidden_output_input, kings_stage_input, taper, StackHead, COUNT_COLUMN,
    TAPER_PHASE_COLUMN,
};
use fattorini::stack_buckets::COUNT_BUCKETS;
use super::value_head::{Activation, ValueHead};

/// `labels::LOGISTIC`'s score on a tensor of evaluations in pawns, `tanh(y / (2 S))`, in `[-1, 1]`:
/// the networks' unit, the prediction every network's output stands for.
pub fn score(pawns: &Tensor) -> Tensor {
    (pawns / (2.0 * S_PAWNS)).tanh()
}

/// The loss every network trains on, from its evaluation in pawns and the label `t` in `[-1, 1]`:
/// the binary cross entropy of `sigma(y / S)` against the expected score `(t + 1) / 2`, computed from
/// the logit `y / S` for numerical stability. Its gradient on the pawns is `(sigma(y / S) - (t + 1) / 2)
/// / S`: bounded, never zero while the prediction is wrong, so every position keeps a gradient, and a
/// decisive label (`t = ±1`) pushes the output ever more weakly as it grows, never to a finite optimum.
/// S is the attempt's unit in pawns, `s_pawns` (`labels::S_PAWNS`, Elo's, unless its config says
/// `unit: lc0`). Both tracks train on it, NNUE and transformer.
pub fn bce_loss(pawns: &Tensor, label: &Tensor, s_pawns: f64) -> Tensor {
    (pawns / s_pawns).binary_cross_entropy_with_logits(&((label + 1.0) / 2.0), None::<Tensor>, None::<Tensor>, tch::Reduction::Mean)
}

/// The bound on a psq network's first hidden layer weights: what an `i8` holds at a fixed scale of
/// 64, Stockfish's (and nnue-pytorch's) choice, so that the engine can read that layer as `i8`
/// and multiply it with `maddubs`. Kept in training (`Network::weight_bounds`) rather than imposed
/// at export, so the network learns within it. Betty's generation 1, trained without it, already
/// fit: its largest weight was 1.943 (2026-10-07).
pub const FIRST_HIDDEN_WEIGHT_BOUND: f64 = 127.0 / 64.0;

/// The name `VarStore` files a psq network's first hidden layer weights under.
pub const FIRST_HIDDEN_WEIGHT: &str = "value_head.hidden0.weight";

/// The bound every NNUE network's transform, weights and bias, is kept within in training, so that
/// the engine's quantization (`QuantizedPsqNetwork::quantize`) can never refuse it (the developer,
/// 2026-11-16: safety by construction). The engine refuses when a lane's bias plus its 37 largest
/// rows within one group exceeds `32,767 / 255`, about 128.5, at the strictest scale. halfk is the
/// worst case: an exported row is its trained row plus its factor row, so a lane reaches at most
/// `B + 37 * 2B = 75B`, which fits for `B` up to about 1.71. Trained weights stay far below it, so
/// the bound guarantees without regularising.
pub const TRANSFORM_BOUND: f64 = 1.5;

/// The name `VarStore` files every NNUE network's transform weights under: `[rows, embedding]`, a
/// row a feature, as `embedding_bag` reads it and the engine stores it.
pub const TRANSFORM_TABLE: &str = "transform.table";

/// The name of the transform's bias, `[embedding]`.
pub const TRANSFORM_BIAS: &str = "transform.bias";

/// The name the transform's weights had before they became a table (2026-12-01): an `nn::Linear`'s
/// weight, `[embedding, rows]`, its transpose. Every checkpoint and optimizer file written before
/// holds it; `upgrade_transform` reads them.
pub const OLD_TRANSFORM_WEIGHT: &str = "transform.weight";

/// The names `VarStore` files every NNUE network's transform under, and their bound.
pub const TRANSFORM_BOUNDS: [(&str, f64); 2] = [(TRANSFORM_TABLE, TRANSFORM_BOUND), (TRANSFORM_BIAS, TRANSFORM_BOUND)];

/// `tensors`, a loaded checkpoint's or optimizer file's named tensors, with the transform in today's
/// layout: a weight under its old name (`OLD_TRANSFORM_WEIGHT`, `prefix` before it: `""` for a
/// checkpoint, `"m."` and `"v."` for an optimizer file's moments) becomes the table, transposed. A
/// file holding both names is refused: it is no file either layout wrote. Files are never rewritten:
/// old ones are read through this every time, and the next save writes the new layout.
pub fn upgrade_transform(tensors: Vec<(String, Tensor)>, prefixes: &[&str], path: &str) -> Result<Vec<(String, Tensor)>, String> {
    for prefix in prefixes {
        let (old, new) = (format!("{prefix}{OLD_TRANSFORM_WEIGHT}"), format!("{prefix}{TRANSFORM_TABLE}"));
        if tensors.iter().any(|(name, _)| *name == old) && tensors.iter().any(|(name, _)| *name == new) {
            return Err(format!("{path} holds both {old} and {new}: neither layout writes both"));
        }
    }
    Ok(tensors
        .into_iter()
        .map(|(name, tensor)| match prefixes.iter().find(|prefix| name == format!("{prefix}{OLD_TRANSFORM_WEIGHT}")) {
            Some(prefix) => (format!("{prefix}{TRANSFORM_TABLE}"), tensor.tr().contiguous()),
            None => (name, tensor),
        })
        .collect())
}

/// Loads the checkpoint at `path` into `vs`, as `VarStore::load` does (every variable of `vs` copied
/// from its name, a missing or misshapen one an error), the transform upgraded from the old layout
/// first (`upgrade_transform`). Every NNUE checkpoint is loaded through it.
pub fn load_store(vs: &mut nn::VarStore, path: &str) -> Result<(), String> {
    let tensors = Tensor::load_multi(path).map_err(|error| format!("failed to load {path}: {error}"))?;
    let tensors: std::collections::HashMap<String, Tensor> = upgrade_transform(tensors, &[""], path)?.into_iter().collect();
    tch::no_grad(|| {
        for (name, mut variable) in vs.variables() {
            let loaded = tensors.get(&name).ok_or_else(|| format!("{path} has no {name}"))?;
            if loaded.size() != variable.size() {
                return Err(format!("{path}: {name} is {:?}, the network's {:?}", loaded.size(), variable.size()));
            }
            variable.copy_(loaded);
        }
        Ok(())
    })
}

/// Fattorini's own eval network, one variant per feature set (there is no bypass, no
/// piece-square-table term, and no MoE mixture any more).
pub enum Network {
    Psq(NetworkPsq),
    /// psq's shape over `psq_threats::ROWS` rows: the threat rows go through the same transform
    /// as the piece-square ones, added before the activation, so one neuron can see a threat and
    /// the pieces on its squares together.
    PsqThreats(NetworkPsq),
    /// psq_threats_screlu's shape over its layout's `training_rows`: halfk's, then the factor's
    /// (`with_options` sets their starting weights), and the state and defence rows when its feature
    /// set has them. The feature set it was built with, kept: which rows a network reads is declared
    /// once, at construction, never worked out again from its head or its width.
    HalfKav2Hm(NetworkPsq, FeatureSet),
}

impl Network {
    /// `embedding_dim`/`value_head_hidden_dims` come from `net.yaml`'s `architecture.embedding_dim`/
    /// `architecture.value_head.hidden_dim` -- the one shape both NNUE and the transformer read the
    /// same way (`net_config::Architecture`'s own doc comment). Every other width (the feature
    /// transformer's own input width) stays fixed by the feature set itself, in code, not
    /// configurable.
    #[cfg(test)]
    pub fn new(vs: &nn::Path, feature_set: FeatureSet, embedding_dim: i64, value_head_hidden_dims: &[i64]) -> Network {
        Network::with_pairwise(vs, feature_set, false, embedding_dim, value_head_hidden_dims)
    }

    /// `new`, with each perspective's clipped transform split in two halves multiplied element-wise
    /// when `pairwise` (`NetworkPsq::pawns`). Psq and psq_threats only.
    #[cfg(test)]
    pub fn with_pairwise(
        vs: &nn::Path, feature_set: FeatureSet, pairwise: bool, embedding_dim: i64, value_head_hidden_dims: &[i64],
    ) -> Network {
        Network::with_head(vs, feature_set, pairwise, HeadShape::Plain, embedding_dim, value_head_hidden_dims)
    }

    /// `with_pairwise`, its head `head`: plain, bucketed by our king, their king and the material
    /// (`HeadShape::Stack`, `stack_head::StackHead`, two hidden layers), or a single output bucketed
    /// by the material (`HeadShape::Material`, no hidden layer). A bucketed head is pairwise, psq or
    /// psq_threats; a material one psq_threats.
    #[cfg(test)]
    pub fn with_head(
        vs: &nn::Path, feature_set: FeatureSet, pairwise: bool, head: HeadShape, embedding_dim: i64, value_head_hidden_dims: &[i64],
    ) -> Network {
        Network::with_options(vs, feature_set, pairwise, false, head, embedding_dim, value_head_hidden_dims)
    }

    /// `with_head`, each perspective's clipped transform squared lane by lane when `screlu`
    /// (`NetworkPsq::pawns`): psq_threats only, unpaired, its head plain or material sets reading the
    /// squares with no hidden layer, or the kings' two sides, one hidden width.
    pub fn with_options(
        vs: &nn::Path, feature_set: FeatureSet, pairwise: bool, screlu: bool, head: HeadShape, embedding_dim: i64,
        value_head_hidden_dims: &[i64],
    ) -> Network {
        let halfk = feature_set.halfk();
        let dual = matches!(head, HeadShape::Dual | HeadShape::DualCount);
        let counted = matches!(head, HeadShape::DualCount | HeadShape::HiddenCount);
        let defence = matches!(feature_set, FeatureSet::HalfKav2HmDefence(_));
        let full = matches!(feature_set, FeatureSet::HalfKav2HmFull(_));
        assert!(
            feature_set.has_state() == (halfk && (pairwise || dual || counted || defence || full)),
            "halfk's castling and en passant rows are a halfk pairwise, dual, counted, defence or typed threats \
             network's, and it has them: the engine reads them from those alone (`PsqNetwork::halfk_state`), never \
             from tags 20 and 21"
        );
        assert!(
            !(defence || full) || (screlu && !pairwise && head == HeadShape::Plain && value_head_hidden_dims.len() == 2),
            "the defence and typed threat rows are halfk_threats_screlu_hidden_defence's and \
             halfk_full_threats_screlu_hidden's alone: screlu, two hidden layers, a plain head"
        );
        assert!(
            !full || feature_set.layout() == Some(halfk::Layout::Eight),
            "typed threats are built for 8 king buckets only"
        );
        let halfk_activation = match value_head_hidden_dims.len() {
            0 => screlu && !pairwise,
            2 => screlu != pairwise,
            _ => false,
        };
        assert!(
            !halfk
                || (halfk_activation
                    && (head == HeadShape::Plain
                    || head == HeadShape::Dual
                    || (head == HeadShape::DualCount && pairwise)
                    || (head == HeadShape::HiddenCount && screlu))),
            "a halfk network is halfk_threats_screlu, halfk_threats_screlu_hidden, halfk_threats_pairwise_hidden, \
             a dual one, halfk_threats_pairwise_dual_count or halfk_threats_screlu_hidden_count: a plain head, screlu \
             with no hidden layer or two, or pairwise with two, plain or dual; a dual head with two, screlu or pairwise; \
             counted heads with two, dual for pairwise, plain for screlu"
        );
        assert!(
            head != HeadShape::HiddenCount || (halfk && screlu && value_head_hidden_dims.len() == 2),
            "a hidden count head is halfk_threats_screlu_hidden_count's, screlu with two hidden layers"
        );
        assert!(
            !dual || (halfk && value_head_hidden_dims.len() == 2 && value_head_hidden_dims[0] >= 2),
            "a dual head is halfk_threats_pairwise_dual's, _dual_count's or halfk_threats_screlu_dual's, two hidden \
             layers, the first at least 2 wide"
        );
        assert!(
            !screlu
                || ((feature_set == FeatureSet::PsqThreats || halfk)
                    && !pairwise
                    && head != HeadShape::Stack
                    && (value_head_hidden_dims.is_empty() || halfk || matches!(head, HeadShape::Kings | HeadShape::Hidden))),
            "a screlu network is psq_threats or halfk with no hidden layer outside halfk's plain head, the kings' stages or the hidden head, not pairwise or a stack"
        );
        assert!(
            head != HeadShape::Hidden || (value_head_hidden_dims.len() == 1 && feature_set == FeatureSet::PsqThreats && (screlu || pairwise)),
            "a hidden-beside head is psq_threats screlu's or pairwise's, with one hidden layer"
        );
        assert!(
            !pairwise || matches!(feature_set, FeatureSet::Psq | FeatureSet::PsqThreats) || halfk,
            "pairwise products exist for psq, psq_threats and halfk only, not {feature_set:?}"
        );
        // A screlu material, phase, count, kings or dual head reads the squares instead.
        assert!(
            !head.bucketed()
                || pairwise
                || (screlu
                    && (head.output_only() || matches!(head, HeadShape::Kings | HeadShape::Hidden | HeadShape::Dual | HeadShape::HiddenCount))),
            "a bucketed head reads pairwise products, or squares for screlu's output-only, kings, hidden, dual and hidden count heads"
        );
        assert!(!head.screlu_only() || screlu, "a {head:?} head is screlu's output");
        assert!(
            !head.output_only() || (feature_set == FeatureSet::PsqThreats && value_head_hidden_dims.is_empty()),
            "a material or phase head is psq_threats pairwise's or screlu's output, with no hidden layer"
        );
        match feature_set {
            FeatureSet::Psq => {
                Network::Psq(NetworkPsq::with_rows(vs, psq::ROWS, pairwise, false, head, embedding_dim, value_head_hidden_dims))
            }
            FeatureSet::PsqThreats => Network::PsqThreats(NetworkPsq::with_rows(
                vs, psq_threats::ROWS, pairwise, screlu, head, embedding_dim, value_head_hidden_dims,
            )),
            FeatureSet::HalfKav2Hm(layout)
            | FeatureSet::HalfKav2HmState(layout)
            | FeatureSet::HalfKav2HmDefence(layout)
            | FeatureSet::HalfKav2HmFull(layout) => {
                let rows = feature_set.training_rows();
                let network = NetworkPsq::with_rows(vs, rows, pairwise, screlu, head, embedding_dim, value_head_hidden_dims);
                network.start_factorised(layout, rows, full);
                Network::HalfKav2Hm(network, feature_set)
            }
        }
    }

    /// The feature set its batches are built under: for halfk, the one it was built with
    /// (`with_options` checks it against the head).
    pub fn feature_set(&self) -> FeatureSet {
        match self {
            Network::Psq(_) => FeatureSet::Psq,
            Network::PsqThreats(_) => FeatureSet::PsqThreats,
            Network::HalfKav2Hm(_, feature_set) => *feature_set,
        }
    }

    /// `new` for a network described by `architecture`.
    pub fn of(vs: &nn::Path, feature_set: FeatureSet, architecture: &Architecture) -> Network {
        Network::with_options(
            vs, feature_set, architecture.pairwise(), architecture.screlu(), architecture.head_shape(), architecture.embedding_dim(),
            architecture.value_head_hidden_dim(),
        )
    }

    /// This network trained in the unit `s_pawns` (`NetConfig::s_pawns`), not Elo's.
    pub fn with_s(mut self, s_pawns: f64) -> Network {
        self.psq_mut().s_pawns = s_pawns;
        self
    }

    fn psq(&self) -> &NetworkPsq {
        match self {
            Network::Psq(network) | Network::PsqThreats(network) | Network::HalfKav2Hm(network, _) => network,
        }
    }

    fn psq_mut(&mut self) -> &mut NetworkPsq {
        match self {
            Network::Psq(network) | Network::PsqThreats(network) | Network::HalfKav2Hm(network, _) => network,
        }
    }

    /// The parameters training keeps within a bound (`AdamW::bound`), by name: a psq or psq_threats
    /// network's first hidden layer weights, for the engine's `i8` layer. None for any other, a stack
    /// included: the bound served the shelved `i8` layer, and one on its shared part and its deltas
    /// apart would not bound their sum. Nor halfk's: the engine quantizes its first hidden layer on
    /// one scale per row, which fits any range.
    /// Every network's transform is bounded too (`TRANSFORM_BOUNDS`), first.
    pub fn weight_bounds(&self) -> Vec<(&'static str, f64)> {
        let mut bounds = TRANSFORM_BOUNDS.to_vec();
        if let Network::Psq(network) | Network::PsqThreats(network) = self
            && let Head::Plain(value_head) = &network.head
            && value_head.has_hidden_layer()
        {
            bounds.push((FIRST_HIDDEN_WEIGHT, FIRST_HIDDEN_WEIGHT_BOUND));
        }
        bounds
    }

    /// The loss one training step descends, for every kind: `bce_loss` on the pawns, against the
    /// batch's labels (`DenseBatch::label`), in this network's unit.
    pub fn training_loss(&self, batch: &DenseBatch) -> Tensor {
        bce_loss(&self.pawns(batch), batch.label(), self.psq().s_pawns)
    }

    /// The test loss, for every kind: the same binary cross entropy as `training_loss`, comparable
    /// across architectures.
    pub fn test_loss(&self, batch: &DenseBatch) -> Tensor {
        bce_loss(&self.pawns(batch), batch.label(), self.psq().s_pawns)
    }

    /// The label-space prediction, `score(pawns)`: `[batch, 1]`.
    pub fn forward(&self, batch: &DenseBatch) -> Tensor {
        score(&self.pawns(batch))
    }

    /// The evaluation in pawns, from the side to move's view: `[batch, 1]`, unbounded (the engine
    /// clamps it to `±CEILING_PAWNS`; in training a clamp would zero the gradient of any overshoot,
    /// while `score` saturates anyway). The transform sums the active weight columns
    /// (`NetworkPsq::sparse_transform`). Dispatches to whichever concrete network `self` is, matched
    /// against the same-variant `DenseBatch`. The mismatched combinations (a psq network handed a
    /// psq_threats batch) have no real arm -- training builds one `Network` and feeds it batches
    /// built under that same `FeatureSet` for the run's whole lifetime, so the wildcard arm below is
    /// an assertion against a logic bug.
    pub fn pawns(&self, batch: &DenseBatch) -> Tensor {
        let (network, batch) = self.matched(batch);
        let (own, opponent) = network.sparse_transform(batch);
        network.head_pawns(own, opponent, batch.buckets())
    }

    /// `pawns` through the dense transform, the matmul over every input that the sparse one
    /// replaces: the reference the tests compare it against.
    #[cfg(test)]
    pub fn dense_pawns(&self, batch: &DenseBatch) -> Tensor {
        let (network, batch) = self.matched(batch);
        let (own_dense, opponent_dense) = batch.dense();
        let own = Activation::ClippedRelu.apply(&(own_dense.matmul(&network.table) + &network.bias));
        let opponent = Activation::ClippedRelu.apply(&(opponent_dense.matmul(&network.table) + &network.bias));
        network.head_pawns(own, opponent, batch.buckets())
    }

    /// The network and the batch's psq form, once their kinds are checked to match, a halfk layout
    /// and its castling and en passant rows included: a halfk batch of another layout has the same
    /// variant and could be read with the wrong rows.
    fn matched<'a>(&'a self, batch: &'a DenseBatch) -> (&'a NetworkPsq, &'a DenseBatchPsq) {
        assert_eq!(batch.feature_set(), self.feature_set(), "Network/DenseBatch feature-set mismatch");
        match (self, batch) {
            (Network::Psq(network), DenseBatch::Psq(batch))
            | (Network::PsqThreats(network), DenseBatch::PsqThreats(batch))
            | (
                Network::HalfKav2Hm(network, _),
                DenseBatch::HalfKav2Hm(batch, _)
                | DenseBatch::HalfKav2HmState(batch, _)
                | DenseBatch::HalfKav2HmDefence(batch, _)
                | DenseBatch::HalfKav2HmFull(batch, _),
            ) => {
                (network, batch)
            }
            _ => panic!("Network/DenseBatch feature-set mismatch"),
        }
    }
}

/// psq's shape: one shared transform (`psq::ROWS -> embedding_dim`) applied to both
/// perspectives, concatenated side to move first. Clipped ReLU, after the transform and in the
/// value head, so the integer version computes the same function up to rounding.
///
/// With `pairwise`, each perspective's clipped output is split in two halves multiplied
/// element-wise, `a * b`, with no weights of their own: every product is a learned "group A present
/// AND group B present" over pairs of pieces, and the head reads `embedding_dim` values, half from
/// each perspective. The integer rescale of the product lives in the engine alone.
///
/// With `screlu`, each perspective's clipped output is squared lane by lane, `a * a`, the squared
/// clipped ReLU; the head reads `2 * embedding_dim` squares. The engine computes it as a pairwise
/// product of a lane with itself.
pub struct NetworkPsq {
    /// The transform's weights, `[rows, embedding]` (`TRANSFORM_TABLE`), a row a feature.
    table: Tensor,
    /// The transform's bias, `[embedding]` (`TRANSFORM_BIAS`).
    bias: Tensor,
    head: Head,
    pairwise: bool,
    screlu: bool,
    /// The unit, S in pawns, the losses read the output through (`Network::with_s`): Elo's
    /// (`labels::S_PAWNS`) unless the attempt's config says `unit: lc0`.
    s_pawns: f64,
}

/// A psq network's head: one MLP, or bucketed stages per position (`stack_head::StackHead`), a
/// stack's or a material output's, or a taper's two outputs (`value_head.output`, `[2, in]`,
/// middlegame then endgame, not factorised) blended by the phase (`stack_head::taper`), or a
/// hidden-beside head: `value_head.hidden0` over the squares or the products, detached, and
/// `value_head.output` over its values and them (`stack_head::hidden_output_input`).
enum Head {
    Plain(ValueHead),
    Stack(StackHead),
    Taper(nn::Linear),
    HiddenBeside { hidden: nn::Linear, output: nn::Linear },
    /// A dual head (halfk_threats_pairwise_dual): `value_head.hidden0` over the products, its outputs
    /// but the last clipped and squared (`dual_input`) into `value_head.hidden1`, clipped, then
    /// `value_head.output`, plus `hidden0`'s last output, raw.
    Dual { first: nn::Linear, second: nn::Linear, output: nn::Linear },
    /// `Dual` (`dual`, halfk_threats_pairwise_dual_count) or two clipped hidden layers and an output
    /// (halfk_threats_screlu_hidden_count), each layer one independent set per piece-count bucket
    /// (`stack_head::bucketed_linear`), `(weight, bias)` each, every row through its own count's.
    Counted { first: (Tensor, Tensor), second: (Tensor, Tensor), output: (Tensor, Tensor), dual: bool },
}

impl NetworkPsq {
    /// psq's shape over a transform of `rows` rows: psq_threats' is psq's rows plus its threats.
    fn with_rows(
        vs: &nn::Path, rows: usize, pairwise: bool, screlu: bool, shape: HeadShape, embedding_dim: i64, value_head_hidden_dims: &[i64],
    ) -> NetworkPsq {
        assert!(!pairwise || embedding_dim % 2 == 0, "pairwise products need an even embedding_dim, not {embedding_dim}");
        // Drawn as `nn::linear(rows, embedding_dim)` drew its weight and bias before the transform
        // became a table: Kaiming uniform over the fan-in, the rows, `sqrt(3) * sqrt(2) / sqrt(rows)`,
        // and the bias within `1 / sqrt(rows)` (`tch` 0.24, `nn/init.rs` and `nn/linear.rs`). Kaiming
        // itself would read the table's fan-in as its embedding, its second dimension.
        let path = vs / "transform";
        let weight_bound = (6.0 / rows as f64).sqrt();
        let bias_bound = 1.0 / (rows as f64).sqrt();
        let table = path.var("table", &[rows as i64, embedding_dim], nn::Init::Uniform { lo: -weight_bound, up: weight_bound });
        let bias = path.var("bias", &[embedding_dim], nn::Init::Uniform { lo: -bias_bound, up: bias_bound });
        let head_input = if pairwise { embedding_dim } else { embedding_dim * 2 };
        let head = match shape {
            HeadShape::Stack => Head::Stack(StackHead::new(&(vs / "value_head"), head_input, value_head_hidden_dims)),
            HeadShape::Kings => Head::Stack(StackHead::kings(&(vs / "value_head"), head_input, value_head_hidden_dims)),
            HeadShape::Material | HeadShape::Phase | HeadShape::Count => Head::Stack(StackHead::output_only(&(vs / "value_head"), head_input, shape)),
            HeadShape::Taper => {
                Head::Taper(nn::linear(vs / "value_head" / "output", head_input, TAPER_SETS as i64, Default::default()))
            }
            HeadShape::Hidden => {
                let width = value_head_hidden_dims[0];
                let hidden = nn::linear(vs / "value_head" / "hidden0", head_input, width, Default::default());
                let output = nn::linear(vs / "value_head" / "output", 2 * width + head_input, 1, Default::default());
                Head::HiddenBeside { hidden, output }
            }
            HeadShape::Dual => {
                let [first_width, second_width] = [value_head_hidden_dims[0], value_head_hidden_dims[1]];
                let first = nn::linear(vs / "value_head" / "hidden0", head_input, first_width, Default::default());
                let second = nn::linear(vs / "value_head" / "hidden1", 2 * (first_width - 1), second_width, Default::default());
                let output = nn::linear(vs / "value_head" / "output", second_width, 1, Default::default());
                Head::Dual { first, second, output }
            }
            HeadShape::DualCount | HeadShape::HiddenCount => {
                let [first_width, second_width] = [value_head_hidden_dims[0], value_head_hidden_dims[1]];
                let dual = shape == HeadShape::DualCount;
                let buckets = COUNT_BUCKETS as i64;
                let path = vs / "value_head";
                let second_input = if dual { 2 * (first_width - 1) } else { first_width };
                let first = bucketed_linear(&(&path / "hidden0"), buckets, head_input, first_width);
                let second = bucketed_linear(&(&path / "hidden1"), buckets, second_input, second_width);
                let output = bucketed_linear(&(&path / "output"), buckets, second_width, 1);
                Head::Counted { first, second, output, dual }
            }
            HeadShape::Plain => {
                Head::Plain(ValueHead::new(&(vs / "value_head"), head_input, value_head_hidden_dims, Activation::ClippedRelu))
            }
        };
        NetworkPsq { table, bias, head, pairwise, screlu, s_pawns: S_PAWNS }
    }

    /// A halfk network's starting weights, factorised: its piece rows (`layout`'s) at zero, so that every
    /// bucket starts as the factor and learns only how it differs from it, and its threat rows, factor
    /// rows and bias drawn as a fresh psq_threats network's would be. `nn::linear` draws every row
    /// within a bound proportional to `1 / sqrt(rows)`, here over the training width; rescaled to
    /// psq_threats' width, a fresh halfk network starts as a fresh psq_threats one in distribution.
    /// Stockfish's choice: a rare king bucket keeps the factor's weights until its own data moves it.
    /// The castling and en passant rows of a network with them (`rows` its training width) are drawn
    /// as the threat rows are.
    ///
    /// With typed threats (`full`), the typed rows start at zero too, each as its factor, for the
    /// same reason: a rare (attacker type, target type) learns from its factor until its own data
    /// moves it.
    fn start_factorised(&self, layout: halfk::Layout, rows: usize, full: bool) {
        let scale = (rows as f64 / psq_threats::ROWS as f64).sqrt();
        tch::no_grad(|| {
            let mut table = self.table.shallow_clone();
            let _ = table.g_mul_scalar_(scale);
            let _ = table.narrow(0, 0, layout.halfk_rows() as i64).zero_();
            if full {
                let _ = table.narrow(0, layout.training_full_threat_row() as i64, full_threats::ROWS as i64).zero_();
            }
            let _ = self.bias.shallow_clone().g_mul_scalar_(scale);
        });
    }

    /// Both perspectives of `batch` through the transform and its clipped ReLU, `[batch, embedding]`
    /// each: the dense product as a sum of the active weight columns, every active input being
    /// exactly 1.0. The table is `[width, embedding]`, as `embedding_bag` reads it, so no copy is made
    /// a step (it was a transposed weight's until 2026-12-01: a full pass each way on a wide
    /// transform). One `embedding_bag` sums both perspectives' rows at once (the bags are the own
    /// rows, then the opponent's). It fuses the gather and the sum, so the `[nnz, embedding]` gather
    /// never exists. Its gradient is dense, zero on the rows no position touched, as the matmul's.
    fn sparse_transform(&self, batch: &DenseBatchPsq) -> (Tensor, Tensor) {
        let (sums, _, _, _) =
            Tensor::embedding_bag(&self.table, batch.features(), batch.offsets(), false, 0, false, None::<Tensor>, false);
        let sums = sums + &self.bias;
        let both = Activation::ClippedRelu.apply(&sums);
        let rows = batch.rows();
        (both.narrow(0, 0, rows), both.narrow(0, rows, rows))
    }

    /// The head on both perspectives' activated transforms, `[batch, embedding]` each. `buckets`
    /// (`Int64 [batch, 5]`) are read by a bucketed head only.
    fn head_pawns(&self, own: Tensor, opponent: Tensor, buckets: &Tensor) -> Tensor {
        let (own, opponent) = if self.pairwise {
            (pairwise_products(&own, 1), pairwise_products(&opponent, 1))
        } else if self.screlu {
            (own.square(), opponent.square())
        } else {
            (own, opponent)
        };
        let accumulator = Tensor::cat(&[own, opponent], 1);
        match &self.head {
            Head::Plain(value_head) => value_head.forward(&accumulator),
            Head::Stack(stack_head) => stack_head.forward(&accumulator, buckets),
            Head::Taper(output) => taper(&accumulator.apply(output), &buckets.select(1, TAPER_PHASE_COLUMN)).unsqueeze(1),
            Head::HiddenBeside { hidden, output } => {
                let values = kings_stage_input(&accumulator).apply(hidden);
                hidden_output_input(&values, &accumulator).apply(output)
            }
            Head::Dual { first, second, output } => {
                let (inputs, shortcut) = dual_input(&accumulator.apply(first));
                Activation::ClippedRelu.apply(&inputs.apply(second)).apply(output) + shortcut
            }
            Head::Counted { first, second, output, dual } => {
                let bucket = buckets.select(1, COUNT_COLUMN);
                let layer = |input: &Tensor, (weight, bias): &(Tensor, Tensor)| bucketed_forward(input, weight, bias, &bucket);
                if *dual {
                    let (inputs, shortcut) = dual_input(&layer(&accumulator, first));
                    layer(&Activation::ClippedRelu.apply(&layer(&inputs, second)), output) + shortcut
                } else {
                    let values = Activation::ClippedRelu.apply(&layer(&accumulator, first));
                    layer(&Activation::ClippedRelu.apply(&layer(&values, second)), output)
                }
            }
        }
    }
}

/// The first half of `x` along `dim` times its second half, element-wise: a pairwise network's
/// perspective, from its clipped transform.
pub fn pairwise_products(x: &Tensor, dim: i64) -> Tensor {
    let half = x.size()[dim as usize] / 2;
    x.narrow(dim, 0, half) * x.narrow(dim, half, half)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tch::Kind;
    use super::super::batch::DenseBatchPsq;

    /// The sparse transform, which training steps, computes what the dense matmul over every input
    /// does, for a plain psq head, halfk screlu-hidden and halfk pairwise dual, with its castling and
    /// en passant rows; and the gradients it gives the weights are the dense one's.
    #[test]
    fn the_sparse_transform_computes_and_differentiates_as_the_dense_one() {
        use fattorini::board::Board;
        use fattorini::features::extract_canonical;
        let fens = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/ppp2ppp/2n1bn2/3pp3/3PP3/2N1BN2/PPP2PPP/R3K2R w KQkq d6 0 8",
            "8/5k2/8/3P4/8/8/2K5/8 b - - 0 1",
        ];
        let records: Vec<super::super::cache::CacheRecord> = fens
            .iter()
            .map(|fen| super::super::cache::CacheRecord::new(extract_canonical(&Board::from_fen(fen).unwrap().0), 0.3))
            .collect();
        let layout = halfk::Layout::ALL[0];
        let cases: [(FeatureSet, bool, bool, HeadShape, &[i64]); 5] = [
            (FeatureSet::Psq, false, false, HeadShape::Plain, &[4]),
            (FeatureSet::HalfKav2Hm(layout), false, true, HeadShape::Plain, &[4, 4]),
            (FeatureSet::HalfKav2HmState(layout), true, false, HeadShape::Dual, &[4, 4]),
            (FeatureSet::HalfKav2HmDefence(layout), false, true, HeadShape::Plain, &[4, 4]),
            (FeatureSet::HalfKav2HmFull(halfk::Layout::Eight), false, true, HeadShape::Plain, &[4, 4]),
        ];
        for (feature_set, pairwise, screlu, head, hidden) in cases {
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let network = Network::with_options(&vs.root(), feature_set, pairwise, screlu, head, 8, hidden);
            let batch = super::super::batch::to_dense_batch(&records, feature_set);
            let gradients = |pawns: Tensor| {
                for (_, mut variable) in vs.variables() {
                    variable.zero_grad();
                }
                pawns.sum(Kind::Float).backward();
                let mut grads: Vec<(String, Tensor)> = vs.variables().into_iter().map(|(name, value)| (name, value.grad().copy())).collect();
                grads.sort_by(|a, b| a.0.cmp(&b.0));
                grads
            };
            let (sparse, dense) = (network.pawns(&batch), network.dense_pawns(&batch));
            assert!(sparse.allclose(&dense, 1e-4, 1e-5, false), "{feature_set:?}: {sparse:?} against {dense:?}");
            for ((name, sparse), (_, dense)) in gradients(sparse).iter().zip(gradients(dense)) {
                assert!(sparse.allclose(&dense, 1e-4, 1e-5, false), "{feature_set:?} {name}'s gradient");
            }
        }
    }

    fn dense_row(active_rows: &[usize], width: usize) -> Tensor {
        let mut row = vec![0f32; width];
        for &index in active_rows {
            row[index] = 1.0;
        }
        Tensor::from_slice(&row).view([1, width as i64])
    }

    fn zero_batch(feature_set: FeatureSet, batch_size: i64) -> DenseBatch {
        match feature_set {
            FeatureSet::Psq => {
                let zeros = Tensor::zeros([batch_size, psq::ROWS as i64], (tch::Kind::Float, tch::Device::Cpu));
                let label = Tensor::zeros([batch_size, 1], (tch::Kind::Float, tch::Device::Cpu));
                DenseBatch::Psq(DenseBatchPsq::from_dense(&zeros, &zeros, label))
            }
            FeatureSet::PsqThreats => {
                let zeros = Tensor::zeros([batch_size, psq_threats::ROWS as i64], (tch::Kind::Float, tch::Device::Cpu));
                let label = Tensor::zeros([batch_size, 1], (tch::Kind::Float, tch::Device::Cpu));
                DenseBatch::PsqThreats(DenseBatchPsq::from_dense(&zeros, &zeros, label))
            }
            FeatureSet::HalfKav2Hm(layout) => {
                let zeros = Tensor::zeros([batch_size, layout.training_rows() as i64], (tch::Kind::Float, tch::Device::Cpu));
                let label = Tensor::zeros([batch_size, 1], (tch::Kind::Float, tch::Device::Cpu));
                DenseBatch::HalfKav2Hm(DenseBatchPsq::from_dense(&zeros, &zeros, label), layout)
            }
            FeatureSet::HalfKav2HmState(layout) => {
                let zeros = Tensor::zeros([batch_size, layout.training_rows_with_state() as i64], (tch::Kind::Float, tch::Device::Cpu));
                let label = Tensor::zeros([batch_size, 1], (tch::Kind::Float, tch::Device::Cpu));
                DenseBatch::HalfKav2HmState(DenseBatchPsq::from_dense(&zeros, &zeros, label), layout)
            }
            FeatureSet::HalfKav2HmDefence(layout) => {
                let zeros = Tensor::zeros([batch_size, layout.training_rows_with_defence() as i64], (tch::Kind::Float, tch::Device::Cpu));
                let label = Tensor::zeros([batch_size, 1], (tch::Kind::Float, tch::Device::Cpu));
                DenseBatch::HalfKav2HmDefence(DenseBatchPsq::from_dense(&zeros, &zeros, label), layout)
            }
            FeatureSet::HalfKav2HmFull(layout) => {
                let zeros = Tensor::zeros([batch_size, layout.training_rows_with_full_threats() as i64], (tch::Kind::Float, tch::Device::Cpu));
                let label = Tensor::zeros([batch_size, 1], (tch::Kind::Float, tch::Device::Cpu));
                DenseBatch::HalfKav2HmFull(DenseBatchPsq::from_dense(&zeros, &zeros, label), layout)
            }
        }
    }

    #[test]
    fn forward_produces_the_expected_shape_for_every_feature_set() {
        let mut feature_sets = vec![FeatureSet::Psq, FeatureSet::PsqThreats];
        for layout in halfk::Layout::ALL {
            feature_sets.extend([FeatureSet::HalfKav2Hm(layout), FeatureSet::HalfKav2HmState(layout), FeatureSet::HalfKav2HmDefence(layout)]);
        }
        feature_sets.push(FeatureSet::HalfKav2HmFull(halfk::Layout::Eight));
        for feature_set in feature_sets {
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let network = if matches!(feature_set, FeatureSet::HalfKav2Hm(_)) {
                Network::with_options(&vs.root(), feature_set, false, true, HeadShape::Plain, 8, &[])
            } else if matches!(feature_set, FeatureSet::HalfKav2HmDefence(_) | FeatureSet::HalfKav2HmFull(_)) {
                let network = Network::with_options(&vs.root(), feature_set, false, true, HeadShape::Plain, 8, &[8, 4]);
                assert_eq!(network.feature_set(), feature_set, "a defence network keeps the feature set it was built with");
                network
            } else if matches!(feature_set, FeatureSet::HalfKav2HmState(_)) {
                Network::with_options(&vs.root(), feature_set, true, false, HeadShape::Plain, 8, &[8, 4])
            } else {
                Network::new(&vs.root(), feature_set, 8, &[4])
            };
            let batch = zero_batch(feature_set, 3);

            let output = network.forward(&batch);
            assert_eq!(output.size(), [3, 1]);
        }
    }

    #[test]
    fn forward_produces_one_finite_unbounded_value_per_row_for_every_feature_set() {
        for feature_set in [FeatureSet::Psq, FeatureSet::PsqThreats] {
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let network = Network::new(&vs.root(), feature_set, 8, &[4]);

            let width = match feature_set {
                FeatureSet::Psq => psq::ROWS,
                FeatureSet::PsqThreats => psq_threats::ROWS,
                FeatureSet::HalfKav2Hm(_) | FeatureSet::HalfKav2HmState(_) | FeatureSet::HalfKav2HmDefence(_) | FeatureSet::HalfKav2HmFull(_) => {
                    unreachable!("halfk has its own forward test, `forward_produces_the_expected_shape_for_every_feature_set`")
                }
            };
            let batch = match feature_set {
                FeatureSet::HalfKav2Hm(_) | FeatureSet::HalfKav2HmState(_) | FeatureSet::HalfKav2HmDefence(_) | FeatureSet::HalfKav2HmFull(_) => {
                    unreachable!()
                }
                FeatureSet::Psq => DenseBatch::Psq(DenseBatchPsq::from_dense(
                    &dense_row(&[0, 53, width - 1], width),
                    &Tensor::zeros([1, width as i64], (tch::Kind::Float, tch::Device::Cpu)),
                    Tensor::zeros([1, 1], (tch::Kind::Float, tch::Device::Cpu)),
                )),
                FeatureSet::PsqThreats => DenseBatch::PsqThreats(DenseBatchPsq::from_dense(
                    &dense_row(&[0, 53, width - 1], width),
                    &Tensor::zeros([1, width as i64], (tch::Kind::Float, tch::Device::Cpu)),
                    Tensor::zeros([1, 1], (tch::Kind::Float, tch::Device::Cpu)),
                )),
            };

            let output = network.pawns(&batch);
            let value = f64::try_from(&output).expect("network output should reduce to a scalar");
            assert!(value.is_finite(), "expected a finite unbounded value, got {value} for {feature_set:?}");
        }
    }

    /// The gradient on the pawns is `(sigma(y / S) - (t + 1) / 2) / S`; a decisive label far past the
    /// prediction keeps a gradient, vanishing only as the output grows.
    #[test]
    fn the_bce_loss_has_the_logistic_gradient() {
        let sigma = |x: f64| 1.0 / (1.0 + (-x).exp());
        // 50 pawns, about 29 units of S past the won label: far enough for its push to die away.
        let (pawns, labels) = ([0.3f64, -2.0, 1.0, 50.0], [0.1f64, 0.5, 1.0, 1.0]);
        let tensor = Tensor::from_slice(&pawns.map(|p| p as f32)).set_requires_grad(true);
        // `mean` divides the gradient by the row count, so it is scaled back here.
        (bce_loss(&tensor, &Tensor::from_slice(&labels.map(|t| t as f32)), S_PAWNS) * 4.0).backward();
        let gradient = Vec::<f32>::try_from(&tensor.grad()).unwrap();
        for i in 0..4 {
            let expected = (sigma(pawns[i] / S_PAWNS) - (labels[i] + 1.0) / 2.0) / S_PAWNS;
            assert!((gradient[i] as f64 - expected).abs() < 1e-5, "{i}: {} against {expected}", gradient[i]);
        }
        assert!(gradient[2] < 0.0, "a won label above the prediction pushes the output up");
        assert!(gradient[3].abs() < 1e-9, "far past a won label the push has died away");
    }

    /// The loss's value is the binary cross entropy written out, `-(p log s + (1 - p) log(1 - s))`
    /// with `s = sigma(y / S)` and `p = (t + 1) / 2`.
    #[test]
    fn the_bce_loss_is_the_binary_cross_entropy_written_out() {
        let sigma = |x: f64| 1.0 / (1.0 + (-x).exp());
        let (pawns, labels) = ([0.3f64, -2.0, 1.0], [0.1f64, 0.5, -1.0]);
        let expected = pawns
            .iter()
            .zip(labels)
            .map(|(&y, t)| {
                let (s, p) = (sigma(y / S_PAWNS), (t + 1.0) / 2.0);
                -(p * s.ln() + (1.0 - p) * (1.0 - s).ln())
            })
            .sum::<f64>()
            / 3.0;
        let loss = bce_loss(&Tensor::from_slice(&pawns.map(|p| p as f32)), &Tensor::from_slice(&labels.map(|t| t as f32)), S_PAWNS);
        let got = f64::try_from(&loss).unwrap();
        assert!((got - expected).abs() < 1e-5, "{got} against {expected}");
    }

    #[test]
    fn a_dense_networks_training_loss_is_its_test_loss() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let network = Network::new(&vs.root(), FeatureSet::Psq, 8, &[4]);
        let width = psq::ROWS;
        let batch = DenseBatch::Psq(DenseBatchPsq::from_dense(
            &dense_row(&[0, 53, width - 1], width),
            &dense_row(&[7], width),
            Tensor::from_slice(&[0.4f32]).view([1, 1]),
        ));
        let test = network.test_loss(&batch);
        let loss = network.training_loss(&batch);
        let (got, expected) = (f64::try_from(&loss).unwrap(), f64::try_from(&test).unwrap());
        assert!((got - expected).abs() < 1e-6, "{got} against {expected}");
    }

    #[test]
    fn swapping_which_perspective_is_active_changes_the_output() {
        // `own_dense`/`opponent_dense` are concatenated in a fixed order before the MLP, so
        // moving the same active input from one slot to the other must generally change the
        // final output -- if it didn't, the MLP would be structurally blind to which perspective
        // is which, silently discarding real information `forward`'s own signature promises to
        // use. Checked against psq alone -- the concatenation order is the same logic for every
        // feature set.
        //
        // A single random weight draw can, by pure chance, land every hidden unit on the
        // same side of its clip for both perspectives at once, collapsing both forward
        // passes to the exact same value regardless of which perspective is active -- not a
        // structural bug, just an unlucky init. Retried over several independent draws: that
        // coincidence landing on every single one is vanishingly unlikely, so this only fails
        // when the structural property itself is actually broken.
        let width = psq::ROWS;
        let input = dense_row(&[10, 200], width);
        let zero = Tensor::zeros([1, width as i64], (tch::Kind::Float, tch::Device::Cpu));
        let label = || Tensor::zeros([1, 1], (tch::Kind::Float, tch::Device::Cpu));

        for _ in 0..20 {
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let network = Network::new(&vs.root(), FeatureSet::Psq, 8, &[4]);

            let own_active = DenseBatch::Psq(DenseBatchPsq::from_dense(&input, &zero, label()));
            let opponent_active = DenseBatch::Psq(DenseBatchPsq::from_dense(&zero, &input, label()));

            let own_active_value = f64::try_from(&network.forward(&own_active)).unwrap();
            let opponent_active_value = f64::try_from(&network.forward(&opponent_active)).unwrap();

            if own_active_value != opponent_active_value {
                return;
            }
        }
        panic!("own/opponent perspective produced the same output on 20 independent random inits in a row");
    }

    #[test]
    fn a_halfk_network_starts_factorised_as_a_fresh_psq_threats_one() {
        for layout in halfk::Layout::ALL {
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let _ = Network::with_options(&vs.root(), FeatureSet::HalfKav2Hm(layout), false, true, HeadShape::Plain, 64, &[]);
            let weight = &vs.variables()[TRANSFORM_TABLE];
            assert_eq!(weight.size(), [layout.training_rows() as i64, 64]);
            let pieces = weight.narrow(0, 0, layout.halfk_rows() as i64);
            assert_eq!(pieces.abs().max().double_value(&[]), 0.0, "{layout:?}: every bucket starts as the factor");
            // The rest within a fresh psq_threats transform's bound, and filling it, not
            // `1 / sqrt(training_rows)`'s narrower one.
            let rest = weight.narrow(0, layout.halfk_rows() as i64, (layout.training_rows() - layout.halfk_rows()) as i64);
            let reference = nn::VarStore::new(tch::Device::Cpu);
            let _ = Network::with_options(&reference.root(), FeatureSet::PsqThreats, false, true, HeadShape::Plain, 64, &[]);
            let bound = reference.variables()[TRANSFORM_TABLE].abs().max().double_value(&[]);
            let largest = rest.abs().max().double_value(&[]);
            assert!(largest <= bound * 1.001 && largest > bound * 0.9, "{layout:?}: {largest} against psq_threats' {bound}");
        }
    }

    #[test]
    fn an_old_transform_weight_is_upgraded_to_the_table_transposed() {
        // [embedding 2, rows 3], as an `nn::Linear` stored it.
        let old = Tensor::from_slice(&[1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0]).view([2, 3]);
        let bias = Tensor::from_slice(&[0.5f32, -0.5]);
        let tensors = vec![(OLD_TRANSFORM_WEIGHT.to_string(), old.shallow_clone()), (TRANSFORM_BIAS.to_string(), bias.shallow_clone())];
        let upgraded: std::collections::HashMap<String, Tensor> = upgrade_transform(tensors, &[""], "old.vs").unwrap().into_iter().collect();
        assert!(!upgraded.contains_key(OLD_TRANSFORM_WEIGHT));
        let table = &upgraded[TRANSFORM_TABLE];
        assert_eq!(table.size(), [3, 2]);
        assert!(table.is_contiguous());
        assert_eq!(Vec::<f32>::try_from(&table.flatten(0, -1)).unwrap(), vec![1.0, 4.0, 2.0, 5.0, 3.0, 6.0], "row r is the old column r");
        assert!(upgraded[TRANSFORM_BIAS].equal(&bias), "the bias untouched");

        // An optimizer file's moments, by their prefixes; a name of today's layout passes untouched.
        let moments = vec![
            (format!("m.{OLD_TRANSFORM_WEIGHT}"), old.shallow_clone()),
            (format!("v.{OLD_TRANSFORM_WEIGHT}"), old.shallow_clone()),
            ("m.value_head.output.weight".to_string(), old.shallow_clone()),
        ];
        let upgraded: std::collections::HashMap<String, Tensor> = upgrade_transform(moments, &["m.", "v."], "old.opt").unwrap().into_iter().collect();
        assert_eq!(upgraded[&format!("m.{TRANSFORM_TABLE}")].size(), [3, 2]);
        assert_eq!(upgraded[&format!("v.{TRANSFORM_TABLE}")].size(), [3, 2]);
        assert_eq!(upgraded["m.value_head.output.weight"].size(), [2, 3], "another parameter untouched");
    }

    #[test]
    fn a_file_with_both_transform_names_is_refused() {
        let tensor = Tensor::zeros([2, 2], (Kind::Float, tch::Device::Cpu));
        let both = vec![(OLD_TRANSFORM_WEIGHT.to_string(), tensor.shallow_clone()), (TRANSFORM_TABLE.to_string(), tensor)];
        let error = upgrade_transform(both, &[""], "both.vs").expect_err("refused");
        assert!(error.contains("both.vs holds both"), "{error}");
    }

    #[test]
    fn an_old_checkpoint_loads_into_a_new_network_as_its_transposed_twin() {
        // A network's store saved under the old name and layout, as every checkpoint before the table
        // was, loads into a fresh network with every parameter equal, the table the old weight's
        // transpose.
        let path = std::env::temp_dir().join(format!("smithy-old-transform-{}.vs", std::process::id()));
        let path = path.to_str().unwrap();
        let source = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&source.root(), FeatureSet::PsqThreats, false, true, HeadShape::Plain, 8, &[]);
        let named: Vec<(String, Tensor)> = source
            .variables()
            .into_iter()
            .map(|(name, tensor)| if name == TRANSFORM_TABLE { (OLD_TRANSFORM_WEIGHT.to_string(), tensor.tr().contiguous()) } else { (name, tensor) })
            .collect();
        Tensor::save_multi(&named, path).unwrap();

        let mut target = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&target.root(), FeatureSet::PsqThreats, false, true, HeadShape::Plain, 8, &[]);
        load_store(&mut target, path).unwrap();
        std::fs::remove_file(path).ok();
        for (name, tensor) in source.variables() {
            assert!(target.variables()[&name].equal(&tensor), "{name} differs after the load");
        }
    }

    #[test]
    #[should_panic(expected = "a halfk network is halfk_threats_screlu")]
    fn a_halfk_network_of_another_shape_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&vs.root(), FeatureSet::HalfKav2Hm(halfk::Layout::Squares), false, false, HeadShape::Plain, 8, &[]);
    }

    #[test]
    #[should_panic(expected = "a halfk network is halfk_threats_screlu")]
    fn a_halfk_network_with_one_hidden_layer_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&vs.root(), FeatureSet::HalfKav2Hm(halfk::Layout::Squares), false, true, HeadShape::Plain, 8, &[4]);
    }

    #[test]
    fn a_halfk_networks_hidden_layers_are_not_bounded() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let network = Network::with_options(&vs.root(), FeatureSet::HalfKav2Hm(halfk::Layout::Squares), false, true, HeadShape::Plain, 8, &[8, 4]);
        assert!(vs.variables().contains_key(FIRST_HIDDEN_WEIGHT));
        assert_eq!(network.weight_bounds(), TRANSFORM_BOUNDS.to_vec(), "the engine quantizes each hidden row on its own scale");
    }

    #[test]
    fn only_a_psq_networks_first_hidden_layer_is_bounded() {
        for feature_set in [FeatureSet::Psq, FeatureSet::PsqThreats] {
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let network = Network::new(&vs.root(), feature_set, 8, &[4, 4]);
            let bounds = network.weight_bounds();
            let mut expected = TRANSFORM_BOUNDS.to_vec();
            expected.push((FIRST_HIDDEN_WEIGHT, FIRST_HIDDEN_WEIGHT_BOUND));
            assert_eq!(bounds, expected);
            assert!(vs.variables().contains_key(FIRST_HIDDEN_WEIGHT), "the name tch registers it under");
            for (name, _) in TRANSFORM_BOUNDS {
                assert!(vs.variables().contains_key(name), "{name}: the name tch registers it under");
            }

            let vs = nn::VarStore::new(tch::Device::Cpu);
            assert_eq!(Network::new(&vs.root(), feature_set, 8, &[]).weight_bounds(), TRANSFORM_BOUNDS.to_vec(), "no hidden layer");
        }
    }

    /// A pairwise network's value, computed by hand from its parameters: each perspective's clipped
    /// transform, its halves multiplied, both into a linear head. For psq_threats too, its last row a
    /// threat's.
    #[test]
    fn a_pairwise_networks_value_is_its_halves_products_through_the_head() {
        for feature_set in [FeatureSet::Psq, FeatureSet::PsqThreats] {
            let width = if feature_set == FeatureSet::Psq { psq::ROWS } else { psq_threats::ROWS };
            let own_dense = dense_row(&[0, 53, width - 1], width);
            let opponent_dense = dense_row(&[7, 300], width);
            let label = Tensor::zeros([1, 1], (Kind::Float, tch::Device::Cpu));
            let dense = DenseBatchPsq::from_dense(&own_dense, &opponent_dense, label);
            let batch = if feature_set == FeatureSet::Psq { DenseBatch::Psq(dense) } else { DenseBatch::PsqThreats(dense) };

            let vs = nn::VarStore::new(tch::Device::Cpu);
            let network = Network::with_pairwise(&vs.root(), feature_set, true, 8, &[]);
            let variables = vs.variables();
            let (weight, bias) = (&variables[TRANSFORM_TABLE], &variables["transform.bias"]);
            let clipped = |dense: &Tensor| -> Tensor { (dense.matmul(weight) + bias).clamp(0.0, 1.0) };
            let (own, opponent) = (clipped(&own_dense), clipped(&opponent_dense));
            let products = Tensor::cat(
                &[own.narrow(1, 0, 4) * own.narrow(1, 4, 4), opponent.narrow(1, 0, 4) * opponent.narrow(1, 4, 4)],
                1,
            );
            assert_eq!(variables["value_head.output.weight"].size(), [1, 8], "{feature_set:?}: the head reads embedding_dim values");
            let expected = products.matmul(&variables["value_head.output.weight"].tr()) + &variables["value_head.output.bias"];

            let got = tch::no_grad(|| network.pawns(&batch));
            assert!(got.allclose(&expected, 1e-5, 1e-6, false), "{feature_set:?}: {got:?} against {expected:?}");
        }
    }

    #[test]
    fn a_pairwise_networks_gradient_reaches_both_halves() {
        let width = psq::ROWS;
        let batch = DenseBatch::Psq(DenseBatchPsq::from_dense(
            &dense_row(&[0, 53, width - 1], width),
            &dense_row(&[7, 300], width),
            Tensor::from_slice(&[0.4f32]).view([1, 1]),
        ));
        let vs = nn::VarStore::new(tch::Device::Cpu);
        // Biases at 0.5 keep every lane inside the clamp, so no gradient is cut there by chance.
        let network = Network::with_pairwise(&vs.root(), FeatureSet::Psq, true, 8, &[]);
        tch::no_grad(|| {
            let _ = vs.variables()["transform.bias"].shallow_clone().fill_(0.5);
            let _ = vs.variables()[TRANSFORM_TABLE].shallow_clone().fill_(0.01);
        });
        network.training_loss(&batch).backward();
        let gradient = vs.variables()[TRANSFORM_TABLE].grad();
        for (half, lanes) in [("first", 0..4), ("second", 4..8)] {
            let magnitude = f64::try_from(gradient.narrow(1, lanes.start, 4).abs().sum(Kind::Float)).unwrap();
            assert!(magnitude > 0.0, "no gradient reached the {half} half");
        }
    }

    /// A one-row psq_threats batch, its last row a threat's, and a screlu network of width 8 over it.
    fn screlu_network_and_batch() -> (nn::VarStore, Network, DenseBatch, Tensor, Tensor) {
        let width = psq_threats::ROWS;
        let own_dense = dense_row(&[0, 53, width - 1], width);
        let opponent_dense = dense_row(&[7, 300], width);
        let label = Tensor::zeros([1, 1], (Kind::Float, tch::Device::Cpu));
        let batch = DenseBatch::PsqThreats(DenseBatchPsq::from_dense(&own_dense, &opponent_dense, label));
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let network = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Plain, 8, &[]);
        (vs, network, batch, own_dense, opponent_dense)
    }

    /// A screlu network's value, computed by hand from its parameters: each perspective's clipped
    /// transform squared, both into a linear head reading 16 values.
    #[test]
    fn a_screlu_networks_value_is_its_squares_through_the_head() {
        let (vs, network, batch, own_dense, opponent_dense) = screlu_network_and_batch();
        let variables = vs.variables();
        let (weight, bias) = (&variables[TRANSFORM_TABLE], &variables["transform.bias"]);
        let squared = |dense: &Tensor| -> Tensor { (dense.matmul(weight) + bias).clamp(0.0, 1.0).square() };
        let squares = Tensor::cat(&[squared(&own_dense), squared(&opponent_dense)], 1);
        assert_eq!(variables["value_head.output.weight"].size(), [1, 16], "the head reads 2 * embedding_dim squares");
        let expected = squares.matmul(&variables["value_head.output.weight"].tr()) + &variables["value_head.output.bias"];
        let got = tch::no_grad(|| network.pawns(&batch));
        assert!(got.allclose(&expected, 1e-5, 1e-6, false), "{got:?} against {expected:?}");
    }

    /// Inside the clamp a lane's square passes back `2a` times its output weight, outside nothing.
    #[test]
    fn a_screlu_lanes_gradient_is_twice_its_value_inside_the_clamp() {
        let (vs, network, batch, own_dense, opponent_dense) = screlu_network_and_batch();
        let variables = vs.variables();
        tch::no_grad(|| {
            let _ = variables[TRANSFORM_TABLE].shallow_clone().fill_(0.01);
            // Lanes 0 to 5 inside the clamp, 6 below it, 7 above it.
            let biases = Tensor::from_slice(&[0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6, -2.0, 3.0]);
            variables["transform.bias"].shallow_clone().copy_(&biases);
        });
        network.pawns(&batch).sum(Kind::Float).backward();
        let gradient = Vec::<f32>::try_from(&variables["transform.bias"].grad()).unwrap();
        let output = Vec::<f32>::try_from(&variables["value_head.output.weight"].view([-1])).unwrap();
        let lanes = |dense: &Tensor| -> Vec<f32> {
            let z = dense.matmul(&variables[TRANSFORM_TABLE]) + &variables["transform.bias"];
            Vec::<f32>::try_from(&z.view([-1]).detach()).unwrap()
        };
        let (own, opponent) = (lanes(&own_dense), lanes(&opponent_dense));
        for lane in 0..8 {
            let inside = |z: f32| if (0.0..1.0).contains(&z) { 2.0 * z } else { 0.0 };
            let expected = inside(own[lane]) * output[lane] + inside(opponent[lane]) * output[8 + lane];
            assert!((gradient[lane] - expected).abs() < 1e-6, "lane {lane}: {} against {expected}", gradient[lane]);
        }
        assert_eq!((gradient[6], gradient[7]), (0.0, 0.0), "outside the clamp, no gradient");
    }

    /// A screlu hidden network's value, computed by hand: the squares through the hidden layer,
    /// clipped and squared beside it, then the squares, into the output. And the squares' gradient,
    /// with the transform's: the output's weights on the squares alone, the hidden layer's cut.
    #[test]
    fn a_screlu_hidden_networks_value_reads_the_squares_twice_and_learns_through_the_output_alone() {
        let width = psq_threats::ROWS;
        let own_dense = dense_row(&[0, 53, width - 1], width);
        let opponent_dense = dense_row(&[7, 300], width);
        let label = Tensor::zeros([1, 1], (Kind::Float, tch::Device::Cpu));
        let batch = DenseBatch::PsqThreats(DenseBatchPsq::from_dense(&own_dense, &opponent_dense, label));
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let network = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Hidden, 8, &[4]);
        let variables = vs.variables();
        assert_eq!(variables["value_head.hidden0.weight"].size(), [4, 16]);
        assert_eq!(variables["value_head.output.weight"].size(), [1, 2 * 4 + 16]);
        tch::no_grad(|| {
            // Lanes inside the clamp, so the squares and their gradient show.
            let _ = variables[TRANSFORM_TABLE].shallow_clone().fill_(0.01);
            variables["transform.bias"].shallow_clone().copy_(&Tensor::from_slice(&[0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]));
            // The hidden layer inside its clamp too: at random, all four of its values could fall
            // outside it, and then none of its weights would have a gradient.
            let _ = variables["value_head.hidden0.weight"].shallow_clone().fill_(0.1);
            let _ = variables["value_head.hidden0.bias"].shallow_clone().fill_(0.1);
        });
        let (weight, bias) = (&variables[TRANSFORM_TABLE], &variables["transform.bias"]);
        let squared = |dense: &Tensor| -> Tensor { (dense.matmul(weight) + bias).clamp(0.0, 1.0).square() };
        let squares = Tensor::cat(&[squared(&own_dense), squared(&opponent_dense)], 1);
        let values = (squares.matmul(&variables["value_head.hidden0.weight"].tr()) + &variables["value_head.hidden0.bias"]).clamp(0.0, 1.0);
        let inputs = Tensor::cat(&[values.shallow_clone(), values.square(), squares.shallow_clone()], 1);
        let expected = inputs.matmul(&variables["value_head.output.weight"].tr()) + &variables["value_head.output.bias"];
        let got = network.pawns(&batch);
        assert!(got.allclose(&expected.detach(), 1e-5, 1e-6, false), "{got:?} against {expected:?}");

        got.sum(Kind::Float).backward();
        // Each lane z inside the clamp passes back 2z times the output's weight on its square.
        let gradient = Vec::<f32>::try_from(&variables["transform.bias"].grad()).unwrap();
        let on_squares = Vec::<f32>::try_from(&variables["value_head.output.weight"].narrow(1, 8, 16).view([-1])).unwrap();
        let lanes = |dense: &Tensor| -> Vec<f32> { Vec::<f32>::try_from(&(dense.matmul(weight) + bias).view([-1]).detach()).unwrap() };
        let (own, opponent) = (lanes(&own_dense), lanes(&opponent_dense));
        for lane in 0..8 {
            let expected = 2.0 * own[lane] * on_squares[lane] + 2.0 * opponent[lane] * on_squares[8 + lane];
            assert!((gradient[lane] - expected).abs() < 1e-6, "lane {lane}: {} against {expected}", gradient[lane]);
        }
        assert!(variables["value_head.hidden0.weight"].grad().abs().sum(Kind::Float).double_value(&[]) > 0.0, "the hidden layer learns");
    }

    /// A psq_threats_pairwise_hidden network's value by hand: each perspective's halves clipped and
    /// multiplied, own first, through the hidden layer, each value clipped and squared beside it, then
    /// the products, into the output. And the transform's gradient: the output's weights on the
    /// products alone, the hidden layer's cut.
    #[test]
    fn a_pairwise_hidden_networks_value_reads_the_products_twice_and_learns_through_the_output_alone() {
        let width = psq_threats::ROWS;
        let own_dense = dense_row(&[0, 53, width - 1], width);
        let opponent_dense = dense_row(&[7, 300], width);
        let label = Tensor::zeros([1, 1], (Kind::Float, tch::Device::Cpu));
        let batch = DenseBatch::PsqThreats(DenseBatchPsq::from_dense(&own_dense, &opponent_dense, label));
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let network = Network::with_options(&vs.root(), FeatureSet::PsqThreats, true, false, HeadShape::Hidden, 8, &[4]);
        let variables = vs.variables();
        assert_eq!(variables["value_head.hidden0.weight"].size(), [4, 8]);
        assert_eq!(variables["value_head.output.weight"].size(), [1, 2 * 4 + 8]);
        tch::no_grad(|| {
            // Lanes inside the clamp, so the products and their gradient show.
            let _ = variables[TRANSFORM_TABLE].shallow_clone().fill_(0.01);
            variables["transform.bias"].shallow_clone().copy_(&Tensor::from_slice(&[0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]));
            // The hidden layer inside its clamp too: at random, all four of its values could fall
            // outside it, and then none of its weights would have a gradient.
            let _ = variables["value_head.hidden0.weight"].shallow_clone().fill_(0.1);
            let _ = variables["value_head.hidden0.bias"].shallow_clone().fill_(0.1);
        });
        let (weight, bias) = (&variables[TRANSFORM_TABLE], &variables["transform.bias"]);
        let multiplied = |dense: &Tensor| -> Tensor {
            let lanes = (dense.matmul(weight) + bias).clamp(0.0, 1.0);
            lanes.narrow(1, 0, 4) * lanes.narrow(1, 4, 4)
        };
        let products = Tensor::cat(&[multiplied(&own_dense), multiplied(&opponent_dense)], 1);
        let values = (products.matmul(&variables["value_head.hidden0.weight"].tr()) + &variables["value_head.hidden0.bias"]).clamp(0.0, 1.0);
        let inputs = Tensor::cat(&[values.shallow_clone(), values.square(), products.shallow_clone()], 1);
        let expected = inputs.matmul(&variables["value_head.output.weight"].tr()) + &variables["value_head.output.bias"];
        let got = network.pawns(&batch);
        assert!(got.allclose(&expected.detach(), 1e-5, 1e-6, false), "{got:?} against {expected:?}");

        got.sum(Kind::Float).backward();
        // Lane i of the first half passes back the output's weight on product i times lane i + 4,
        // and lane i + 4 the same weight times lane i, each perspective's own.
        let gradient = Vec::<f32>::try_from(&variables["transform.bias"].grad()).unwrap();
        let on_products = Vec::<f32>::try_from(&variables["value_head.output.weight"].narrow(1, 8, 8).view([-1])).unwrap();
        let lanes = |dense: &Tensor| -> Vec<f32> { Vec::<f32>::try_from(&(dense.matmul(weight) + bias).view([-1]).detach()).unwrap() };
        let (own, opponent) = (lanes(&own_dense), lanes(&opponent_dense));
        for (lane, &got) in gradient.iter().enumerate() {
            let (product, partner) = (lane % 4, if lane < 4 { lane + 4 } else { lane - 4 });
            let expected = on_products[product] * own[partner] + on_products[4 + product] * opponent[partner];
            assert!((got - expected).abs() < 1e-6, "lane {lane}: {got} against {expected}");
        }
        assert!(variables["value_head.hidden0.weight"].grad().abs().sum(Kind::Float).double_value(&[]) > 0.0, "the hidden layer learns");
    }

    #[test]
    #[should_panic(expected = "a hidden-beside head is psq_threats screlu's or pairwise's")]
    fn a_hidden_beside_head_on_plain_psq_threats_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, false, HeadShape::Hidden, 8, &[4]);
    }

    #[test]
    #[should_panic(expected = "a screlu network is psq_threats or halfk with no hidden layer")]
    fn a_screlu_network_with_a_hidden_layer_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Plain, 8, &[4]);
    }

    #[test]
    #[should_panic(expected = "a screlu network is psq_threats or halfk with no hidden layer")]
    fn a_screlu_psq_network_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&vs.root(), FeatureSet::Psq, false, true, HeadShape::Plain, 8, &[]);
    }

    #[test]
    fn a_non_pairwise_psq_network_reads_twice_its_embedding() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::new(&vs.root(), FeatureSet::Psq, 8, &[]);
        assert_eq!(vs.variables()["value_head.output.weight"].size(), [1, 16]);
    }

    #[test]
    #[should_panic(expected = "a bucketed head reads pairwise products")]
    fn a_stack_without_pairwise_products_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_head(&vs.root(), FeatureSet::PsqThreats, false, HeadShape::Stack, 8, &[4, 4]);
    }

    #[test]
    #[should_panic(expected = "a bucketed head reads pairwise products")]
    fn a_material_head_without_pairwise_products_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_head(&vs.root(), FeatureSet::PsqThreats, false, HeadShape::Material, 8, &[]);
    }

    #[test]
    #[should_panic(expected = "a material or phase head is psq_threats pairwise's or screlu's output")]
    fn a_material_head_over_psq_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_head(&vs.root(), FeatureSet::Psq, true, HeadShape::Material, 8, &[]);
    }

    #[test]
    #[should_panic(expected = "a Phase head is screlu's output")]
    fn a_pairwise_phase_head_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_head(&vs.root(), FeatureSet::PsqThreats, true, HeadShape::Phase, 8, &[]);
    }

    #[test]
    #[should_panic(expected = "a Count head is screlu's output")]
    fn a_pairwise_count_head_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_head(&vs.root(), FeatureSet::PsqThreats, true, HeadShape::Count, 8, &[]);
    }

    #[test]
    #[should_panic(expected = "a Taper head is screlu's output")]
    fn a_pairwise_taper_head_is_refused() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_head(&vs.root(), FeatureSet::PsqThreats, true, HeadShape::Taper, 8, &[]);
    }

    #[test]
    #[should_panic(expected = "feature-set mismatch")]
    fn forward_panics_on_a_mismatched_network_and_batch() {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let network = Network::new(&vs.root(), FeatureSet::Psq, 8, &[4]);
        let mismatched_batch = zero_batch(FeatureSet::PsqThreats, 1);

        let _ = network.forward(&mismatched_batch);
    }
}
