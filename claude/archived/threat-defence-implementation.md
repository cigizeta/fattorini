# Defence in the threats: implementation plan

**Superseded (2026-12-17): Stockfish's threat set replaced this line of work, see stockfish-threats.md.**

Status: written 2026-11-30; steps 1, 2, 5 and 6 (the config) applied the same day (the developer:
"yes"); tests and clippy clean the same day (the developer). Step 3 (the cost bench) written and
measured; step 4 (incremental threat sums) written, measured slower on both networks, and reverted
(run log). Left: the attempt's result, then the duel. Implements threat-defence.md: the defence rows, the
network `lc0-halfk-threats-defence-screlu-hidden-512-8-budget`, the cost bench, and the incremental
threat accumulator before the duel.

## Findings that shape the plan (2026-11-30, from the code)

- **One loop finds the threats** (`psq_threats::push_threat_rows_from`, features.rs): per attacker
  of the perspective's colour, `attacks & opponent occupancy`, rows `first_row + 64 * attacker +
  target`, both oriented and mirrored. Defence is the same loop with the perspective's own
  occupancy as targets.
- **halfk's row order** (`halfk::Layout`): engine piece rows, threat rows (`threat_row()`), the 12
  state rows (`castling_row() = rows()`), so `rows_with_state()`; trainer `rows()`, factor rows,
  then state rows (`training_rows_with_state()`). Appending defence after the state rows in both
  keeps every existing network and trainer index unchanged. 32 buckets: 26,636 + 4,096 = 30,732,
  under `u16`.
- **The trainer's feature sets are an enum** (`FeatureSet`, feature_set.rs), mirrored by
  `HostBatch` and `DenseBatch` (batch.rs) and matched in nnue_network.rs, candidates.rs and
  export.rs. `HalfKav2HmState` is the model: a variant, its width, its indices
  (`halfk_state_indices` over `halfk::expand_with_state`).
- **The engine's tags are per kind and layout** (`HALFK_TAGS`, nnue.rs, 7 rows, tags 20 to 40).
  41 up are free. `halfk_state` is `halfk && (pairwise || dual || counted)`.
- **The engine never keeps threats incrementally:** `evaluate_by_color_cp` finds both perspectives'
  rows into `THREAT_SCRATCH`, and `add_rows_saturating_i16_avx2` writes the `i16` piece lanes plus
  the rows, summed in `i32`, saturated, into a scratch copy the head reads. `quantize` leaves
  threat rows out of its `i16` bound for that reason. `refresh` (both `PsqNetwork` and
  `QuantizedPsqNetwork`) and `add_threats` find them through the one `push_threat_rows` (nnue.rs).
- **The search keeps piece accumulators per ply** (`Search::accumulators`, search.rs), each child's
  updated from its parent's in `update_accumulators`, right after its move is found legal; a node
  evaluated reads `accumulators[ply]` (`Search::evaluate`). Not every node is evaluated.
- **`--threat-parts`** (nnue_bench.rs) takes a psq_threats network only: it truncates the
  transform to `psq::ROWS` to time the head without threats. It needs a halfk path.

## Steps

### 1. The rows (`crates/fattorini/src/features.rs`)

- `psq_threats::push_threat_rows_from`'s body becomes `push_attack_rows_from(board, perspective,
  targets, first_row, mirror, rows)`; `push_threat_rows_from` calls it with the opponent's
  occupancy, `push_defence_rows_from` with the perspective's own. Same attack rules, unchanged.
- `halfk`: `DEFENCE_ROWS = 64 * 64`; `Layout::defence_row()` = `rows_with_state()`,
  `rows_with_defence()`; `training_defence_row()` = `training_rows_with_state()`,
  `training_rows_with_defence()`. `expand_with_defence(layout, canonical, state_base,
  defence_base)`: `expand_with_state`, then each perspective's defence rows, mirrored with its king.
- **Tests:** the starting position's defences (each side's, oriented alike for both colours); a
  defence never targets an opponent piece nor its own square; every defence agrees with
  `attackers_to` restricted to the defender's colour; mirrored with the king as threats are; a
  colour-swapped mirror gives the same rows; the threats unchanged by the refactor (the existing
  tests pass as they are).

### 2. The engine (`crates/fattorini/src/nnue.rs`)

- `PsqNetwork::defence: bool` (and the quantized network's): the transform `rows_with_defence()`;
  `halfk_state` widened to `halfk && (pairwise || dual || counted || defence)`.
- `push_threat_rows` takes the network's defence flag and pushes the defence rows after the
  threats, from `defence_row()`, mirrored as the threats. Every caller passes it: both `refresh`es,
  `add_threats`, `evaluate_by_color_cp`. So defence rows go everywhere threat rows go, and
  `quantize`'s exclusion from the bound covers them alike (each weight must still fit `i16`).
- **Tags 41, 42, 43** (32, 8, 10 king buckets), `FEATURE_SET_HALFK*_THREATS_SCRELU_HIDDEN_DEFENCE`:
  tag 21's network with the state and defence rows. An eighth row of `HALFK_TAGS`; names;
  `shape_of` (`rows_with_defence`, 2); `write` picks it for a halfk screlu two-hidden network with
  defence and no count head; `from_bytes` sets `defence`. Other kinds with defence get tags when an
  experiment needs them, not now.
- **Tests,** beside tag 21's: a sample with defence writes and loads under each layout's tag; a
  defence row reaches the accumulator (as `a_threat_row_reaches_the_accumulator`); f32 and
  quantized close; vectorized equal to scalar; incremental equal to from scratch along random
  games; its state rows present.

### 3. The cost bench (`benches/nnue_bench.rs`), before training

- `--threat-parts` for halfk networks: the head without threats from a copy whose threat and
  defence rows are zeroed (not truncated, since halfk's rows are not a prefix). Parts printed: the
  whole evaluation, the head alone, finding the threats, finding the defences, the copy and add, and
  the active rows per perspective of each kind.
- `--random-defence`: a random halfk screlu-hidden-512 network with defence (as
  `random_psq_network` builds others), so the bench runs before any training. Its weights do not
  matter to the cost; its row counts come from real positions (trial 37's games).
- The developer runs it on an idle machine; its figures go to the run log below. They size the
  gain step 4 should bring, and say whether finding (not adding) dominates.

### 4. The incremental threat accumulator (`nnue.rs`, `search.rs`, `simd.rs`)

For every network with threats, the champion included. Rows incremental, finding from scratch
(threat-defence.md, step 2's first level).

- **Per ply, per colour:** the sorted rows found last (threats and defences together), their sum
  as `i32` lanes, the king's bucket and mirror they were found under, and whether the entry is
  valid. `Search` holds them beside `accumulators`; `update_accumulators` marks the child's entry
  invalid (a null move too: its rows equal the parent's, so the diff is empty).
- **At evaluation** (`Search::evaluate` at `ply`): for each colour, the rows found as today and
  sorted; the nearest valid entry at or above `ply`'s ancestors with the same bucket and mirror
  (not only the parent: a parent may not have been evaluated); its sums copied, the rows it lacks
  added and those it has subtracted, the two sorted lists merged once. None found: summed from
  zero. The entry stored, valid.
- **Exact:** the head reads the `i16` piece lanes plus the `i32` sums, saturated to `i16`, the same
  integers `add_rows_saturating_i16_avx2` produces today. New kernels in simd.rs:
  `add_row_i32_avx2` and `sub_row_i32_avx2` (an `i16` row widened into `i32` lanes) and
  `saturating_sum_i16_avx2` (`i16` lanes plus `i32` sums, packed with saturation, permuted as
  today's).
- **`QuantizedPsqNetwork::evaluate_with_threat_sums(accumulators, sums, board)`** beside
  `evaluate_by_color_cp`, which stays as the reference.
- **Tests:** along random games with random subsets of nodes evaluated (so ancestors are skipped),
  null moves, king moves crossing buckets and mirrors, captures and promotions, the incremental
  value equal to `evaluate(board)` from scratch, for a threats network without defence and one with
  it; each kernel against a scalar version, saturated lanes included.
- **A switch, both paths in one binary** (the developer, 2026-11-30: incremental benched against
  from scratch): `evaluate_by_color_cp` stays as the reference, the search picks the path by an
  option, so both are measured on the same build and machine.
- **Benched, both networks** (the champion, about 1.6 threat rows a side, and a random defence
  network, where the gain is expected), on one idle machine:
  - `nnue_bench`: evaluation alone along real games' move sequences (trial 37's), from scratch
    against incremental, no search noise.
  - `bench`: nodes per second, from scratch against incremental. The node counts must be equal
    (exact), which checks it too.
  If the champion loses and the defence network gains, incremental is used for defence networks
  only; if neither gains, it is reverted.

### 5. The trainer (`smithy`)

- `FeatureSet::HalfKav2HmDefence(layout)`: the state and defence rows, `training_rows_with_defence()`;
  `HostBatch` and `DenseBatch` variants; `halfk_defence_indices` over `expand_with_defence(layout,
  canonical, training_rows(), training_defence_row())`, the factor rows as `with_factor_rows` (the
  defence rows lie past the piece rows, so get none). Every match over feature sets gains it where
  `HalfKav2HmState` is.
- `ArchitectureKind::HalfkThreatsScreluHiddenDefence` (net_config.rs): halfk, screlu, two hidden
  widths, `HalfKav2HmDefence`, exported as halfk with defence; `candidates.rs`' `feature_set_of`.
  The state-rows assertion in nnue_network.rs widened as the engine's rule.
- `export.rs`: the defence flag set on the engine network, so `write` picks tag 41 to 43.
- **Checked first:** whether the test-set cache (`test_cache.rs`) or any batch cache keys on the
  feature set; if it does not, a defence run must not reuse a cache built without it.
- **Tests:** the indices' fill against the element-by-element one (as
  `psq_threats_from_indices_matches_the_element_by_element_fill_exactly`); the export through a
  file agreeing with the engine's forward pass (as the screlu-hidden one).

### 6. Config and docs

- `configs/lc0-halfk-threats-defence-screlu-hidden-512-8-budget.yaml`: screlu-hidden-512-8-budget's,
  the kind changed, `unit: elo`; the config tests' list.
- DEV.md: `--threat-parts` on halfk, `--random-defence`.
- TODO.md: the item, written.

## Order

Steps 1, 2 and 5 first, so the training can start on the GPU machine; step 3's bench beside them
on this one; step 4 while the network trains, finished and measured before the duel.

## Commands for the developer

After any running trial, never beside it:

```bash
cargo test --workspace --release
```

```bash
cargo clippy --workspace --all-targets --release -- -D warnings
```

## Run log

- **2026-11-30, applied:** steps 1, 2 and 5, and step 6's config and its entry in the config
  tests' list. As planned, but for:
  - the trainer's halfk network keeps the feature set it was built with
    (`Network::HalfKav2Hm(NetworkPsq, FeatureSet)`), returned as is by `feature_set`: first written
    to tell defence by the transform's width, which the developer found not robust (2026-11-30), so
    no feature set is deduced any more, the state rows' from the head included. `with_options`
    still checks the declared one against the head. `FeatureSet::has_state` for the state-rows rule;
  - export through its own `halfk_defence_network_from`, the other halfk exports unchanged;
  - **the cache check:** the test cache (`test_cache.rs`) is in memory, one run's, its batches
    built under that run's feature set; the disk cache holds canonical positions, feature-set
    free. Nothing to guard.
- DEV.md and the TODO item wait for steps 3 and 4.
- **2026-11-30, step 3 written:** `--defence` with `--halfk --hidden` (in place of the planned
  `--random-defence`, beside the bench's other random-network options) builds a random tag 41
  network. `--threat-parts` on a halfk network (`halfk_threat_parts`): the whole evaluation from
  built accumulators; finding the threats and the defences, each timed alone; each kind's rows per
  perspective; with defence, the same network timed without its defence rows (tag 21's
  transform), the difference split into finding and adding. The search share as before
  (`search_share`, now shared with psq's path). DEV.md does not document `nnue_bench`; its usage
  stays in the bench's header.
- **2026-11-30, step 3 measured** (the developer, one machine): `--halfk --hidden --defence
  --king-buckets 8 --width 512 --threat-parts` on trial 37's 94,565 positions, a random network:

  | per evaluation, both perspectives | ns | share |
  |---|---|---|
  | whole | 736.9 | |
  | without defence | 477.1 | |
  | defence in all | 259.9 | 35.3% |
  | of which finding | 82.7 | |
  | of which adding | 177.2 | |
  | finding threats | 58.9 | 8.0% |

  Rows per perspective: threats mean 1.8 (largest 11), defences mean 8.8 (largest 35), about five
  times the threats, not the ten the design guessed. Evaluation at most 56.5% of a depth-9 search.
  **Read:** defence makes an evaluation 54% dearer, about a fifth more time a node at most; adding
  is two thirds of it, about 10 ns a row for 17.6 rows. That is what step 4 removes: a move changes
  a few defence rows, not all of them, so the adds should fall to a few, finding (83 ns) staying.
  Expected after step 4: defence about 100 to 130 ns, half today's. The champion, 1.8 threat rows a
  side, has little to gain. Step 4 goes ahead, finding left from scratch.
- **2026-11-30, step 4 written**, not yet compiled. As planned, but for:
  - **no king condition:** the rows are diffed as whole sorted sets (`nnue::threat_diff`), so a
    diff against any ancestor is exact, a king's bucket or mirror changing included, only longer;
    the nearest ancestor with sums kept is taken, whatever its king.
  - **the switch is process-wide,** `search::INCREMENTAL_THREATS`, on by default, read when a
    search sets its evaluator; `fattorini bench-network <network> --scratch-threats` turns it off
    for that bench. Tests set it per search (`Search::set_evaluator_with`), never globally.
  - **kernels:** `update_i32_rows_avx2` (sums moved by `i16` rows widened) and
    `saturating_sum_i16_avx2` (piece lanes plus sums, packed as `add_rows_saturating_i16_avx2`);
    tested against the latter, saturated lanes included.
  - **exactness in every search test:** under `cfg(test)`, `Search::evaluate` asserts each
    incremental value equal to the from-scratch one; a new test searches a psq_threats network and
    a halfk defence one (8 buckets) both ways, the same score, best move and nodes.
  - **the bench:** `bench-network` both ways on one machine. The plan's `nnue_bench` isolation
    along games is left out unless `bench-network`'s figures need explaining. The defence network
    is benched once training gives a file (its first candidates, at epoch 2); the champion now.
- **2026-11-30, the champion benched both ways** (the developer, one machine, `bench-network` on
  its `candidate.nnue`, twice each): 3,536,927 nodes both ways (exact), **1.31M nodes a second
  incremental against 1.64M from scratch: 20% slower.** With 1.8 threat rows a side there is
  almost nothing to save, and the sums cost about 150 ns a node: two sides' `i32` lanes copied
  from the ancestor and written (4 KB each way), read again at the saturating sum, and every ply's
  state (about 0.5 MB a thread) crowding the cache. As fused-threats.md foresaw for sparse
  threats. **By the plan's rule, incremental now for networks with defence only**
  (`QuantizedPsqNetwork::has_defence`); the defence network's own bench decides whether it stays
  at all. If that loses too, the next idea is to shrink the copies, not to keep them: sums kept
  only where a node is evaluated, or `i16` sums with a saturation check. Benched again with the
  rule in (twice): the same nodes, 1.63M and 1.64M nodes a second, the champion's from-scratch
  speed back.
- **2026-11-30, `nnue_bench --scratch-threats`** (the developer: measure now, not wait for the
  trained network): the switch in the bench too, so a random defence network (`--halfk --hidden
  --defence`) is searched both ways by `--search-only`, the 49 bench positions at depth 9. The
  weights change the tree, not the comparison: both paths search the same nodes.
- **2026-11-30, the defence network benched both ways** (the developer, one machine, twice each):
  3,446,747 nodes both ways (exact), **813K and 804K nodes a second incremental against 919K and
  921K from scratch: 12% slower.** Five times the champion's rows were not enough: 8.8 rows a side
  cost less to add than the sums cost to keep.
- **Step 4 reverted the same day, by the plan's rule** (neither network gains): the kernels
  (`update_i32_rows_avx2`, `saturating_sum_i16_avx2`), `threat_diff`, the network's incremental
  API, the search's `ThreatState`, `INCREMENTAL_THREATS` and both `--scratch-threats` flags, and
  their tests, all gone. Every threats network, defence included, finds and adds its rows from
  scratch at each evaluation, as before step 4. Step 3's cost bench stays. The duel plays the
  from-scratch defence network: defence must pay its own 260 ns. Not tried, and not worth it while
  rows stay this few: sums kept only at evaluated nodes, or `i16` sums with a saturation check
  (smaller copies, the same idea).
