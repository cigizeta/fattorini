# Typed threats in the engine: implementation plan

**Superseded (2026-12-17): Stockfish's threat set replaced typed threats, see stockfish-threats.md.**

Status: written 2026-12-02, for the developer to review; nothing applied. The design is
typed-threats-engine.md; its decisions (both stages before any duel, the `Threats` enum, the
trainer's row layout, tags 44 to 46) are not repeated here.

## Prior art read (Stockfish master, 2026-12-02)

Stockfish's `FullThreats` (`src/nnue/features/full_threats.cpp`, `position.h`) confirms the design's
stage B and differs only in the features:

- **Same mechanism:** `put_piece`, `remove_piece`, `move_piece` call `update_piece_threats` for each
  elementary change, which records the piece's own attacks, the attackers of its square, and the
  sliders whose rays through the square are discovered or blocked (`process_sliders`,
  `ray_pass_bb`). Each record is (attacker piece, target piece, squares, add or remove), colour-blind,
  mapped to each perspective's index later.
- **Same accumulator** as the piece features, one pass (`apply_combined_features`). No cancellation
  of a threat added and removed within one move: both are applied.
- **Refresh:** the piece part from the refresh cache, the threats found from scratch and added on
  top, as the design has it. Stockfish also carries threats over from the parent when only the king
  bucket changes, not its mirror (`update_accumulator_hybrid`); not in this plan, a later optimization
  if refreshes show in the profile.
- **Different features, kept ours:** Stockfish drops king attackers and king targets, some
  attacker and target pairs (a pawn only on knights and rooks), and one direction of same-type
  pairs: 59,808 indices. Ours are every attack (full-threats.md), and the network is trained on them.
- Stockfish updates lazily, at evaluation; ours stays eager, at the move (`update_accumulators`),
  as every network today.

## Stage A: correct, from scratch

### Step 1: the `Threats` enum

`PsqNetwork` and `QuantizedPsqNetwork`: `threats: bool` and `defence: bool` replaced by
`threats: Threats` (`None`, `Untyped`, `Defence`, `Typed`). Every read of the two flags rewritten
through it (`halfk_defence`, `halfk_state`, `threats_in_accumulator`, `validate`, `write_version`,
`quantize`, `sample_for_tests`, smithy's exporters). No behaviour change.

**Check:** tests and clippy clean; `bin/fattorini bench-network` on the champion and on a defence
network, nodes/s within noise of before (the const-generic split of `update_from` stays, since a
shared copy once cost the champion 2%).

### Step 2: row indices `u32` in the engine

`push_threat_rows`, `piece_square_active_rows`, `halfk_state_rows`, the refresh cache's `state`,
`threat_rows_by_color`, `ChangedRows` and `diff_sorted_rows` carry `u32`. `update_i16_avx2` and
`add_rows_saturating_i16_avx2` already take `usize` slices or are changed alike. The features module's
`u16` functions for older kinds stay; their rows are widened where the engine collects them.

**Check:** tests and clippy clean; `bench-network` on the champion within noise (the lists are short;
twice the bytes should not show).

### Step 3: the kind in the engine

- **Tags:** `FEATURE_SET_HALFK_FULL_THREATS_SCRELU_HIDDEN` 44, `HALFK8_` 45, `HALFK10_` 46, a ninth
  row of `HALFK_TAGS`; `feature_set_name`; `shape_of` gives `(layout.rows_with_full_threats(), 2)`.
  Load refuses 44 and 46 by name ("built for 8 king buckets only").
- **Rows:** `push_threat_rows` for `Threats::Typed` calls `full_threats::push_rows_from(board,
  perspective, layout.full_threat_row(), mirrored, rows)`, no untyped or defence rows. Everything
  that adds threat rows goes through it already: the float `PsqNetwork::add_threats`, the quantized
  `refresh`, `evaluate_by_color_cp`, `threat_lanes_out_of_i16`.
- **Where they are summed:** at evaluation, as the champion's (`threats_in_accumulator` false for
  `Typed` in this stage): `i32`, saturated, exact.
- **`halfk_state` true** for `Typed` (the network has the castling and en passant rows).
- **Validate:** `Typed` is halfk, screlu, two hidden layers, a plain head, 8 king buckets.

**Tests:** a tag-45 sample network round-trips through `write` and load; tags 44 and 46 refused;
`push_threat_rows` for `Typed` equals `halfk::expand_with_full_threats`'s rows in the engine layout
on the bench positions (the trainer's entry point, so the two layouts agree).

### Step 4: the export in smithy

- `export::halfk_full_network_from(vs, layout, embedding_dim, hidden_dims, step, learning_rate)`:
  the piece rows folded with the halfk piece factor as `halfk_defence_network_from` does; the 4,096
  untyped threat rows written as zeros; the state rows as they are; each typed row plus its factor
  row (`full_threats::factor_row`, from `training_full_factor_row`); the factor rows themselves
  dropped. Then the head.
- `candidates.rs`: `FeatureSet::HalfKav2HmFull` exports through it, `QuantizedPsqNetwork::quantize`
  first, as every halfk kind; `candidate_kind` names it. The refusal and its comment go, and the
  "not yet exported" notes in `net_config.rs` and the config's comment are updated.

**Tests:** smithy's float agreement test, as defence's: a small random checkpoint of the kind,
smithy's forward against the exported `PsqNetwork::evaluate_pawns` on a handful of records, to
float tolerance.

### Step 5: stage A's readings (the developer, on the training attempt's checkpoint)

Exported from a checkpoint of the running attempt with the existing export path (which command,
checked while writing step 4, and given as a fenced block then), while it trains or after it ends:

1. Quantized drift against float on the bench positions, mean and p99 cp, the champion's alongside.
2. `threat_lanes_out_of_i16` over a set of positions (the bench's, or a duel's PGNs if a reader
   exists then): for stage B's wrapping.
3. `bin/fattorini bench-network` nodes/s, the champion beside it, one idle machine: the baseline.

## Stage B: deltas from the move

### Step 6: the deltas, in `features.rs`, without a network

`full_threats::push_changes(board, op, changes)`: for one elementary operation (`Remove(piece,
square)` or `Put(piece, square)`) on `board` as it stands, pushes every changed attack as
`ThreatChange { attacker: Piece, from: Square, target: Piece, to: Square, added: bool }`:

- the piece's own attacks on occupied squares (`attacks_of` with the current occupancy);
- the attackers of the square (`attackers_to`, both colours, every type, kings included);
- for each slider among them, the first piece beyond the square on its ray: gained on a remove,
  lost on a put (`added` the opposite of the operation's).

And `full_threats::push_move_changes(parent, ops, changes)`: applies the operations in order on a
scratch copy of the occupancy and piece bitboards, calling `push_changes` before each. The
operations come from `PieceChanges::of_move`, reordered so every remove precedes every put (castling
in Chess960, where the king may land on the rook's square, needs it; standard chess does not mind).

A `ThreatChange` becomes a perspective's row through the same orientation, mirror and
`full_threats::row` as `push_rows_from`, one shared helper, so the two cannot disagree.

**Tests (the core of stage B):** along random games from the bench positions, every legal move
including captures, promotions, castling, en passant, checks and king moves: the move's changes as a
multiset of rows, for both perspectives and both mirrors, equal `push_rows_from(child)` minus
`push_rows_from(parent)` as multisets. Plus hand cases: a rook discovered by a moving bishop, a
slider blocked by the piece put, a capture by a slider along its own ray, en passant opening a
rank.

### Step 7: typed threats in the accumulator

- `threats_in_accumulator` true for `Typed`: `refresh_by_color` adds the typed rows with the pieces,
  wrapping, and `evaluate_by_color_cp` reads the accumulators alone.
- `update_from` gains a third shape for `Typed`, its own monomorphized copy so the champion's stays
  untouched: the move's `ThreatChange`s computed once (step 6), mapped to each perspective's rows,
  appended to `changes.added` and `changes.removed`, one `update_i16_avx2` pass. A perspective
  refreshed by its king (bucket or mirror) adds its typed rows from scratch on top of the cache, as
  defence's path does. A null move changes nothing.
- The search's per-ply `threat_rows` stay empty for `Typed` (they serve defence's diffing only).
- The changed-row buffers: `MAX_CHANGED_ROWS` (16) is the piece rows' bound; the typed changes get
  their own buffer of 256 a perspective, with a `debug_assert` on its use, Stockfish's
  `MaxActiveDimensions`.
- A `node-stats` counter of typed changes a move, for the design's estimate (6 to 12 a quiet move).

**Tests:** along random games, the incremental accumulators equal `refresh_by_color` bit for bit,
on a sample `Typed` network; the existing exactness tests still pass for every other kind.

### Step 8: stage B's readings (the developer)

1. The changes a move, from the counter, on the bench.
2. `nnue_bench` and `bench-network` nodes/s: stage B against step 5's baseline and the champion,
   the same idle machine; against the design's prediction (about 1.1M to 1.2M against 1.59M).
3. If `threat_lanes_out_of_i16` (step 5) was not negligible, stop here: the bound needs its design.

## Then

The duels against the champion, both `@untuned`: depth 9, then 10+0.1 (typed-threats-engine.md).
Each step's tests and clippy clean before the next; the developer commits between steps.

## Run log

**2026-12-02, step 1 written** (not yet compiled): `nnue::Threats` (`None`, `Untyped`, `Defence`;
`Typed` comes with step 3), `PsqNetwork::threats` and `QuantizedPsqNetwork::threats` of that type,
`defence` gone from both; `push_threat_rows` takes the `Threats`; the loader, smithy's exporters
and their tests, `nnue_bench` and the engine's tests rewritten through it (`threats.any()` where a
flag was read). No behaviour change intended. Tests (both crates) and clippy clean the same day
(the developer). Its speed check deferred, no idle machine: steps 1 and 2 measured together against
c1dc99a, the commit before step 1, once one is idle.

**2026-12-02, step 2 written** (not yet compiled): `psq_threats::push_threat_rows`,
`push_threat_rows_from`, `push_defence_rows_from` generic over the row type (`R: From<u16>`), so the
trainer keeps `u16` and the engine collects `u32`; in `nnue.rs`, `piece_square_active_rows`,
`push_threat_rows`, `ThreatRowsPair`, `diff_sorted_rows`, `THREAT_SCRATCH`, `threat_rows_by_color`
and `update_with_move_and_threats` on `u32`, the search's `threat_rows` too, and
`add_rows_saturating_i16_avx2` reads `u32` rows. `ChangedRows` already held `usize`. Left `u16`:
the features module's piece and state functions, `halfk_state_rows` and the refresh cache's state
rows, all far below `u16::MAX`, widened where collected. Test and bench locals whose type the
generic functions no longer fixed annotated `Vec::<u16>`. Tests (both crates) and clippy clean the
same day (the developer); its speed check waits with step 1's.

**2026-12-02, step 3 written** (not yet compiled): `Threats::Typed`; tags 44 to 46 as a ninth row of
`HALFK_TAGS`, `feature_set_name`; `shape_of` gives `rows_with_full_threats` for the 8-bucket layout
alone, so tags 44 and 46 load as "cannot run yet" by name; the loader reads the head as tag 41's
(two hidden layers, screlu, halfk); `rows`, `halfk_state` (true), `halfk_typed`, `validate` (halfk,
8 buckets, screlu, two hidden, plain head) and `write_version` (tag 45). `push_threat_rows` for
`Typed` calls `full_threats::push_rows_from` from `full_threat_row`, no untyped rows; summed at
evaluation as the champion's (`threats_in_accumulator` stays defence's alone). Tests: a tag-45
round trip with 44 and 46 refused and other layouts and heads invalid; the engine's rows equal
`halfk::expand_with_full_threats`'s with the engine bases; a typed row reaches the value; quantized
within 0.02 pawns of f32 and the search's path equal to `evaluate`. Noted: the f32 network in
memory beside the quantized one is about 205 MB plus 102 MB, the `.nnue` about 205 MB; fine for
stage A. Tests and clippy clean the same day (the developer).

**2026-12-02, step 4 written** (not yet compiled): `export::halfk_full_network_from`, the piece rows
folded by `folded_halfk_transform` over the trainer's rows up to the state rows, the untyped threat
rows zeroed, the 12 state rows as they are, then each typed row plus its factor row; quantized
before it is written, as every halfk kind. `candidates.rs` exports `HalfKav2HmFull` through it and
no longer lists the kind as unsupported; the "not yet exported" notes in `net_config.rs` and the
config's comment updated. Test: `the_engines_halfk_full_threats_forward_pass_agrees_with_tch_through_a_file`,
tag 45, the untyped rows zeros, the engine's forward pass against tch's on `AGREEMENT_POSITIONS`,
the typed rows and their factor rows made random so the folding is checked. Tests and clippy clean
the same day (the developer).

**Found while writing it, for step 5:** smithy has no command that exports one checkpoint on its
own; exports happen only inside a run (`export_budget_candidates`, at the end of training, then the
round robin). The running attempt uses the old build, so at its end its export fails and stops it,
as planned. Rerun on this build, that same step would export every budget candidate, and the round
robin would then run on stage A's slow evaluation.

**2026-12-03, step 5 deferred, step 6 written ahead of it** (the developer: a well-trained network
takes hours, so stage B goes on without one). Step 5's readings wait for the attempt's network; its
nodes/s baseline then comes from a build of the step 4 commit (7a76003), since step 7 changes the
evaluation path. A scaled attempt was considered and set aside: its weights are too small for the
drift and the lanes, and it exports only at its end.

Step 6 as written (not yet compiled): `full_threats::row_of(perspective, mirror, attacker, from,
target, to)`, the one helper from an absolute attack to a perspective's row, now also behind
`push_rows_from`; `ThreatChange`; `push_move_changes(parent, ops, changes)` over a private
`Scratch` (the 12 bitboards, a mailbox, the occupancy), every removal applied before any put. The
slider beyond the square is found without ray tables: its attacks with the square empty, less its
attacks with the square occupied, intersected with the occupancy, is the first piece beyond it.
`PieceChanges`, its `of_move` and `entries` made `pub(crate)` for the tests. Tests: every legal
move at every ply of three random games of 60 plies from each of the five `POSITIONS`, both
perspectives and both mirrors, as signed multisets, at least 10,000 moves; and the plan's hand
cases (a discovered rook, en passant opening a rank, promotions with and without capture, a rook
capturing along its own ray, both castlings), every legal move of each. Tests and clippy clean
the same day, committed and pushed (the developer).

**2026-12-03, step 7 written** (not yet compiled). `threats_in_accumulator` is now true for
`Typed`: `refresh_by_color` sums the typed rows, `evaluate_by_color_cp` reads the accumulators
alone, `narrow_lane` wraps. A new `diffs_threat_rows` (defence alone) now decides what
`threats_in_accumulator` used to decide for the search's per-ply `threat_rows` and
`threat_rows_by_color`, so these stay empty for `Typed`. `update_from`'s const parameter went from
a bool to a shape (`PIECES_ONLY`, `THREAT_ROWS`, `TYPED_THREATS`), the champion's copy unchanged in
code. The typed path, `update_typed`: the move's operations (`PieceChanges`, or for `update`
without a move the boards' twelve bitboards differenced, `push_board_ops`), their `ThreatChange`s
once, then each perspective's rows through `row_of` appended to its piece rows, one
`update_i16_avx2` pass; a perspective refreshed by its king adds its typed rows from scratch on top
of the cache. **A departure from the plan:** the buffers are reused per-thread `Vec`s
(`TYPED_SCRATCH`), as defence's `THREAT_DELTAS`, not stack arrays of 256; `MAX_TYPED_CHANGES`
(256) is a `debug_assert` on the changes a move. `node-stats` gains `typed_updates` and
`typed_changes`, printed by `nnue_bench --search-only` when nonzero. Tests: every legal move at
every ply of two random games of 60 plies from each `DUAL_COUNT_POSITIONS` position, on a quantized
sample typed network, through the move and through the boards, equal `refresh_by_color` bit for
bit; the game goes on incrementally, and its evaluation equals `evaluate`'s. The sample test's
assertion now says the typed rows are in the accumulators. Tests and clippy clean the same day,
committed and pushed (the developer). Stage B is complete in code; step 8's readings wait for the
attempt's network, as step 5's.

**2026-12-03, the speed readings brought forward by a graft** (typed-threats-graft.md, the
developer: nodes/s can be benched without a trained network, the depth at equal time cannot).
`fattorini graft-typed <source> <output>` (`nnue::graft_typed_threats`) writes the champion as a tag
45 network evaluating as it does; test
`a_graft_of_untyped_threats_evaluates_as_its_source_through_the_searchs_path`. Tests and clippy
clean the same day (the developer).

**2026-12-03, the graft benched** (the developer, `bin/fattorini bench-network`, default depth, two
runs each, the champion copied beside the graft so both run untuned, pawn percent 35 for both):

| Network | Nodes | nodes/s | ns a node |
|---|---|---|---|
| champion | 3,536,927 | 1,673,194 and 1,636,116 (mean 1.65M) | about 604 |
| typed graft | 3,536,927 | 1,092,110 and 1,095,842 (mean 1.09M) | about 914 |

- **Exact in a real search:** the same node count, so stage B's incremental typed threats agree
  with the champion's evaluation on every node of the bench.
- **Cost:** typed threats keep 66% of the champion's speed, about 310 ns more a node. The design
  predicted 1.1M to 1.2M: met at its lower edge, just under it.
- Not yet read: stage A's baseline (a build of 7a76003 on the same file), and where the 310 ns go
  (a profile).

**2026-12-03, the typed changes a move** (the developer, `nnue_bench --features node-stats`, the
graft, `--search-only`, depth 9, one thread): **11.67 attacks made or broken a move**, over 3,211,525
updates, every move alike; 82.6% of the nodes are quiescence's, so mostly captures. The design's
estimate, 6 to 12 a quiet move, was not split by kind here. Each perspective's update therefore adds
or removes about 12 typed rows beside its 2 to 4 piece rows, each 1 KB (512 `i16` lanes) from the
100 MB table; the champion's update reads only the piece rows, its threats (about 1.8 rows a
perspective) added at evaluation. 7.3% of the updates are never read by an evaluation (lazy updates
would spare them, at most). Speed under the counting: 1.04M nodes/s.

**2026-12-03, depth 16** (the developer, `bin/fattorini bench-network <file> 16`): both 164,511,808
nodes, exact again; **the champion 1.59M nodes/s, the graft 1.13M (71%)**, about 628 against 884 ns
a node, 256 ns more. So the cost holds with depth, a little lower than at the default depth (66%).

**The profiles** (samply, `nnue_bench --search-only --depth 16`, both 174,252,127 nodes): the
graft's at 1.03M nodes/s is usable; the champion's, at 1.06M where `bench-network` gives 1.59M, is
not (the machine or the run disturbed), to rerun. The graft's self time: summing rows about 25%
(`_mm256_add_epi16` 8.3%, `_mm256_sub_epi16` 8.2%, their `_mm256_loadu_si256` loads 6.3%,
`update_i16_blocks` 2.1%), mostly waiting on the table; finding and mapping the typed changes about
15% (`full_threats::row` 2.4%, `Vec` pushes about 5%, `Scratch::of` 1.1%, `row_of`,
`oriented_square`, `attacks_of`, piece and bitboard iteration). The champion pays part of the first
(its piece rows, and its threat rows at evaluation, `add_rows_saturating_i16_avx2` 3.9% in the
disturbed run), none of the second.
