//! The network's sections of a forge config, `configs/<name>.yaml` (`preprocessing_config::net_config_path`),
//! one file holding the forge's own keys beside them (the smithy's `load_config`), parsed via
//! `serde`/`serde_yaml`: YAML is a generic, well-established format with a mature library, unlike
//! FEN, which this project writes by hand.
//!
//! `architecture` is one of two things:
//!
//! - **An NNUE network,** the simplified engine's (`fattorini::network::spec::Architecture`), by its
//!   keys: `core`, `king_buckets` (halfk only), `threats`, `embedding_dim`, `transform_output`, and
//!   `head` with `hidden_dim` and `piece_counts`. See `examples/net_psq.yaml`.
//! - **The transformer,** `kind: transformer` and its own fields, unchanged until the MCTS work
//!   resumes it. See `examples/net_transformer.yaml`.
//!
//! Any other `kind:` is refused: the key named the older kinds, which the simplification removed.

use serde::Deserialize;

use fattorini::network::spec::{self, Core, Head, TransformOutput};

/// One network's settings, grouped the way its sections are: `architecture` and `training` are
/// everything training reads (split between the model's own shape and how it's optimized).
#[derive(Debug, Deserialize)]
pub struct NetConfig {
    pub architecture: Architecture,
    pub training: Training,
    /// The networks' unit, the S the loss reads the output through: `elo` (`labels::S_PAWNS`) or
    /// `lc0` (`labels::OLD_S_PAWNS`). An NNUE network is always Elo's (`unit`): the simplified file
    /// carries no unit, and `read` refuses `lc0` for one. The transformer keeps the key as it was,
    /// `lc0` when absent.
    #[serde(default)]
    pub unit: Option<Unit>,
}

/// The networks' unit (`NetConfig::unit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    /// Lc0's slope at equality, the old S: version 2.
    Lc0,
    /// Elo's scale, `400 / ln 10` centipawns: version 3.
    Elo,
}

impl NetConfig {
    /// The unit this config trains in: Elo's for an NNUE network; the transformer's own, or `lc0`
    /// for a config written before the key.
    pub fn unit(&self) -> Unit {
        match self.architecture {
            Architecture::Nnue(_) => Unit::Elo,
            Architecture::Transformer(_) => self.unit.unwrap_or(Unit::Lc0),
        }
    }

    /// The unit's S, in pawns.
    pub fn s_pawns(&self) -> f64 {
        match self.unit() {
            Unit::Lc0 => fattorini::labels::OLD_S_PAWNS,
            Unit::Elo => fattorini::labels::S_PAWNS,
        }
    }

    /// The curve a network trained under this config means, what a self-play generation reads its
    /// teacher's centipawns through.
    pub fn curve(&self) -> fattorini::labels::Curve {
        match self.unit() {
            Unit::Lc0 => fattorini::labels::OLD_LOGISTIC,
            Unit::Elo => fattorini::labels::LOGISTIC,
        }
    }

    /// The older format version a teacher in this config's unit was written as: what the self-play
    /// teacher's unit check compares against until the engine reads the simplified files.
    pub fn network_version(&self) -> u32 {
        match self.unit() {
            Unit::Lc0 => fattorini::nnue::OLD_LOGISTIC_VERSION,
            Unit::Elo => fattorini::nnue::VERSION,
        }
    }
}

/// The model's shape: an NNUE network or the transformer.
#[derive(Deserialize)]
#[serde(try_from = "serde_yaml::Value")]
pub enum Architecture {
    Nnue(spec::Architecture),
    Transformer(Transformer),
}

/// The text `attempt_config.txt` freezes (`lockstep`), so that an attempt never resumes as another
/// network: an NNUE network's core and notation, `halfk 8, (96,028 +> 512) * 2 -> 16 -> 32 -> 1,
/// screlu`; the transformer's fields.
impl std::fmt::Debug for Architecture {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Architecture::Nnue(architecture) => {
                let core = match architecture.core {
                    Core::Psq => "psq".to_string(),
                    Core::Halfk(layout) => format!("halfk {}", layout.buckets()),
                };
                write!(formatter, "{core}, {}", architecture.notation())
            }
            Architecture::Transformer(transformer) => std::fmt::Debug::fmt(transformer, formatter),
        }
    }
}

