//! What the network costs a search, call by call: an accumulator update (`Evaluator::push`), an
//! evaluation from the accumulators (`Evaluator::evaluate`), and an evaluation from scratch
//! (`Network::evaluate`), in nanoseconds. In-process and single-threaded, unlike `search_bench`,
//! which drives a real UCI engine: a process boundary would bury these numbers.
//!
//! `cargo bench --bench network_bench` measures random networks of the v1 shapes; a `.nnue` path
//! measures that network instead. The line each call is measured on: every bench position, then 40
//! random legal plies from it, the same for every run.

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

fn main() {
    let lines = lines();
    let plies: usize = lines.iter().map(|(_, changes)| changes.len()).sum();
    println!("{} positions, {plies} plies, each line {REPEATS} times\n", lines.len());
    match std::env::args().skip(1).find(|argument| argument.ends_with(".nnue")) {
        Some(path) => measure(&path, &Network::load(&path).unwrap_or_else(|problem| panic!("{problem}")), &lines),
        None => {
            measure("psq v1, random", &random_network(Core::Psq, 256, Vec::new()), &lines);
            println!();
            measure("halfk v1, random", &random_network(Core::halfk(8).unwrap(), 512, vec![16, 32]), &lines);
        }
    }
}
