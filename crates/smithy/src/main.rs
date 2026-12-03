//! `smithy`: everything that touches tensors and datasets, and so the one binary that needs
//! libtorch. `start` runs the smithy, whose jobs, started from its page, train every network,
//! generation by generation, or tune a player's search parameters, every game played by the arenas
//! (`arena start`), make a source's corpus, Lc0's converted or PeSTO's played, or make an opening
//! book. The two binaries talk only through the
//! files and requests `fattorini::pipeline` defines.

// MSVC's linker reports the import library it creates for smithy's exported symbols (the one
// `build.rs` forces in to keep `torch_cuda.dll` linked): a side product, nothing to act on.
#![allow(linker_messages)]

// The pipeline contract, shared with `arena`.
use fattorini::pipeline::{preprocessing_config, remote};

mod cache;
mod game_labels;
mod lc0;
mod bucketed_train_stream;
mod grouped_test_set;
mod pgn_stream;
mod pgn_train_stream;

mod adamw;
mod archive;
mod fused_adamw;
mod batch_rows;
mod book;
mod book_scores;
mod budget;
mod candidates;
mod census;
mod material;
mod checkpoint_store;
mod freeze;
mod history;
mod lease;
mod net_config;
mod network_batch;
mod network_model;
mod opening_book;
mod pesto;
mod pipeline;
mod polyline;
mod round;
mod round_robin;
mod rounds_display;
mod attempt_config;
mod scale;
mod smithy;
mod sprt;
mod test_cache;
mod train_stream;
mod training;
mod transformer_batch;
mod transformer_network;
mod transformer_vocab;
mod tree;
mod buckets;
mod tasks;
mod trials;
mod tune;
mod value_head;

use std::env;
use std::process;

// As the arena's: the bench the arenas' clocks are scaled by (`fattorini::bench::loaded_bench`) allocates on
// half the cores at once, and Windows' system allocator does not scale with them. The measurement is
// beside `mimalloc` in Cargo.toml.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let mut args = env::args();
    args.next(); // skip argv[0], the binary's own path
    let subcommand = args.next();
    let rest: Vec<String> = args.collect();

    match subcommand.as_deref() {
        // The Convert job's child, started by the smithy alone: in no usage line.
        Some(lc0::CHILD_COMMAND) => lc0::run(&rest),
        // The one-off rewrite of Lc0's corpus into Lc0's curve, run by hand once: in no usage line.
        Some(lc0::rewrite::REWRITE_COMMAND) => lc0::rewrite::run(&rest),
        // Where the kings stand in Lc0's test set and corpus, a check run by hand: in no usage line.
        Some(census::COMMAND) => census::run(&rest),
        // What material is worth to Lc0, the results, the labels and a network: run by hand.
        Some(material::COMMAND) => material::run(&rest),
        // How many of the transform's rows a training batch touches, a check run by hand.
        Some(batch_rows::COMMAND) => batch_rows::run(&rest),
        // A running attempt's latest round as a `.nnue`, for the engine's speed work: run by hand.
        Some(candidates::EXPORT_COMMAND) => candidates::run_export(&rest),
        // Every player's old, classical tune files into its network's unit: run by hand once, when
        // the search's constants moved into that unit (2026-11-20). In no usage line.
        Some("translate-tunes") if rest.is_empty() => {
            if !smithy::translate_tunes() {
                process::exit(1);
            }
        }
        // The book job's child, likewise.
        Some(book::CHILD_COMMAND) => book::run(&rest),
        // The opening book grown by Dijkstra, its Polyglot book and its probe: run by hand, in no
        // usage line.
        Some(opening_book::FRAGMENT_COMMAND) => opening_book::run_fragment(&rest),
        Some(opening_book::POLYGLOT_COMMAND) => opening_book::run_polyglot(&rest),
        Some(opening_book::PROBE_COMMAND) => opening_book::run_probe(&rest),
        Some(opening_book::SIMULATE_COMMAND) => opening_book::run_simulate(&rest),
        Some(verb @ ("start" | "stop" | "status")) => smithy::run(verb, &rest),
        _ => {
            eprintln!("{}", USAGE);
            process::exit(1);
        }
    }
}

const USAGE: &str = "usage: smithy start | stop | status\n       \
     (the smithy, on any machine, in the foreground, on 127.0.0.1\n        \
     and the LAN, every game played by the arenas it claims on the machines that file lists, each\n        \
     started by hand (arena start); its jobs are started and stopped from its page opened on this machine,\n        \
     http://127.0.0.1:47821/: a forge, the training run of a configs/ config, full where CUDA is or\n        \
     scaled anywhere on the CPU, a tune of a player's search\n        \
     or, after it, time parameters, a test, or PeSTO's Play, one at a time; beside them Lc0's Convert, which converts Lc0's\n        \
     training tars into data/lc0 up to configs/lc0.yaml's cap, or a book job, which makes an opening\n        \
     book of a PGN in data/books/ on Drive. stop and status reach it from another terminal on\n        \
     the same machine)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usage_offers_no_dev_smithy() {
        assert!(!USAGE.contains("--dev"), "a scaled run is asked from the page, on any smithy");
    }

    #[test]
    fn the_usage_offers_no_opening_book_command() {
        for command in
            [opening_book::FRAGMENT_COMMAND, opening_book::POLYGLOT_COMMAND, opening_book::PROBE_COMMAND, opening_book::SIMULATE_COMMAND]
        {
            assert!(!USAGE.contains(command), "{command} is run by hand, a hidden feature");
        }
    }

    #[test]
    fn the_usage_offers_no_export_command() {
        assert!(!USAGE.contains(candidates::EXPORT_COMMAND), "export is run by hand, a hidden feature");
    }

    #[test]
    fn the_usage_offers_no_lc0_command() {
        assert!(!USAGE.contains("smithy lc0") && !USAGE.contains(lc0::CHILD_COMMAND), "Lc0's conversion is a job of the page");
    }
}
