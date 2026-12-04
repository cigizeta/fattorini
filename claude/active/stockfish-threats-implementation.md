# Stockfish's threat inputs, the implementation plan

The design: stockfish-threats.md. Status: planned 2026-12-04. Step 1 written 2026-12-04, tests not
yet run: `MAP`, `VALID_TARGETS`, `LUT1`, `LUT2` at compile time (`lut1` asserts the 59,808), `row`
as `make_index`, `row_of` an `Option`, `factor_row` from a table of every row's colours and squares;
step 2's "correct first" done with it (`push_rows_from` and the update skip `None`), so every test
of today holds. Of the 59,808 rows, 53,312 are reachable: Stockfish's index reserves both
directions of a same-type pair and uses one, so 6,496 rows (half of 4 x (336 + 560 + 896 + 1,456))
are never active; the tests assert both counts, and `factor_row` is `None` for them. Step 1 passed
2026-12-04. Step 2's cheap enumeration written 2026-12-04 (`TARGET_BITS`, `can_target`,
`targetable`; no king attacker, every attack masked to its attacker's targets, in
`push_rows_from` and `push_changes`); its proof is the existing tests' independent references:
`push_rows_from` against `attackers_to` filtered by the set, an update against a refresh. The row counts in `spec.rs`, `net_config.rs` and both configs: psq 60,588 engine
rows (76,972 in training), halfk 8 65,452 (82,540).

Everything outside `features.rs` reads the threat rows through `full_threats::row_of`,
`push_rows_from`, `for_each_move_change`, `factor_row`, `ROWS` and `FACTOR_ROWS` (the accumulator,
`network/rows.rs`, `network/spec.rs`), so the change is local to `full_threats`. An old `.nnue` is
refused by its transform's size (`file.rs`).

## Step 1: the index

- `full_threats::ROWS = 59_808`; `PAIRS` and the per-colour empty-board tables replaced by
  Stockfish's two tables, built at compile time (`const fn`, as `REACH` and `OFFSETS` are):
  - `LUT2[attacker type][from][to]`: the pair's rank among its type's empty-board attacks from
    `from`, pawns as Stockfish counts them (upward attacks, from the second to the seventh rank; a
    target below `from` read on the downward attacks).
  - `LUT1[attacker][target][from < to]`, by piece identity relative to the perspective (own 0..6,
    opponent 6..12): the attacker's block start, plus the target's slot times its type's pair count;
    `ROWS` for an excluded pair (`map` below 0), and for the `from < to` direction of a same-type
    pair (`semi_excluded`).
  - The `map` and `numValidTargets` tables copied from Stockfish's header, with a comment naming it.
- `row(attacker, attacker_type, from, target, target_type, to) -> usize` as Stockfish's
  `make_index`: `LUT1 + LUT2`, at least `ROWS` when excluded. `row_of` returns `Option<usize>`.
- `factor_row`: the inverse, a row's (attacker colour, target colour, from, to), from a table built
  once (`OnceLock`, training and export only, never in the search). `FACTOR_ROWS` unchanged.
- Our mirror stays the king view's (`king_view`), as today's rows; Stockfish's `OrientTBL` is the
  same idea.
- **Tests:** every (attacker, target, from, to) an empty board allows, mapped: the kept ones cover
  `0..ROWS` exactly once (59,808, a bijection); the excluded ones (`map` below 0, the kings, the
  `from < to` same-type direction) at least `ROWS`; for a same-type pair, exactly one direction
  kept; `factor_row` inverts `row` on every kept row.

## Step 2: the enumeration

- **Correct first:** `push_rows_from` and the update's sink skip a `None` from `row_of`. The
  existing tests (an update equals a refresh, the cache equals scratch, on every variant) then hold
  as they are.
- **Then cheap, as Stockfish's `append_active_indices`:** `push_rows_from` enumerates no king as an
  attacker and masks each attacker's attacks to its target types' pieces (pawns to knights and rooks,
  bishops and rooks without queens, kings never). `push_changes` (a move's changes): a king put or
  removed adds no attack of its own and none on it, only the sliders it uncovers or blocks; the
  attackers of a square read only those whose type can target the piece. Each restriction proven by
  a test: on the positions and random games of today's tests, the rows equal step 2's filtered ones,
  as multisets.

## Step 3: measured

- node-stats on `network_bench --search 12`, a random halfk network, before (the commit before step 1)
  and after: rows a updated perspective, cancelled pairs, refreshes. Rows depend on the moves only.
- Speed: `network_bench --search 12`, random halfk network, three runs a side, idle machine (not
  exact: different networks).
- The profile again (samply), for the enumeration's and the apply step's new shares.

**Measured 2026-12-04**, `network_bench --search 12 halfk`, random networks, one idle machine:

| | before (a0cd851) | after |
|---|---|---|
| nodes a second | 1,320,393 (one run) | 1,406,796, 1,409,060, 1,368,275 (mean 1,394,710) |
| rows a updated perspective | 14.85 | 11.50 (-22.6%) |
| cancelled pairs | 0.63 | 0.50 |
| refreshes | 7.2% | 6.0% |
| updates never read | 4.0% | 4.5% |
| nodes to depth 12 | 365,066,327 | 101,093,684 |

About +5.6% nodes a second. Not exact: the random networks differ, so the trees differ (3.6 times
the nodes before, and 0.89 against 0.68 quiescence nodes a node). The profile (samply, the same bench, self time): copies (`copy_nonoverlapping`) 10%, `dpbusd`
8.1%, `sll` 6.6%, sub 4.4%, add 4.3%; the threat enumeration about 7% (`row` 2.6%,
`Bitboard::next` 2.6%, slider attacks 2.2%), against about 10% before. The `sll` share means the
random network sits above shift 0, so it takes the shifted path a trained network (shift 0) does
not: its profile overstates the apply step. Step 3 done.

## Step 4: the attempts

- halfk v1 and psq v1 restarted from scratch on the new set (the old attempts purged 2026-12-04).
- The old set's bounded attempt, read before its purge (2026-12-04): test loss 0.621608 at round 9,
  112 s a round; the nearest reference for the new attempt's round 9.
- The loss against the notes' readings of the unbounded halfk run (rounds 9 to 13: 0.621052; 27 to
  31: 0.619212; round 40: 0.618593); then speed on an exported round, then the arena.

**Under way (2026-12-04):** `lc0-halfk-v1-a1` started on the new set, 592 rounds, about 14 hours.
Readings: 85.4 s a round (against 112 s, -24%: 82,540 training rows against 113,116); test loss
0.622293 at round 9 (0.0007 above the old set's 0.621608), 0.621356 at round 15, still falling.
psq v1 not started: it follows halfk on the training machine.

**Next, when a1 finishes:**

- Read the final round's test loss against the notes' readings above.
- Speed: export the final round, `network_bench --search 12` on our 49 positions against
  Stockfish's 1,591,155 nodes a second (this machine, one thread, depth 12).
- **Elo: a1 against release 2026.11.0** (the developer, 2026-12-04), the decision on the new set.
  Not in the arena: no backward compatibility, today's engine cannot load 2026.11.0's network.
  Two binaries over UCI instead: the released `.exe` (its network built in) against today's build
  with a1 exported, through cutechess-cli as in release-checks.md, under ccrl-conditions.md's time
  control and openings. Before it: a match plan in `claude/active/`, time control and game count
  (SPRT or fixed with an error margin) agreed with the developer.
- Then psq v1 from scratch.
