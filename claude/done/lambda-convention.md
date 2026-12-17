# Lambda: Stockfish's convention (the developer, 2026-12-10)

**Status:** first commit in (2026-12-10, tests passed). The flip, the second commit, written
2026-12-10: `labels::compute_labels_direct`, `buckets::blend`, `game_labels::self_play_game_ends`,
`polyline::Moments::lambda` (and its fallback, now 1), their tests, README's lambda section.
Awaiting `cargo test`, then the developer's manual conversion of every `polyline.txt`.

**Conversion, 2026-12-10:** Drive's files converted (checked: Lc0's first value 0.988356), and the
local `data/` of the machine they were converted from. **The training machine's own `data/` converted
too (the developer, 2026-12-17): nothing left; never run the conversion again.** It was to be done
once, after pulling the flip and before any training there. Not Drive again: a second run turns
the values back. In Git Bash, at the repository root:

```
find data -name polyline.txt -exec sh -c 'awk -F"\t" "\$1 ~ /^[0-9]\$/ { printf \"%s\t%.6f\n\", \$1, 1 - \$2; next } { print }" "$1" > "$1.new" && mv "$1.new" "$1"' _ {} \;
```

Check: an Lc0 attempt's `gen-1/polyline.txt` then starts near 0.97, never near 0.03.

## The decision

The blend's weight is turned around to match Stockfish's trainer, so the book and the code read
the way the reader's other sources do:

```
label = λ × Q + (1 - λ) × z
```

λ = 1 trains on the teacher's Q alone, and λ = 0 on the game's payoff alone. Source:
official-stockfish/nnue-pytorch, `model/config.py`, the lambda docstring: "1.0=train on
evaluations, 0.0=train on game results, interpolates between (default=1.0)". Lc0's `q_ratio`
points the same way. Today Fattorini's lambda is the weight of the result, the opposite.

No retraining is needed: every label stays the same number, and only the name of its weight
changes, from λ to 1 - λ. docs/training/labels.md already uses the new convention.

## What the change touches

About 220 mentions in 34 files (a grep for "lambda", case ignored, outside target/, data/ and
claude/). Most are comments and names. What needs care is what **persists on disk**, where an old
file read with the new meaning would silently change its labels:

- **`polyline.txt`** (polyline.rs): ten values, the weight of the result. Either convert on read,
  or mark the format (a header line) and refuse an unmarked file.
- **Frozen label sets** (freeze.rs): directories named `lambda-0.95/`, and `LabelHeader { lambda }`
  in their files (cache.rs).
- **`buckets.tsv`'s label kind** (buckets.rs:189, `LabelSet::Constant(lambda)` written as
  `{lambda:.2}`), compared as text by `freeze::matches`.
- **Attempt directories and `history.tsv` paths** named by a lambda (archive.rs, smithy.rs).
- **The page** (page.html) and the logs, which show values.

The code itself flips in one place, `labels::compute_labels_direct`, and in the estimator,
`polyline::Moments::lambda` (numerator Var(z) - Cov instead of Var(s) - Cov; clamp unchanged,
[0, 1]).

## Decisions (the developer, 2026-12-10)

1. **Old files are converted on read:** a file without the new marker holds the old weight, read
   as 1 - λ; a file written from now on carries the marker and the new weight. Frozen test sets
   stay comparable across attempts.
2. **`lambda-0.95/` and the other constant-lambda names do not matter:** they belonged to the
   grids, which are gone. Before implementing, check whether any code still writes or reads a
   constant label set (`LabelSet::Constant`); if none, it is removed rather than converted.

3. **Two commits:** the arithmetic and the formats first, then the names and comments.
4. **Constant label sets are dropped** (the developer, 2026-12-10): only the polyline remains.
   `LabelSet::Constant` goes, with the `lambda-xxx/` directories, `LabelHeader`'s lambda (the
   polyline's header value, -1, was only a sentinel beside the constants), and `buckets.tsv`'s
   constant label kind. Done in the first commit, before the flip, so the flip touches the
   polyline alone. material.rs's arms, `Constant(0.0)`, `Constant(1.0)` and `Polyline`, become the
   polyline alone (confirmed by the developer, 2026-12-10).
   **Scope, option 2 (the developer, 2026-12-10): constants removed from the code entirely,** not
   only from disk. The design:
   - **`LabelSet` goes; `Labelling` becomes the polyline alone** (`Labelling::new(polyline)`, no
     arms, no `Option`). A frozen test set holds one label set; its directory keeps the name
     `lambda-polyline/`, so frozen sets on disk stay valid with no migration, and its header keeps
     the -1 it already holds.
   - **`CacheRecord.labels: Vec<f32>` becomes one label** where a polyline labels it (buckets,
     freezer, training), and the freezer's `labels: Vec<Vec<f32>>` one `Vec<f32>`.
   - **`PgnStream` emits the two ends, not a list of lambdas:** `StreamOptions.lambdas` goes; every
     record carries the teacher's label and the result's, the pair the buckets store
     (`write_record`'s `at_zero`, `at_one`, renamed for what they are: `teacher`, `result`).
   - **Tests** that checked the pipeline at constant lambdas check it at the polyline, or at the
     two ends directly; `Polyline::new([x; 10])` stands in where one constant weight is wanted.
   - **batch_rows.rs** counts rows with a flat polyline, its labels unread.
   - Built and tested by the developer after each step (Claude cannot run cargo): `cargo test -p
     smithy`.
5. **The conversion is manual, by the developer, not code** (2026-12-10): no marker, no conversion
   on read. After the flip, every `polyline.txt` (a corpus's, a generation's, and each frozen
   `lambda-polyline/` copy) has each of its ten values replaced by 1 minus it, written with six
   decimals, so a corpus's file and its frozen copy still match as text (freeze.rs:297). Frozen
   constant label sets are deleted. Before implementing, list where these files live, so the
   steps name every one.
