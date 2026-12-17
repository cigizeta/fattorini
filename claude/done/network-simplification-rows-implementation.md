# Network simplification, step 1: the shared row code, the implementation plan

The design: network-simplification.md, its "order of work", step 1. The library code that both the
trainer (step 2) and the engine (step 3) will read rows from, so the two agree by construction.

**Additive:** nothing existing changes behaviour. The old modules (`features::psq`,
`psq_threats`, `halfk`, `nnue.rs`'s kinds) stay until steps 2 and 3 switch to the new code, and are
deleted there. `features::full_threats` is reused as it is (rows, `row_of`, the move's changes).

## Where it lives

A new module, `crates/fattorini/src/network/`, one file a concern, as the design asks of the code:

- `network/spec.rs`: the specification, `Architecture` and its parts; its validation; the layout
  it implies (every offset and count derived, none written by hand); its notation.
- `network/rows.rs`: a position's active rows, for the engine and for training, and the single
  rows the engine's incremental update needs.
- `network/header.rs`: the `.nnue` header that carries the specification.

`network`, not `nnue`, so the old `nnue.rs` and the new code coexist until step 3 deletes the old.

## Step 1a: the specification and its layout

```rust
pub enum Core { Psq, Halfk(halfk::Layout) }      // Layout: Eight, Ten, Squares, as today's tables
pub enum TransformOutput { Screlu, Pairwise }
pub struct Head { pub hidden: Vec<usize>, pub piece_counts: bool }
pub struct Architecture {
    pub core: Core,
    pub threats: bool,
    pub embedding_dim: usize,
    pub transform_output: TransformOutput,
    pub head: Head,
}
```

`Architecture::validate`: halfk's buckets one of 8, 10, 32 (`halfk::Layout`, so 1 cannot be
written); `embedding_dim` positive, even for pairwise; every hidden width positive. Engine-side
constraints (widths a multiple of the SIMD lanes) are step 3's, not the specification's.

`Architecture::rows() -> RowMap`, the row map (not `Layout`, which stays halfk's bucket tables), in
this order a perspective:

| Block | psq | halfk |
|---|---|---|
| piece rows | 12 x 64 = 768 | buckets x 11 x 64 (704 a bucket) |
| state rows (castling, en passant) | 12 | 12 |
| typed threat rows, if `threats` | 90,384 | 90,384 |
| **engine rows** | | |
| piece factor (training only) | none | 704 |
| threat factor (training only), if `threats` | 16,384 | 16,384 |
| **training rows** | | |

The factors come after every engine row, so the engine's rows are the training rows' prefix and
the export folds the factors and drops them: no reordering anywhere.

`RowMap` exposes each block's first row and count, `engine_rows()`, `training_rows()`; and
`Architecture::head_inputs()` (`2 * embedding_dim` screlu, `embedding_dim` pairwise),
`head_sets()` (8 with piece counts, else 1).

**`Architecture::notation()`**, the project's notation generated from the specification, so every
log, error, the smithy page and `fattorini about` print the same truth:

- psq_v1: `(91,164 +> 256) * 2 -> 1`
- halfk_v1: `(96,028 +> 512) * 2 -> 16 -> 32 -> 1`

with the transform output and piece counts after it in words (`screlu`, `pairwise`, `8 heads by
piece count`).

**Tests:** the two configs' counts and notations above, engine and training rows (psq 91,164 and
107,548; halfk 96,028 and 113,116); `threats: false` drops both threat blocks; the validation's
refusals.

## Step 1b: the rows

One input, a `Board`: the trainer builds it from its `CanonicalPosition`, as its threats already
need (`board_from_canonical`). Rows are `u32` throughout (typed threat rows pass `u16`).

- `rows::push_engine_rows(arch, board, perspective, rows)`: the piece rows, the state rows, the
  typed threat rows; what a refresh sums.
- `rows::push_training_rows(arch, board, perspective, rows)`: the same, then each piece row's factor
  (halfk) and each typed row's factor (`full_threats::factor_row`), offset into their blocks.
- The single rows the engine's update needs, the same functions underneath, so a refresh and an
  update cannot disagree:
  - `piece_row(arch, perspective, king_view, piece, square)`, `king_view` the perspective's
    (bucket, mirrored), psq's always (0, false);
  - `push_state_rows(arch, rights, en_passant_file, perspective, mirrored, rows)`;
  - typed threats through `full_threats::row_of` plus the layout's first threat row.
- `rows::king_view(arch, board, perspective)`: halfk's (bucket, mirrored) from the own king, psq's
  (0, false). The one place mirroring is decided.
- `rows::piece_count_set(board)`: `(pieces - 1) / 4`, kings counted, 0 to 7; read only when the
  head has piece counts.

The piece planes: psq's 12 (own pawn to king, the opponent's pawn to king), oriented by the
perspective, never mirrored; halfk's 11 (both kings on the shared plane), today's
`halfk::piece_row` exactly. The state rows: today's `halfk::push_state_rows` exactly, mirrored with
halfk's king and never for psq.

