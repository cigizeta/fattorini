//! What a finished lambda's run leaves behind: its budget's candidates (`export_budget_candidates`),
//! then the round robin's winner exported to the engine's `.nnue` format beside `candidate.txt`
//! (`export_budget_winner`), and the helpers every export shares (`write_engine_network`,
//! `write_record`, `feature_set_of`).

use std::process;

use fattorini::features::halfk::Layout;
use fattorini::nnue::QuantizedPsqNetwork;
use fattorini::pipeline::{generation, preprocessing_config};

use crate::budget::{self, Budget};
use crate::feature_set::FeatureSet;
use crate::net_config::{Architecture, ArchitectureKind, NetConfig};
use crate::stack_head::HeadShape;
use crate::{checkpoint_store, export, history, nnue_network};

/// Exports the run's candidate to `gen-<g>/lambda-polyline/candidate.nnue`, with `candidate.txt`
/// beside it naming the checkpoint. Called by `export_budget_winner` for the checkpoint the budget's
/// round robin chose, which pruning keeps, as every candidate. `learning_rate` is the rate
/// that round trained at, written into the `.nnue` header only: `candidate.txt` records none, as
/// `champion.txt` does not (the rate falls every step; `history.tsv` keeps each round's).
///
/// Written under a staging name and renamed into place, so the gate never loads a half-written
/// file, and `candidate.txt` last, since its presence is what marks the candidate chosen
/// (`read_candidate_step`). The `.nnue` is written for psq and psq_threats networks only: the engine
/// has no forward pass for the other kinds yet, so for them the record alone ends the run, with a
/// note, rather than failing a run that trained correctly or training it again when the server resumes.
/// The line saying what was exported, for the caller to print.
fn export_candidate(
    config: &NetConfig, run_dir: &str, checkpoints_dir: &str, learning_rate: f64, step: u64, test_loss: f64,
) -> String {
    let checkpoint_path = checkpoint_store::checkpoint_path(checkpoints_dir, step);
    let output_path = generation::candidate_network_path(run_dir);
    let unsupported = match &config.architecture.kind {
        ArchitectureKind::Psq => None,
        ArchitectureKind::PsqThreats => None,
        ArchitectureKind::PsqPairwise => None,
        ArchitectureKind::PsqThreatsPairwise => None,
        ArchitectureKind::PsqStack => None,
        ArchitectureKind::PsqThreatsStack => None,
        ArchitectureKind::PsqThreatsPairwiseMaterial => None,
        ArchitectureKind::PsqThreatsScrelu => None,
        ArchitectureKind::HalfkThreatsScrelu => None,
        ArchitectureKind::HalfkThreatsScreluHidden => None,
        ArchitectureKind::HalfkThreatsPairwiseHidden => None,
        ArchitectureKind::HalfkThreatsPairwiseDual => None,
        ArchitectureKind::HalfkThreatsPairwiseDualCount => None,
        ArchitectureKind::HalfkThreatsScreluDual => None,
        ArchitectureKind::HalfkThreatsScreluHiddenCount => None,
        ArchitectureKind::HalfkThreatsScreluHiddenDefence => None,
        ArchitectureKind::HalfkFullThreatsScreluHidden => None,
        ArchitectureKind::PsqThreatsScreluMaterial => None,
        ArchitectureKind::PsqThreatsScreluPhase => None,
        ArchitectureKind::PsqThreatsScreluCount => None,
        ArchitectureKind::PsqThreatsScreluTaper => None,
        ArchitectureKind::PsqThreatsScreluKings => None,
        ArchitectureKind::PsqThreatsScreluHidden => None,
        ArchitectureKind::PsqThreatsPairwiseHidden => None,
        ArchitectureKind::Transformer { .. } => Some("transformer"),
    };
    let exported = match unsupported {
        None => {
            let staging_path = format!("{run_dir}/candidate.partial.nnue");
            write_engine_network(config, &checkpoint_path, &staging_path, step, learning_rate);
            std::fs::rename(&staging_path, &output_path)
                .unwrap_or_else(|error| panic!("failed to rename {staging_path} to {output_path}: {error}"));
            format!("exported to {output_path}")
        }
        Some(kind) => {
            log::info!("no candidate.nnue: the engine has no forward pass for {kind} networks yet, only psq ones");
            format!("recorded in {}", candidate_record_path(run_dir))
        }
    };
    write_record(
        &candidate_record_path(run_dir),
        &[
            ("lambda", preprocessing_config::POLYLINE_TEXT.to_string()),
            ("step", step.to_string()),
            ("test_loss", test_loss.to_string()),
            ("checkpoint", checkpoint_path),
        ],
    );
    format!("candidate: step {step} (test loss {test_loss:.7}), {exported}")
}

