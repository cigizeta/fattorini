//! The network of the simplified engine: one implementation, specified by a few keys. Shared by the
//! trainer and the engine, so the two agree by construction.
//!
//! - `spec`: the specification, `Architecture`, and the row map and notation it implies.
//!
//! The rows of a position and the `.nnue` header follow in their own files. Until the trainer and the
//! engine switch to this module, the older network code (`features`' feature sets, `nnue`'s kinds)
//! runs beside it, unchanged.

pub mod spec;
