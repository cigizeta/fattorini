/// `fattorini bench`: the node count and speed an SPSA client reports, and its clock is scaled by.
pub mod bench;
pub mod bench_positions;
pub mod board;
mod core_pinning;
pub mod eval;
/// The training record of a position and the row encodings the network builds on, shared by the
/// training binaries and the engine alike, so the two agree by construction.
pub mod features;
/// The label scale (`score`/`pawns_from_score` and the ceiling around them) plus the direct blend
/// that builds on it. Here for the same reason as `features`: the engine clamps a
/// network's pawns to exactly the ceiling the labels were built with, and one set of constants in
/// one place is what keeps those two from drifting apart.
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