/// Which checkpoint `generation::candidate_network_path` holds. Written last by the export, so its
/// presence is what marks the candidate chosen.
pub(crate) fn candidate_record_path(run_dir: &str) -> String {
    generation::candidate_record_path(run_dir)
}

/// The step of the run's candidate, from the `candidate.txt` its export writes: `name<TAB>value`
/// lines, among them `step`. What the server's promotion reads.
pub(crate) fn read_candidate_step(run_dir: &str) -> Result<u64, String> {
    let path = candidate_record_path(run_dir);
    let text = std::fs::read_to_string(&path).map_err(|error| format!("failed to read {path}: {error}"))?;
    generation::record_field(&text, "step", &path)?.parse().map_err(|error| format!("{path}: invalid step: {error}"))
}

/// Writes `fields` to `path` as one `name<TAB>value` line each, like `attempt_config.txt`: a value may hold
/// spaces but never a tab. Under a staging name and renamed into place, so a reader never sees a
/// half-written record.
pub(crate) fn write_record(path: &str, fields: &[(&str, String)]) {
    let rendered: String = fields.iter().map(|(name, value)| format!("{name}\t{value}\n")).collect();
    let staging_path = format!("{path}.partial");
    std::fs::write(&staging_path, rendered).unwrap_or_else(|error| panic!("failed to write {staging_path}: {error}"));
    std::fs::rename(&staging_path, path).unwrap_or_else(|error| panic!("failed to rename {staging_path} to {path}: {error}"));
}

