//! Converting a trained `tch` `VarStore` into the engine's own `fattorini::nnue::PsqNetwork`.
//!
//! The only place the two representations meet. Everything about the file format itself lives in
//! `fattorini::nnue`, so this module is purely the extraction: pull each parameter out of the store by
//! name (the feature transform already in the orientation the engine's gather wants, a row a feature),
//! fold what training factorises, and hand over a plain struct.

use std::collections::HashMap;

use tch::nn;
use tch::Tensor;

use fattorini::features::{full_threats, halfk, psq, psq_threats};
use fattorini::nnue::{Layer, PsqNetwork, StackLayers, Threats};
use fattorini::stack_buckets::TAPER_SETS;
#[cfg(test)]
use fattorini::stack_buckets::{COUNT_BUCKETS, MATERIAL_BUCKETS, PHASE_BUCKETS};

use super::nnue_network::{FIRST_HIDDEN_WEIGHT, FIRST_HIDDEN_WEIGHT_BOUND, TRANSFORM_BIAS, TRANSFORM_TABLE};
use super::stack_head::{BUCKETS, STAGES};

/// One parameter, by the name `VarStore` filed it under.
///
/// Panics listing every name the store actually holds when one is missing, rather than returning a
/// default or a zero tensor. A renamed layer on the training side would otherwise export a network
/// that loads perfectly and evaluates to nonsense -- and the failure has to name the alternatives,
/// because the exact spelling is `tch`'s own path convention rather than anything this project
/// chooses.
fn parameter<'a>(variables: &'a HashMap<String, Tensor>, name: &str) -> &'a Tensor {
    variables.get(name).unwrap_or_else(|| {
        let mut available: Vec<&String> = variables.keys().collect();
        available.sort();
        panic!(
            "the checkpoint has no parameter named {name:?} -- it holds {:?}. The exporter's names have to \
             match the ones nnue_network.rs registers.",
            available
        )
    })
}

/// A parameter's values, flattened row-major.
fn values(tensor: &Tensor) -> Vec<f32> {
    Vec::try_from(&tensor.contiguous().view([-1])).expect("failed to read a parameter's values")
}

/// The transform's weights, `[rows, embedding_dim]` row-major, and its bias, as the engine reads
/// them. Training stores the table in the engine's layout (`TRANSFORM_TABLE`), a row a feature, so
/// each row's whole contribution is one contiguous run for the engine's gather and nothing is
/// transposed. A store loaded from a checkpoint of the old layout was upgraded on the load
/// (`nnue_network::load_store`).
fn transform_from(variables: &HashMap<String, Tensor>, rows: i64, embedding_dim: i64) -> (Vec<f32>, Vec<f32>) {
    let table = parameter(variables, TRANSFORM_TABLE);
    assert_eq!(
        table.size(), [rows, embedding_dim],
        "{TRANSFORM_TABLE} has an unexpected shape -- does this checkpoint match the config's architecture?"
    );
    (values(table), values(parameter(variables, TRANSFORM_BIAS)))
}

/// Builds the engine-side network from a `VarStore` already loaded with a psq checkpoint:
/// `psq::ROWS` transform rows, and a head reading both perspectives' accumulators,
/// `2 * embedding_dim` values.
///
/// `embedding_dim`/`hidden_dims` come from the same `net.yaml` the checkpoint was trained under;
/// they are not recoverable from the store alone in a way worth trusting (shapes would have to be
/// reverse-engineered), and a mismatch surfaces immediately as a wrong parameter shape here rather
/// than as a wrong number later.
///
/// With `pairwise`, the head reads `embedding_dim` values, each perspective's halves multiplied, so
/// a flag that disagrees with the checkpoint fails on the first head layer's shape.
pub fn psq_network_from(
    vs: &nn::VarStore, pairwise: bool, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64,
) -> PsqNetwork {
    network_from(vs, false, pairwise, embedding_dim, hidden_dims, step, learning_rate)
}

/// `psq_network_from` for a psq_threats checkpoint: `psq_threats::ROWS` transform rows, the same
/// head, pairwise or not.
pub fn psq_threats_network_from(
    vs: &nn::VarStore, pairwise: bool, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64,
) -> PsqNetwork {
    network_from(vs, true, pairwise, embedding_dim, hidden_dims, step, learning_rate)
}

/// `psq_threats_network_from` for a psq_threats_screlu checkpoint: the same parameters under the same
/// names, no hidden layer, the network marked as squaring its lanes. A checkpoint of another shape
/// fails on its head's.
pub fn screlu_network_from(vs: &nn::VarStore, embedding_dim: i64, step: u64, learning_rate: f64) -> PsqNetwork {
    let mut network = network_from(vs, true, false, embedding_dim, &[], step, learning_rate);
    network.screlu = true;
    network
}

/// `screlu_network_from` for a halfk_threats_screlu checkpoint in `layout`'s king buckets: its
/// transform holds the layout's `training_rows`, the engine's and then the factor's. Each piece row becomes its own
/// weights plus its factor row's (`halfk::factor_row`), and the factor rows go, so the engine reads
/// plain per-bucket rows and never the factorisation; the threat rows and the bias as they are.
/// With `hidden_dims` (halfk_threats_screlu_hidden's two), the head's hidden layers as they are; with
/// `pairwise` too (halfk_threats_pairwise_hidden), the first reading `embedding_dim` products; with
/// `dual` (halfk_threats_pairwise_dual, or halfk_threats_screlu_dual without `pairwise`), the second
/// reading the first's outputs but the last, each twice.
#[allow(clippy::too_many_arguments)]
pub fn halfk_network_from(
    vs: &nn::VarStore, layout: halfk::Layout, pairwise: bool, dual: bool, embedding_dim: i64, hidden_dims: &[i64], step: u64,
    learning_rate: f64,
) -> PsqNetwork {
    assert!(!dual || hidden_dims.len() == 2, "a dual network has two hidden layers, not {hidden_dims:?}");
    let head_input = if pairwise { embedding_dim } else { 2 * embedding_dim };
    // A pairwise or dual network has the castling and en passant rows, after the factor rows in
    // training and after the threat rows in the engine (`Layout::castling_row`).
    let state = pairwise || dual;
    let training_rows = if state { layout.training_rows_with_state() } else { layout.training_rows() };
    let (training, transform_bias, hidden, output) =
        weights_from(vs, training_rows as i64, embedding_dim, head_input, hidden_dims, false, dual);
    let dim = embedding_dim as usize;
    let transform = folded_halfk_transform(&training, layout, state, dim);
    PsqNetwork {
        embedding_dim: dim,
        transform,
        transform_bias,
        hidden,
        output,
        step,
        learning_rate,
        threats: Threats::Untyped,
        pairwise,
        screlu: !pairwise,
        stack: None,
        material: None,
        halfk: true,
        king_layout: layout,    }
}

/// `halfk_network_from` for a halfk_threats_screlu_hidden_defence checkpoint: screlu, two hidden
/// layers, its transform the layout's `training_rows_with_defence`. Folded as the others; the state
/// and defence rows lie together after the factor rows in training and after the threat rows in the
/// engine, so they go across as one block, in order.
pub fn halfk_defence_network_from(
    vs: &nn::VarStore, layout: halfk::Layout, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64,
) -> PsqNetwork {
    assert_eq!(hidden_dims.len(), 2, "a defence network has two hidden layers, not {hidden_dims:?}");
    let (training, transform_bias, hidden, output) =
        weights_from(vs, layout.training_rows_with_defence() as i64, embedding_dim, 2 * embedding_dim, hidden_dims, false, false);
    let dim = embedding_dim as usize;
    let transform = folded_halfk_transform(&training, layout, true, dim);
    debug_assert_eq!(transform.len(), layout.rows_with_defence() * dim);
    PsqNetwork {
        embedding_dim: dim,
        transform,
        transform_bias,
        hidden,
        output,
        step,
        learning_rate,
        threats: Threats::Defence,
        pairwise: false,
        screlu: true,
        stack: None,
        material: None,
        halfk: true,
        king_layout: layout,
    }
}

