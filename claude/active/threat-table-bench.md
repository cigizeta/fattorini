# Threat table bench: the cost of summing rows from a large table

Status: designed and approved 2026-12-01; written the same day, not yet compiled or run.

## Why

Typed threats (full-threats.md) make the threat table about 100 MB at 512 lanes (`i16`), against the
champion's 10 MB, and about 21 rows are active per perspective, about twice defence's count. With
no incremental threat updates (defence's attempt at them was reverted as slower), every evaluation
sums the threat rows from scratch. The engine side of typed threats is not written, so the cost
cannot be measured there yet. This bench measures the one thing that changes: summing `k` rows of
512 `i16` from a table of `N` rows, with `N` and `k` at the champion's, defence's and typed
threats' values.

It answers one question before the engine work: is summing ~42 rows from a 100 MB table a few
tens of nanoseconds slower than today, or hundreds?

## What it is

A standalone Criterion-free bench, `crates/fattorini/benches/threat_table_bench.rs`, with
`harness = false`, beside `nnue_bench`. It does not depend on `fattorini::nnue`: it allocates its
own table and sums rows with its own AVX2 loop (`_mm256_add_epi16`, 16 lanes a load, 32 loads a
row), the same loop shape as the accumulator's. No new dependency.

1. **Table:** `rows x 512` `i16`, filled with small pseudo-random values (a fixed-seed xorshift, so
   runs repeat), aligned to 64 bytes, every page touched once before timing.
2. **Feature sets:** drawn inside the loop by the xorshift, about a nanosecond a row and the same
   on every line. Not precomputed (changed while writing it): a stored list of a million sets of
   42 indices is about 170 MB, and reading it would itself evict the table.
3. **Timed loop:** for each set, zero a 512-lane accumulator, add its `k` rows, then fold the
   accumulator into a checksum (`std::hint::black_box`), so nothing is optimized away. Report
   nanoseconds a set and a row, the median of 5 repetitions.

## Two access patterns

- **Cold:** each set's `k` rows drawn uniformly from the whole table. The worst case: almost every
  row from DRAM once the table is past the cache.
- **Walk:** consecutive sets share all but `r` rows (default `r = 3`): a search's neighbouring
  nodes differ by a move, which changes a few threats, so most rows are still in cache from the
  last evaluation. Closer to a search, still pessimistic: the replaced rows are uniform over the
  table, while a real game reaches a small fraction of it.

Neither is the real cost. Cold bounds it from above; walk is the planning number. The real number
comes only from `nnue_bench` and nodes/s once the engine side exists.

## Configurations

Command-line flags `--rows`, `--k`, `--walk R` (omitted: cold), `--positions` (default 1,000,000).
The run to record, every line cold and walk:

| Line | rows | k (both perspectives) | Stands for |
| ---- | ---- | --------------------- | ---------- |
| A | 10,444 (~10 MB) | 4 | the champion's threat rows, simplified threats |
| B | 10,444 | 18 | defence |
| C | 100,124 (~100 MB) | 42 | typed threats |
| D | 100,124, as `i8` | 42 | typed threats with `i8` threat weights (~50 MB) |
| E | 10,444 | 42 | C's count on a small table: separates the count's cost from the memory's |

Line A's and B's `k` to check against the engine's measured active counts before the run; the
bench takes them as flags, so a wrong guess costs nothing. D needs a second loop (`i8` rows widened
with `_mm256_cvtepi8_epi16` before the add), about ten lines.

**Calibration:** B minus A should be no more than defence's measured 260 ns (737 ns against 477),
which also includes finding the defences. If it is larger, the bench does not model the engine
and its other lines are not trusted; if it is a small part of 260 ns, finding the threats, not
summing them, is what defence pays for, and typed threats will pay that too.

## Run

Idle machine, plugged in, every line on the same machine, as CLAUDE.md asks:

`cargo bench --bench threat_table_bench -- --rows 100124 --k 42 --walk 3`

Results go in this document's run log: the machine's role only, ns a set and a row per line.

## How it is read

- **C (walk) minus A (walk)** is the added cost per evaluation in the planning model. Against the
  champion's 477 ns: under ~150 ns, typed threats are affordable as they are; ~150 to 400 ns, the
  engine needs incremental threat deltas or `i8` (line D says how much `i8` buys); over ~400 ns,
  the loss gain has to be very large, and the deltas are a prerequisite, not an option.
- **C minus E** is the memory's share; **E minus A** the count's. If memory dominates, `i8` and
  large pages are the levers; if the count dominates, only incremental deltas help.

## Not in scope

Large pages (they need a Windows privilege, a separate decision), incremental deltas themselves,
the dense head, and real positions' threat sets (the typed feature code does not exist in the
engine). Throwaway or kept: kept beside `nnue_bench`, since the same question returns for any
large sparse table.

## Run log

**2026-12-01, first run** (the developer; one machine for every line; its role, and whether it was
idle, not recorded). Walk 3 throughout, plus C cold. Median of 5; spreads within a few percent
except E (383 to 463).

| Line | Table | k | ns a set |
| ---- | ----- | - | -------- |
| A | 10.7 MB, i16 | 4 | 113.7 |
| B | 10.7 MB, i16 | 18 | 249.7 |
| E | 10.7 MB, i16 | 42 | 402.4 |
| C | 102.5 MB, i16 | 42 | 632.4 |
| D | 51.3 MB, i8 | 42 | 607.0 |
| C cold | 102.5 MB, i16 | 42 | 2265.1 |

Lines A, B, D and E cold not run.

**Read:**

- **Fixed overhead:** A, B and E lie near a line of about 7.6 ns a row plus about 85 ns a set (the
  fold and the draws). The per-row column misleads at small `k`; the differences below cancel the
  overhead.
- **Calibration passes:** B minus A is 136 ns against defence's measured 260 ns. Summing is about
  half of what defence costs; the other half is most likely finding the defences, which typed
  threats pay at about twice defence's count.
- **C minus A is 519 ns,** past the 400 ns line: by the rule above, incremental threat deltas are
  a prerequisite for typed threats in the engine, not an option.
- **The split is even:** the count (E minus A) 289 ns, the memory (C minus E) 230 ns. About three
  new rows a set from DRAM, about 75 ns each, matches the memory share: latency, not bandwidth.
- **`i8` buys 25 ns only** (D against C): a cold row is one miss's latency whether it is 512 or
  1024 bytes. Not a lever on its own.
- **What deltas would leave:** they remove the count's share (only the changed rows are added),
  not the misses on the new rows. In this model that remainder is about the 230 ns memory share,
  still pessimistic, since a real game reaches a small part of the table and keeps it warmer than
  uniform draws do. Defence's incremental attempt was slower because it diffed whole sets; the
  deltas need to come from the move itself.
