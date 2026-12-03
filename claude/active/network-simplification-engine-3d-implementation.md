# Network simplification, step 3d: the implementation plan

The design: network-simplification-engine-3d.md. This plan covers 3d.1, the measurements; each
option after it gets its own section here once 3d.1 has ranked them.

## Step 3d.1: measure

### `network_bench --search <depth>`

The bench positions (`bench_positions::POSITIONS`) searched to `depth`, one thread, a fresh TT per
position, through `bench::bench_at_depth` as `fattorini bench` does, with the network the bench
measures (random v1, or a `.nnue`). Prints nodes, seconds and nodes a second per network. Without
`--search`, the bench is unchanged.

Under `--features node-stats`, after each network's search, the calling thread's `node_stats::take`:

- **Per node:** updates, evaluations, evaluations of a position the TT held, quiescence nodes.
- **Updates:** the share never read by any evaluation (`needed_updates` against `updates`).
- **Per update, new counters:** rows applied (added plus removed, one perspective's mean), the
  perspectives refreshed instead (a king crossing a bucket or the mirror), and the pairs of one row
  both added and removed in one update (option C's saving).

### The new counters

`node_stats` gains `update_rows`, `cancelled_rows` and `refreshes`, counted in
`accumulator::update` under `#[cfg(feature = "node-stats")]`, from the scratch it already fills:
for each perspective not refreshed, its added and removed counts, and the rows in both lists (a
quadratic match over at most `MAX_ROWS`, for counting, never in a real build). A refreshed
perspective counts one refresh.

**Test:** `node_stats`' own test extended with the new fields; and in `accumulator`'s tests, under
the feature, a rook moving between two rooks (a3 to a5, rooks a1 and a8) counts its two cancelled
x-ray pairs per perspective, a lone king step none, as the deleted `cancelled_pairs` test did.

### The runs (the developer, any idle machine)

```
cargo bench --bench network_bench -- --search 12
```

```
cargo bench --bench network_bench --features node-stats -- --search 12
```

Then a samply profile of the first, on halfk v1. Depth 12, not 16: random weights grow broad trees,
and 16 would take long on 49 positions; the parent design's depth 16 is for the candidate.

### Then

The ranking in network-simplification-engine-3d.md revised from the ratios and the profile, logged
below, before any option is planned.

## Step 3d.2: no allocation in the evaluation

The profile (run log, 2026-12-03) found `RtlAllocateHeap` at 3.5% of the run, from `RawVec`, and a
`zip` fold at 4.2%: `evaluate_sums` computes a head's later `f32` layers through `dense`, which
returns a new `Vec`, plus a `clone` of the first layer's values, three allocations an evaluation on
halfk. Fix: `Buffers` gains two `f32` buffers as wide as the widest hidden layer, and `dense_into`
writes a layer's outputs into one with `dense`'s own expression, so every value is the same `f32`.
**Oracle:** the vectorized evaluation equals the scalar one bit for bit (the existing test).
**Measure:** `network_bench` (calls) and `--search 8` (nodes a second), before and after.

## Step 3d.3: the refresh in one vectorized pass

A halfk-only profile after 3d.2 (run log) put `accumulator::update` at 50% of the search, and a
scalar `zip` fold at 8.9% with `add_row` 3.4%: `RefreshCache::refresh` brings its entry to the board
with a scalar `add_row` or `subtract_row` for each piece that differs, then adds every typed threat
row of the board, often 60 to 100, each a scalar loop over 512 lanes. Halfk refreshes 6.7% of its
perspectives; psq never.

Fix: the refresh collects its rows into lists (the entry's removed and added pieces; then the state
and threat rows) and applies each list with `update_i16_avx2`, the update's own kernel: the entry
brought to the board in one call, `sums` from the entry plus the rest in a second. The same
wrapping integer sums, so **the oracle**, every update equal to a refresh from scratch bit for bit,
holds as it is; `refresh_from_scratch` keeps the scalar `add_row`, the independent path.
**Measure:** `network_bench` and `--search 8`, before and after; the node count unchanged.

## Step 3d.4: the threat changes' board copied whole

`full_threats::for_each_move_change` starts each update by building its own copy of the parent
board (`Scratch::of`): the 12 bitboards one at a time, and the mailbox rebuilt by walking every
occupied square, about 32 `Bitboard::next` and `piece_at` calls an update, part of the profile's
`Bitboard::next` (3.7%). Fix: `Board` gains `pieces()` and `mailbox()`, its arrays by value, and
`Scratch::of` copies them whole. The same pieces and mailbox, so the same changes in the same order:
**the oracle** is `full_threats`' own tests (a move's changes against both boards' rows) and every
update equal to a refresh. **Measure:** as 3d.3; the node count unchanged.

## Step 3d.5: the later `f32` layers, eight outputs at a time

The profile after 3d.4 (run log) traced the scalar-loop cluster, about 9% of halfk's search (the
`zip` fold, `mul`, the `sum` closure, `range` `next`, `unchecked_add`), to `dense_into` under
`evaluate_sums`: halfk's `16 -> 32` layer, 512 scalar multiply-adds an evaluation, and the `32 -> 1`.

Fix: `dense_into` computes eight outputs in one AVX register. Each output keeps its own sum in
the same order as today: start at `0.0`; for each input in order, a separate `_mm256_mul_ps` then
`_mm256_add_ps`, never a fused multiply-add, which rounds once instead of twice; the bias added
last. Every lane does exactly the scalar expression's operations, so every output is the same
`f32`. It loads eight consecutive weights per input, so the layer's weights are kept transposed
too (input-major), made once at load beside the file's order. A layer whose outputs are not a
multiple of eight (the `32 -> 1`) keeps the scalar loop for its remainder.

**Oracle:** the vectorized evaluation equals the scalar one bit for bit (the existing test), plus
a new test of `dense_into` against the scalar expression on random layers of 16, 32 and 1 outputs;
the node count unchanged. **Measure:** as 3d.3.

## Step 3d.6: the update's rows prefetched as they are found

The apply step is about 23% of halfk's search (run log, after 3d.4): about 15 rows of 512 lanes a
perspective from a 98 MB table, read block by block across the rows, a pattern the hardware
prefetcher cannot follow. Part arithmetic (about 1,000 vector adds a push), part waiting: how much of
each is not known.

Fix: `simd::prefetch_row` issues one `_mm_prefetch` (`T0`) a cache line of a row; `update` calls it
for each piece and threat row the moment it pushes the row to the scratch, so the loads run while it
still finds the move's other changes. Prefetches change no value: **the oracle** is untouched (every
update equal to a refresh; the node count). **Measure:** as 3d.3. If the push barely moves, the
apply step is arithmetic, and cancelled pairs (option C) is next; if it drops, prefetching the
refresh's rows too.

