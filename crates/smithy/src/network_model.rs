//! The NNUE network in training: one model, built from `fattorini::network::spec::Architecture`,
//! reading `network_batch::Batch`; and what every network's training shares, the loss and loading a
//! checkpoint.
//!
//! The forward pass, in the spec's order:
//!
//! 1. **Transform:** each side's training rows summed from `transform.table` (`embedding_bag`), plus
//!    `transform.bias`, clipped to `[0, 1]`.
//! 2. **Transform output:** screlu squares each lane (the head reads `2 * embedding_dim` values, the
//!    side to move's first); pairwise multiplies each side's first half by its second (the head reads
//!    `embedding_dim`).
//! 3. **Head:** each hidden layer, clipped to `[0, 1]`, then the output, in pawns. Every layer is one
//!    tensor `[sets, out, in]`, a weight set per piece-count set (`Architecture::head_sets`, 1 without
//!    piece counts), each position through its own set's.

use tch::{nn, Kind, Tensor};

use super::adamw::Bound;
use super::network_batch::Batch;
use fattorini::labels::S_PAWNS;
use fattorini::network::file;
use fattorini::network::rows::factor_row;
use fattorini::network::spec::{Architecture, Core, TransformOutput};

/// The loss every network trains on, from its evaluation in pawns and the label `t` in `[-1, 1]`:
/// the binary cross entropy of `sigma(y / S)` against the expected score `(t + 1) / 2`, computed from
/// the logit `y / S` for numerical stability. Its gradient on the pawns is `(sigma(y / S) - (t + 1) / 2)
/// / S`: bounded, never zero while the prediction is wrong, so every position keeps a gradient, and a
/// decisive label (`t = ±1`) pushes the output ever more weakly as it grows, never to a finite optimum.
/// S is the attempt's unit in pawns, `s_pawns`. The transformer trains on it too.
pub fn bce_loss(pawns: &Tensor, label: &Tensor, s_pawns: f64) -> Tensor {
    (pawns / s_pawns).binary_cross_entropy_with_logits(&((label + 1.0) / 2.0), None::<Tensor>, None::<Tensor>, tch::Reduction::Mean)
}

/// The bound the transform, weights and bias, is kept within in training, so that the engine's `i16`
/// quantization can never refuse it (the developer, 2026-11-16: safety by construction). An exported
/// row is its trained row plus its factor row, so a lane of a few dozen active rows reaches a few
/// dozen times twice the bound; trained weights stay far below it, so the bound guarantees without
/// regularising.
pub const TRANSFORM_BOUND: f64 = 1.5;

/// The bound of the threat rows and of the threat factor rows, each, within the transform's: the
/// engine stores threat rows in `i8` at a fixed scale of 255, and an exported threat row is its row
/// plus its factor row, so each within 127/510 keeps the sum within 127/255, `i8` by construction.
/// Each part clamped on its own, as Bullet clips its factoriser and its bucketed weights; an even
/// split, Bullet's one clip for both.
pub const THREAT_BOUND: f64 = 127.0 / 510.0;