/// `halfk_network_from` for a halfk_full_threats_screlu_hidden checkpoint: screlu, two hidden
/// layers, its transform the layout's `training_rows_with_full_threats`. The piece rows folded with
/// their factor as the others', the untyped threat rows written as zeros (never active, kept so
/// every offset stays the trainer's), the state rows as they are, then each typed row plus its own
/// factor row (`full_threats::factor_row`), the factor rows dropped: the engine's
/// `rows_with_full_threats`.
pub fn halfk_full_network_from(
    vs: &nn::VarStore, layout: halfk::Layout, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64,
) -> PsqNetwork {
    assert_eq!(hidden_dims.len(), 2, "a typed threats network has two hidden layers, not {hidden_dims:?}");
    let (training, transform_bias, hidden, output) =
        weights_from(vs, layout.training_rows_with_full_threats() as i64, embedding_dim, 2 * embedding_dim, hidden_dims, false, false);
    let dim = embedding_dim as usize;
    let mut transform = folded_halfk_transform(&training[..layout.training_rows_with_state() * dim], layout, true, dim);
    transform[layout.threat_row() * dim..layout.rows() * dim].fill(0.0);
    let (typed, factors) = (layout.training_full_threat_row(), layout.training_full_factor_row());
    transform.reserve(full_threats::ROWS * dim);
    for row in 0..full_threats::ROWS {
        let own = (typed + row) * dim;
        let shared = (factors + full_threats::factor_row(row)) * dim;
        transform.extend(training[own..own + dim].iter().zip(&training[shared..shared + dim]).map(|(weight, factor)| weight + factor));
    }
    debug_assert_eq!(transform.len(), layout.rows_with_full_threats() * dim);
    PsqNetwork {
        embedding_dim: dim,
        transform,
        transform_bias,
        hidden,
        output,
        step,
        learning_rate,
        threats: Threats::Typed,
        pairwise: false,
        screlu: true,
        stack: None,
        material: None,
        halfk: true,
        king_layout: layout,
    }
}

/// A halfk transform as the engine reads it, from its training form `training` (`[training rows,
/// dim]`, transposed): each piece row plus its factor row (`halfk::factor_row`), the factor rows
/// dropped, the threat rows as they are; with `state` (a pairwise or dual kind's), the castling and
/// en passant rows after them.
fn folded_halfk_transform(training: &[f32], layout: halfk::Layout, state: bool, dim: usize) -> Vec<f32> {
    let mut transform = training[..layout.rows() * dim].to_vec();
    for row in 0..layout.halfk_rows() {
        let factor = (layout.rows() + halfk::factor_row(row)) * dim;
        for (weight, shared) in transform[row * dim..(row + 1) * dim].iter_mut().zip(&training[factor..factor + dim]) {
            *weight += shared;
        }
    }
    if state {
        transform.extend_from_slice(&training[layout.training_rows() * dim..]);
    }
    transform
}

/// Builds the engine-side network from a `VarStore` loaded with a counted checkpoint in `layout`'s
/// king buckets, halfk_threats_pairwise_dual_count (`pairwise`, `dual`) or
/// halfk_threats_screlu_hidden_count (neither): the transform folded as `halfk_network_from`'s, then
/// each head layer's `COUNT_BUCKETS` sets (`value_head.hidden0`, `hidden1`, `output`, each
/// `[buckets, out, in]`) as the engine's per-bucket layers, held as a stack's.
#[allow(clippy::too_many_arguments)]
pub fn counted_network_from(
    vs: &nn::VarStore, layout: halfk::Layout, pairwise: bool, dual: bool, embedding_dim: i64, hidden_dims: &[i64], step: u64,
    learning_rate: f64,
) -> PsqNetwork {
    assert_eq!(hidden_dims.len(), 2, "a counted network has two hidden layers, not {hidden_dims:?}");
    assert_eq!(pairwise, dual, "the counted kinds are pairwise dual and screlu two-hidden");
    let variables = vs.variables();
    let training_rows = layout.training_rows_with_state() as i64;
    let (training, transform_bias) = transform_from(&variables, training_rows, embedding_dim);
    let dim = embedding_dim as usize;
    let transform = folded_halfk_transform(&training, layout, true, dim);

    let buckets = fattorini::stack_buckets::COUNT_BUCKETS as i64;
    let sets = |name: &str, in_dim: i64, out_dim: i64| -> Vec<Layer> {
        let weight = parameter(&variables, &format!("value_head.{name}.weight"));
        let bias = parameter(&variables, &format!("value_head.{name}.bias"));
        assert_eq!(weight.size(), [buckets, out_dim, in_dim], "value_head.{name}.weight has an unexpected shape");
        assert_eq!(bias.size(), [buckets, out_dim], "value_head.{name}.bias has an unexpected shape");
        (0..buckets)
            .map(|bucket| Layer {
                in_dim: in_dim as usize,
                out_dim: out_dim as usize,
                weight: values(&weight.get(bucket)),
                bias: values(&bias.get(bucket)),
            })
            .collect()
    };
    let [first, second] = [hidden_dims[0], hidden_dims[1]];
    let head_input = if pairwise { embedding_dim } else { 2 * embedding_dim };
    let l1 = sets("hidden0", head_input, first);
    let l2 = sets("hidden1", if dual { 2 * (first - 1) } else { first }, second);
    let output = sets("output", second, 1);
    PsqNetwork {
        embedding_dim: dim,
        transform,
        transform_bias,
        hidden: Vec::new(),
        output: Layer::default(),
        step,
        learning_rate,
        threats: Threats::Untyped,
        pairwise,
        screlu: !pairwise,
        stack: Some(StackLayers { l1, l2, output }),
        material: None,
        halfk: true,
        king_layout: layout,    }
}

fn network_from(
    vs: &nn::VarStore, threats: bool, pairwise: bool, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64,
) -> PsqNetwork {
    let rows = if threats { psq_threats::ROWS } else { psq::ROWS };
    let head_input = if pairwise { embedding_dim } else { 2 * embedding_dim };
    let (transform, transform_bias, hidden, output) = weights_from(vs, rows as i64, embedding_dim, head_input, hidden_dims, true, false);
    PsqNetwork {
        embedding_dim: embedding_dim as usize,
        transform,
        transform_bias,
        hidden,
        output,
        step,
        learning_rate,
        threats: if threats { Threats::Untyped } else { Threats::None },
        pairwise,
        screlu: false,
        stack: None,
        material: None,
        halfk: false,
        king_layout: halfk::Layout::Squares,    }
}

/// Builds the engine-side network from a `VarStore` loaded with a psq_stack checkpoint, or with
/// `threats` a psq_threats_stack one: its transform, and for each stage (`stack_head::STAGES`) and
/// bucket the summed weights `shared + delta[bucket]`, so the engine sees plain per-bucket layers and
/// never the factorisation.
pub fn stack_network_from(
    vs: &nn::VarStore, threats: bool, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64,
) -> PsqNetwork {
    assert_eq!(hidden_dims.len(), 2, "a stack has two hidden layers, not {hidden_dims:?}");
    let variables = vs.variables();
    let rows = if threats { psq_threats::ROWS } else { psq::ROWS };
    let (transform, transform_bias) = transform_from(&variables, rows as i64, embedding_dim);

    let widths = [embedding_dim, hidden_dims[0], hidden_dims[1], 1];
    let mut stages: Vec<Vec<Layer>> =
        (0..3).map(|index| summed_stage(&variables, STAGES[index], widths[index], widths[index + 1], BUCKETS[index])).collect();
    let output = stages.pop().expect("three stages");
    let l2 = stages.pop().expect("three stages");
    let l1 = stages.pop().expect("three stages");
    PsqNetwork {
        embedding_dim: embedding_dim as usize,
        transform,
        transform_bias,
        hidden: Vec::new(),
        output: Layer::default(),
        step,
        learning_rate,
        threats: if threats { Threats::Untyped } else { Threats::None },
        pairwise: true,
        screlu: false,
        stack: Some(StackLayers { l1, l2, output }),
        material: None,
        halfk: false,
        king_layout: halfk::Layout::Squares,    }
}

