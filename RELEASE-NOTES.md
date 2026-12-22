# Fattorini 2027.1.0

Fattorini is a UCI chess engine written in Rust, with a neural network evaluation (NNUE) trained on a limited compute budget.

## Changes since 2026.11.0

- **A new network,** `lc0-halfk-v1` generation 1, written `(65,452 +> 512) * 2 -> 16 -> 32 -> 1` against 2026.11.0's `(4,876 +> 256) * 2 -> 1`: 8 king buckets of piece-square inputs, the castling rights and the en passant file, and 59,808 typed threats following Stockfish's set; two hidden layers. Trained on Leela Chess Zero's data, like the previous one.
- **Search and time parameters tuned again by SPSA,** with the new network.
- **`Move Overhead` defaults to 100 ms** (was 20).
- **An en passant square that no legal capture can use is dropped,** as the rules of repetition require: such positions now repeat, and the network no longer sees the square.
- **A book,** [*Behind Fattorini: Techniques of computer chess programming*](https://cigizeta.github.io/fattorini/), written alongside the engine, explains the techniques behind it. It is also attached to this release as `fattorini-v2027.1.0.pdf` and `fattorini-v2027.1.0.epub`.

## Requirements

Windows, 64-bit, and a CPU of the x86-64-v3 level (AVX2, BMI2: Intel Haswell or AMD Excavator or later; AMD CPUs before Zen 3 run it slowly). On an older CPU the engine says so and exits. Nothing to install: one `.exe`, which writes no file. The `.exe` is not code-signed, so SmartScreen may warn on its first run.

## Use

Add `fattorini-v2027.1.0.exe` to any UCI GUI. The options (`Hash`, `Threads`, `SyzygyPath`, `MultiPV`, `Ponder`, `Move Overhead`) are described in the [README](https://github.com/cigizeta/fattorini#uci-options). `fattorini about` prints the version, network and build.

## Strength

We estimate Fattorini 2027.1.0 at **3423 ± 12 on CCRL 40/15's scale, one CPU**, and 2026.11.0 at 3204 ± 13: a gain of **219 ± 17 Elo**. Both estimates come from our own games at a short time control, where the two versions played the same six engines. As a cross-check, CCRL itself rates 2026.11.0 at 3231 ± 54 (list of 2026-12-14, 68 games), which agrees with our estimate within the error. The [README](https://github.com/cigizeta/fattorini#strength) explains the method.

## License

Fattorini is free software under the GNU Affero General Public License, version 3 only. The source of this release is the repository at its tag, `v2027.1.0`. `fattorini licenses` prints the notices of the third-party code built into the executable.

The network was trained on positions from the self-play games of [Leela Chess Zero](https://lczero.org), test91 run's training data (storage.lczero.org), made available under the [Open Database License (ODbL) 1.0](https://opendatacommons.org/licenses/odbl/1-0/), its contents under the [Database Contents License (DbCL) 1.0](https://opendatacommons.org/licenses/dbcl/1-0/). The conversion of that data into Fattorini's training positions is in `crates/smithy/src/lc0/`.