/// Exports one psq or psq_threats checkpoint, pairwise or stack or not, to the engine's `.nnue`
/// format at `output_path`.
///
/// On the CPU whatever the machine has: this reads weights and writes a file, with no forward or
/// backward pass to accelerate, and a CUDA context would be pure startup cost.
pub(crate) fn write_engine_network(config: &NetConfig, checkpoint_path: &str, output_path: &str, step: u64, learning_rate: f64) {
    let mut vs = tch::nn::VarStore::new(tch::Device::Cpu);
    let feature_set = feature_set_for(&config.architecture);
    let _ = nnue_network::Network::of(&vs.root(), feature_set, &config.architecture);
    nnue_network::load_store(&mut vs, checkpoint_path).unwrap_or_else(|message| panic!("{message}"));

    // The format version says the unit the network was trained in (`NetConfig::network_version`).
    let version = config.network_version();
    let written = match feature_set {
        FeatureSet::Psq | FeatureSet::PsqThreats if config.architecture.stack() => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            let threats = feature_set == FeatureSet::PsqThreats;
            export::stack_network_from(&vs, threats, embedding_dim, hidden_dims, step, learning_rate).write_version(output_path, version)
        }
        FeatureSet::PsqThreats if config.architecture.kings() => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            export::kings_network_from(&vs, embedding_dim, hidden_dims, step, learning_rate).write_version(output_path, version)
        }
        FeatureSet::PsqThreats if config.architecture.hidden_beside() => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            let pairwise = config.architecture.pairwise();
            export::hidden_beside_network_from(&vs, pairwise, embedding_dim, hidden_dims, step, learning_rate).write_version(output_path, version)
        }
        FeatureSet::PsqThreats if config.architecture.head_shape() == HeadShape::Taper => {
            export::taper_network_from(&vs, config.architecture.embedding_dim(), step, learning_rate).write_version(output_path, version)
        }
        FeatureSet::PsqThreats if config.architecture.material() => {
            let (screlu, buckets) = (config.architecture.screlu(), config.architecture.head_shape().output_buckets());
            export::material_network_from(&vs, screlu, buckets, config.architecture.embedding_dim(), step, learning_rate)
                .write_version(output_path, version)
        }
        FeatureSet::Psq => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            let pairwise = config.architecture.pairwise();
            export::psq_network_from(&vs, pairwise, embedding_dim, hidden_dims, step, learning_rate).write_version(output_path, version)
        }
        FeatureSet::PsqThreats if config.architecture.screlu() => {
            export::screlu_network_from(&vs, config.architecture.embedding_dim(), step, learning_rate).write_version(output_path, version)
        }
        FeatureSet::PsqThreats => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            let pairwise = config.architecture.pairwise();
            export::psq_threats_network_from(&vs, pairwise, embedding_dim, hidden_dims, step, learning_rate).write_version(output_path, version)
        }
        // The engine's own quantization first, so that a network whose folded rows do not fit
        // `i16` is refused here, by name, never written to be refused at load.
        FeatureSet::HalfKav2Hm(layout) | FeatureSet::HalfKav2HmState(layout) => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            let pairwise = config.architecture.pairwise();
            let network = match config.architecture.head_shape() {
                shape @ (HeadShape::DualCount | HeadShape::HiddenCount) => {
                    let dual = shape == HeadShape::DualCount;
                    export::counted_network_from(&vs, layout, pairwise, dual, embedding_dim, hidden_dims, step, learning_rate)
                }
                shape => {
                    let dual = shape == HeadShape::Dual;
                    export::halfk_network_from(&vs, layout, pairwise, dual, embedding_dim, hidden_dims, step, learning_rate)
                }
            };
            QuantizedPsqNetwork::quantize(&network).and_then(|_| network.write_version(output_path, version))
        }
        FeatureSet::HalfKav2HmDefence(layout) => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            let network = export::halfk_defence_network_from(&vs, layout, embedding_dim, hidden_dims, step, learning_rate);
            QuantizedPsqNetwork::quantize(&network).and_then(|_| network.write_version(output_path, version))
        }
        FeatureSet::HalfKav2HmFull(layout) => {
            let (embedding_dim, hidden_dims) = (config.architecture.embedding_dim(), config.architecture.value_head_hidden_dim());
            let network = export::halfk_full_network_from(&vs, layout, embedding_dim, hidden_dims, step, learning_rate);
            QuantizedPsqNetwork::quantize(&network).and_then(|_| network.write_version(output_path, version))
        }
    };
    written.unwrap_or_else(|problem| {
        log::error!("failed to write {output_path}: {problem}");
        process::exit(1);
    });
}

/// The rows and batches `architecture` trains on: its kind's (`feature_set_of`), a halfk kind's in
/// its `king_buckets` layout.
pub(crate) fn feature_set_for(architecture: &Architecture) -> FeatureSet {
    match feature_set_of(&architecture.kind) {
        FeatureSet::HalfKav2Hm(_) => FeatureSet::HalfKav2Hm(architecture.king_layout()),
        FeatureSet::HalfKav2HmState(_) => FeatureSet::HalfKav2HmState(architecture.king_layout()),
        FeatureSet::HalfKav2HmDefence(_) => FeatureSet::HalfKav2HmDefence(architecture.king_layout()),
        FeatureSet::HalfKav2HmFull(_) => FeatureSet::HalfKav2HmFull(architecture.king_layout()),
        other => other,
    }
}