/// One factorised stage of a stack head, `value_head.{stage}`, as the engine's per-bucket layers:
/// for each of `buckets`, the summed `shared + delta[bucket]`, `in_dim` to `out_dim`.
fn summed_stage(variables: &HashMap<String, Tensor>, stage: &str, in_dim: i64, out_dim: i64, buckets: i64) -> Vec<Layer> {
    let get = |part: &str, shape: &[i64]| -> Tensor {
        let name = format!("value_head.{stage}.{part}");
        let tensor = parameter(variables, &name);
        assert_eq!(tensor.size(), shape, "{name} has an unexpected shape");
        tensor.shallow_clone()
    };
    let weight = get("delta.weight", &[buckets, out_dim, in_dim]) + get("shared.weight", &[out_dim, in_dim]);
    let bias = get("delta.bias", &[buckets, out_dim]) + get("shared.bias", &[out_dim]);
    (0..buckets)
        .map(|bucket| Layer {
            in_dim: in_dim as usize,
            out_dim: out_dim as usize,
            weight: values(&weight.get(bucket)),
            bias: values(&bias.get(bucket)),
        })
        .collect()
}

/// Builds the engine-side network from a `VarStore` loaded with a psq_threats_screlu_kings
/// checkpoint: psq_threats' transform, each side's stage summed per bucket as a stack's
/// (`summed_stage`), reading its `embedding_dim` squares, our side's as the stack's first layer and
/// their side's as its second, and the plain output (`value_head.output`, not factorised, over both
/// sides' values clipped and squared and every square) as the stack's one output set.
pub fn kings_network_from(vs: &nn::VarStore, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64) -> PsqNetwork {
    assert_eq!(hidden_dims.len(), 1, "a kings head has one hidden width, a side's, not {hidden_dims:?}");
    let width = hidden_dims[0];
    let variables = vs.variables();
    let (transform, transform_bias) = transform_from(&variables, psq_threats::ROWS as i64, embedding_dim);

    let l1 = summed_stage(&variables, STAGES[0], embedding_dim, width, BUCKETS[0]);
    let l2 = summed_stage(&variables, STAGES[1], embedding_dim, width, BUCKETS[1]);
    let input = 4 * width + 2 * embedding_dim;
    let weight = parameter(&variables, "value_head.output.weight");
    assert_eq!(weight.size(), [1, input], "value_head.output.weight has an unexpected shape");
    let bias = parameter(&variables, "value_head.output.bias");
    assert_eq!(bias.size(), [1], "value_head.output.bias has an unexpected shape");
    let output = vec![Layer { in_dim: input as usize, out_dim: 1, weight: values(weight), bias: values(bias) }];
    PsqNetwork {
        embedding_dim: embedding_dim as usize,
        transform,
        transform_bias,
        hidden: Vec::new(),
        output: Layer::default(),
        step,
        learning_rate,
        threats: Threats::Untyped,
        pairwise: false,
        screlu: true,
        stack: Some(StackLayers { l1, l2, output }),
        material: None,
        halfk: false,
        king_layout: halfk::Layout::Squares,    }
}

/// Builds the engine-side network from a `VarStore` loaded with a psq_threats_screlu_hidden
/// checkpoint, or with `pairwise` a psq_threats_pairwise_hidden one: psq_threats' transform, the
/// hidden layer (`value_head.hidden0`, over the `2 * embedding_dim` squares or the `embedding_dim`
/// products) and the output (`value_head.output`, over the hidden values clipped and squared and
/// every square or product), both copied as they are, nothing factorised.
pub fn hidden_beside_network_from(
    vs: &nn::VarStore, pairwise: bool, embedding_dim: i64, hidden_dims: &[i64], step: u64, learning_rate: f64,
) -> PsqNetwork {
    assert_eq!(hidden_dims.len(), 1, "a hidden-beside head has one hidden layer, not {hidden_dims:?}");
    let width = hidden_dims[0];
    let variables = vs.variables();
    let (transform, transform_bias) = transform_from(&variables, psq_threats::ROWS as i64, embedding_dim);

    let layer = |name: &str, in_dim: i64, out_dim: i64| -> Layer {
        let weight = parameter(&variables, &format!("value_head.{name}.weight"));
        assert_eq!(weight.size(), [out_dim, in_dim], "value_head.{name}.weight has an unexpected shape");
        let bias = parameter(&variables, &format!("value_head.{name}.bias"));
        assert_eq!(bias.size(), [out_dim], "value_head.{name}.bias has an unexpected shape");
        Layer { in_dim: in_dim as usize, out_dim: out_dim as usize, weight: values(weight), bias: values(bias) }
    };
    let inputs = if pairwise { embedding_dim } else { 2 * embedding_dim };
    let hidden = layer("hidden0", inputs, width);
    let output = layer("output", 2 * width + inputs, 1);
    PsqNetwork {
        embedding_dim: embedding_dim as usize,
        transform,
        transform_bias,
        hidden: vec![hidden],
        output,
        step,
        learning_rate,
        threats: Threats::Untyped,
        pairwise,
        screlu: !pairwise,
        stack: None,
        material: None,
        halfk: false,
        king_layout: halfk::Layout::Squares,    }
}

/// Builds the engine-side network from a `VarStore` loaded with a psq_threats_pairwise_material
/// checkpoint, or with `screlu` a psq_threats_screlu_material, _phase or _count one:
/// psq_threats' transform, and for each of the `buckets` buckets (`MATERIAL_BUCKETS`,
/// `PHASE_BUCKETS` or `COUNT_BUCKETS`) its output, the summed `shared + delta[bucket]` of the head's one stage
/// (`stack_head::StackHead::output_only`), so the engine sees plain per-bucket layers, as a stack's.
/// Each set reads `embedding_dim` products, or `2 * embedding_dim` squares.
pub fn material_network_from(
    vs: &nn::VarStore, screlu: bool, buckets: usize, embedding_dim: i64, step: u64, learning_rate: f64,
) -> PsqNetwork {
    let variables = vs.variables();
    let (transform, transform_bias) = transform_from(&variables, psq_threats::ROWS as i64, embedding_dim);

    let buckets = buckets as i64;
    let get =|part: &str, shape: &[i64]| -> Tensor {
        let name = format!("value_head.output.{part}");
        let tensor = parameter(&variables, &name);
        assert_eq!(tensor.size(), shape, "{name} has an unexpected shape");
        tensor.shallow_clone()
    };
    let in_dim = if screlu { 2 * embedding_dim } else { embedding_dim };
    let weight = get("delta.weight", &[buckets, 1, in_dim]) + get("shared.weight", &[1, in_dim]);
    let bias = get("delta.bias", &[buckets, 1]) + get("shared.bias", &[1]);
    let material = (0..buckets)
        .map(|bucket| Layer {
            in_dim: in_dim as usize,
            out_dim: 1,
            weight: values(&weight.get(bucket)),
            bias: values(&bias.get(bucket)),
        })
        .collect();
    PsqNetwork {
        embedding_dim: embedding_dim as usize,
        transform,
        transform_bias,
        hidden: Vec::new(),
        output: Layer::default(),
        step,
        learning_rate,
        threats: Threats::Untyped,
        pairwise: !screlu,
        screlu,
        stack: None,
        material: Some(material),
        halfk: false,
        king_layout: halfk::Layout::Squares,    }
}

/// Builds the engine-side network from a `VarStore` loaded with a psq_threats_screlu_taper
/// checkpoint: psq_threats' transform, and the head's one layer of two outputs (`value_head.output`,
/// `[2, 2 * embedding_dim]`, not factorised) split into the engine's two sets, middlegame then
/// endgame, which it blends by the phase (`fattorini::stack_buckets::taper`).
pub fn taper_network_from(vs: &nn::VarStore, embedding_dim: i64, step: u64, learning_rate: f64) -> PsqNetwork {
    let variables = vs.variables();
    let (transform, transform_bias) = transform_from(&variables, psq_threats::ROWS as i64, embedding_dim);

    let (sets, in_dim) = (TAPER_SETS as i64, 2 * embedding_dim);
    let weight = parameter(&variables, "value_head.output.weight");
    assert_eq!(weight.size(), [sets, in_dim], "value_head.output.weight has an unexpected shape");
    let bias = parameter(&variables, "value_head.output.bias");
    assert_eq!(bias.size(), [sets], "value_head.output.bias has an unexpected shape");
    let material = (0..sets)
        .map(|set| Layer {
            in_dim: in_dim as usize,
            out_dim: 1,
            weight: values(&weight.get(set)),
            bias: values(&bias.narrow(0, set, 1)),
        })
        .collect();
    PsqNetwork {
        embedding_dim: embedding_dim as usize,
        transform,
        transform_bias,
        hidden: Vec::new(),
        output: Layer::default(),
        step,
        learning_rate,
        threats: Threats::Untyped,
        pairwise: false,
        screlu: true,
        stack: None,
        material: Some(material),
        halfk: false,
        king_layout: halfk::Layout::Squares,    }
}

