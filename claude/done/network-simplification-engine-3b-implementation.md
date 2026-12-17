# Network simplification, step 3b: the accumulator, the implementation plan

The design: network-simplification-engine.md, "order of work", 3b. Step 3a gave `network::quantized`
and the scalar `network::evaluate`. This step gives the incremental accumulator, its refresh cache,
and the SIMD paths, each against its oracle. Additive: the search still runs the old `nnue.rs` until
3c.

## Step 3b.1: `network/changes.rs`, what a move changes

- `PieceChanges::of_move(parent, mv)`: the old one moved here unchanged (at most four entries:
  the capture, the mover off, the mover or its promotion on, the castling rook off and on).
  `PieceChanges::between(parent, child)`: the 12 bitboards' differences, for a null move and the
  tests' oracle.
- Nothing else of the old `ChangedRows`: the rows come from `rows.rs` below.

## Step 3b.2: `network/accumulator.rs`

```rust
/// Both perspectives' lane sums, indexed by colour, as the search's per-ply stack holds them.
pub struct Accumulator { pub sums: [Vec<i16>; 2] }

/// The rows one update adds and removes, a perspective: fixed arrays, owned by the search thread.
pub struct Scratch { added: [[u32; MAX_ROWS]; 2], removed: [[u32; MAX_ROWS]; 2], counts: ... }
```

- `refresh(quantized, board, perspective, sums)`: the bias plus `rows::push_engine_rows`, wrapping;
  the same integers as `evaluate::sums`.
- `update(quantized, parent, child, parent_board, child_board, changes, scratch, cache)`, per
  perspective:
  1. **King view changed** (`rows::king_view` of parent and child differ: halfk's bucket or mirror):
     refresh through the cache (3b.3), done.
  2. **Pieces:** each change's `rows::piece_row` with the perspective's view, into added or removed.
  3. **State:** `rows::push_state_rows` of the parent and the child, their difference.
  4. **Threats** (if the spec has them): `full_threats::for_each_move_change(parent_board,
     changes, ...)`, each change's row `rows().threat_row() + full_threats::row_of(...)`, as the
     old `update_typed` maps it; a row added and removed in one move cancels in the sum (wrapping).
  5. **Apply:** one pass, child = parent + added rows - removed rows.
- `MAX_ROWS`: 256 for threats (the old `MAX_TYPED_CHANGES`) plus 16 for pieces and state; more is a
  bug, a panic naming it.

## Step 3b.3: the refresh cache

Owned by the search thread, cleared when the network changes (no global identity counter): an entry
per (perspective, bucket, mirror) holding the sums of the bias and its piece rows, and the 12
bitboards they were computed for. A refresh: the entry's bitboards against the board's give the
pieces added and removed, applied to the entry (which is then the board's); then the state rows and
the typed threat rows added from scratch, since they do not depend on the bucket alone. Psq never
refreshes in search (its view never changes) but the same function serves the root.

## Step 3b.4: SIMD

- The update's pass: `simd::update_i16_avx2`'s kernel (it adds wrapping, as `_mm256_add_epi16`),
  its row indices as `u32` rows of the quantized table.
- The evaluation: the transform output to `u8` products (`simd`'s screlu and pairwise activation
  kernels, adapted to `HALF_ONE << shift`), the first hidden layer by `dots_i8_8` (AVX-VNNI where
  detected), the output-only head's `i16` dot; later layers' `f32` as the old
  `second_layer_and_output`.
- Each SIMD path has the scalar path of 3a as its oracle: equal, bit for bit, `f32` included (the
  same order of operations, as the old engine's paths were).

## Tests

- **Oracle 1, update equals refresh,** bit for bit: random games from varied positions (castling
  both ways, en passant, promotions and under-promotions, kings crossing the board's middle and the
  bucket edges, null moves), every spec variant, every ply's updated sums against a refresh.
- **The cache:** a refresh through the cache equals one from scratch, after many cached refreshes
  of other boards in between.
- **Oracle 3, SIMD equals scalar:** the update and every evaluation step, bit for bit, on the same
  games.
- **The bounds:** the most rows a move changed, over the games, printed and under `MAX_ROWS`.

## Not in this step

The search and every consumer, loading, the deletions (3c); speed (3d).

## Run log

**2026-12-03, 3b.1 to 3b.3 written** (not yet compiled): `network/changes.rs` and
`network/accumulator.rs`. Changes from the plan:

- **No `PieceChanges::between`:** a null move changes no piece (`PieceChanges::none()`), only the
  side to move and the en passant file, which the state rows' difference already covers; and the
  tests' oracle is a refresh from scratch, not a board difference.
- The update's apply is already the SIMD kernel (`simd::update_i16_avx2`, wrapping), so oracle 1
  checks it against the scalar refresh directly. The refresh cache's piece rows are applied scalar
  for now (3d's to speed up if the profile asks).
- Not yet: 3b.4's SIMD evaluation (the activations, the head's `i8` dots), next.

Test: every variant (psq and halfk 8 with threats, psq and halfk 10 without, halfk 32 with), 6
positions (castling both ways, en passant, promotions, kings far apart) times 4 random games of 60
plies, a null move every ninth ply when not in check: every update equal to a refresh from scratch,
every root through the cache equal too; the most rows one perspective changed printed.

First run: 1,416 plies a variant, every update equal to its refresh. At most 31 rows a perspective
in one update with typed threats, 6 without, far under `MAX_ROWS` (272). Committed and pushed
(the developer).

**2026-12-03, 3b.4 written** (not yet compiled): `evaluate::evaluate_sums`, the vectorized
evaluation, over `simd`'s screlu and pairwise activation kernels, `pack_u8_avx2`, `dots_i8_8` and
`hidden_values_avx2`, and a new `simd::dot_i16_avx2` for the output-only head. `I8Rows` and the
output head now hold their denominators (`PRODUCT_ONE * scale`), computed once at load, so both paths
divide by the same `f32`. The head's later `f32` layers stay scalar, in the scalar path's order, so
the result is bit for bit the same; they and the per-evaluation allocations there are 3d's.
`vectorizable` says whether a network's widths suit the kernels (every v1 network's do). Test: on
every variant and every position of 3a's set, the vectorized evaluation equal to the scalar one, bit
for bit.
