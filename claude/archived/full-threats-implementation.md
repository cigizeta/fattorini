# Full threats: implementation plan

**Superseded (2026-12-17): Stockfish's threat set replaced this line of work, see stockfish-threats.md.**

Design: full-threats.md. Status: planned 2026-11-30; the loss-only part applied the same day (run
log).

## Order

**Loss first (the developer, 2026-11-30):** only what training needs now: step 2's rows (as `u32`
in their own path, no general widening), step 4's trainer without the export, step 5. Steps 1 and
3, the export and step 6 wait for the loss to justify them. The engine's update would also find
the rows incrementally, not only add them (threat-defence.md's second level), a design of its own
when the time comes.

## 1. Rows to `u32` (engine and trainer)

Every active-row list widens from `u16` to `u32`: `PositionFeatures`' `own` and `opponent`
(features.rs), every `push_*_rows*` and `active_rows`, `halfk::piece_rows`, `push_state_rows`,
nnue.rs' row vectors (`push_threat_rows`, `ThreatRowsPair`, `diff_sorted_rows`,
`threat_rows_by_color`, `halfk_state_rows`, `RefreshEntry::state`, `THREAT_SCRATCH`), the kernels
in simd.rs that take row lists, search.rs' per-ply threat rows, and smithy's batch.rs
(`active_indices`' closure, `with_factor_rows`, the factor filter at the indices' fill). The
`as u16` casts go; any `u16` that is not a row (squares, moves, book keys) stays.

A pure refactor: every existing test passes unchanged, no tag and no file changes.

## 2. The rows (`crates/fattorini/src/features.rs`)

- `halfk`: `FULL_THREAT_PAIRS = 3_766`, `FULL_THREAT_ROWS = 2 * 12 * FULL_THREAT_PAIRS` (90,384),
  `FULL_FACTOR_ROWS = 4 * 4096`. `Layout::full_threat_row()` = `rows_with_state()`,
  `rows_with_full_threats()`; `training_full_threat_row()` = `training_rows_with_state()`,
  `training_full_factor_row()` after the typed rows, `training_rows_with_full_threats()`.