/// The extraction: the transform (`transform_from`), its bias, each head layer and the output.
/// `head_input` is what the first head layer reads; `bounded` when training kept its weights within
/// `FIRST_HIDDEN_WEIGHT_BOUND` (`Network::weight_bounds`). With `dual`, the second hidden layer
/// reads the first's outputs but the last, each twice (`nnue::dual_head`).
fn weights_from(
    vs: &nn::VarStore, rows: i64, embedding_dim: i64, head_input: i64, hidden_dims: &[i64], bounded: bool, dual: bool,
) -> (Vec<f32>, Vec<f32>, Vec<Layer>, Layer) {
    let variables = vs.variables();
    let (transform, transform_bias) = transform_from(&variables, rows, embedding_dim);

    let mut hidden = Vec::with_capacity(hidden_dims.len());
    let mut input_dim = head_input;
    for (index, &out_dim) in hidden_dims.iter().enumerate() {
        let weight = parameter(&variables, &format!("value_head.hidden{index}.weight"));
        assert_eq!(weight.size(), [out_dim, input_dim], "value_head.hidden{index}.weight has an unexpected shape");
        let weight = values(weight);
        // Training keeps it within the bound (`Network::weight_bounds`), so this only fails on a
        // checkpoint that bypassed it, which the engine's `i8` layer could not hold.
        if index == 0 && bounded {
            let largest = weight.iter().fold(0.0f32, |most, w| most.max(w.abs()));
            assert!(
                largest as f64 <= FIRST_HIDDEN_WEIGHT_BOUND,
                "{FIRST_HIDDEN_WEIGHT} reaches {largest}, beyond the bound of {FIRST_HIDDEN_WEIGHT_BOUND} training keeps"
            );
        }
        hidden.push(Layer {
            in_dim: input_dim as usize,
            out_dim: out_dim as usize,
            weight,
            bias: values(parameter(&variables, &format!("value_head.hidden{index}.bias"))),
        });
        input_dim = if dual && index == 0 { 2 * (out_dim - 1) } else { out_dim };
    }

    let output_weight = parameter(&variables, "value_head.output.weight");
    assert_eq!(output_weight.size(), [1, input_dim], "value_head.output.weight has an unexpected shape");
    let output = Layer {
        in_dim: input_dim as usize,
        out_dim: 1,
        weight: values(output_weight),
        bias: values(parameter(&variables, "value_head.output.bias")),
    };

    (transform, transform_bias, hidden, output)
}

#[cfg(test)]
mod tests {
    use super::*;

    use fattorini::board::Board;

    use super::super::batch::to_dense_batch;
    use super::super::cache::CacheRecord;
    use super::super::feature_set::FeatureSet;
    use super::super::nnue_network::{load_store, HeadShape, Network, OLD_TRANSFORM_WEIGHT};

    /// One randomly initialised psq network, and the store holding it.
    ///
    /// Both are returned together because they have to be the *same* network. Calling
    /// `Network::new` a second time against the same `VarStore` root does not hand back the
    /// existing parameters -- `tch` mangles the colliding names and initialises fresh ones -- so an
    /// earlier version of this helper, which returned only the store and let each test build its
    /// own `Network`, silently compared two unrelated random networks and failed with values that
    /// merely looked like a forward-pass bug.
    fn store(embedding_dim: i64, hidden_dims: &[i64]) -> (nn::VarStore, Network) {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let network = Network::new(&vs.root(), FeatureSet::Psq, embedding_dim, hidden_dims);
        (vs, network)
    }

    /// Reads `path` back, insisting it is a psq network.
    fn load_psq(path: &str) -> PsqNetwork {
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(path).expect("what the exporter wrote should load");
        engine
    }

