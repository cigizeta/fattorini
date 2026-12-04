//! What a finished lambda's run leaves behind: its budget's candidates (`export_budget_candidates`),
//! then the round robin's winner exported as a `.nnue` file beside `candidate.txt`
//! (`export_budget_winner`), and the helpers every export shares (`write_engine_network`,
//! `write_record`).

use std::process;

use fattorini::network::file;
use fattorini::network::quantized::Quantized;
use fattorini::pipeline::{generation, preprocessing_config};

use crate::budget::{self, Budget};
use crate::net_config::{Architecture, NetConfig};
use crate::network_model::{self, load_store};
use crate::{checkpoint_store, history};

/// Exports the run's candidate to `gen-<g>/lambda-polyline/candidate.nnue`, with `candidate.txt`
/// beside it naming the checkpoint. Called by `export_budget_winner` for the checkpoint the budget's
/// round robin chose, which pruning keeps, as every candidate.
///
/// Written under a staging name and renamed into place, so the gate never loads a half-written
/// file, and `candidate.txt` last, since its presence is what marks the candidate chosen
/// (`read_candidate_step`). A transformer has no `.nnue` until MCTS: for it the record alone ends the
/// run, with a note. The line saying what was exported, for the caller to print.
fn export_candidate(config: &NetConfig, run_dir: &str, checkpoints_dir: &str, step: u64, test_loss: f64) -> String {
    let checkpoint_path = checkpoint_store::checkpoint_path(checkpoints_dir, step);
    let output_path = generation::candidate_network_path(run_dir);
    let exported = match &config.architecture {
        Architecture::Nnue(_) => {
            let staging_path = format!("{run_dir}/candidate.partial.nnue");
            write_engine_network(config, &checkpoint_path, &staging_path);
            std::fs::rename(&staging_path, &output_path)
                .unwrap_or_else(|error| panic!("failed to rename {staging_path} to {output_path}: {error}"));
            format!("exported to {output_path}")
        }
        Architecture::Transformer(_) => {
            log::info!("no candidate.nnue: the engine has no forward pass for transformer networks yet");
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

/// Exports an NNUE checkpoint as a `.nnue` file at `output_path` (`fattorini::network::file`): the
/// header naming its architecture, then its weights, the factors folded in. Every `.nnue` smithy
/// writes comes through here.
///
/// Quantized first as the engine will at load, and nothing written if the engine would refuse it
/// (a threat weight past `i8`, which the training bounds make impossible but for a bug), as Bullet
/// refuses to save a network that does not quantize: the error names the weight.
///
/// On the CPU whatever the machine has: this reads weights and writes a file, with no forward or
/// backward pass to accelerate, and a CUDA context would be pure startup cost.
pub(crate) fn write_engine_network(config: &NetConfig, checkpoint_path: &str, output_path: &str) {
    let Architecture::Nnue(architecture) = &config.architecture else {
        panic!("write_engine_network is an NNUE network's; the transformer has no .nnue file");
    };
    let mut vs = tch::nn::VarStore::new(tch::Device::Cpu);
    let network = network_model::Network::new(&vs.root(), architecture);
    load_store(&mut vs, checkpoint_path).unwrap_or_else(|message| panic!("{message}"));
    let exported = network.export();
    if let Err(problem) = Quantized::from(&exported) {
        log::error!("{checkpoint_path} would not load in the engine, so {output_path} is not written: {problem}");
        process::exit(1);
    }
    std::fs::write(output_path, file::write(&exported)).unwrap_or_else(|error| {
        log::error!("failed to write {output_path}: {error}");
        process::exit(1);
    });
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
    let engine_file = matches!(config.architecture, Architecture::Nnue(_));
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
            write_engine_network(config, &checkpoint_path, &staging_path);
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
    export_candidate(config, run_dir, &checkpoints_dir, step, record.test_loss)
}

/// `smithy export`, run by hand, in no usage line: a running attempt's latest round exported as a
/// `.nnue`, for the engine's speed work, which needs real weights long before the attempt ends and
/// exports its candidates. Reads only; writes only the output.
pub(crate) const EXPORT_COMMAND: &str = "export";

pub(crate) fn run_export(args: &[String]) {
    const USAGE: &str = "usage: smithy export <run dir> <output.nnue>, the run dir a lambda's, \
                         .../attempt-<n>/gen-<g>/lambda-polyline";
    let [run_dir, output_path] = args else {
        eprintln!("{USAGE}");
        process::exit(1);
    };
    match export_latest(run_dir.trim_end_matches('/'), output_path) {
        Ok(line) => println!("{line}"),
        Err(message) => {
            eprintln!("{message}");
            process::exit(1);
        }
    }
}

/// The latest checkpoint of `run_dir` written to `output_path`, by the attempt's frozen config. The
/// latest is the last finished round's: training keeps it until its next round ends (`keep_steps`).
fn export_latest(run_dir: &str, output_path: &str) -> Result<String, String> {
    let attempt_dir = std::path::Path::new(run_dir)
        .parent()
        .and_then(|generation| generation.parent())
        .ok_or_else(|| format!("{run_dir} is not .../attempt-<n>/gen-<g>/lambda-polyline"))?;
    let config_path = attempt_dir.join("config.yaml");
    let config_path = config_path.to_str().ok_or_else(|| format!("{} is not UTF-8", config_path.display()))?;
    let config = crate::smithy::load_net_config(config_path)?;
    if !matches!(config.architecture, Architecture::Nnue(_)) {
        return Err(format!("{config_path}: not an NNUE network, nothing for the engine to read"));
    }
    let checkpoints_dir = format!("{run_dir}/checkpoints");
    let Some(&step) = checkpoint_store::checkpoint_steps(&checkpoints_dir).last() else {
        return Err(format!("{checkpoints_dir} holds no checkpoint yet: wait for the first round to end"));
    };
    let history_path = format!("{run_dir}/history.tsv");
    let test_loss = history::read_all(&history_path)
        .into_iter()
        .find(|record| record.step == step)
        .map_or_else(|| "not yet in history.tsv".to_string(), |record| format!("{:.7}", record.test_loss));
    let checkpoint_path = checkpoint_store::checkpoint_path(&checkpoints_dir, step);
    let staging_path = format!("{output_path}.partial");
    // A checkpoint read the moment training writes or prunes it fails to load: `write_engine_network`
    // then panics with the load's message, and running the command again reads the next one.
    write_engine_network(&config, &checkpoint_path, &staging_path);
    std::fs::rename(&staging_path, output_path).map_err(|error| format!("failed to rename {staging_path} to {output_path}: {error}"))?;
    Ok(format!("step {step} (test loss {test_loss}) exported to {output_path}"))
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
