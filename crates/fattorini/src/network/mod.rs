//! The network of the simplified engine: one implementation, specified by a few keys. Shared by the
//! trainer and the engine, so the two agree by construction.
//!
//! - `spec`: the specification, `Architecture`, and the row map and notation it implies.
//! - `rows`: a position's rows, for the engine and for training, and the single rows an update reads.
//! - `header`: the `.nnue` header, which carries the specification.
//!
//! Until the trainer and the engine switch to this module, the older network code (`features`'
//! feature sets, `nnue`'s kinds) runs beside it, unchanged.

pub mod header;
pub mod rows;
pub mod spec;
