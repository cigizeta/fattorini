# One progress line

**Status:** proposed 2026-12-01, on the developer's request ("there is only one kind of progress bar
text, and it should be uniform across the code base"); implemented the same day at the developer's
word ("Implement. We can fix later if needed"), no separate plan. **Seen in use** (the developer, 2026-12-18): seen on the page many times since,
nothing amiss; not every bar below was checked one by one, and a fault found later is an ordinary
bug.

**Written:** `page.html`'s `progressLine`, `progressParts`, `pace`, `secondsSince` (with `underWay`
on it) and `gamesLine`; every place below through them; `rate`, `times`, `etaAt`, `gamesUnderWay`,
`liveElapsed` and `clockSeconds` gone. The `progress` crate's `LiveBar` an enum, `bar` (numbers) or
`notice` (text); `duration_text`, `bytes_text`, `eta_text`, `rate_text` and their tests gone (nothing
else used them), a JSON test added. The gate's line keeps its `; ` after the search limit, then the
timed parts. The tune's line now counts games throughout (its bar was in pairs).

**Units (the developer, 2026-12-01):** no grammar rule can cover every noun, so none is derived:
`page.html`'s `UNITS` lists every unit by its key (the plural, as sent) with both forms, closed:
bytes, games, moves, positions, rounds, rows, segments, steps. Singular for a total of exactly one
and in `s/unit`, plural otherwise; an unknown key shows as `[unknown unit ...]` on the page and in
the console, to be added to the table. Tests and clippy clean before this change (the developer).

## Why

Every progress bar is shown on smithy's page alone (the `progress` crate draws nothing on a
terminal), yet its text is written in about eight places of `page.html`, each its own way:

| Place | Today |
|---|---|
| `budgetProgress` (training) | `round N of M (p%), X s/round, elapsed 9s, ETA about 76s`, no label, its own pace (no units/s switch: showed `0.8 s/round`, 2026-12-01) |
| `roundLine` (a round, no budget yet) | `round N, training: d of t steps (p%), X steps/s, ETA about E` |
| self-play's two sets (`work`) | `test: d of t positions (p%), elapsed E, X positions/s, ETA about E`, pace whole, elapsed before pace |
| trials, tunes, round robins (`times`) | `..., elapsed E, X games/s, ETA about E` through `rate()`, which switches to s/game |
| `drawScoreProgress` | `d of t moves (p%), X moves/s, ETA about E`, no elapsed, no switch |
| `drawBookProgress` | `pass: d of t (p%), X MiB/s, ETA about E` |
| `convertLine`, `conversionLine` (Lc0's Convert) | `downloading tar: d of t (p%), X MiB/s, ETA about E`; `converting tar (size): p%, ETA about E` |
| `liveLine` (the `progress` crate's live bars) | `label: d/t unit (p%), X unit/s, ETA about E`, from strings the crate formats in Rust (`HH:MM:SS`, `d/t`), its elapsed never shown |

So the order of the parts, the counts (`d of t` against `d/t`), the pace's unit switch, the elapsed
time and the time format differ from bar to bar, and a fix in one (as `rate()`'s switch) misses the
others.

## The line

One function in `page.html` writes every bar's text, and the bar under it:

```
{label}: {done} of {total} {unit} ({percent}), {pace}, elapsed {elapsed}, ETA about {eta}
```

- **Each part only when known**: no label, no counts (a conversion by time), no pace before any
  work, no ETA with nothing left. The comma before each part, as today.
- **Counts** grouped (`whole`), or bytes (`bytes`), `of` always; a cap reads `of max` (Convert's,
  the one exception, kept).
- **Percent** to one decimal, of the bar's position, so it moves with the bar (as today).
- **Pace**, one function, generalizing `rate()`: `X units/s` from one a second up, `X s/unit` below
  (singular noun), bytes as `X MiB/s`. Training's round becomes `X s/round` or `X rounds/s` by it.
- **Elapsed and ETA** both in `duration()`'s form (`1h 5m`, `35s`), never `HH:MM:SS`.
- **The bar**: `bar(position, total)`; a line with no total (a notice) is its text alone, no bar.

## Continuity

One page-clock helper for "the part under way": `underWay` (games, by time since the count last
changed) and `liveElapsed` (training's elapsed, by time since the round was first seen) become one
function keyed by place, both reading "seconds since this place's count last changed".

## The `progress` crate

`LiveBar` sends numbers, not text: `label`, `unit` (a noun or bytes), `position`, `length`,
`start` (where this run's pace is measured from), `elapsed_seconds`. The page computes pace and ETA
from them through the same function. `duration_text`, `eta_text` and `rate_text` go if nothing else
uses them (to check), with their tests moved to what replaces them. Notices unchanged.

## Not changed

What each bar counts and where its numbers come from; the bars' places on the page; the gate's and
duels' gauges (no count, not a progress line).

## Checks

`cargo test` for the `progress` crate and smithy, clippy; then each bar seen once on the page,
listed in the plan's run log: training (full and scaled), self-play, a trial, a tune, a round robin,
scoring, a book pass, Convert, a live bar (the bucket scatter or the test set's read).