impl TryFrom<serde_yaml::Value> for Architecture {
    type Error = String;

    fn try_from(value: serde_yaml::Value) -> Result<Architecture, String> {
        let kind = value.get("kind").map(|kind| kind.as_str().unwrap_or("").to_string());
        match kind.as_deref() {
            Some("transformer") => serde_yaml::from_value(value).map(Architecture::Transformer).map_err(|error| error.to_string()),
            Some(kind) => Err(format!(
                "architecture.kind ({kind}) is retired: an NNUE network is written by its keys, core, king_buckets, \
                 threats, embedding_dim, transform_output and head; only kind: transformer remains"
            )),
            None => {
                let keys: NnueKeys = serde_yaml::from_value(value).map_err(|error| error.to_string())?;
                keys.architecture()
            }
        }
    }
}

/// An NNUE network's keys as the file writes them, read strictly: a key misspelt is refused, never
/// ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NnueKeys {
    core: CoreKey,
    #[serde(default)]
    king_buckets: Option<usize>,
    threats: bool,
    embedding_dim: usize,
    transform_output: TransformOutputKey,
    head: HeadKeys,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum CoreKey {
    Psq,
    Halfk,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum TransformOutputKey {
    Screlu,
    Pairwise,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeadKeys {
    hidden_dim: Vec<usize>,
    piece_counts: bool,
}

impl NnueKeys {
    /// The specification the keys write, validated.
    fn architecture(self) -> Result<Architecture, String> {
        let core = match (self.core, self.king_buckets) {
            (CoreKey::Psq, None) => Core::Psq,
            (CoreKey::Psq, Some(_)) => return Err("king_buckets is halfk's: psq has no king buckets".to_string()),
            (CoreKey::Halfk, Some(buckets)) => Core::halfk(buckets)?,
            (CoreKey::Halfk, None) => return Err("halfk needs king_buckets: 8, 10 or 32".to_string()),
        };
        let transform_output = match self.transform_output {
            TransformOutputKey::Screlu => TransformOutput::Screlu,
            TransformOutputKey::Pairwise => TransformOutput::Pairwise,
        };
        let architecture = spec::Architecture {
            core,
            threats: self.threats,
            embedding_dim: self.embedding_dim,
            transform_output,
            head: Head { hidden: self.head.hidden_dim, piece_counts: self.head.piece_counts },
        };
        architecture.validate()?;
        Ok(Architecture::Nnue(architecture))
    }
}

/// The transformer's shape, as it was before the simplification: pre-norm blocks, no dropout
/// (2026-11-18: post-norm with dropout barely learned from Lc0's data).
#[derive(Debug, Deserialize)]
pub struct Transformer {
    pub embedding_dim: i64,
    pub value_head: ValueHeadConfig,
    pub num_layers: i64,
    pub num_heads: i64,
    pub feedforward_dim: i64,
}

/// The transformer's value head MLP (`value_head::ValueHead`): one width per hidden layer, in order.
#[derive(Debug, Deserialize)]
pub struct ValueHeadConfig {
    pub hidden_dim: Vec<i64>,
}

/// Everything about *how* the model trains, as opposed to its shape. `attention` is the one field
/// here that isn't shared by every architecture -- `Some` only makes sense for the transformer
/// (design point A: full and kings-only select which of two architectures sharing one
/// implementation gets trained, never a weight-shape difference), so `read` below asserts the two
/// agree rather than leaving a `None`/`Some` mismatch to surface later as a confusing panic.
///
/// **The training fields are read-only once an attempt has started.** The NNUE track derives where it
/// reads from and how far into the current round it is from `optimizer.opt`'s persisted step count
/// alone, so changing `training_batch_size` or `steps_per_round` between two invocations of one
/// attempt would reinterpret every step already taken. `attempt_config.rs` freezes them beside the
/// weights on the first invocation and refuses a later one that disagrees; the fix is to restore the
/// value or start the attempt over, never to edit around it.
#[derive(Debug, Deserialize)]
pub struct Training {
    /// The budget's two rates, start then end: the rate falls geometrically from the first to the
    /// second (`budget.rs`). A scalar in the file reads as one rate, which `read` refuses.
    #[serde(deserialize_with = "one_or_many_rates")]
    pub learning_rate: Vec<f64>,
    /// Rows per gradient step. Together with `steps_per_round` this fixes one evaluation round's own
    /// train volume (`training_batch_size * steps_per_round`).
    ///
    /// The test set's size is not configurable and does not appear in this file: a frozen test set
    /// holds exactly `TEST_POSITIONS_CAP` (4Mi) positions, and a dataset's test half about as many.
    /// So a round's test pass costs the same whatever the corpus size, rather than growing with it
    /// past the training it measures.
    pub training_batch_size: i64,
    /// Rows per batch during a no-grad pass (an evaluation round's own test pass). Deliberately
    /// separate from, and typically much
    /// larger than, `training_batch_size`: nothing here holds a backward pass's worth of
    /// intermediate activations, so a bigger batch costs only memory for the rows themselves and
    /// spends less time per row.
    pub test_batch_size: i64,
    /// Gradient steps in one evaluation round -- the round being the unit both tracks measure in: one
    /// full no-grad pass over the test set follows every one of them, and `warmup_rounds` counts in it
    /// too.
    pub steps_per_round: u64,
    pub attention: Option<Attention>,
    /// Rounds over which the rate ramps linearly up from a fresh optimizer. A zero-moment AdamW's
    /// first updates are close to `lr * sign(grad)` on every parameter, a jolt to the champion's
    /// trained weights at the start of every promoted generation; the ramp absorbs it until the second
    /// moment has seen about `1 / (1 - beta2)` = 1000 gradients. `0` for none. Every architecture;
    /// `read` requires it.
    pub warmup_rounds: Option<u64>,
    /// Patience's, which is no longer trained (2026-11-26): read only so that `read` refuses a config
    /// still carrying it, naming the key, rather than ignoring it.
    pub patience_rounds: Option<u64>,
    /// The budget's length in passes over the training set; `read` requires it. The budget is the one
    /// schedule: the rate falls geometrically from `learning_rate`'s first rate to its second over
    /// `epochs` passes, the candidate chosen afterwards by a round robin among checkpoints from half the
    /// budget to its end (`budget.rs`). The former `schedule:` key is refused by the smithy's
    /// `load_config`.
    pub epochs: Option<f64>,
    /// A scaled attempt's budget in rounds, `scale::ROUNDS`, in place of `epochs`: set by the smithy's
    /// `scale_forge` alone, never read from a file.
    #[serde(skip)]
    pub rounds: Option<u64>,
    /// Read by nothing: every architecture trains on its training set fully shuffled, scattered into
    /// buckets and shuffled again every epoch, with no buffer to size. Kept so that `read` refuses
    /// the key rather than silently ignoring a value meant to take effect.
    pub shuffle_buffer: Option<u64>,
}

/// `net.yaml`'s `training.attention` field -- `full` attends every token pair, `kings-only`
/// attends only pairs touching a king. Same parameter count either way (design point A) -- this
/// only ever changes which mask a forward pass is given, never a weight shape. `rename_all =
/// "kebab-case"` is what makes `serde_yaml` accept the file's own lowercase, hyphenated spellings
/// (`full`, `kings-only`) directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Attention {
    Full,
    KingsOnly,
}

/// Accepts `learning_rate: 3.0e-4` and `learning_rate: [3.0e-3, 1.0e-3]` alike, widening the scalar
/// into a one-element list. An untagged enum rather than a custom visitor: `serde` tries the variants
/// in order, and a float and a sequence of floats cannot be confused for one another.
fn one_or_many_rates<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<f64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(f64),
        Many(Vec<f64>),
    }
    Ok(match OneOrMany::deserialize(deserializer)? {
        OneOrMany::One(rate) => vec![rate],
        OneOrMany::Many(rates) => rates,
    })
}