/// The rows and batches each NNUE `architecture.kind` trains on, a halfk kind's in 32 buckets
/// (`feature_set_for` gives the config's layout): separate types, since
/// `net_config::ArchitectureKind` also has to carry a non-NNUE value (`Transformer`) that
/// `FeatureSet` has no business knowing about.
pub(crate) fn feature_set_of(kind: &ArchitectureKind) -> FeatureSet {
    match kind {
        ArchitectureKind::Psq => FeatureSet::Psq,
        ArchitectureKind::PsqThreats => FeatureSet::PsqThreats,
        // The same rows and batches as psq: the product is the network's, not the data's.
        ArchitectureKind::PsqPairwise => FeatureSet::Psq,
        // psq_threats' rows and batches, for the same reason.
        ArchitectureKind::PsqThreatsPairwise => FeatureSet::PsqThreats,
        // The same rows again; the buckets every psq batch carries are the stack head's.
        ArchitectureKind::PsqStack => FeatureSet::Psq,
        // psq_threats' rows, whose batches carry the buckets as psq's do.
        ArchitectureKind::PsqThreatsStack => FeatureSet::PsqThreats,
        // psq_threats' rows; the material bucket is the third of the buckets its batches carry.
        ArchitectureKind::PsqThreatsPairwiseMaterial => FeatureSet::PsqThreats,
        // psq_threats' rows and batches: the square is the network's, as the product is.
        ArchitectureKind::PsqThreatsScrelu => FeatureSet::PsqThreats,
        // halfk's rows, and batches of its own carrying each piece row's factor row.
        ArchitectureKind::HalfkThreatsScrelu => FeatureSet::HalfKav2Hm(Layout::Squares),
        // halfk's rows and batches; the hidden layers read no bucket.
        ArchitectureKind::HalfkThreatsScreluHidden => FeatureSet::HalfKav2Hm(Layout::Squares),
        // halfk's rows plus psq's castling and en passant rows, for MCTS.
        ArchitectureKind::HalfkThreatsPairwiseHidden => FeatureSet::HalfKav2HmState(Layout::Squares),
        // The same rows and batches: the dual head reads no bucket.
        ArchitectureKind::HalfkThreatsPairwiseDual => FeatureSet::HalfKav2HmState(Layout::Squares),
        // The same again: the piece count is the fifth of the buckets every psq-form batch carries.
        ArchitectureKind::HalfkThreatsPairwiseDualCount => FeatureSet::HalfKav2HmState(Layout::Squares),
        // The pairwise dual's rows and batches, the castling and en passant rows included, so that the
        // two duals differ by the transform alone.
        ArchitectureKind::HalfkThreatsScreluDual => FeatureSet::HalfKav2HmState(Layout::Squares),
        // The castling and en passant rows every new network has; the piece count is the fifth bucket.
        ArchitectureKind::HalfkThreatsScreluHiddenCount => FeatureSet::HalfKav2HmState(Layout::Squares),
        // The state rows, then the defence rows; its own batches.
        ArchitectureKind::HalfkThreatsScreluHiddenDefence => FeatureSet::HalfKav2HmDefence(Layout::Squares),
        // The state rows, then typed threats and their factor rows; its own batches. Only 8 king
        // buckets are built: `net_config::load` refuses any other.
        ArchitectureKind::HalfkFullThreatsScreluHidden => FeatureSet::HalfKav2HmFull(Layout::Eight),
        // psq_threats' rows; the square the network's, the bucket the batches' third.
        ArchitectureKind::PsqThreatsScreluMaterial => FeatureSet::PsqThreats,
        // psq_threats' rows; the phase bucket is the fourth of the buckets its batches carry.
        ArchitectureKind::PsqThreatsScreluPhase => FeatureSet::PsqThreats,
        // psq_threats' rows; the piece-count bucket is the fifth of the buckets its batches carry.
        ArchitectureKind::PsqThreatsScreluCount => FeatureSet::PsqThreats,
        // psq_threats' rows; the taper reads the phase, the fourth of the buckets its batches carry.
        ArchitectureKind::PsqThreatsScreluTaper => FeatureSet::PsqThreats,
        // psq_threats' rows; the kings' stages read the first two of the buckets its batches carry.
        ArchitectureKind::PsqThreatsScreluKings => FeatureSet::PsqThreats,
        // psq_threats' rows and batches; the hidden layer reads no bucket.
        ArchitectureKind::PsqThreatsScreluHidden => FeatureSet::PsqThreats,
        ArchitectureKind::PsqThreatsPairwiseHidden => FeatureSet::PsqThreats,
        ArchitectureKind::Transformer { .. } => panic!("feature_set_of called with a transformer architecture"),
    }
}

/// One candidate of a budgeted run (`budget.rs`): a checkpoint at a sixteenth of its rounds, as
/// `candidates.txt` lists it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BudgetCandidate {
    /// Its name, its round (`budget::round_label`): `r8`, `r296`, ...
    pub(crate) round: String,
    pub(crate) step: u64,
    pub(crate) test_loss: f64,
}

