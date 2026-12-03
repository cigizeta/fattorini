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
//! A bare `psq` or `halfk` measures that random network alone.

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
    Network::from_bytes(&file::write(&random(architecture, 1)), "random").unwrap_or_else(|problem| panic!("{problem}"))
}

/// `fattorini bench`'s searches to `depth` with `network`: nodes a second, and under the
/// `node-stats` feature what a node spends on the network.
fn search(name: &str, network: &Network, depth: u32) {
    #[cfg(feature = "node-stats")]
    let _ = fattorini::node_stats::take();
    let (nodes, seconds) = fattorini::bench::bench_at_depth(Some(network), depth);
    println!("{name}");
    println!("  {}", network.description());
    println!("  depth {depth}: {nodes} nodes in {seconds:.2} s, {:.0} nodes a second", nodes as f64 / seconds);
    #[cfg(feature = "node-stats")]
    {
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
        if stats.first_layer_inputs > 0 {
            println!("  first layer inputs: {:.1}% zero, {:.1}% all-zero blocks of 4",
                share(stats.zero_inputs, stats.first_layer_inputs), share(4 * stats.zero_blocks, stats.first_layer_inputs));
        }
    }
}

/// Hidden, for the `i8` threat rows' design: the threat rows' weights at the scale the engine
/// quantizes them to, and what fitting them to `i8` would change, over the bench lines' positions.
/// Option 1 clips each weight to `i8`; option 2 quantizes the threats `k` bits coarser, the least
/// `k` at which all fit, and adds them back `<< k`. A change is in the units of a lane's 1.0.
fn weights(path: &str, lines: &[(Vec<Board>, Vec<PieceChanges>)]) {
    use fattorini::board::color::Color;
    use fattorini::network::quantized::{Quantized, HALF_ONE};
    use fattorini::network::rows::push_engine_rows;

    let bytes = std::fs::read(path).unwrap_or_else(|problem| panic!("{path}: {problem}"));
    let floats = file::read(&bytes).unwrap_or_else(|problem| panic!("{path}: {problem}"));
    let quantized = Quantized::from(&floats).unwrap_or_else(|problem| panic!("{path}: {problem}"));
    let architecture = &quantized.architecture;
    let rows = architecture.rows();
    let width = architecture.embedding_dim;
    let threats = rows.threat_row()..rows.engine_rows();
    let one = (HALF_ONE << quantized.shift) as f32;
    println!("{path}");
    println!("  {}", architecture.notation());
    println!("  shift {}, a lane's 1.0 is {one}", quantized.shift);
    if threats.is_empty() {
        println!("  no threat rows");
        return;
    }

    let largest = |range: std::ops::Range<usize>| quantized.table[range.start * width..range.end * width].iter().map(|q| q.unsigned_abs()).max().unwrap_or(0);
    println!("  largest |weight|: piece and state rows {}, threat rows {}", largest(0..rows.threat_row()), largest(threats.clone()));
    let mut magnitudes: Vec<u16> = quantized.table[threats.start * width..threats.end * width].iter().map(|q| q.unsigned_abs()).collect();
    magnitudes.sort_unstable();
    let percentile = |p: f64| magnitudes[((magnitudes.len() - 1) as f64 * p) as usize];
    let beyond = magnitudes.iter().filter(|&&m| m > 127).count();
    println!("  threat |weight| percentiles: 50% {}, 90% {}, 99% {}, 99.9% {}, 99.99% {}",
        percentile(0.5), percentile(0.9), percentile(0.99), percentile(0.999), percentile(0.9999));
    println!("  threat weights beyond 127: {beyond} of {} ({:.4}%)", magnitudes.len(), 100.0 * beyond as f64 / magnitudes.len() as f64);
    let mut k = 0;
    while floats.table[threats.start * width..threats.end * width].iter().any(|w| (w * one / (1 << k) as f32).round().abs() > 127.0) {
        k += 1;
    }
    println!("  option 2's k: {k}");

    // Each position's lanes: the threat rows' exact sum against each option's.
    let (mut perspectives, mut active, mut active_threats) = (0u64, 0u64, 0u64);
    let (mut clipped_total, mut clipped_most, mut coarse_total, mut coarse_most) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut active_rows = Vec::new();
    for (boards, _) in lines {
        for board in boards {
            for perspective in [Color::White, Color::Black] {
                active_rows.clear();
                push_engine_rows(architecture, board, perspective, &mut active_rows);
                let threat_rows: Vec<usize> = active_rows.iter().map(|&row| row as usize).filter(|row| threats.contains(row)).collect();
                perspectives += 1;
                active += active_rows.len() as u64;
                active_threats += threat_rows.len() as u64;
                for lane in 0..width {
                    let (mut exact, mut clipped, mut coarse) = (0i64, 0i64, 0i64);
                    for &row in &threat_rows {
                        let q = quantized.table[row * width + lane] as i64;
                        exact += q;
                        clipped += q.clamp(-127, 127);
                        coarse += ((floats.table[row * width + lane] * one / (1 << k) as f32).round() as i64) << k;
                    }
                    let clipped_change = (clipped - exact).abs() as f64 / one as f64;
                    let coarse_change = (coarse - exact).abs() as f64 / one as f64;
                    clipped_total += clipped_change;
                    coarse_total += coarse_change;
                    clipped_most = clipped_most.max(clipped_change);
                    coarse_most = coarse_most.max(coarse_change);
                }
            }
        }
    }
    let lanes = (perspectives * width as u64) as f64;
    println!("  over {perspectives} perspectives: {:.1} active rows, {:.1} of them threat rows ({:.1}%)",
        active as f64 / perspectives as f64, active_threats as f64 / perspectives as f64, 100.0 * active_threats as f64 / active.max(1) as f64);
    println!("  a lane's change, option 1 (clipped): mean {:.5}, largest {:.4}", clipped_total / lanes, clipped_most);
    println!("  a lane's change, option 2 (k = {k}): mean {:.5}, largest {:.4}", coarse_total / lanes, coarse_most);

    // The evaluation's drift: the network rebuilt with each option's threat weights, back in float
    // so that the engine quantizes them to exactly those integers, against the network as it is.
    let original = Network::from_bytes(&bytes, path).unwrap_or_else(|problem| panic!("{problem}"));
    let boards: Vec<&Board> = lines.iter().flat_map(|(boards, _)| boards).collect();
    let before: Vec<i32> = boards.iter().map(|board| original.evaluate(board)).collect();
    for bits in 0..=k {
        let mut changed = floats.clone();
        let mut clipped = 0usize;
        for weight in &mut changed.table[threats.start * width..threats.end * width] {
            let q = (*weight * one / (1 << bits) as f32).round();
            if q.abs() > 127.0 {
                clipped += 1;
            }
            *weight = ((q.clamp(-127.0, 127.0) as i32) << bits) as f32 / one;
        }
        let network = Network::from_bytes(&file::write(&changed), "changed").unwrap_or_else(|problem| panic!("{problem}"));
        let drifts: Vec<i32> = boards.iter().zip(&before).map(|(board, before)| (network.evaluate(board) - before).abs()).collect();
        let mean = drifts.iter().map(|&drift| drift as f64).sum::<f64>() / drifts.len() as f64;
        println!("  k = {bits}: {:.3}% clipped, drift over {} positions: mean {mean:.2} cp, largest {} cp",
            100.0 * clipped as f64 / magnitudes.len() as f64, drifts.len(), drifts.iter().max().unwrap_or(&0));
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Some(at) = arguments.iter().position(|argument| argument == "--weights") {
        let path = arguments.get(at + 1).unwrap_or_else(|| panic!("--weights takes a .nnue path"));
        weights(path, &lines());
        return;
    }
    let depth = arguments.iter().position(|argument| argument == "--search").map(|at| {
        arguments.get(at + 1).and_then(|depth| depth.parse::<u32>().ok()).unwrap_or_else(|| panic!("--search takes a depth"))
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
            search(name, network, depth);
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
