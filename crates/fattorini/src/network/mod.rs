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
//! - `engine`: the network the engine plays with (`Engine`) and a search thread's state (`Evaluator`).
//!
//! Until the trainer and the engine switch to this module, the older network code (`features`'
//! feature sets, `nnue`'s kinds) runs beside it, unchanged.

pub mod accumulator;
pub mod changes;
pub mod engine;
pub mod evaluate;
pub mod file;
pub mod header;
pub mod quantized;
pub mod reference;
pub mod rows;
pub mod spec;
#[cfg(test)]
mod testing;