/// A budgeted run's list of its candidates, written last by `export_budget_candidates`: its presence
/// marks the training done, as `candidate.txt`'s does under patience.
pub(crate) fn budget_record_path(run_dir: &str) -> String {
    format!("{run_dir}/candidates.txt")
}

/// The engine network of a budgeted run's candidate `round` (`budget::round_label`), as `r14`.
pub(crate) fn budget_candidate_path(run_dir: &str, round: &str) -> String {
    format!("{run_dir}/candidates/{round}.nnue")
}

/// Ends a budgeted run's training: every candidate's checkpoint exported to
/// `candidates/r<N>.nnue`, each staged and renamed, then `candidates.txt` listing them,
/// `round<TAB>step<TAB>test_loss` a line. No `candidate.nnue`: the round robin among these chooses it
/// (`export_budget_winner`). Doing it again after a crash rewrites the same files. The line saying so.
pub(crate) fn export_budget_candidates(config: &NetConfig, run_dir: &str, plan: &Budget) -> String {
    let history_path = format!("{run_dir}/history.tsv");
    let records = history::read_all(&history_path);
    let checkpoints_dir = format!("{run_dir}/checkpoints");
    std::fs::create_dir_all(format!("{run_dir}/candidates"))
        .unwrap_or_else(|error| panic!("failed to create {run_dir}/candidates: {error}"));
    // A transformer has no engine network to write until MCTS: its candidates are recorded alone,
    // their test losses its comparison, with no round robin among them.
    let engine_file = !matches!(config.architecture.kind, ArchitectureKind::Transformer { .. });
    if !engine_file {
        log::info!("no candidate networks: the engine has no forward pass for transformer networks yet");
    }
    let mut candidates = Vec::new();
    for (round, step) in plan.candidates() {
        let Some(record) = records.iter().find(|record| record.step == step) else {
            log::error!("{history_path} records no round at step {step}, the candidate of round {round}. Stop and look at the run.");
            process::exit(1);
        };
        let round = budget::round_label(round);
        if engine_file {
            let output_path = budget_candidate_path(run_dir, &round);
            let staging_path = format!("{output_path}.partial");
            let checkpoint_path = checkpoint_store::checkpoint_path(&checkpoints_dir, step);
            write_engine_network(config, &checkpoint_path, &staging_path, step, record.learning_rate);
            std::fs::rename(&staging_path, &output_path)
                .unwrap_or_else(|error| panic!("failed to rename {staging_path} to {output_path}: {error}"));
        }
        candidates.push(BudgetCandidate { round, step, test_loss: record.test_loss });
    }
    write_budget_record(&budget_record_path(run_dir), &candidates);
    format!(
        "{} candidates exported, rounds {} to {}",
        candidates.len(),
        candidates.first().map_or("", |candidate| candidate.round.as_str()),
        candidates.last().map_or("", |candidate| candidate.round.as_str())
    )
}

fn write_budget_record(path: &str, candidates: &[BudgetCandidate]) {
    let rendered: String =
        candidates.iter().map(|candidate| format!("{}\t{}\t{}\n", candidate.round, candidate.step, candidate.test_loss)).collect();
    let staging_path = format!("{path}.partial");
    std::fs::write(&staging_path, rendered).unwrap_or_else(|error| panic!("failed to write {staging_path}: {error}"));
    std::fs::rename(&staging_path, path).unwrap_or_else(|error| panic!("failed to rename {staging_path} to {path}: {error}"));
}

/// A budgeted run's candidates, from its `candidates.txt`; an error before its training is done.
pub(crate) fn read_budget_candidates(run_dir: &str) -> Result<Vec<BudgetCandidate>, String> {
    let path = budget_record_path(run_dir);
    let text = std::fs::read_to_string(&path).map_err(|error| format!("failed to read {path}: {error}"))?;
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [round, step, test_loss] = fields[..] else { return Err(format!("{path}: not round, step, test loss: {line}")) };
            Ok(BudgetCandidate {
                round: round.to_string(),
                step: step.parse().map_err(|error| format!("{path}: invalid step {step}: {error}"))?,
                test_loss: test_loss.parse().map_err(|error| format!("{path}: invalid test loss {test_loss}: {error}"))?,
            })
        })
        .collect()
}