    /// Positions chosen to reach every part of psq's encoding rather than to be interesting
    /// chess: both sides to move, full and partial and absent castling rights, an en passant file,
    /// and a sparse endgame where almost every row is zero.
    const AGREEMENT_POSITIONS: [&str; 8] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
        "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
        "r3k2r/8/8/8/8/8/8/R3K2R w Kq - 0 1",
        "8/8/8/4k3/8/4K3/8/8 w - - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "4k3/8/8/8/8/8/PPPPPPPP/4K3 b - - 0 1",
    ];

    /// The same position's value in pawns as `tch` computes it, through the exact path training
    /// uses: `extract_canonical`, `to_dense_batch`, `Network::pawns`.
    fn oracle_value(network: &Network, board: &Board) -> f32 {
        let feature_set = network.feature_set();
        let record = CacheRecord::new(fattorini::features::extract_canonical(board), 0.0);
        let batch = to_dense_batch(&[record], feature_set);
        let output = tch::no_grad(|| network.pawns(&batch));
        f32::try_from(&output.view([-1])).expect("the network produces one value per row")
    }

    /// Asserts two `f32` forward passes agree.
    ///
    /// Not bitwise equality, deliberately: the two implementations sum their products in
    /// different orders, and libtorch is free to vectorize or block its matrix multiplies however
    /// it likes, so the last bits legitimately differ. `1e-4` relative is far tighter than any real
    /// defect -- a missed transpose, a wrong row or a dropped feature all move the value by whole
    /// units, not by parts per ten thousand -- so the tolerance separates float noise from bugs
    /// without being able to hide one.
    fn assert_agrees(engine: f32, oracle: f32, what: &str) {
        let tolerance = 1e-4 * oracle.abs().max(1.0);
        assert!(
            (engine - oracle).abs() <= tolerance,
            "{what}: the engine computed {engine}, tch computed {oracle} (tolerance {tolerance})"
        );
    }

    #[test]
    fn the_engines_psq_forward_pass_agrees_with_tch() {
        // Betty's own shape, (780 -> 256) x 2 -> 1, and a small one with hidden layers, so both
        // the no-hidden-layer head and the clipped ReLU between layers are covered.
        for (embedding_dim, hidden_dims) in [(256, &[][..]), (16, &[12, 8][..])] {
            let (vs, oracle) = store(embedding_dim, hidden_dims);
            let engine = psq_network_from(&vs, false, embedding_dim, hidden_dims, 0, 0.0);

            for fen in AGREEMENT_POSITIONS {
                let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
                assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
            }
        }
    }

    #[test]
    fn the_engines_pairwise_forward_pass_agrees_with_tch_through_a_file() {
        // Greta's shape, (780 -> 256) x 2 with halves multiplied -> 1, and a small one with a
        // hidden layer: exporter, file, loader, f32 forward pass.
        for (embedding_dim, hidden_dims) in [(256, &[][..]), (16, &[8][..])] {
            let path = std::env::temp_dir()
                .join(format!("fattorini-export-pairwise-agreement-{embedding_dim}-{}.nnue", std::process::id()))
                .to_str()
                .unwrap()
                .to_string();
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let oracle = Network::with_pairwise(&vs.root(), FeatureSet::Psq, true, embedding_dim, hidden_dims);

            psq_network_from(&vs, true, embedding_dim, hidden_dims, 512, 1e-3).write(&path).expect("export should succeed");
            let engine = load_psq(&path);
            assert!(engine.pairwise, "a pairwise export must load as pairwise");

            for fen in AGREEMENT_POSITIONS {
                let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
                assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
            }
            std::fs::remove_file(&path).ok();
        }
    }

    #[test]
    fn the_engines_stack_forward_pass_agrees_with_tch_through_a_file() {
        // Hilda's shape at a small width, and the same over psq_threats' rows, the deltas randomised
        // so that every position's buckets matter: exporter (shared + delta), file, loader, f32
        // forward pass.
        for feature_set in [FeatureSet::Psq, FeatureSet::PsqThreats] {
            let threats = feature_set == FeatureSet::PsqThreats;
            let path = std::env::temp_dir()
                .join(format!("fattorini-export-stack-agreement-{threats}-{}.nnue", std::process::id()))
                .to_str()
                .unwrap()
                .to_string();
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let oracle = Network::with_head(&vs.root(), feature_set, true, HeadShape::Stack, 16, &[8, 8]);
            tch::no_grad(|| {
                for (name, variable) in vs.variables() {
                    if name.contains(".delta.") {
                        variable.shallow_clone().copy_(&(Tensor::randn_like(&variable) * 0.3));
                    }
                }
            });

            stack_network_from(&vs, threats, 16, &[8, 8], 512, 1e-3).write(&path).expect("export should succeed");
            let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
            assert!(engine.stack.is_some() && engine.pairwise, "a stack export must load as a stack");
            assert_eq!(engine.threats.any(), threats, "{feature_set:?}");

            for fen in AGREEMENT_POSITIONS {
                let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
                assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), &format!("{feature_set:?} {fen}"));
            }
            std::fs::remove_file(&path).ok();
        }
    }

    #[test]
    fn the_engines_material_forward_pass_agrees_with_tch_through_a_file() {
        // psq_threats_pairwise_material at a small width, the deltas randomised so that every
        // position's material bucket matters: exporter (shared + delta), file under its own tag,
        // loader, f32 forward pass. The fixtures span many materials, the start to bare kings.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-material-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::with_head(&vs.root(), FeatureSet::PsqThreats, true, HeadShape::Material, 16, &[]);
        tch::no_grad(|| {
            for (name, variable) in vs.variables() {
                if name.contains(".delta.") {
                    variable.shallow_clone().copy_(&(Tensor::randn_like(&variable) * 0.3));
                }
            }
        });

        material_network_from(&vs, false, MATERIAL_BUCKETS, 16, 512, 1e-3).write(&path).expect("export should succeed");
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert!(engine.material.is_some() && engine.pairwise && engine.threats.any(), "a material export must load as one");

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_screlu_material_forward_pass_agrees_with_tch_through_a_file() {
        // psq_threats_screlu_material at a small width, as the pairwise one: the deltas randomised,
        // exporter (shared + delta over the squares), file under tag 13, loader, f32 forward pass.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-screlu-material-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Material, 16, &[]);
        tch::no_grad(|| {
            for (name, variable) in vs.variables() {
                if name.contains(".delta.") {
                    variable.shallow_clone().copy_(&(Tensor::randn_like(&variable) * 0.3));
                }
            }
        });

        material_network_from(&vs, true, MATERIAL_BUCKETS, 16, 512, 1e-3).write(&path).expect("export should succeed");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), fattorini::nnue::FEATURE_SET_PSQ_THREATS_SCRELU_MATERIAL);
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert!(engine.material.is_some() && engine.screlu && !engine.pairwise && engine.threats.any(), "a screlu material export must load as one");

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_screlu_phase_forward_pass_agrees_with_tch_through_a_file() {
        // psq_threats_screlu_phase, as the material one: the trainer's bucket from the batch's phase
        // column, the engine's from the board, through a file under tag 14.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-screlu-phase-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Phase, 16, &[]);
        tch::no_grad(|| {
            for (name, variable) in vs.variables() {
                if name.contains(".delta.") {
                    variable.shallow_clone().copy_(&(Tensor::randn_like(&variable) * 0.3));
                }
            }
        });

        material_network_from(&vs, true, PHASE_BUCKETS, 16, 512, 1e-3).write(&path).expect("export should succeed");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), fattorini::nnue::FEATURE_SET_PSQ_THREATS_SCRELU_PHASE);
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert_eq!(engine.material.as_ref().map(|material| material.len()), Some(PHASE_BUCKETS));

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_screlu_count_forward_pass_agrees_with_tch_through_a_file() {
        // psq_threats_screlu_count, as the phase one: the trainer's bucket from the batch's count
        // column, the engine's from the board, through a file under tag 15.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-screlu-count-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Count, 16, &[]);
        tch::no_grad(|| {
            for (name, variable) in vs.variables() {
                if name.contains(".delta.") {
                    variable.shallow_clone().copy_(&(Tensor::randn_like(&variable) * 0.3));
                }
            }
        });

        material_network_from(&vs, true, COUNT_BUCKETS, 16, 512, 1e-3).write(&path).expect("export should succeed");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), fattorini::nnue::FEATURE_SET_PSQ_THREATS_SCRELU_COUNT);
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert_eq!(engine.material.as_ref().map(|material| material.len()), Some(COUNT_BUCKETS));

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_screlu_taper_forward_pass_agrees_with_tch_through_a_file() {
        // psq_threats_screlu_taper: the trainer blends its two outputs by the batch's phase column,
        // the engine its two sets by the board's phase, through a file under tag 16. The two sets
        // start from `nn::linear`'s random initialisation, so they differ and a swap shows.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-screlu-taper-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Taper, 16, &[]);

        taper_network_from(&vs, 16, 512, 1e-3).write(&path).expect("export should succeed");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), fattorini::nnue::FEATURE_SET_PSQ_THREATS_SCRELU_TAPER);
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert_eq!(engine.material.as_ref().map(|material| material.len()), Some(TAPER_SETS));

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_kings_forward_pass_agrees_with_tch_through_a_file() {
        // psq_threats_screlu_kings at a small width, the deltas randomised so that every position's
        // kings matter: exporter (shared + delta for each side's stage, the plain output as is),
        // file under tag 17, loader, f32 forward pass, their king flipped on both sides alike.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-screlu-kings-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, HeadShape::Kings, 16, &[8]);
        tch::no_grad(|| {
            for (name, variable) in vs.variables() {
                if name.contains(".delta.") {
                    variable.shallow_clone().copy_(&(Tensor::randn_like(&variable) * 0.3));
                }
            }
        });

        kings_network_from(&vs, 16, &[8], 512, 1e-3).write(&path).expect("export should succeed");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), fattorini::nnue::FEATURE_SET_PSQ_THREATS_SCRELU_KINGS);
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert!(engine.screlu && engine.threats.any() && !engine.pairwise, "a kings export must load as one");
        assert_eq!(engine.stack.as_ref().map(|stack| stack.output.len()), Some(1));

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_screlu_and_pairwise_hidden_forward_passes_agree_with_tch_through_a_file() {
        // psq_threats_screlu_hidden and psq_threats_pairwise_hidden at a small width: exporter (the
        // hidden layer and the output as they are), file under tag 18 or 19, loader, f32 forward pass.
        for (kind, pairwise, tag) in [
            ("screlu", false, fattorini::nnue::FEATURE_SET_PSQ_THREATS_SCRELU_HIDDEN),
            ("pairwise", true, fattorini::nnue::FEATURE_SET_PSQ_THREATS_PAIRWISE_HIDDEN),
        ] {
            let path = std::env::temp_dir()
                .join(format!("fattorini-export-{kind}-hidden-agreement-{}.nnue", std::process::id()))
                .to_str()
                .unwrap()
                .to_string();
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let oracle = Network::with_options(&vs.root(), FeatureSet::PsqThreats, pairwise, !pairwise, HeadShape::Hidden, 16, &[8]);

            hidden_beside_network_from(&vs, pairwise, 16, &[8], 512, 1e-3).write(&path).expect("export should succeed");
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), tag, "{kind}");
            let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
            assert!(
                engine.screlu == !pairwise && engine.pairwise == pairwise && engine.threats.any() && engine.hidden.len() == 1,
                "a {kind} hidden export must load as one"
            );

            for fen in AGREEMENT_POSITIONS {
                let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
                assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
            }
            std::fs::remove_file(&path).ok();
        }
    }

    #[test]
    #[should_panic(expected = "unexpected shape")]
    fn a_pairwise_flag_that_disagrees_with_the_checkpoint_is_refused() {
        let (vs, _) = store(8, &[]);
        let _ = psq_network_from(&vs, true, 8, &[], 0, 0.0);
    }

    #[test]
    fn the_engines_psq_threats_forward_pass_agrees_with_tch_through_a_file() {
        // Emily's shape, (4876 -> 256) x 2 -> 16 -> 1, end to end: trained weights, exporter,
        // file, loader, and the f32 forward pass. The fixtures hold threats of both sides. The
        // search's quantized path cannot meet this tolerance by design; `nnue.rs` tests it exactly
        // against its own from-scratch reference instead.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-psq-threats-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::new(&vs.root(), FeatureSet::PsqThreats, 256, &[16]);

        psq_threats_network_from(&vs, false, 256, &[16], 512, 1e-3).write(&path).expect("export should succeed");
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert!(engine.threats.any() && !engine.pairwise, "a psq_threats export must load as psq_threats");

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_psq_threats_pairwise_forward_pass_agrees_with_tch_through_a_file() {
        // The experiments' shape, (4876 -> 256) x 2 with halves multiplied -> 1, and a small one
        // with a hidden layer: exporter, file, loader, f32 forward pass, threats of both sides.
        for (embedding_dim, hidden_dims) in [(256, &[][..]), (16, &[8][..])] {
            let path = std::env::temp_dir()
                .join(format!("fattorini-export-psq-threats-pairwise-agreement-{embedding_dim}-{}.nnue", std::process::id()))
                .to_str()
                .unwrap()
                .to_string();
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let oracle = Network::with_pairwise(&vs.root(), FeatureSet::PsqThreats, true, embedding_dim, hidden_dims);

            psq_threats_network_from(&vs, true, embedding_dim, hidden_dims, 512, 1e-3).write(&path).expect("export should succeed");
            let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
            assert!(engine.threats.any() && engine.pairwise, "a psq_threats_pairwise export must load as both");

            for fen in AGREEMENT_POSITIONS {
                let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
                assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
            }
            std::fs::remove_file(&path).ok();
        }
    }

    #[test]
    fn the_engines_psq_threats_screlu_forward_pass_agrees_with_tch_through_a_file() {
        // The experiment's shape, (4876 -> 256) x 2 squared -> 1: exporter, file, loader, f32 forward
        // pass, threats of both sides.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-psq-threats-screlu-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let oracle = Network::with_options(&vs.root(), FeatureSet::PsqThreats, false, true, crate::stack_head::HeadShape::Plain, 256, &[]);

        screlu_network_from(&vs, 256, 512, 1e-3).write(&path).expect("export should succeed");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), fattorini::nnue::FEATURE_SET_PSQ_THREATS_SCRELU);
        let fattorini::nnue::Network::Psq(engine, _) = fattorini::nnue::Network::load(&path).expect("the export should load");
        assert!(engine.threats.any() && engine.screlu && !engine.pairwise, "a psq_threats_screlu export must load as one");

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_engines_halfk_forward_pass_agrees_with_tch_through_a_file() {
        // The factorised training network against the folded engine one: exporter, file, loader,
        // f32 forward pass, on positions whose kings stand in many buckets, mirrored and not. With
        // no hidden layer and with two, over the squares and over the products, the first hidden
        // layer's weights drawn beyond psq's bound, which halfk does not keep.
        // Each kind in every king layout, its tag the layout's (`fattorini::nnue`, 3 a layout), the
        // dual head's apart (29 to 31), the dual count head's (32 to 34) and the screlu hidden count
        // head's (38 to 40), whose positions span several piece-count buckets, each bucket's first
        // layer drawn apart.
        use fattorini::nnue::{
            FEATURE_SET_HALFK10_THREATS_PAIRWISE_DUAL, FEATURE_SET_HALFK10_THREATS_PAIRWISE_DUAL_COUNT, FEATURE_SET_HALFK10_THREATS_SCRELU,
            FEATURE_SET_HALFK8_THREATS_PAIRWISE_DUAL, FEATURE_SET_HALFK8_THREATS_PAIRWISE_DUAL_COUNT, FEATURE_SET_HALFK8_THREATS_SCRELU,
            FEATURE_SET_HALFK_THREATS_PAIRWISE_DUAL, FEATURE_SET_HALFK_THREATS_PAIRWISE_DUAL_COUNT, FEATURE_SET_HALFK_THREATS_SCRELU,
            FEATURE_SET_HALFK10_THREATS_SCRELU_DUAL, FEATURE_SET_HALFK8_THREATS_SCRELU_DUAL, FEATURE_SET_HALFK_THREATS_SCRELU_DUAL,
            FEATURE_SET_HALFK10_THREATS_SCRELU_HIDDEN_COUNT, FEATURE_SET_HALFK8_THREATS_SCRELU_HIDDEN_COUNT,
            FEATURE_SET_HALFK_THREATS_SCRELU_HIDDEN_COUNT,
        };
        for (layout, first_tag, dual_tag, dual_count_tag, screlu_dual_tag, hidden_count_tag) in [
            (
                halfk::Layout::Squares,
                FEATURE_SET_HALFK_THREATS_SCRELU,
                FEATURE_SET_HALFK_THREATS_PAIRWISE_DUAL,
                FEATURE_SET_HALFK_THREATS_PAIRWISE_DUAL_COUNT,
                FEATURE_SET_HALFK_THREATS_SCRELU_DUAL,
                FEATURE_SET_HALFK_THREATS_SCRELU_HIDDEN_COUNT,
            ),
            (
                halfk::Layout::Eight,
                FEATURE_SET_HALFK8_THREATS_SCRELU,
                FEATURE_SET_HALFK8_THREATS_PAIRWISE_DUAL,
                FEATURE_SET_HALFK8_THREATS_PAIRWISE_DUAL_COUNT,
                FEATURE_SET_HALFK8_THREATS_SCRELU_DUAL,
                FEATURE_SET_HALFK8_THREATS_SCRELU_HIDDEN_COUNT,
            ),
            (
                halfk::Layout::Ten,
                FEATURE_SET_HALFK10_THREATS_SCRELU,
                FEATURE_SET_HALFK10_THREATS_PAIRWISE_DUAL,
                FEATURE_SET_HALFK10_THREATS_PAIRWISE_DUAL_COUNT,
                FEATURE_SET_HALFK10_THREATS_SCRELU_DUAL,
                FEATURE_SET_HALFK10_THREATS_SCRELU_HIDDEN_COUNT,
            ),
        ] {
        let kinds = [
            (false, HeadShape::Plain, &[][..]),
            (false, HeadShape::Plain, &[16, 32][..]),
            (true, HeadShape::Plain, &[16, 32][..]),
            (true, HeadShape::Dual, &[16, 32][..]),
            (true, HeadShape::DualCount, &[16, 32][..]),
            (false, HeadShape::Dual, &[16, 32][..]),
            (false, HeadShape::HiddenCount, &[16, 32][..]),
        ];
        for (index, (pairwise, head, hidden_dims)) in kinds.into_iter().enumerate() {
            let counted = matches!(head, HeadShape::DualCount | HeadShape::HiddenCount);
            let tag = match head {
                HeadShape::Dual if pairwise => dual_tag,
                HeadShape::Dual => screlu_dual_tag,
                HeadShape::DualCount => dual_count_tag,
                HeadShape::HiddenCount => hidden_count_tag,
                _ => first_tag + index as u32,
            };
            let path = std::env::temp_dir()
                .join(format!("fattorini-export-halfk-agreement-{tag}-{}.nnue", std::process::id()))
                .to_str()
                .unwrap()
                .to_string();
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let state = pairwise || counted || head == HeadShape::Dual;
            let feature_set = if state { FeatureSet::HalfKav2HmState(layout) } else { FeatureSet::HalfKav2Hm(layout) };
            let oracle = Network::with_options(&vs.root(), feature_set, pairwise, !pairwise, head, 32, hidden_dims);
            // The piece rows start at zero; drawn here, so that a row of the wrong bucket, or a factor
            // folded into the wrong row, moves the value.
            tch::no_grad(|| {
                let variables = vs.variables();
                let mut pieces = variables[TRANSFORM_TABLE].narrow(0, 0, layout.halfk_rows() as i64);
                let _ = pieces.uniform_(-0.05, 0.05);
                if let Some(first) = variables.get(FIRST_HIDDEN_WEIGHT) {
                    let _ = first.shallow_clone().uniform_(-3.0, 3.0);
                }
            });

            let network = if counted {
                counted_network_from(&vs, layout, pairwise, head == HeadShape::DualCount, 32, hidden_dims, 512, 1e-3)
            } else {
                halfk_network_from(&vs, layout, pairwise, head == HeadShape::Dual, 32, hidden_dims, 512, 1e-3)
            };
            network.write(&path).expect("export should succeed");
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), tag, "{layout:?}");
            let engine = load_psq(&path);
            assert!(engine.halfk && engine.threats.any() && engine.screlu != engine.pairwise, "a halfk export must load as one");
            assert_eq!(engine.king_layout, layout);
            assert_eq!(engine.pairwise, pairwise);
            if counted {
                assert!(engine.hidden.is_empty() && engine.stack.as_ref().is_some_and(|stack| stack.l1.len() == 8));
            } else {
                assert_eq!(engine.hidden.len(), hidden_dims.len());
            }

            for fen in AGREEMENT_POSITIONS {
                let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
                assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
            }
            std::fs::remove_file(&path).ok();
        }
        }
    }

    #[test]
    fn the_engines_halfk_defence_forward_pass_agrees_with_tch_through_a_file() {
        // The training network with the state and defence rows against the folded engine one, in
        // every king layout, its tag 41, 42 or 43: a defence row read from the wrong place, or the
        // state and defence block folded out of order, moves the value.
        use fattorini::nnue::{
            FEATURE_SET_HALFK10_THREATS_SCRELU_HIDDEN_DEFENCE, FEATURE_SET_HALFK8_THREATS_SCRELU_HIDDEN_DEFENCE,
            FEATURE_SET_HALFK_THREATS_SCRELU_HIDDEN_DEFENCE,
        };
        for (layout, tag) in [
            (halfk::Layout::Squares, FEATURE_SET_HALFK_THREATS_SCRELU_HIDDEN_DEFENCE),
            (halfk::Layout::Eight, FEATURE_SET_HALFK8_THREATS_SCRELU_HIDDEN_DEFENCE),
            (halfk::Layout::Ten, FEATURE_SET_HALFK10_THREATS_SCRELU_HIDDEN_DEFENCE),
        ] {
            let path = std::env::temp_dir()
                .join(format!("fattorini-export-halfk-defence-agreement-{tag}-{}.nnue", std::process::id()))
                .to_str()
                .unwrap()
                .to_string();
            let vs = nn::VarStore::new(tch::Device::Cpu);
            let feature_set = FeatureSet::HalfKav2HmDefence(layout);
            let hidden_dims = [16, 32];
            let oracle = Network::with_options(&vs.root(), feature_set, false, true, HeadShape::Plain, 32, &hidden_dims);
            assert_eq!(oracle.feature_set(), feature_set);
            tch::no_grad(|| {
                let variables = vs.variables();
                let mut pieces = variables[TRANSFORM_TABLE].narrow(0, 0, layout.halfk_rows() as i64);
                let _ = pieces.uniform_(-0.05, 0.05);
                let mut defences =
                    variables[TRANSFORM_TABLE].narrow(0, layout.training_defence_row() as i64, halfk::DEFENCE_ROWS as i64);
                let _ = defences.uniform_(-0.2, 0.2);
                if let Some(first) = variables.get(FIRST_HIDDEN_WEIGHT) {
                    let _ = first.shallow_clone().uniform_(-3.0, 3.0);
                }
            });

            let network = halfk_defence_network_from(&vs, layout, 32, &hidden_dims, 512, 1e-3);
            network.write(&path).expect("export should succeed");
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), tag, "{layout:?}");
            let engine = load_psq(&path);
            assert!(engine.halfk && engine.threats == Threats::Defence && engine.screlu, "{layout:?}: a defence export loads as one");
            assert_eq!(engine.king_layout, layout);
            for fen in AGREEMENT_POSITIONS {
                let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
                assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
            }
            std::fs::remove_file(&path).ok();
        }
    }

    #[test]
    fn the_engines_halfk_full_threats_forward_pass_agrees_with_tch_through_a_file() {
        // The training network with the typed threat rows and their factor rows against the folded
        // engine one, 8 king buckets, tag 45: a typed row folded with the wrong factor, read from
        // the wrong place, or the state rows out of order, moves the value. The typed rows and their
        // factors both made random (training starts the typed rows at zero), so each is checked.
        use fattorini::nnue::FEATURE_SET_HALFK8_FULL_THREATS_SCRELU_HIDDEN;
        let layout = halfk::Layout::Eight;
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-halfk-full-threats-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let feature_set = FeatureSet::HalfKav2HmFull(layout);
        let hidden_dims = [16, 32];
        let oracle = Network::with_options(&vs.root(), feature_set, false, true, HeadShape::Plain, 32, &hidden_dims);
        assert_eq!(oracle.feature_set(), feature_set);
        tch::no_grad(|| {
            let variables = vs.variables();
            let mut pieces = variables[TRANSFORM_TABLE].narrow(0, 0, layout.halfk_rows() as i64);
            let _ = pieces.uniform_(-0.05, 0.05);
            let mut state = variables[TRANSFORM_TABLE].narrow(0, layout.training_rows() as i64, halfk::STATE_ROWS as i64);
            let _ = state.uniform_(-0.2, 0.2);
            let typed_and_factors = (full_threats::ROWS + full_threats::FACTOR_ROWS) as i64;
            let mut typed = variables[TRANSFORM_TABLE].narrow(0, layout.training_full_threat_row() as i64, typed_and_factors);
            let _ = typed.uniform_(-0.1, 0.1);
            if let Some(first) = variables.get(FIRST_HIDDEN_WEIGHT) {
                let _ = first.shallow_clone().uniform_(-3.0, 3.0);
            }
        });

        let network = halfk_full_network_from(&vs, layout, 32, &hidden_dims, 512, 1e-3);
        network.write(&path).expect("export should succeed");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), FEATURE_SET_HALFK8_FULL_THREATS_SCRELU_HIDDEN);
        let engine = load_psq(&path);
        assert!(engine.halfk && engine.threats == Threats::Typed && engine.screlu, "a typed threats export loads as one");
        assert_eq!(engine.king_layout, layout);
        let dim = 32;
        assert!(
            engine.transform[layout.threat_row() * dim..layout.rows() * dim].iter().all(|&weight| weight == 0.0),
            "the untyped threat rows are written as zeros"
        );
        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn psq_agreement_survives_the_round_trip_through_a_file() {
        // The whole chain end to end, which is what the gate actually runs: trained weights ->
        // exporter -> bytes on disk -> engine loader -> forward pass. The test above uses an
        // in-memory `PsqNetwork`, so it would not notice a format that wrote or read a block in
        // the wrong place.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-psq-agreement-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let (vs, oracle) = store(16, &[8]);

        psq_network_from(&vs, false, 16, &[8], 512, 1e-3).write(&path).expect("export should succeed");
        let engine = load_psq(&path);

        for fen in AGREEMENT_POSITIONS {
            let (board, _) = Board::from_fen(fen).expect("fixture FENs are valid");
            assert_agrees(engine.evaluate_pawns(&board), oracle_value(&oracle, &board), fen);
        }
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_psq_agreement_test_would_notice_swapped_perspectives() {
        // A mistake specific to two perspectives: concatenating the two accumulators in the wrong
        // order. Evaluating the engine with its accumulators swapped must disagree with tch on some
        // position. The weights are random and unseeded (`tch::manual_seed` is one global the
        // parallel tests share), and a draw whose hidden layer saturates everywhere answers the same
        // value whatever its input, swapped or not (seen 2026-10-22): such a draw is drawn again.
        let boards: Vec<Board> = AGREEMENT_POSITIONS.iter().map(|fen| Board::from_fen(fen).unwrap().0).collect();
        for _ in 0..10 {
            let (vs, oracle) = store(16, &[8]);
            let truths: Vec<f32> = boards.iter().map(|board| oracle_value(&oracle, board)).collect();
            if truths.iter().all(|truth| (truth - truths[0]).abs() <= 1e-6) {
                continue;
            }
            let engine = psq_network_from(&vs, false, 16, &[8], 0, 0.0);
            let noticed = boards.iter().zip(&truths).any(|(board, &truth)| {
                let side_to_move = board.side_to_move();
                let own = engine.refresh(board, side_to_move);
                let opponent = engine.refresh(board, side_to_move.opposite());
                let swapped = engine.evaluate_accumulators(&opponent, &own);
                (swapped - truth).abs() > 1e-4 * truth.abs().max(1.0)
            });
            assert!(noticed, "swapped perspectives agreed with tch on every position -- the agreement test cannot tell");
            return;
        }
        panic!("ten random networks in a row answered every position alike");
    }

    /// A halfk network whose every transform parameter is `value`, folded as the export folds it
    /// (each real row plus its factor row, so every lane at `value + 37 * 2 * value` in the worst
    /// case), then quantized as the engine does at load.
    fn quantize_halfk_at(value: f64) -> Result<(), String> {
        let vs = nn::VarStore::new(tch::Device::Cpu);
        let _ = Network::with_options(&vs.root(), FeatureSet::HalfKav2Hm(halfk::Layout::Squares), false, true, HeadShape::Plain, 8, &[]);
        tch::no_grad(|| {
            for name in [TRANSFORM_TABLE, TRANSFORM_BIAS] {
                let _ = vs.variables()[name].shallow_clone().fill_(value);
            }
        });
        let network = halfk_network_from(&vs, halfk::Layout::Squares, false, false, 8, &[], 0, 0.0);
        fattorini::nnue::QuantizedPsqNetwork::quantize(&network).map(|_| ())
    }

    #[test]
    fn a_transform_at_its_training_bound_always_quantizes() {
        use super::super::nnue_network::TRANSFORM_BOUND;
        // halfk is the worst case of every architecture (its folded rows are two parameters each):
        // at the bound, positive or negative, the engine must accept it.
        for value in [TRANSFORM_BOUND, -TRANSFORM_BOUND] {
            quantize_halfk_at(value).unwrap_or_else(|message| panic!("refused at {value}: {message}"));
        }
        // The check can fail: a little past the margin the bound leaves, the same network is refused.
        assert!(quantize_halfk_at(1.8).is_err(), "1.8 should overflow i16 when folded");
    }

    #[test]
    fn the_agreement_test_would_actually_notice_a_scrambled_transform() {
        // A test that only ever passes proves nothing, so this checks the check: reading the
        // transform in the wrong layout (the table's transpose, the layout it had before 2026-12-01)
        // is the single most likely real mistake on this path, and it produces a file of exactly the
        // right size full of misplaced weights. Reconstructing that mistake here must make the
        // comparison fail.
        // The weights are random and unseeded, and a draw whose hidden layers saturate answers the
        // same value whatever its input (seen 2026-11-26): such a draw is drawn again.
        let embedding_dim = 16;
        let hidden_dims = [12, 8];
        let boards: Vec<Board> = AGREEMENT_POSITIONS.iter().map(|fen| Board::from_fen(fen).unwrap().0).collect();
        for _ in 0..10 {
            let (vs, oracle) = store(embedding_dim, &hidden_dims);
            let truths: Vec<f32> = boards.iter().map(|board| oracle_value(&oracle, board)).collect();
            if truths.iter().all(|truth| (truth - truths[0]).abs() <= 1e-6) {
                continue;
            }
            let mut engine = psq_network_from(&vs, false, embedding_dim, &hidden_dims, 0, 0.0);
            engine.transform = values(&parameter(&vs.variables(), TRANSFORM_TABLE).tr());
            let noticed = boards
                .iter()
                .zip(&truths)
                .any(|(board, &truth)| (engine.evaluate_pawns(board) - truth).abs() > 1e-4 * truth.abs().max(1.0));
            assert!(
                noticed,
                "a transposed transform agreed with tch on every position -- the agreement test cannot tell \
                 the two apart, so it is not testing what it claims to"
            );
            return;
        }
        panic!("ten random networks in a row answered every position alike");
    }

    #[test]
    fn the_transform_comes_out_row_for_row() {
        // The table is the engine's layout, `[ROWS, embedding_dim]`, so the export copies it as it
        // is: `[embedding_dim, ROWS]` holds the same count of floats, so a stray transpose would
        // produce a perfectly well-formed file whose weights are scrambled. Checked exhaustively at a
        // small width rather than spot-checked.
        let embedding_dim = 3;
        let (vs, _) = store(embedding_dim, &[4]);
        let table = parameter(&vs.variables(), TRANSFORM_TABLE).shallow_clone();
        assert_eq!(table.size(), [psq::ROWS as i64, embedding_dim]);
        let trained = values(&table);

        let network = psq_network_from(&vs, false, embedding_dim, &[4], 512, 1e-3);

        for row in 0..psq::ROWS {
            for column in 0..embedding_dim as usize {
                let index = row * embedding_dim as usize + column;
                assert_eq!(network.transform[index], trained[index], "transform mismatch at row {row}, column {column}");
            }
        }
    }

    #[test]
    fn an_old_layout_checkpoint_exports_the_same_file_as_its_twin() {
        // A checkpoint written before the transform became a table (`transform.weight`,
        // `[embedding, rows]`) and the same network in today's layout export byte for byte the same
        // `.nnue`: the upgrade on load (`load_store`) is the whole of the change for old networks.
        let dir = std::env::temp_dir();
        let pid = std::process::id();
        let (old_path, twin_nnue, old_nnue) = (
            dir.join(format!("fattorini-export-old-layout-{pid}.vs")),
            dir.join(format!("fattorini-export-old-layout-twin-{pid}.nnue")),
            dir.join(format!("fattorini-export-old-layout-old-{pid}.nnue")),
        );
        let (old_path, twin_nnue, old_nnue) = (old_path.to_str().unwrap(), twin_nnue.to_str().unwrap(), old_nnue.to_str().unwrap());

        let (vs, _) = store(16, &[8]);
        psq_network_from(&vs, false, 16, &[8], 512, 1e-3).write(twin_nnue).expect("export should succeed");
        let old_layout: Vec<(String, Tensor)> = vs
            .variables()
            .into_iter()
            .map(|(name, tensor)| if name == TRANSFORM_TABLE { (OLD_TRANSFORM_WEIGHT.to_string(), tensor.tr().contiguous()) } else { (name, tensor) })
            .collect();
        Tensor::save_multi(&old_layout, old_path).unwrap();

        let (mut loaded, _) = store(16, &[8]);
        load_store(&mut loaded, old_path).unwrap();
        psq_network_from(&loaded, false, 16, &[8], 512, 1e-3).write(old_nnue).expect("export should succeed");
        let same = std::fs::read(twin_nnue).unwrap() == std::fs::read(old_nnue).unwrap();
        for path in [old_path, twin_nnue, old_nnue] {
            std::fs::remove_file(path).ok();
        }
        assert!(same, "an old-layout checkpoint exported differently from its twin");
    }

    #[test]
    fn every_value_head_layer_arrives_with_its_declared_shape() {
        let (vs, _) = store(8, &[6, 4]);
        let network = psq_network_from(&vs, false, 8, &[6, 4], 0, 0.0);

        assert_eq!(network.embedding_dim, 8);
        assert_eq!(network.hidden.len(), 2);
        assert_eq!((network.hidden[0].in_dim, network.hidden[0].out_dim), (16, 6));
        assert_eq!((network.hidden[1].in_dim, network.hidden[1].out_dim), (6, 4));
        assert_eq!((network.output.in_dim, network.output.out_dim), (4, 1));
    }

    #[test]
    #[should_panic(expected = "beyond the bound")]
    fn a_first_hidden_weight_beyond_the_bound_is_refused() {
        let (vs, _) = store(8, &[4]);
        tch::no_grad(|| {
            let _ = vs.variables()[FIRST_HIDDEN_WEIGHT].get(0).get(0).fill_(2.5);
        });
        let _ = psq_network_from(&vs, false, 8, &[4], 0, 0.0);
    }

    #[test]
    fn an_exported_network_survives_a_write_and_a_load() {
        // Ties this module to the format: what the exporter builds has to be something
        // `Network::load` accepts, including every shape agreement `validate` enforces.
        let path = std::env::temp_dir()
            .join(format!("fattorini-export-round-trip-{}.nnue", std::process::id()))
            .to_str()
            .unwrap()
            .to_string();
        let (vs, _) = store(8, &[6, 4]);
        let network = psq_network_from(&vs, false, 8, &[6, 4], 80896, 1e-3);

        network.write(&path).expect("an exported network should be writable");
        assert_eq!(load_psq(&path), network);

        std::fs::remove_file(&path).ok();
    }
}