## Step 3d.7: cancelled pairs dropped (option C)

3d.6 showed the apply step is arithmetic: every row it skips is saved. A row both added and removed
in one update (about 0.67 pairs of 15 rows a perspective, 3d.1) is dropped before the apply step, a
search of the removed rows for each added one (a few dozen comparisons). Wrapping sums: the dropped
pair and the reordered lists change no value, so **the oracle** stands (every update equal to a
refresh, the node count). The node-stats counters still count the rows before the drop.
**Measure:** as 3d.3; expected about 2% of the search, the apply step's share times 9%.

## Step 3d.8: the release profile

The workspace had no `[profile.release]`: 16 codegen units and thin local LTO. It gains
`lto = "fat"` and `codegen-units = 1` (the bench profile inherits them). Not `panic = "abort"`:
lan-http and the smithy catch panics, and a profile is the whole workspace's. Code generation
only, no value changes: **the oracle** is the node count. **Measure:** `--search 8` three times
before and three after, the median of each, since the runs spread by about ±4% (3d.7); release
builds get slower, to note.

## Step 3d.9: the table aligned to 64 bytes

`Quantized.table` is a `Vec<i16>`, aligned to 2 bytes by its type, to 16 by the allocator in
practice: if a row's start is 16 and not 32 bytes aligned, half the apply step's 32-byte loads
straddle a cache line. Fix: the table (and the transform's bias) in a small type that allocates
on a 64-byte boundary and derefs to `[i16]`, so no caller changes; a row is 512 or 256 lanes,
1,024 or 512 bytes, so every row then starts on a line. The refresh cache's entries alike if the
table alone moves the push. No value changes: **the oracle** as 3d.8, with a test that the table's
start is 64-byte aligned. **Measure:** as 3d.8.

## Step 3d.10: the threat rows' tables at compile time

A psq-only profile at `--search 12` (run log) showed `Once::is_completed` 1.1% and `atomic_load`
1.8% self: `full_threats::row`, on every typed row of every update, reads its tables through
`tables()`' `OnceLock`. Fix: the two tables `row` reads, each piece's empty-board reach and its
first pair, become `static`s computed at compile time by a `const fn` that walks steps and rays
itself; `tables()` stays for the training's `factor_row` and the tests. **Oracle:** a test that
the compile-time tables equal `tables()`' (built through the move generator), the rows' existing
tests, the node count. **Measure:** three runs a side, medians, both networks. The move
generator's rook and bishop tables are `LazyLock`s too: a later step if this one pays.

## Step 3d.11: the rook and bishop tables at compile time

The move generator's PEXT tables were `LazyLock`s, checked on every slider lookup: move generation,
SEE, check detection, the threat changes. `SlidingAttackTable<N>` now holds a fixed array of `N`
patterns (rook 102,400, bishop 5,248) and `build` is a `const fn` (a hand-written PDEP, the masks
and rays walked by file and rank), so both tables are plain `static`s; the rook's needs
`#[allow(long_running_const_eval)]`. **Oracle:** a test that walks every square and every subset of
its mask, comparing `rook_attacks` and `bishop_attacks` with a run-time walk over `Square`s; the
node count. **Measure:** three runs a side, medians; compile time noted.

## Step 3d.12: the move picker's sort, one array of keys

A psq-only profile after 3d.11 (run log) put `move_picker::sort_descending`, a stable insertion sort
shifting `moves` and `scores` together, at 8.1% self, the search's largest function. Fix: each move
becomes one `u64`, its score made unsigned (order kept) above its index inverted, sorted by
`sort_unstable` descending; the moves and scores are rebuilt from the keys. The keys' order is the
stable descending order exactly, so **the oracle** is a test against the old insertion sort (kept
in the test) on random scores with many ties and the extremes, and the node count. Stockfish's
partial sort (only quiets above `-3560 * depth` sorted) would save more but changes the search: a
duel's question, not this step's.

## Step 3d.13: a whole board's threats, one loop over the attacked pieces

A halfk-only profile after 3d.12 (run log) put `Bitboard::next` at 4.4% self, the largest entry
outside the network's arithmetic; 188 of its 619 samples come from `full_threats::push_rows_from`,
which a refresh calls once a perspective. For every attacking piece it loops over the 12 target
bitboards (2 colours by 6 types), building and draining a `squares()` iterator for each, most of them
empty. Fix: one loop over `attacks & occupancy`, the target read from the board's mailbox
(`Board::piece_at`), so an attacker costs one iterator and one step an attacked piece. The rows are
the same set, in another order; the accumulator adds them, and `i16` wrapping addition does not
depend on the order, so the sums are bit for bit the same. **The oracle:** the existing tests, which
compare the rows sorted (`the_rows_are_every_attack_on_the_board_typed` against `attackers_to`, the
colour swap, the mirror, the change sums), and the node count. **Measure:** three runs a side on
halfk, medians.

## Run log

**2026-12-03, 3d.1 written** (not yet compiled): the counters `updated_perspectives`, `update_rows`,
`cancelled_pairs`, `refreshes`; `network_bench --search`. The cancelled-pairs test runs only under
`--features node-stats`.

**2026-12-03, 3d.1 measured** (random weights). Depth 12 never finished on halfk: its random head
(weights within ±0.5 on 1,024 inputs) makes the evaluation jump between neighbouring positions, the
move ordering fails and the tree explodes (depth 6: 1.93M nodes against psq's 0.22M). A node's cost
is the code's, so depth 8, which both finish:

| | nodes | nodes a second | ns a node |
|---|---|---|---|
| psq v1, depth 8 | 1,335,607 | 1,444,379 | 692 |
| halfk v1, depth 8 | 16,250,333 | 907,230 | 1,102 |
| psq v1, depth 12 | 22,011,501 | 1,749,678 | 572 |

Under `node-stats` (slower, its counting included):

| | updates a node | evaluations a node | TT held | never read | rows a perspective | cancelled pairs | refreshes |
|---|---|---|---|---|---|---|---|
| psq v1 | 0.964 | 0.872 | 5.3% | 3.4% | 14.65 | 0.69 | 0.0% |
| halfk v1 | 0.967 | 0.834 | 2.5% | 4.1% | 15.03 | 0.67 | 6.7% |

**Read:** a node pushes and evaluates almost every time. With the call costs of `network_bench`,
halfk's network is about `0.967 x 311 + 0.834 x 330 = 576 ns` of its 1,102, and psq's
`0.964 x 183 + 0.872 x 28 = 200 ns` of its 692: the rest, about 500 ns in both, is the search
outside the network, the whole 2M budget by itself. The ratios come from random trees; the rows
and pairs a perspective depend on the moves, not the weights, so those should hold.

**The ranking revised** (network-simplification-engine-3d.md):

1. **A, the sparse first hidden layer:** halfk's evaluation is about 275 ns a node, the largest
   network item. Its saving is measured on a candidate (the zero share).
2. **The search outside the network, about 500 ns a node:** new to the design. The profile places
   it: move generation, the picker, the TT, the refresh cache's refreshes (6.7% of halfk's
   perspectives).
3. **C, cancelled pairs:** 0.67 pairs of about 15 rows, about 9% of the push's rows, about 25 ns a
   node. Small.
4. **B, lazy updates:** 4.1% of updates never read, about 12 ns a node. Small.
5. **D, the TT's evaluation:** 2.5% to 5.3% of evaluations. Small; skipped unless the profile or a
   candidate says otherwise.

**2026-12-03, the first profile** (samply, `--search 8`, psq and halfk together, line tables on
through `CARGO_PROFILE_BENCH_DEBUG=line-tables-only`), self time: the update's apply step about 16%
(`sub_epi16` 6.0%, `add_epi16` 5.8%, and `loadu` shown as `copy_nonoverlapping`, about 4.1%), 82% of
it under quiescence; a `zip` fold 4.2%; `RtlAllocateHeap` 3.5%, from `RawVec`; the `i8` first hidden
layer (`dpbusd`) 3.2%. The allocation is `evaluate_sums`' later layers: step 3d.2. The apply step
waits on the 98 MB table's rows: a prefetch, or `i8` threat rows as Stockfish keeps them, joins the
options, to rank on a halfk-only profile after 3d.2.

**2026-12-03, 3d.2 measured:** halfk's evaluation 330 to 251 ns (-24%), its push unchanged (313 ns);
`--search 8` 907,230 to 980,517 nodes a second (+8%), the node count unchanged (16,250,333), as an
evaluation equal bit for bit must leave it. psq unchanged (no hidden layer): 1,413,104.

**2026-12-03, a halfk-only profile after 3d.2** (samply, 6,293 samples of halfk's `--search 8`),
self time: the apply step's loads 6.8%, `sub_epi16` 6.0%, `add_epi16` 5.0% (`update_i16_blocks`
21% in all); a scalar `zip` fold 4.7% (8.9% in all, with `add_row` 3.4%: the refresh); attacks walked
(`Bitboard::next` 3.7%, `attacks_of` 1.8%, `full_threats::row` 1.4%, the update's threat closure
5.6% in all); `dpbusd` 2.6%. `accumulator::update` is 50% of the search. The order: 3d.3, the
refresh vectorized; then the update's threat changes (about 15%); then the apply step's memory wait
(21%); then the sparse first layer (about 8%, on a candidate).

**2026-12-03, 3d.3 written** (not yet compiled): `RefreshCache::refresh` applies the entry's piece
diffs in one `update_i16_avx2` call (into `sums`, copied back to the entry, since the kernel's child
and parent are distinct slices), then the state and threat rows in a second; `subtract_row` gone.

**2026-12-03, 3d.3 measured:** halfk's push 313 to 295 ns (-6%), its evaluation 264 ns (noise
against 251); `--search 8` 980,517 to 1,021,915 nodes a second (+4%), the node count unchanged
(16,250,333). psq unchanged (it never refreshes): push 183 ns, 1,452,516 nodes a second.