/// Reads and parses a real, in-use `net.yaml` at `path`. Panics on anything wrong with it (`read`'s
/// errors), for tests that cannot go on without it.
#[cfg(test)]
pub fn load(path: &str) -> NetConfig {
    read(path).unwrap_or_else(|message| panic!("{message}"))
}

/// `load`'s checks as an error: a missing file, invalid YAML, a missing, mistyped or unknown
/// architecture key, a retired kind, `unit: lc0` for an NNUE network, or `training.attention`
/// disagreeing with the architecture. The smithy's server reads every config in `configs/`, and one
/// written for a newer binary must not bring it down.
pub fn read(path: &str) -> Result<NetConfig, String> {
    macro_rules! ensure {
        ($condition:expr, $($message:tt)+) => {{
            let holds: bool = $condition;
            if !holds {
                return Err(format!($($message)+));
            }
        }};
    }
    let contents = std::fs::read_to_string(path).map_err(|error| format!("failed to read {path}: {error}"))?;
    let config: NetConfig = serde_yaml::from_str(&contents).map_err(|error| format!("failed to parse {path}: {error}"))?;
    let nnue = matches!(config.architecture, Architecture::Nnue(_));
    ensure!(
        !(nnue && config.unit == Some(Unit::Lc0)),
        "{path}: unit: lc0 is refused for an NNUE network, which is always Elo's; delete the key"
    );
    match (nnue, config.training.attention) {
        (false, Some(_)) | (true, None) => {}
        (false, None) => return Err(format!("{path}: architecture.kind is transformer, but training.attention is missing")),
        (true, Some(_)) => return Err(format!("{path}: training.attention is only meaningful when architecture.kind is transformer")),
    }
    // `shuffle_buffer` is read by nothing any more: every architecture trains on its training set fully
    // shuffled through buckets, a transformer's grouped by piece count. Kept as a field only to say so.
    ensure!(
        config.training.shuffle_buffer.is_none(),
        "{path}: training.shuffle_buffer is read by nothing any more: every architecture, the transformer included, \
         trains on its training set fully shuffled through buckets; delete it"
    );
    match config.training.warmup_rounds {
        Some(_) => {}
        None => return Err(format!("{path}: training.warmup_rounds is missing")),
    }
    let rates = &config.training.learning_rate;
    // The budget, the one schedule. The lambda's mode, polyline only, is a forge key, checked by the
    // smithy's `load_config`. A transformer's budget ends at its training: no round robin, its
    // candidates' test losses recorded alone (`candidates::export_budget_candidates`).
    ensure!(
        config.training.patience_rounds.is_none(),
        "{path}: training.patience_rounds is patience's, which is no longer trained: give the config \
         the budget's epochs and two rates, start then end"
    );
    match config.training.epochs {
        Some(epochs) => {
            ensure!(epochs.is_finite() && epochs > 0.0, "{path}: training.epochs must be a positive number, got {epochs}")
        }
        None => return Err(format!("{path}: training.epochs is missing, and the budget needs it")),
    }
    ensure!(
        rates.len() == 2,
        "{path}: the budget takes a learning_rate of exactly two rates, start then end, got {}",
        rates.len()
    );
    for rate in rates {
        ensure!(
            rate.is_finite() && *rate > 0.0,
            "{path}: training.learning_rate holds {rate}, which is not a finite, strictly positive rate. Zero would \
             train nothing and a negative rate would ascend the gradient."
        );
    }
    for pair in rates.windows(2) {
        ensure!(
            pair[1] < pair[0],
            "{path}: training.learning_rate must be strictly decreasing, the rate falling from the first to the \
             second, but {:e} is followed by {:e}",
            pair[0],
            pair[1]
        );
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixture at a fresh temporary path, `name` in it, holding `contents`.
    fn fixture(name: &str, contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("smithy-net-config-test-{}-{name}.yaml", std::process::id()));
        std::fs::write(&path, contents).expect("failed to write the fixture file");
        path
    }

    /// `read` of a fixture, which is removed after.
    fn read_fixture(name: &str, contents: &str) -> Result<NetConfig, String> {
        let path = fixture(name, contents);
        let result = read(path.to_str().unwrap());
        std::fs::remove_file(&path).ok();
        result
    }

    /// A small psq network's keys.
    const NNUE: &str = "architecture:\n  core: psq\n  threats: false\n  embedding_dim: 8\n  transform_output: screlu\n  \
                        head:\n    hidden_dim: []\n    piece_counts: false\n";

    /// A training section, its budget lines given verbatim.
    fn training(schedule: &str) -> String {
        format!("training:\n  training_batch_size: 1\n  test_batch_size: 1\n  steps_per_round: 1\n  warmup_rounds: 1\n{schedule}")
    }

    /// An NNUE config with `architecture` as written and a valid training section.
    fn nnue_config(architecture: &str) -> String {
        format!("{architecture}{}", training("  epochs: 4\n  learning_rate: [1.0e-3, 1.0e-5]\n"))
    }

    /// The NNUE architecture `read` gives a config, or its error.
    fn nnue_of(name: &str, architecture: &str) -> Result<spec::Architecture, String> {
        read_fixture(name, &nnue_config(architecture)).map(|config| match config.architecture {
            Architecture::Nnue(architecture) => architecture,
            Architecture::Transformer(_) => panic!("expected an NNUE network"),
        })
    }

    #[test]
    fn every_committed_forge_config_loads() {
        fattorini::pipeline::repository_root::enter_for_tests();
        let mut loaded = 0;
        for entry in std::fs::read_dir("configs").expect("configs/ exists") {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            // The forge configs; `lc0.yaml` and `pesto.yaml` are the sources', with no network.
            if !name.starts_with("lc0-") {
                continue;
            }
            read(path.to_str().unwrap()).unwrap_or_else(|error| panic!("{error}"));
            loaded += 1;
        }
        assert!(loaded >= 2, "the v1 configs at least");
    }

    #[test]
    fn the_v1_configs_read_as_their_notations() {
        fattorini::pipeline::repository_root::enter_for_tests();
        let psq = load("configs/lc0-psq-v1.yaml");
        assert_eq!(format!("{:?}", psq.architecture), "psq, (91,164 +> 256) * 2 -> 1, screlu");
        let halfk = load("configs/lc0-halfk-v1.yaml");
        assert_eq!(format!("{:?}", halfk.architecture), "halfk 8, (96,028 +> 512) * 2 -> 16 -> 32 -> 1, screlu");
        assert_eq!((psq.unit(), halfk.unit()), (Unit::Elo, Unit::Elo));
    }

    #[test]
    fn load_parses_the_committed_examples() {
        fattorini::pipeline::repository_root::enter_for_tests();
        let config = load("examples/net_psq.yaml");
        assert!(matches!(config.architecture, Architecture::Nnue(_)));
        assert_eq!(config.training.attention, None);
        assert_eq!(config.training.learning_rate, vec![1.0e-3, 1.0e-5]);
        assert_eq!(config.training.warmup_rounds, Some(2));
        assert_eq!(config.training.epochs, Some(4.0));

        let config = load("examples/net_transformer.yaml");
        let Architecture::Transformer(transformer) = &config.architecture else { panic!("expected the transformer") };
        assert_eq!((transformer.embedding_dim, transformer.num_layers, transformer.num_heads, transformer.feedforward_dim), (256, 6, 8, 1024));
        assert_eq!(transformer.value_head.hidden_dim, vec![128, 64]);
        assert_eq!(config.training.attention, Some(Attention::Full));
        assert_eq!(config.training.training_batch_size, 1024);
        assert_eq!(config.training.test_batch_size, 16384);
        assert_eq!(config.training.steps_per_round, 8192);
        assert_eq!(config.training.learning_rate, vec![1.0e-4, 1.0e-6]);
        assert_eq!(config.training.warmup_rounds, Some(1));
        assert_eq!(config.training.epochs, Some(4.0));
    }

    #[test]
    fn every_key_reads_into_the_specification() {
        let architecture = nnue_of(
            "keys",
            "architecture:\n  core: halfk\n  king_buckets: 10\n  threats: false\n  embedding_dim: 6\n  \
             transform_output: pairwise\n  head:\n    hidden_dim: [4, 2]\n    piece_counts: true\n",
        )
        .unwrap();
        assert_eq!(
            architecture,
            spec::Architecture {
                core: Core::halfk(10).unwrap(),
                threats: false,
                embedding_dim: 6,
                transform_output: TransformOutput::Pairwise,
                head: Head { hidden: vec![4, 2], piece_counts: true },
            }
        );
        assert_eq!(nnue_of("psq", NNUE).unwrap().core, Core::Psq);
    }

    #[test]
    fn each_key_is_refused_when_wrong() {
        let refused = |name: &str, architecture: &str, expected: &str| {
            let error = nnue_of(name, architecture).expect_err(name);
            assert!(error.contains(expected), "{name}: {error}");
        };
        let halfk = |buckets: &str| {
            format!(
                "architecture:\n  core: halfk\n{buckets}  threats: true\n  embedding_dim: 8\n  transform_output: screlu\n  \
                 head:\n    hidden_dim: []\n    piece_counts: false\n"
            )
        };
        refused("no-buckets", &halfk(""), "halfk needs king_buckets");
        refused("seven-buckets", &halfk("  king_buckets: 7\n"), "8, 10 or 32");
        refused("psq-buckets", &NNUE.replace("core: psq\n", "core: psq\n  king_buckets: 8\n"), "psq has no king buckets");
        refused("unknown-core", &NNUE.replace("core: psq", "core: halfka"), "unknown variant");
        refused("unknown-output", &NNUE.replace("transform_output: screlu", "transform_output: relu"), "unknown variant");
        refused("odd-pairwise", &NNUE.replace("screlu", "pairwise").replace("embedding_dim: 8", "embedding_dim: 7"), "even");
        refused("zero-width", &NNUE.replace("hidden_dim: []", "hidden_dim: [0]"), "has width 0");
        refused("unknown-key", &NNUE.replace("threats: false", "threats: false\n  mirror: true"), "unknown field `mirror`");
        refused("unknown-head-key", &NNUE.replace("piece_counts: false", "piece_counts: false\n    dual: true"), "unknown field `dual`");
        refused("missing-key", &NNUE.replace("  threats: false\n", ""), "missing field `threats`");
    }

    #[test]
    fn an_old_kind_is_refused_as_retired_and_the_transformer_kept() {
        let error = read_fixture(
            "old-kind",
            &nnue_config("architecture:\n  kind: halfk_full_threats_screlu_hidden\n  embedding_dim: 8\n  value_head:\n    hidden_dim: []\n"),
        )
        .unwrap_err();
        assert!(error.contains("architecture.kind (halfk_full_threats_screlu_hidden) is retired"), "{error}");
        let config = read_fixture("transformer", &transformer_config("  warmup_rounds: 0\n  epochs: 1\n")).unwrap();
        assert!(matches!(config.architecture, Architecture::Transformer(Transformer { num_layers: 1, .. })));
    }

    #[test]
    fn an_nnue_network_is_always_elos() {
        let error = read_fixture("lc0-unit", &format!("unit: lc0\n{}", nnue_config(NNUE))).unwrap_err();
        assert!(error.contains("unit: lc0 is refused"), "{error}");
        assert_eq!(read_fixture("no-unit", &nnue_config(NNUE)).unwrap().unit(), Unit::Elo);
        assert_eq!(read_fixture("elo-unit", &format!("unit: elo\n{}", nnue_config(NNUE))).unwrap().unit(), Unit::Elo);
    }

    /// A transformer config whose `training` section ends with `schedule` verbatim.
    fn transformer_config(schedule: &str) -> String {
        format!(
            "architecture:\n  kind: transformer\n  embedding_dim: 8\n  value_head:\n    hidden_dim: [4]\n  num_layers: 1\n  \
             num_heads: 1\n  feedforward_dim: 8\ntraining:\n  attention: full\n  learning_rate: [0.1, 0.01]\n  \
             training_batch_size: 1\n  test_batch_size: 1\n  steps_per_round: 1\n{schedule}"
        )
    }

    #[test]
    fn attention_belongs_to_the_transformer_alone() {
        let missing = read_fixture("no-attention", &transformer_config("  warmup_rounds: 0\n  epochs: 1\n").replace("  attention: full\n", ""));
        assert!(missing.unwrap_err().contains("attention is missing"));
        let stray = read_fixture("stray-attention", &nnue_config(NNUE).replace("training:\n", "training:\n  attention: full\n"));
        assert!(stray.unwrap_err().contains("only meaningful when architecture.kind is transformer"));
    }

    #[test]
    fn a_shuffle_buffer_is_refused_for_either_architecture() {
        let nnue = read_fixture("nnue-shuffle", &nnue_config(NNUE).replace("training:\n", "training:\n  shuffle_buffer: 16\n"));
        assert!(nnue.unwrap_err().contains("training.shuffle_buffer is read by nothing any more"));
        let transformer = read_fixture("transformer-shuffle", &transformer_config("  warmup_rounds: 0\n  epochs: 1\n  shuffle_buffer: 16\n"));
        assert!(transformer.unwrap_err().contains("training.shuffle_buffer is read by nothing any more"));
    }

    /// `read`'s error for an NNUE config with the budget lines `schedule`.
    fn budget_refusal(name: &str, schedule: &str) -> String {
        read_fixture(name, &format!("{NNUE}{}", training(schedule))).expect_err("the budget fixture should be refused")
    }

    #[test]
    fn load_accepts_a_budget() {
        let config = read_fixture("budget", &nnue_config(NNUE)).unwrap();
        assert_eq!(config.training.epochs, Some(4.0));
        assert_eq!(config.training.learning_rate, vec![1.0e-3, 1.0e-5]);
    }

    #[test]
    fn load_refuses_a_budget_without_epochs() {
        let error = budget_refusal("no-epochs", "  learning_rate: [1.0e-3, 1.0e-5]\n");
        assert!(error.contains("training.epochs is missing"), "{error}");
    }

    #[test]
    fn load_refuses_a_budget_with_a_non_positive_epochs() {
        let error = budget_refusal("zero-epochs", "  epochs: 0\n  learning_rate: [1.0e-3, 1.0e-5]\n");
        assert!(error.contains("must be a positive number"), "{error}");
    }

    #[test]
    fn load_refuses_a_budget_without_exactly_two_rates() {
        for rates in ["1.0e-3", "[1.0e-3, 1.0e-4, 1.0e-5]"] {
            let error = budget_refusal("rates", &format!("  epochs: 4\n  learning_rate: {rates}\n"));
            assert!(error.contains("exactly two rates"), "{rates}: {error}");
        }
    }

    #[test]
    fn load_refuses_a_rate_that_rises_repeats_or_is_zero() {
        for (rates, expected) in [
            ("[1.0e-5, 1.0e-3]", "strictly decreasing"),
            ("[3.0e-4, 0.0003]", "strictly decreasing"),
            ("[3.0e-4, 0.0]", "not a finite, strictly positive rate"),
        ] {
            let error = budget_refusal("bad-rates", &format!("  epochs: 4\n  learning_rate: {rates}\n"));
            assert!(error.contains(expected), "{rates}: {error}");
        }
    }

    #[test]
    fn load_refuses_a_budget_with_a_patience() {
        let error = budget_refusal("patience", "  epochs: 4\n  learning_rate: [1.0e-3, 1.0e-5]\n  patience_rounds: 6\n");
        assert!(error.contains("which is no longer trained"), "{error}");
    }
}