**Tests:**

- **Agreement with the trusted code**, the code that trained the champion and the typed attempt: on
  the bench positions, both perspectives, halfk's piece and state rows equal today's
  `halfk::piece_rows` and `halfk_state_rows` moved by the new offsets, and its typed rows today's
  `full_threats::push_rows_from`; psq's piece rows today's `psq::piece_row`'s, the kings on their
  own planes. The rewrite proved equal to what is known to work, before the old code goes.
- **A census:** a position's engine rows are exactly its pieces plus its active state rows plus its
  attacks (`attackers_to` over every occupied square), all inside `engine_rows()`, none repeated.
- **Symmetry:** a position and its colour-swapped mirror give the swapped perspective the same
  rows, both cores; for halfk, a position and its left-right reflection (castling rights swapped)
  give the same rows; for psq they generally do not, and the test says so.
- **Training rows:** each factor row is its engine row's factor, inside its block.
- `piece_count_set` on the start position (32 pieces, set 7) and a king-and-pawn ending (3, set 0).

## Step 1c: the header

After the magic and a new format version (4): core (0 psq, 1 halfk), king buckets (0 for psq, else
8, 10 or 32), threats (0 or 1), `embedding_dim`, transform output (0 screlu, 1 pairwise), the
hidden widths (count, then each), piece counts (0 or 1); then the weights (step 3 defines their
blocks). `header::write(arch, writer)` and `header::read(bytes) -> Result<Architecture, String>`,
validated; any other version is refused naming it ("format version 2, written by an older
Fattorini; this build reads version 4").

**Tests:** a round trip for each of psq_v1, halfk_v1 and variants (pairwise, piece counts, no
threats, 10 and 32 buckets, no hidden layer); a truncated header, an unknown core, and versions 1
to 3 refused with their messages.

## Checks

Each sub-step: tests and clippy clean (`cargo clippy --workspace --all-targets`). No speed reading:
nothing here runs in the search yet.

## Run log

**2026-12-03, step 1a written** (not yet compiled): `crates/fattorini/src/network/mod.rs` and
`network/spec.rs`, `pub mod network` in `lib.rs`. As planned, with these details:

- `Core::halfk(buckets)` builds halfk from a count through `halfk::Layout::of_buckets`, so 8, 10
  and 32 are the only counts that exist; `Architecture::validate` checks only what the types allow
  (width positive, even for pairwise, hidden widths positive).
- `RowMap` holds each block's size; every first row is a method summing the blocks before it.
- `notation()` writes the transform output and piece counts as words after the notation:
  `(96,028 +> 512) * 2 -> 16 -> 32 -> 1, screlu`; with both options, `..., pairwise, 8 heads by
  piece count`.
- `STATE_ROWS` and halfk's factor and layout come from `features::halfk`, typed threats' counts
  from `features::full_threats`: the old modules stay the source of these constants until steps 2
  and 3 move what survives.

Tests and clippy clean, committed and pushed (the developer).

**2026-12-03, step 1b written** (not yet compiled): `network/rows.rs`. One change from the plan:
**psq's planes are the release network's, interleaved** (`2 * type + opponent`: own pawn, opponent
pawn, own knight, ...), not own then opponent. So psq's rows are not merely remapped from the old
code but equal to it: `features::psq::active_rows`, castling and en passant included, row for row,
with typed threats from row 780. Halfk's piece rows go through `halfk::piece_row` itself, the
champion's. `KingView` (bucket, mirrored) is the one place mirroring is decided.

Tests: on 7 positions and up to 40 random plies after each, both perspectives: psq's rows equal the
release network's (and those plus typed threats from 780); halfk's equal the champion's pieces and
state and the typed threats at the new offsets; a census (pieces + rights + en passant file +
`attackers_to`'s attacks, each row once, all inside the map); colour-swap symmetry for both;
halfk's rows unchanged by a left-right reflection, psq's changed; the training rows the engine's,
unchanged and first, then one factor each for halfk's pieces and every typed threat; the piece-count
set. Tests and clippy clean, committed and pushed (the developer).

**2026-12-03, step 1c written** (not yet compiled): `network/header.rs`. Every field a little-endian
`u32` after the magic, as the old format writes its numbers (the plan's `u8` fields dropped: one
width for every field is simpler, and 28 bytes or so is nothing beside the weights). `write` returns
the bytes; `read` returns the validated architecture and the header's length, where the weights
begin. A guard of 8 hidden layers at most, so garbage is never read as a vast count. Versions other
than 4 refused naming the version and whether it is older or newer.

Tests: five architectures round-trip, the weights' offset right; a header cut at every length is an
error naming the field it lacks; versions 1, 2, 3 and 5 refused by name, a bad magic refused; each
field out of its values refused, psq with king buckets refused.
