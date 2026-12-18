//! The network of the simplified engine: one implementation, specified by a few keys. Shared by the
//! trainer and the engine, so the two agree by construction.
//!
//! - `spec`: the specification, `Architecture`, and the row map and notation it implies.
//! - `rows`: a position's rows, for the engine and for training, and the single rows an update reads.
//! - `header`: the `.nnue` header, which carries the specification.
//! - `file`: a whole `.nnue` file, the header and the weights.
//! - `reference`: the evaluation in plain `f32`, the oracle the trainer and the engine are tested against.
//! - `quantized`: a file's network as the engine computes with it, quantized at load.
//! - `evaluate`: the quantized evaluation, step by step in integers.
//! - `changes`: the pieces a move changes.
//! - `accumulator`: both perspectives' sums, refreshed (through the refresh cache) and updated.
//! - `engine`: the network the engine plays with (`Network`) and a search thread's state (`Evaluator`).
//! - `fit`: whether a network's accumulator sums fit `i16`, measured on positions.
//! - `pawn_scale`: a network's pawn against PeSTO's, measured at load.
//! - `tuning`: the tuned search and clock in the files beside a network.

pub mod accumulator;
pub mod changes;
pub mod engine;
pub mod evaluate;
pub mod file;
pub mod fit;
pub mod header;
pub mod pawn_scale;
pub mod quantized;
pub mod reference;
pub mod rows;
pub mod spec;
pub mod testing;
pub mod tuning;