/// After a budget's round robin: its winner, the candidate at `step`, exported as the run's
/// `candidate.nnue` and `candidate.txt`, which the gate and the promotion read. The line saying so.
pub(crate) fn export_budget_winner(config: &NetConfig, run_dir: &str, step: u64) -> String {
    let history_path = format!("{run_dir}/history.tsv");
    let Some(record) = history::read_all(&history_path).into_iter().find(|record| record.step == step) else {
        log::error!("{history_path} records no round at step {step}, the round robin's winner. Stop and look at the run.");
        process::exit(1);
    };
    let checkpoints_dir = format!("{run_dir}/checkpoints");
    export_candidate(config, run_dir, &checkpoints_dir, record.learning_rate, step, record.test_loss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_budget_record_reads_back_as_written() {
        let dir = std::env::temp_dir().join(format!("smithy-candidates-{}-budget-record", std::process::id()));
        let dir = dir.to_str().unwrap();
        std::fs::remove_dir_all(dir).ok();
        std::fs::create_dir_all(dir).unwrap();
        assert!(read_budget_candidates(dir).is_err(), "no candidates.txt before the training is done");
        let candidates = vec![
            BudgetCandidate { round: "r144".to_string(), step: 589824, test_loss: 0.6213 },
            BudgetCandidate { round: "r162".to_string(), step: 663552, test_loss: 0.6201 },
        ];
        write_budget_record(&budget_record_path(dir), &candidates);
        assert_eq!(read_budget_candidates(dir), Ok(candidates));
        assert_eq!(budget_candidate_path("run", "r144"), "run/candidates/r144.nnue");
        std::fs::write(budget_record_path(dir), "r144\t589824\n").unwrap();
        assert!(read_budget_candidates(dir).is_err(), "a line short of a field");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn feature_set_of_maps_every_nnue_kind() {
        assert_eq!(feature_set_of(&ArchitectureKind::Psq), FeatureSet::Psq);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreats), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsPairwise), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqPairwise), FeatureSet::Psq);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqStack), FeatureSet::Psq);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsStack), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsPairwiseMaterial), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsScrelu), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsScrelu), FeatureSet::HalfKav2Hm(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsScreluHidden), FeatureSet::HalfKav2Hm(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsPairwiseHidden), FeatureSet::HalfKav2HmState(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsPairwiseDual), FeatureSet::HalfKav2HmState(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsPairwiseDualCount), FeatureSet::HalfKav2HmState(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsScreluDual), FeatureSet::HalfKav2HmState(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsScreluHiddenCount), FeatureSet::HalfKav2HmState(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::HalfkThreatsScreluHiddenDefence), FeatureSet::HalfKav2HmDefence(Layout::Squares));
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsScreluMaterial), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsScreluPhase), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsScreluCount), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsScreluTaper), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsScreluKings), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsScreluHidden), FeatureSet::PsqThreats);
        assert_eq!(feature_set_of(&ArchitectureKind::PsqThreatsPairwiseHidden), FeatureSet::PsqThreats);
    }

    #[test]
    fn read_candidate_step_takes_the_step() {
        let generation = std::env::temp_dir().join(format!("smithy-candidates-{}-candidate-record", std::process::id()));
        let generation = generation.to_str().unwrap();
        std::fs::remove_dir_all(generation).ok();
        let dir = generation::run_dir(generation);
        assert!(read_candidate_step(&dir).is_err(), "no candidate.txt at all");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(candidate_record_path(&dir), "lambda\tpolyline\nstep\t15872\ntest_loss\t0.04\ncheckpoint\tx/step_000015872.vs\n").unwrap();
        assert_eq!(read_candidate_step(&dir), Ok(15872));

        std::fs::write(candidate_record_path(&dir), "learning_rate\t3e-4\n").unwrap();
        assert!(read_candidate_step(&dir).unwrap_err().contains("no step line"));
        std::fs::remove_dir_all(generation).ok();
    }
}
