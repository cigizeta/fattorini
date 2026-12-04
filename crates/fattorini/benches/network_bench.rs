//! What the network costs a search, call by call: an accumulator update (`Evaluator::push`), an
//! evaluation from the accumulators (`Evaluator::evaluate`), and an evaluation from scratch
//! (`Network::evaluate`), in nanoseconds. In-process and single-threaded, unlike `search_bench`,
//! which drives a real UCI engine: a process boundary would bury these numbers.
//!
//! `cargo bench --bench network_bench` measures random networks of the v1 shapes; a `.nnue` path
//! measures that network instead. The line each call is measured on: every bench position, then 40
//! random legal plies from it, the same for every run.
//!
//! `-- --search <depth>` instead searches the bench positions to `depth`, as `fattorini bench` does:
//! nodes a second, and with `--features node-stats` the updates, evaluations and rows a node costs.
//! A bare `psq` or `halfk` measures that random network alone. `--repeat <n>` searches `n` times
//! and prints the best and the median: `--search 10 --repeat 9 halfk` is the A/B reading.

use std::hint::black_box;
use std::time::Instant;

use fattorini::bench_positions::{board, POSITIONS};
use fattorini::board::Board;
use fattorini::movegen::legal::legal_moves;
use fattorini::network::changes::PieceChanges;
use fattorini::network::engine::{Evaluator, Network};
use fattorini::network::file;
use fattorini::network::spec::{Architecture, Core, Head, TransformOutput};
use fattorini::network::testing::random;

/// Random plies played from each bench position.
const PLIES: usize = 40;

/// Times each line is measured, so a call's time is well above the clock's resolution.
const REPEATS: usize = 200;