/// Loads the checkpoint at `path` into `vs`: every variable of `vs` copied from its name, a missing or
/// misshapen one an error. Every checkpoint, the transformer's too, is loaded through it.
pub fn load_store(vs: &mut nn::VarStore, path: &str) -> Result<(), String> {
    let tensors: std::collections::HashMap<String, Tensor> =
        Tensor::load_multi(path).map_err(|error| format!("failed to load {path}: {error}"))?.into_iter().collect();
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

/// The fan-in a fresh transform is drawn for, whatever its real row count: 4,876, the old psq_threats
/// table's width, which the champion's start was scaled to. Drawn at a table's own training rows
/// (over 100,000 here) every weight would start near zero.
const START_FAN_IN: f64 = 4_876.0;

/// One layer of the head, every set's weights at once.
struct Layer {
    /// `[sets, out, in]`.
    weight: Tensor,
    /// `[sets, out]`.
    bias: Tensor,
}

impl Layer {
    /// A layer under `path`, every set starting as the same draw within libtorch's linear bound,
    /// `1 / sqrt(in)`, as nnue-pytorch starts its layer stacks; each set then learns from its own
    /// positions.
    fn new(path: &nn::Path, sets: i64, inputs: i64, outputs: i64) -> Layer {
        let weight = path.zeros("weight", &[sets, outputs, inputs]);
        let bias = path.zeros("bias", &[sets, outputs]);
        let bound = 1.0 / (inputs as f64).sqrt();
        tch::no_grad(|| {
            let options = (Kind::Float, weight.device());
            let one_weight = Tensor::empty([outputs, inputs], options).uniform_(-bound, bound);
            let one_bias = Tensor::empty([outputs], options).uniform_(-bound, bound);
            weight.shallow_clone().copy_(&one_weight.unsqueeze(0).expand([sets, outputs, inputs], false));
            bias.shallow_clone().copy_(&one_bias.unsqueeze(0).expand([sets, outputs], false));
        });
        Layer { weight, bias }
    }

    /// `x` `[positions, in]` through each position's own set (`set`, `Int64 [positions]`):
    /// `[positions, out]`. Every set's output computed at once, each position's gathered.
    fn forward(&self, x: &Tensor, set: &Tensor) -> Tensor {
        let (positions, inputs) = (x.size()[0], x.size()[1]);
        let (sets, outputs) = (self.weight.size()[0], self.weight.size()[1]);
        let every_set = x.matmul(&self.weight.reshape([sets * outputs, inputs]).tr()).view([positions, sets, outputs]);
        let index = set.view([positions, 1, 1]).expand([positions, 1, outputs], false);
        every_set.gather(1, &index, false).squeeze_dim(1) + self.bias.index_select(0, set)
    }
}

/// The model. Its parameters, by name: `transform.table` `[training rows, embedding_dim]`,
/// `transform.bias` `[embedding_dim]`, `head.layer{i}.weight` and `.bias` for each hidden layer,
/// `head.output.weight` and `.bias`.
pub struct Network {
    architecture: Architecture,
    table: Tensor,
    bias: Tensor,
    hidden: Vec<Layer>,
    output: Layer,
    /// The unit, S in pawns, the losses read the output through: Elo's unless the attempt's config
    /// says otherwise (`with_s`).
    s_pawns: f64,
}

impl Network {
    /// A fresh network of `architecture` under `vs`. The transform drawn as `nn::linear` would for a
    /// fan-in of `START_FAN_IN`; then, factorised, every row that has a factor starts at zero, so that
    /// it begins as its factor and learns only how it differs: halfk's piece rows (a rare king bucket
    /// keeps the factor's weights until its own data moves it, Stockfish's choice) and every typed
    /// threat row (a rare attacker and target pair likewise). Loading a checkpoint overwrites all of it.
    pub fn new(vs: &nn::Path, architecture: &Architecture) -> Network {
        let rows = architecture.rows();
        let embedding_dim = architecture.embedding_dim as i64;
        let transform = vs / "transform";
        let weight_bound = (6.0 / START_FAN_IN).sqrt();
        let bias_bound = 1.0 / START_FAN_IN.sqrt();
        let table =
            transform.var("table", &[rows.training_rows() as i64, embedding_dim], nn::Init::Uniform { lo: -weight_bound, up: weight_bound });
        let bias = transform.var("bias", &[embedding_dim], nn::Init::Uniform { lo: -bias_bound, up: bias_bound });
        tch::no_grad(|| {
            if matches!(architecture.core, Core::Halfk(_)) {
                let _ = table.narrow(0, 0, rows.pieces as i64).zero_();
            }
            if architecture.threats {
                let _ = table.narrow(0, rows.threat_row() as i64, rows.threats as i64).zero_();
            }
        });

        let head = vs / "head";
        let sets = architecture.head_sets() as i64;
        let mut inputs = architecture.head_inputs() as i64;
        let mut hidden = Vec::new();
        for (index, &width) in architecture.head.hidden.iter().enumerate() {
            hidden.push(Layer::new(&(&head / format!("layer{index}")), sets, inputs, width as i64));
            inputs = width as i64;
        }
        let output = Layer::new(&(&head / "output"), sets, inputs, 1);
        Network { architecture: architecture.clone(), table, bias, hidden, output, s_pawns: S_PAWNS }
    }

    /// This network trained in the unit `s_pawns` (`NetConfig::s_pawns`), not Elo's.
    pub fn with_s(mut self, s_pawns: f64) -> Network {
        self.s_pawns = s_pawns;
        self
    }

    /// What training keeps within a bound (`AdamW::bound`): the transform alone, so the engine's
    /// quantization can never refuse it, its bias and its rows within `TRANSFORM_BOUND`, but the threat
    /// rows and the threat factor rows within `THREAT_BOUND`. The table's bounds are disjoint blocks of
    /// rows covering it, so each weight is clamped once a step, as Bullet clamps each weight once,
    /// inside its update: a whole-table bound under the threat blocks' would clamp most of the table
    /// twice (about 5% of a halfk round, 2026-12-04), for the same weights. The head is not bounded:
    /// how the engine quantizes it is the engine's step to decide.
    pub fn weight_bounds(&self) -> Vec<Bound> {
        let table = "transform.table";
        let mut bounds = vec![Bound::whole("transform.bias", TRANSFORM_BOUND)];
        if !self.architecture.threats {
            bounds.push(Bound::whole(table, TRANSFORM_BOUND));
            return bounds;
        }
        let rows = self.architecture.rows();
        let blocks = [
            (0..rows.threat_row(), TRANSFORM_BOUND),
            (rows.threat_row()..rows.engine_rows(), THREAT_BOUND),
            (rows.piece_factor_row()..rows.threat_factor_row(), TRANSFORM_BOUND),
            (rows.threat_factor_row()..rows.training_rows(), THREAT_BOUND),
        ];
        // psq has no piece factor: its block is empty, and a bound covers at least one row.
        bounds.extend(blocks.into_iter().filter(|(block, _)| !block.is_empty()).map(|(block, limit)| Bound::rows(table, block, limit)));
        bounds
    }

    /// The loss one training step descends, and the test loss alike: `bce_loss` on the pawns against
    /// the batch's labels, in this network's unit.
    pub fn loss(&self, batch: &Batch) -> Tensor {
        bce_loss(&self.pawns(batch), &batch.labels, self.s_pawns)
    }

    /// The evaluation in pawns, from the side to move's view: `[positions, 1]`, unbounded.
    pub fn pawns(&self, batch: &Batch) -> Tensor {
        // One `embedding_bag` sums every bag, the side to move's then the other side's: the gather and
        // the sum fused, the table read as it is stored, a row a feature.
        let (sums, _, _, _) = Tensor::embedding_bag(&self.table, batch.features(), batch.offsets(), false, 0, false, None::<Tensor>, false);
        let positions = batch.positions();
        let both = (sums + &self.bias).clamp(0.0, 1.0);
        self.head(both.narrow(0, 0, positions), both.narrow(0, positions, positions), batch)
    }

    /// `pawns` through a dense matmul over every row, the reference the sparse transform is tested
    /// against.
    #[cfg(test)]
    pub fn dense_pawns(&self, batch: &Batch) -> Tensor {
        let (us, them) = batch.dense(self.table.size()[0]);
        let transform = |rows: &Tensor| (rows.matmul(&self.table) + &self.bias).clamp(0.0, 1.0);
        self.head(transform(&us), transform(&them), batch)
    }

    /// The network as a file holds it (`fattorini::network::file`): the engine's rows alone, each with
    /// its factor row folded in (`rows::factor_row`), the factors dropped; each head set sliced from
    /// its layers' tensors.
    pub fn export(&self) -> file::Network {
        let floats = |tensor: &Tensor| Vec::<f32>::try_from(tensor.to_device(tch::Device::Cpu).contiguous().view([-1])).expect("f32 weights");
        let architecture = &self.architecture;
        let width = architecture.embedding_dim;
        let training = floats(&self.table);
        let engine_rows = architecture.rows().engine_rows();
        let mut table = training[..engine_rows * width].to_vec();
        for row in 0..engine_rows {
            if let Some(factor) = factor_row(architecture, row) {
                let factor = &training[factor * width..(factor + 1) * width];
                for (weight, shared) in table[row * width..(row + 1) * width].iter_mut().zip(factor) {
                    *weight += shared;
                }
            }
        }
        let head = (0..architecture.head_sets() as i64)
            .map(|set| {
                self.hidden
                    .iter()
                    .chain([&self.output])
                    .map(|layer| {
                        let weight = layer.weight.get(set);
                        let (outputs, inputs) = (weight.size()[0] as usize, weight.size()[1] as usize);
                        file::Layer { inputs, outputs, weight: floats(&weight), bias: floats(&layer.bias.get(set)) }
                    })
                    .collect()
            })
            .collect();
        file::Network { architecture: architecture.clone(), bias: floats(&self.bias), table, head }
    }

    /// The transform output and the head, from each side's clipped transform `[positions, embedding]`.
    fn head(&self, us: Tensor, them: Tensor, batch: &Batch) -> Tensor {
        let output = |side: Tensor| match self.architecture.transform_output {
            TransformOutput::Screlu => side.square(),
            TransformOutput::Pairwise => {
                let half = side.size()[1] / 2;
                side.narrow(1, 0, half) * side.narrow(1, half, half)
            }
        };
        let mut x = Tensor::cat(&[output(us), output(them)], 1);
        let set = if self.architecture.head.piece_counts { batch.sets().shallow_clone() } else { batch.sets().zeros_like() };
        for layer in &self.hidden {
            x = layer.forward(&x, &set).clamp(0.0, 1.0);
        }
        self.output.forward(&x, &set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::cache::CacheRecord;
    use super::super::network_batch::{host_batch, upload};
    use fattorini::board::Board;
    use fattorini::features::extract_canonical;
    use fattorini::network::spec::Head;
    use tch::Device;

    const POSITIONS: [&str; 4] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/ppp2ppp/2n1bn2/3pp3/3PP3/2N1BN2/PPP2PPP/R3K2R w KQkq d6 0 8",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b KQkq - 0 1",
        "8/5k2/8/3P4/8/8/2K5/8 b - - 0 1",
    ];

    fn batch(architecture: &Architecture) -> Batch {
        let records: Vec<CacheRecord> =
            POSITIONS.iter().map(|fen| CacheRecord::new(extract_canonical(&Board::from_fen(fen).unwrap().0), 0.3)).collect();
        upload(&host_batch(&records, architecture), Device::Cpu)
    }

    fn architecture(core: Core, threats: bool, transform_output: TransformOutput, hidden: Vec<usize>, piece_counts: bool) -> Architecture {
        Architecture { core, threats, embedding_dim: 8, transform_output, head: Head { hidden, piece_counts } }
    }

    /// psq_v1's and halfk_v1's shapes (narrow), and the variants: pairwise, piece counts, no threats,
    /// 10 and 32 buckets.
    fn variants() -> Vec<Architecture> {
        let halfk = |buckets| Core::halfk(buckets).unwrap();
        vec![
            architecture(Core::Psq, true, TransformOutput::Screlu, Vec::new(), false),
            architecture(halfk(8), true, TransformOutput::Screlu, vec![4, 4], false),
            architecture(halfk(10), false, TransformOutput::Pairwise, vec![4, 4], true),
            architecture(halfk(32), true, TransformOutput::Screlu, vec![4], true),
            architecture(Core::Psq, false, TransformOutput::Pairwise, Vec::new(), true),
        ]
    }

    #[test]
    fn every_variant_gives_one_finite_value_a_position_and_names_its_parameters() {
        for architecture in variants() {
            let vs = nn::VarStore::new(Device::Cpu);
            let network = Network::new(&vs.root(), &architecture);
            let pawns = network.pawns(&batch(&architecture));
            assert_eq!(pawns.size(), [POSITIONS.len() as i64, 1], "{}", architecture.notation());
            assert!(pawns.isfinite().all().int64_value(&[]) == 1, "{}", architecture.notation());
            let variables = vs.variables();
            let sets = architecture.head_sets() as i64;
            assert_eq!(variables["transform.table"].size(), [architecture.rows().training_rows() as i64, 8]);
            assert_eq!(variables["transform.bias"].size(), [8]);
            let mut inputs = architecture.head_inputs() as i64;
            for (index, &width) in architecture.head.hidden.iter().enumerate() {
                assert_eq!(variables[&format!("head.layer{index}.weight")].size(), [sets, width as i64, inputs]);
                assert_eq!(variables[&format!("head.layer{index}.bias")].size(), [sets, width as i64]);
                inputs = width as i64;
            }
            assert_eq!(variables["head.output.weight"].size(), [sets, 1, inputs]);
            assert_eq!(variables.len(), 4 + 2 * architecture.head.hidden.len(), "nothing else");
        }
    }

    #[test]
    fn the_sparse_transform_computes_and_differentiates_as_the_dense_one() {
        for architecture in [&variants()[0], &variants()[1], &variants()[2]] {
            let vs = nn::VarStore::new(Device::Cpu);
            let network = Network::new(&vs.root(), architecture);
            // A fresh network's zeroed rows would hide a wrong row: every row drawn.
            tch::no_grad(|| {
                let _ = network.table.shallow_clone().uniform_(-0.2, 0.3);
            });
            let batch = batch(architecture);
            let gradients = |pawns: Tensor| {
                for (_, mut variable) in vs.variables() {
                    variable.zero_grad();
                }
                pawns.sum(Kind::Float).backward();
                let mut grads: Vec<(String, Tensor)> = vs.variables().into_iter().map(|(name, value)| (name, value.grad().copy())).collect();
                grads.sort_by(|a, b| a.0.cmp(&b.0));
                grads
            };
            let sparse = network.pawns(&batch);
            let dense = network.dense_pawns(&batch);
            assert!(sparse.allclose(&dense, 1e-5, 1e-6, false), "{}", architecture.notation());
            let sparse_grads = gradients(sparse);
            let dense_grads = gradients(dense);
            for ((name, sparse), (_, dense)) in sparse_grads.iter().zip(&dense_grads) {
                assert!(sparse.allclose(dense, 1e-5, 1e-6, false), "{}: {name}", architecture.notation());
            }
        }
    }

    #[test]
    fn with_piece_counts_each_position_reads_its_own_set_and_trains_only_it() {
        let architecture = architecture(Core::halfk(8).unwrap(), true, TransformOutput::Screlu, vec![4], true);
        let vs = nn::VarStore::new(Device::Cpu);
        let network = Network::new(&vs.root(), &architecture);
        let batch = batch(&architecture);
        let sets: Vec<i64> = Vec::try_from(batch.sets()).unwrap();
        assert_eq!(sets, vec![7, 6, 7, 0], "the test's premise: three sets (32, 28, 32 and 3 pieces)");
        // Every hidden unit at 0.5, inside its clamp, so that a loss always reaches the output's
        // weights: drawn at random, a set's few units could all clamp to 0 on a position, and the
        // test would pass or fail with the draws (other tests share libtorch's generator).
        tch::no_grad(|| {
            let _ = network.hidden[0].weight.shallow_clone().zero_();
            let _ = network.hidden[0].bias.shallow_clone().fill_(0.5);
        });
        let before = network.pawns(&batch);
        // Changing set 0's output moves the ending alone.
        tch::no_grad(|| {
            let _ = network.output.bias.get(0).shallow_clone().g_add_scalar_(1.0);
        });
        let moved = (network.pawns(&batch) - &before).abs().view([-1]);
        let moved: Vec<f32> = Vec::try_from(moved).unwrap();
        assert!(moved[..3].iter().all(|&delta| delta == 0.0) && (moved[3] - 1.0).abs() < 1e-6, "{moved:?}");
        // A loss reaches sets 0, 6 and 7 alone.
        network.loss(&batch).backward();
        let grad = network.output.weight.grad().abs().sum_dim_intlist([1, 2].as_slice(), false, Kind::Float);
        let grad: Vec<f32> = Vec::try_from(grad).unwrap();
        for (set, value) in grad.iter().enumerate() {
            assert_eq!(*value > 0.0, matches!(set, 0 | 6 | 7), "set {set}: {value}");
        }
    }

    #[test]
    fn without_piece_counts_one_set_serves_every_position() {
        let architecture = &variants()[1];
        let vs = nn::VarStore::new(Device::Cpu);
        let network = Network::new(&vs.root(), architecture);
        assert_eq!(network.output.weight.size()[0], 1);
        assert_eq!(network.pawns(&batch(architecture)).size(), [POSITIONS.len() as i64, 1], "sets 0 and 7 both read set 0");
    }

    /// The trainer's forward pass and the reference evaluation through a written and read file agree,
    /// for every variant, on every position from both sides to move. Every weight drawn, the factor
    /// rows included, so a factor left unfolded, a row misplaced, a block out of order or the sides
    /// swapped would each fail it.
    #[test]
    fn the_exported_file_evaluates_as_the_trainer_does() {
        use fattorini::network::reference;
        for architecture in variants() {
            let vs = nn::VarStore::new(Device::Cpu);
            let network = Network::new(&vs.root(), &architecture);
            tch::no_grad(|| {
                for (name, mut variable) in vs.variables() {
                    let bound = if name.starts_with("transform") { 0.05 } else { 0.5 };
                    let _ = variable.uniform_(-bound, bound);
                }
            });
            let exported = file::read(&file::write(&network.export())).expect("a written file reads back");
            let trainer: Vec<f32> = Vec::try_from(network.pawns(&batch(&architecture)).view([-1])).unwrap();
            for (fen, trainer) in POSITIONS.iter().zip(trainer) {
                let reference = reference::evaluate(&exported, &Board::from_fen(fen).unwrap().0);
                assert!((reference - trainer).abs() < 1e-4, "{}: {fen}: reference {reference}, trainer {trainer}", architecture.notation());
            }
        }
    }

    #[test]
    fn a_fresh_network_starts_factorised() {
        for architecture in variants() {
            let vs = nn::VarStore::new(Device::Cpu);
            let network = Network::new(&vs.root(), &architecture);
            let rows = architecture.rows();
            let block_is_zero = |first: usize, count: usize| {
                network.table.narrow(0, first as i64, count as i64).abs().max().double_value(&[]) == 0.0
            };
            let halfk = matches!(architecture.core, Core::Halfk(_));
            assert_eq!(block_is_zero(0, rows.pieces), halfk, "{}: pieces zero for halfk alone", architecture.notation());
            assert!(!block_is_zero(rows.state_row(), rows.state), "{}", architecture.notation());
            if architecture.threats {
                assert!(block_is_zero(rows.threat_row(), rows.threats), "{}", architecture.notation());
                assert!(!block_is_zero(rows.threat_factor_row(), rows.threat_factor), "{}", architecture.notation());
            }
            if halfk {
                assert!(!block_is_zero(rows.piece_factor_row(), rows.piece_factor), "{}", architecture.notation());
            }
            let bound = (6.0 / START_FAN_IN).sqrt();
            assert!(network.table.abs().max().double_value(&[]) <= bound, "{}", architecture.notation());
        }
    }

    #[test]
    fn the_threat_rows_and_their_factors_are_bounded_so_their_sum_fits_i8() {
        for architecture in variants() {
            let vs = nn::VarStore::new(Device::Cpu);
            let network = Network::new(&vs.root(), &architecture);
            let rows = architecture.rows();
            let notation = architecture.notation();
            let bounds = network.weight_bounds();
            assert_eq!(bounds[0], Bound::whole("transform.bias", TRANSFORM_BOUND), "{notation}");
            if !architecture.threats {
                assert_eq!(bounds[1..], [Bound::whole("transform.table", TRANSFORM_BOUND)], "{notation}");
                continue;
            }
            // Every table row bounded exactly once, threat and threat factor rows at `THREAT_BOUND`,
            // the others at `TRANSFORM_BOUND`.
            let mut limits: Vec<Vec<f64>> = vec![Vec::new(); rows.training_rows()];
            for bound in &bounds[1..] {
                assert_eq!(bound.name, "transform.table", "{notation}");
                for row in bound.rows.clone().expect("a block of rows") {
                    limits[row].push(bound.limit);
                }
            }
            for (row, limit) in limits.iter().enumerate() {
                let threat = (rows.threat_row()..rows.engine_rows()).contains(&row) || row >= rows.threat_factor_row();
                let expected = if threat { THREAT_BOUND } else { TRANSFORM_BOUND };
                assert_eq!(limit, &vec![expected], "{notation}: row {row}");
            }
            // A row and its factor, both at the bound, quantize to 127 at the engine's 255.
            assert_eq!((2.0 * THREAT_BOUND as f32 * 255.0).round(), 127.0, "{notation}");
        }
        assert!(variants().iter().any(|architecture| architecture.threats), "a threats variant is covered");
        assert!(variants().iter().any(|architecture| !architecture.threats), "a variant without threats is covered");
    }

    /// Every weight pushed outward at a rate of 1 until it sits on its bound, then exported and
    /// quantized as the engine loads it: with the network's bounds every threat weight lands on 127
    /// and loads; with the threat blocks widened to the transform's bound it is refused, so this test
    /// would see a bound on the wrong rows, a factor left unbounded or a scale the engine does not
    /// share.
    #[test]
    fn a_network_trained_to_its_bounds_loads_in_the_engine() {
        use fattorini::network::quantized::Quantized;

        for architecture in variants().into_iter().filter(|architecture| architecture.threats) {
            for with_threat_bounds in [true, false] {
                let vs = nn::VarStore::new(Device::Cpu);
                let network = Network::new(&vs.root(), &architecture);
                let mut optimizer = crate::adamw::AdamW::new(&vs, 1.0);
                for mut bound in network.weight_bounds() {
                    if !with_threat_bounds && bound.limit == THREAT_BOUND {
                        bound.limit = TRANSFORM_BOUND;
                    }
                    optimizer.bound(bound);
                }
                for _ in 0..3 {
                    optimizer.zero_grad();
                    let loss = vs.trainable_variables().iter().map(|variable| variable.sum(Kind::Float)).fold(Tensor::from(0.0f32), |sum, term| sum - term);
                    loss.backward();
                    optimizer.step();
                }
                let notation = architecture.notation();
                match Quantized::from(&network.export()) {
                    Ok(quantized) => {
                        assert!(with_threat_bounds, "{notation}: loaded without the threat bounds");
                        assert_eq!(quantized.threat_table.iter().max(), Some(&127), "{notation}: the threats on their bound");
                    }
                    Err(problem) => {
                        assert!(!with_threat_bounds, "{notation}: refused with its bounds: {problem}");
                        assert!(problem.contains("beyond i8"), "{notation}: {problem}");
                    }
                }
            }
        }
    }
}