**2026-12-03, 3d.4 measured:** push psq 183 to 176 ns (-4%), halfk 295 to 290 ns (-2%); `--search
8` psq 1,452,516 to 1,461,757 (+0.6%), halfk 1,021,915 to 1,034,028 (+1.2%), both node counts
unchanged. Small, as a copy of about 32 squares should be; at the edge of the noise.

**2026-12-03, a halfk-only profile after 3d.4** (samply, inverted call tree), self time: the apply
step `add_epi16` 8.7%, `sub_epi16` 8.6%, `copy_nonoverlapping` 3.5%, `update_i16_blocks` 2.3%
(about 23% in all); `dpbusd` 4.2%; `Bitboard::next` 3.5%; then a run of scalar-loop frames, a `zip`
fold 2.9%, `range` `next` 2.2%, `mul` 2.1%, `unchecked_add` 2.0%, a `sum` closure 1.9%, `ptr::write`
1.6%, `slice` `next` 1.5% (about 14% together, callers to be read); `full_threats::row` 1.8%,
`row_of` 1.6%, the update's threat closure 1.7%.

**2026-12-03, 3d.5 written** (not yet compiled): `simd::dense_f32_avx2`, from each later layer's
weights transposed at load (`Head::Hidden`'s `transposed`); its lanes start at `Iterator::sum`'s own
empty sum, so a signed zero matches whatever std starts from. `dense_into` gone; the scalar `dense`
keeps the expression the kernel's test and the evaluation test compare with.

**2026-12-03, 3d.5 measured:** halfk's evaluation 248 to 188 ns (-24%), its push unchanged (295 ns);
`--search 8` 1,034,028 to 1,144,424 nodes a second (+11%), the node count unchanged (16,250,333).
psq unchanged (no later layer): 1,476,089. halfk since 3d.1: 907,230 to 1,144,424 (+26%).

**2026-12-03, 3d.6 measured and reverted:** halfk's push 295 to 306 ns, `--search 8` 1,144,424 to
1,084,851 nodes a second (-5%); psq 1,476,089 to 1,451,599. The rows were already in cache and the
prefetches (16 a row) cost more than they hid: the apply step is arithmetic, not a memory wait.
Removed; next, rows the update need not apply at all (step 3d.7).

**2026-12-03, 3d.7 measured and reverted:** halfk's push 295 to 293 ns (noise); `--search 8`
1,144,424 to 1,110,579 (-3%), and psq 1,476,089 to 1,408,217 (-5%) with nothing of psq's slower:
the runs' own spread is about ±4%, wider than the 2% expected. The search for pairs costs about
what the pairs save. Removed. Lesson: a gain under about 5% needs repeated runs to be seen.

**2026-12-03, 3d.8 measured, kept:** `--search 8` three runs a side, medians. Before (the old
defaults through `CARGO_PROFILE_BENCH_LTO=false CARGO_PROFILE_BENCH_CODEGEN_UNITS=16`): psq
1,464,270, halfk 1,107,694 (its runs 1,112,171, 1,107,694, 981,944). After: psq 1,515,416 (+3.5%),
halfk 1,183,319 (+7%; runs 1,143,283, 1,183,319, 1,184,645). Node counts unchanged. A clean
rebuild of the bench: 8 to 20 s.

**2026-12-03, 3d.9 written** (not yet compiled): `quantized::AlignedI16`, `Vec`s of a 64-byte
aligned `Line` of 32 `i16`, derefs to `[i16]`; `Quantized.table` is one, its callers unchanged.
The bias left a `Vec`: read once a refresh, not a row a pass. The engine allocates through
mimalloc, which may already have aligned the table: the measurement says.

**2026-12-03, 3d.9 measured and reverted:** three runs, medians: psq 1,524,874 (3d.8: 1,515,416),
halfk 1,150,223 (3d.8: 1,183,319; runs 1,183,575, 1,150,223, 1,144,000). No gain beyond the
noise: mimalloc most likely aligns so large an allocation already. Removed.

**Where 3d stands:** halfk 907,230 to about 1.17M nodes a second (+29%), psq 1,444,379 to about
1.52M, every step exact. Kept: 3d.2, 3d.3, 3d.4, 3d.5, 3d.8. Measured and dropped: prefetching
(3d.6), cancelled pairs (3d.7), alignment (3d.9). What is left waits for a candidate: `i8` threat
rows (half the apply step's arithmetic, not exact) and the sparse first layer (option A, its gain
set by a real network's zeros).

**2026-12-03, the search outside the network, begun:** `network_bench` takes a bare `psq` or
`halfk` to measure one random network alone. A psq-only profile at `--search 12` (psq's network
is cheapest, so the profile is mostly the search) comes first; any change it suggests gets its own
step here, with the node count as its oracle where the search's order of work is unchanged.

**2026-12-03, the psq-only profile** (`--search 12 psq`, inverted, self): `MovePicker::next` 7.4%
plus 2.0% (move generation, scoring and sorting inlined into it); the apply step `add_epi16` 6.3%,
`sub_epi16` 6.1%, `update_i16_blocks` 1.6%; the threat changes about 13% (the update's threat
closure 3.8%, `row_of` 2.0%, `row` 1.8%, `attacks_of` 1.6%, `Scratch::push` 1.6%,
`push_changes` 1.0%, `Option::expect` 1.0%, much of `Bitboard::next` 2.6% and `bitor` 1.9%);
`alpha_beta_with_buffer` 2.8%; `atomic_load` 1.8% and `Once::is_completed` 1.1% (lazy statics);
`SlidingAttackTable::attacks` 1.4%; `TranspositionTable::prefetch` 1.4%. Even on psq the network
is about a third of the search, its threat changes the largest single item: step 3d.10 first.

**2026-12-03, 3d.10 measured, kept:** three runs, medians: psq 1,515,416 to 1,607,711 (+6%; runs
1,564,462, 1,607,711, 1,611,742), halfk 1,183,319 to 1,207,664 (+2%; runs 1,195,195, 1,207,664,
1,210,580), every run above the last step's median, node counts unchanged. psq gains more: its
threat changes are a larger share of its search. `Tables` keeps only `squares`, built from the
compile-time tables; the test builds the move generator's version itself.

**2026-12-03, 3d.11 measured, kept:** three runs, medians: psq 1,607,711 to 1,643,423 (+2%; runs
1,615,639, 1,643,423, 1,651,565), halfk 1,207,664 to 1,268,530 (+5%; runs 1,184,439, 1,271,440,
1,268,530), node counts unchanged. A lib rebuild 15 to 21 s, with rustc's "constant evaluation is
taking a long time" on the rook table at every build (not a lint: the `allow` does not silence
it). Then the subsets walked by the carry-rippler instead of a PDEP each (same order, the
exhaustive test checks it against the instruction), to shorten the evaluation below the warning:
the tests pass and the warning is gone.

**2026-12-03, a psq-only profile after 3d.11** (`--search 12 psq`, inverted, self):
`sort_descending` 8.1%, `sub_epi16` 6.7%, `add_epi16` 6.6%, `Bitboard::next` 3.5%,
`alpha_beta_with_buffer` 3.0%, `SlidingAttackTable::attacks` 2.8% (now with no check before it),
`bitor` 2.2%, `Scratch::push` 2.1%, `MovePicker::next` 2.1%, `full_threats::row` 2.0%,
`update_i16_blocks` 2.0%. No lazy statics left in the list.

**2026-12-03, 3d.12 measured and reverted:** three runs, medians: psq 1,643,423 to 1,642,236, halfk
1,268,530 to 1,277,190: nothing, node counts unchanged (the order was exact). The keys' packing and
the rebuild cost what the shifts did: a stage's moves are few. Insertion sort restored, with a
note in its doc. The sort's 8.1% is then its comparisons and moves, inherent: only sorting fewer
moves (Stockfish's partial sort, a search change for a duel) would cut it.

**2026-12-03, Stockfish on the same machine** (`bench 16 1 13 default depth`, one thread, its
universal build): 2,497,913 nodes, 1,859,950 nodes a second, with a network larger than halfk v1.
The target here is then about 1.86M: psq 13% short of it, halfk 46%. psq's network costs little, so
the search alone is short of it too.

**2026-12-03, a halfk-only profile after 3d.12** (`--search 8 halfk`, inverted, self): `sub_epi16`
10%, `add_epi16` 10%, `copy_nonoverlapping` 6.9% (not a copy: 917 of its 965 samples are
`loadu_si256`, 579 in the first hidden layer's `dots_i8_8`, 324 in `update_i16_blocks`), `dpbusd`
4.4%, `Bitboard::next` 4.4%, `update_i16_blocks` 2.7%, `quiescence_from` 2.6%, `slice` `next` 2.6%,
`SlidingAttackTable::attacks` 2.4%, `ptr::write` 2.3%, `bitor` 1.9%, `range` `next` 1.6%,
`full_threats::row` 1.5%, `accumulator::update` 1.5%. The network about 30%, its levers waiting for
a candidate. `Bitboard::next`'s callers: `push_rows_from` 188 of 619, `push_changes` 176, the move
generators 190 (knight 91). Staged move generation, considered, is already in the picker.

**2026-12-03, 3d.13 measured, kept:** three runs, halfk 1,240,321, 1,254,851, 1,249,387 (median
1,249,387, against 3d.12's 1,277,190 and 3d.11's 1,268,530: noise), node count unchanged. No gain,
but kept: shorter than the loop it replaces, and as fast.
