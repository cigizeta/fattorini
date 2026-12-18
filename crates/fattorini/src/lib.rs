/// `fattorini bench`: the node count and speed an SPSA client reports, and its clock is scaled by.
pub mod bench;
pub mod bench_positions;
pub mod board;
mod core_pinning;
pub mod eval;
/// The training record of a position and the row encodings the network builds on, shared by the
/// training binaries and the engine alike, so the two agree by construction.
pub mod features;
/// The curves that read centipawns as scores (the logistic at Elo's S for networks, atan scales for
/// teachers), the clamp on a network's evaluation, and the direct blend that builds the labels. Here
/// for the same reason as `features`: the engine and the trainer read a network through one set of
/// constants in one place, so the two cannot drift apart.
pub mod labels;
pub mod movegen;
/// The network of the simplified engine, specified by a few keys: shared by trainer and engine.
pub mod network;
/// What the search did with each quiet move, by history score and depth. Only under the
/// `move-stats` feature, for measuring move ordering; the engine never builds it.
#[cfg(feature = "move-stats")]
pub mod move_stats;
/// `node-stats` feature, for measuring what static evaluations cost a search; the engine never
/// builds it.
#[cfg(feature = "node-stats")]
pub mod node_stats;
pub mod perft;
pub mod pesto;
pub mod pipeline;
/// Polyglot keys, move encoding and book bytes. Here, not in `arena`, because `smithy` reads
/// master-game positions by the same key to find where a CCRL game's book ends.
pub mod polyglot;
pub mod search;
/// The AVX2/FMA3 slice kernels the network's forward pass is built on. Crate-private: it is an implementation
/// detail of how this engine evaluates, not part of its interface.
mod simd;
pub mod tablebase;
pub mod tt;
pub mod uci;