- Tables, built once (`OnceLock`): `empty_attacks[a][type][square]` (pawns: White's attacks for
  `a` = own, Black's for opponent, on oriented squares) and `pair_offset[a][type][square]`, the
  running sum of their popcounts. An assertion that each colour's total is 3,766.
- `push_full_threat_rows_from(board, perspective, first_row, mirror, rows)`: for both colours'
  pieces, the same attack rules as `push_attack_rows_from`, targets all occupancy; each pair's row
  from the design's formula, squares oriented then mirrored before the lookup.
- `full_factor_row(row)`: a typed row's factor, `(2 * a + t) * 4096 + 64 * from + to`, decoded
  from the row (the tables' inverse, a third table of pair index to (type, from, to) per colour).
- `expand_with_full_threats(layout, canonical, state_base, full_base)`: `halfk::expand` without
  its untyped threats (a `piece_rows`-based variant), the state rows, then each perspective's full
  rows, mirrored with its king.
- **Tests:** the totals (3,766 a colour; every reachable pair indexed once, the indices dense and
  below `FULL_THREAT_ROWS`); the starting position's rows by hand for a few pieces; every row agrees
  with `attackers_to` over both colours; a colour-swapped mirrored board gives the same rows for
  the swapped perspective; mirroring with the king; the factor of each row recovers its colours and
  squares; no row for an empty-board-unreachable pair.

## 3. The engine (`crates/fattorini/src/nnue.rs`)

- `PsqNetwork::full_threats: bool` (and the quantized network's); the transform
  `rows_with_full_threats()`; `halfk_state` includes it.
- `push_threat_rows` takes the network's threat kind (none, untyped, untyped with defence, full)
  in place of the `defence` flag; full pushes `push_full_threat_rows_from` alone.
- `threats_in_accumulator()`: defence or full. The accumulator path as defence's, wrapping.
- **Tags 44, 45, 46** (32, 8, 10 king buckets), `FEATURE_SET_HALFK*_FULL_THREATS_SCRELU_HIDDEN`:
  a ninth row of `HALFK_TAGS`, names, `shape_of`, `write` and `from_bytes`. Only 45 is accepted:
  loading or building 44 or 46 fails with "full threats are built for 8 king buckets only".
- **Tests,** beside defence's: writes and loads under tag 45, refused under 44 and 46; a full row
  reaches the accumulator; f32 and quantized close; vectorized equal to scalar; incremental equal
  to from scratch along random games (king buckets, mirrors, castling, en passant, promotions,
  null moves); the state rows present.

## 4. The trainer (`smithy`)

- `FeatureSet::HalfKav2HmFull(layout)`, width `training_rows_with_full_threats()`; `HostBatch` and
  `DenseBatch` variants; `halfk_full_indices` over `expand_with_full_threats`, plus the halfk piece
  factor rows (`with_factor_rows`) and each typed row's full factor row. Every match over feature
  sets gains it where `HalfKav2HmDefence` is; the `_ =>` arm at batch.rs' indices' fill made
  explicit, so a new set cannot fall into defence's.
- `ArchitectureKind::HalfkFullThreatsScreluHidden` (`halfk_full_threats_screlu_hidden`),
  `king_buckets: 8` required at config load; `candidates.rs`' `feature_set_of`; nnue_network.rs'
  state-rows rule.
- `export.rs`: `halfk_full_network_from`, the piece factor folded as today, each typed row plus its
  full factor row, the untyped threat block written as zeros, the state rows across; the flag set
  so `write` picks tag 45.
- **Tests:** the indices' fill against the element-by-element one; the export through a file
  agreeing with the engine's forward pass; a folded typed row equal to its two trained parts.

## 5. Config and docs

- `configs/lc0-halfk-full-threats-screlu-hidden-512-8-budget.yaml`: defence's config, the kind
  changed, the row counts in its comment; the config tests' list.
- TODO.md: the item.

## 6. After the loss, only if it justifies it

`nnue_bench --full-threats` (a random network of the kind) for `--threat-parts`, the overflow
count on the trained network (`--threat-overflow`), `bench-network`, then the duels (depth 9
first).

## Commands for the developer

After steps 1 to 5, never beside a running trial:

```bash
cargo test --workspace --release
```

```bash
cargo clippy --workspace --all-targets --release -- -D warnings
```

Then the defence attempt stopped from smithy's page, and the new config's attempt started on the
training machine after `git pull` there and its smithy restarted.

## Run log

- **2026-11-30, the loss-only part written,** not yet compiled or tested:
  - features.rs: a `full_threats` module (the tables, `row`, `factor_row`, `push_rows_from`, rows
    as `u32`), `Layout`'s full offsets, `halfk::expand_with_full_threats`. Its tests: every
    empty-board pair indexed once, densely, its factor recovered; the rows equal every attack found
    by `see::attackers_to`, typed, on five positions; the starting position's rows by hand; a
    colour-swapped board; mirroring.
  - smithy: `FeatureSet::HalfKav2HmFull`, its batches (`halfk_full_indices`, `active_indices`
    generic over `u16` and `u32` rows), `ArchitectureKind::HalfkFullThreatsScreluHidden` (8 king
    buckets enforced at config load and in `Network::with_options`), the typed rows started at zero
    (`start_factorised`), as the piece rows. Added to the batch, sparse-against-dense and forward
    tests.
  - **No export:** `candidates.rs` records the candidate without a `.nnue`, and
    `write_engine_network` refuses the kind with a message. So the attempt trains and logs its
    losses, but its end (round robin, gate) fails: stop it before, or treat that failure as
    expected.
  - The config, and its entry in the config tests' list.
- **2026-11-30, tests and clippy clean** (the developer).
- **2026-11-30, aside:** at the attempt's start the page showed "reading the frozen test set" with
  its own ETA just above the round's bar. The developer: a training's only bar is its rounds'. The
  bar removed from `freeze::read`, a log line in its place; TODO.md's "not yet seen" item for that
  box dropped. Takes effect at the next smithy restart. Tests and clippy clean (the developer).