/// The bench positions' lines: each position's boards and the changes between them.
fn lines() -> Vec<(Vec<Board>, Vec<PieceChanges>)> {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    POSITIONS
        .iter()
        .map(|line| {
            let mut boards = vec![board(line)];
            let mut changes = Vec::new();
            for _ in 0..PLIES {
                let current = *boards.last().unwrap();
                let moves = legal_moves(&current, current.side_to_move());
                if moves.is_empty() {
                    break;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let mv = moves[(seed >> 32) as usize % moves.len()];
                changes.push(PieceChanges::of_move(&current, mv));
                let mut next = current;
                next.make_move(mv);
                boards.push(next);
            }
            (boards, changes)
        })
        .collect()
}

/// Nanoseconds a call of `calls` calls taking `seconds` in all.
fn nanoseconds(seconds: f64, calls: usize) -> f64 {
    1e9 * seconds / calls as f64
}

fn measure(name: &str, network: &Network, lines: &[(Vec<Board>, Vec<PieceChanges>)]) {
    let (mut push, mut evaluate, mut scratch) = (0.0, 0.0, 0.0);
    let (mut pushes, mut evaluations, mut scratches) = (0, 0, 0);
    for (boards, changes) in lines {
        let mut evaluator = Evaluator::new(network, boards.len(), &boards[0]);

        let start = Instant::now();
        for _ in 0..REPEATS {
            for (ply, change) in changes.iter().enumerate() {
                evaluator.push(network, ply, &boards[ply], &boards[ply + 1], change);
            }
        }
        push += start.elapsed().as_secs_f64();
        pushes += REPEATS * changes.len();

        let start = Instant::now();
        for _ in 0..REPEATS {
            for (ply, board) in boards.iter().enumerate() {
                black_box(evaluator.evaluate(network, ply, board));
            }
        }
        evaluate += start.elapsed().as_secs_f64();
        evaluations += REPEATS * boards.len();

        let start = Instant::now();
        for _ in 0..REPEATS / 10 {
            for board in boards {
                black_box(network.evaluate(board));
            }
        }
        scratch += start.elapsed().as_secs_f64();
        scratches += REPEATS / 10 * boards.len();
    }
    println!("{name}");
    println!("  {}", network.description());
    println!("  push                {:>9.1} ns", nanoseconds(push, pushes));
    println!("  evaluate            {:>9.1} ns", nanoseconds(evaluate, evaluations));
    println!("  push + evaluate     {:>9.1} ns", nanoseconds(push, pushes) + nanoseconds(evaluate, evaluations));
    println!("  from scratch        {:>9.1} ns", nanoseconds(scratch, scratches));
}

fn random_network(core: Core, embedding_dim: usize, hidden: Vec<usize>) -> Network {
    let architecture = Architecture {
        core,
        threats: true,
        embedding_dim,
        transform_output: TransformOutput::Screlu,
        head: Head { hidden, piece_counts: false },
    };
    let mut network = random(architecture, 1);
    // A trained network quantizes at shift 0, and its threat rows are added unshifted; the random
    // one's small weights would allow a larger shift, and its profile would carry a shift a trained
    // network never pays (6.6% of a halfk search, samply, 2026-12-04). One weight of 100, too large
    // for `i16` above shift 0 (`255 << 1` times 100), pins it, on row 0: a pawn on the first rank,
    // never active, so the network is the same function, only quantized more coarsely (node counts
    // differ from the benches before 2026-12-04).
    network.table[0] = 100.0;
    Network::from_bytes(&file::write(&network), "random").unwrap_or_else(|problem| panic!("{problem}"))
}

/// `fattorini bench`'s searches to `depth` with `network`, `repeat` times: nodes a second each run,
/// then the best, and under the `node-stats` feature what a node spends on the network (over every
/// run). The best of several short runs: run to run, the machine swung by 4% (2026-12-04), while
/// the best run is the one least disturbed, so it resolves smaller differences than a mean.
fn search(name: &str, network: &Network, depth: u32, repeat: usize) {
    #[cfg(feature = "node-stats")]
    let _ = fattorini::node_stats::take();
    println!("{name}");
    println!("  {}", network.description());
    let mut rates = Vec::new();
    let mut _total_nodes = 0;
    for _ in 0..repeat {
        let (nodes, seconds) = fattorini::bench::bench_at_depth(Some(network), depth);
        _total_nodes += nodes;
        let rate = nodes as f64 / seconds;
        rates.push(rate);
        println!("  depth {depth}: {nodes} nodes in {seconds:.2} s, {rate:.0} nodes a second");
    }
    if repeat > 1 {
        let best = rates.iter().copied().fold(0.0, f64::max);
        rates.sort_by(f64::total_cmp);
        println!("  best {best:.0}, median {:.0} nodes a second, of {repeat} runs", rates[repeat / 2]);
    }
    #[cfg(feature = "node-stats")]
    {
        let nodes = _total_nodes;
        let stats = fattorini::node_stats::take();
        let per_node = |count: u64| count as f64 / nodes as f64;
        let share = |part: u64, whole: u64| 100.0 * part as f64 / whole.max(1) as f64;
        println!("  per node: {:.3} updates, {:.3} evaluations ({:.1}% with a TT entry), {:.3} quiescence nodes",
            per_node(stats.updates), per_node(stats.evaluations), share(stats.evaluations_with_tt_entry, stats.evaluations), per_node(stats.quiescence_nodes));
        println!("  updates never read: {:.1}%", 100.0 - share(stats.needed_updates, stats.updates));
        println!("  per updated perspective: {:.2} rows, {:.2} cancelled pairs; refreshes {:.1}% of perspectives",
            stats.update_rows as f64 / stats.updated_perspectives.max(1) as f64,
            stats.cancelled_pairs as f64 / stats.updated_perspectives.max(1) as f64,
            share(stats.refreshes, stats.refreshes + stats.updated_perspectives));
        if stats.refreshes > 0 {
            let per_refresh = |count: u64| count as f64 / stats.refreshes as f64;
            println!("  per refresh: {:.2} piece rows, {:.2} threat rows; {:.1}% flipped the mirror; threat rows {:.1}% of all rows",
                per_refresh(stats.refresh_piece_rows), per_refresh(stats.refresh_threat_rows), share(stats.mirror_refreshes, stats.refreshes),
                share(stats.refresh_threat_rows, stats.refresh_threat_rows + stats.refresh_piece_rows + stats.update_rows));
        }
        if stats.first_layer_inputs > 0 {
            println!("  first layer inputs: {:.1}% zero, {:.1}% all-zero blocks of 4",
                share(stats.zero_inputs, stats.first_layer_inputs), share(4 * stats.zero_blocks, stats.first_layer_inputs));
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let depth = arguments.iter().position(|argument| argument == "--search").map(|at| {
        arguments.get(at + 1).and_then(|depth| depth.parse::<u32>().ok()).unwrap_or_else(|| panic!("--search takes a depth"))
    });
    let repeat = arguments.iter().position(|argument| argument == "--repeat").map_or(1, |at| {
        arguments.get(at + 1).and_then(|count| count.parse::<usize>().ok()).filter(|&count| count > 0).unwrap_or_else(|| panic!("--repeat takes a count"))
    });
    // A bare `psq` or `halfk` keeps that random network alone: a profile of one.
    let only = arguments.iter().find(|argument| matches!(argument.as_str(), "psq" | "halfk"));
    let networks: Vec<(String, Network)> = match arguments.iter().find(|argument| argument.ends_with(".nnue")) {
        Some(path) => vec![(path.clone(), Network::load(path).unwrap_or_else(|problem| panic!("{problem}")))],
        None => [("psq", "psq v1, random"), ("halfk", "halfk v1, random")]
            .into_iter()
            .filter(|(key, _)| only.is_none_or(|only| only.as_str() == *key))
            .map(|(key, name)| {
                let network = match key {
                    "psq" => random_network(Core::Psq, 256, Vec::new()),
                    _ => random_network(Core::halfk(8).unwrap(), 512, vec![16, 32]),
                };
                (name.to_string(), network)
            })
            .collect(),
    };
    if let Some(depth) = depth {
        for (index, (name, network)) in networks.iter().enumerate() {
            if index > 0 {
                println!();
            }
            search(name, network, depth, repeat);
        }
        return;
    }
    let lines = lines();
    let plies: usize = lines.iter().map(|(_, changes)| changes.len()).sum();
    println!("{} positions, {plies} plies, each line {REPEATS} times\n", lines.len());
    for (index, (name, network)) in networks.iter().enumerate() {
        if index > 0 {
            println!();
        }
        measure(name, network, &lines);
    }
}
