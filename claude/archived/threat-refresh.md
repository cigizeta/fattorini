# Threats across a refresh, the design

**Status: closed 2026-12-04, neither option tried** (the developer: "archive"): the refreshes'
threat rows are 6.4% of all rows, and option B's own cost eats most of what it saves; A taxes every
update. Measurement below. Was: designing, 2026-12-04 (the developer: "try both Reckless two accumulators and
Stockfish's trick, then pick one solution"; then "Swap": this item before the lazy updates).
Follows stockfish-threats.md's step 3.

## Why

A perspective whose king view changes (bucket or mirror) is refreshed: the cached entry of the new
view is brought to the board's pieces (the Finny table, a few rows), then the state rows and **every
threat row of the board** are added from scratch (`full_threats::push_rows_from`), about 60 rows
(to be measured), against 11.50 rows a whole update. Refreshes are 6.0% of perspectives (node-stats,
2026-12-04), so the refreshes' threat rows are likely a quarter or more of all the rows the search
adds, and the whole-board enumeration besides.

But the threat rows depend on the mirror only, never on the bucket (`row_of` reads `mirrored`). A
king move that changes the bucket and keeps the mirror changes the threats exactly as any move does:
the update's own delta.

## Measured first (node-stats, before any design is chosen)

- Refreshes split: bucket changed with the mirror kept, against the mirror flipped.
- Threat rows a refresh adds, and piece rows the cache applies.

If most refreshes keep the mirror, both options below save most of the refreshes' threat rows; if
most flip it, neither helps much, and the item is closed.

**Measured 2026-12-04** (`network_bench --search 12 halfk`, random network at shift 0, node-stats):
refreshes 6.4% of perspectives; a refresh applies 6.71 piece rows and 11.69 threat rows (not about
60: the set keeps few attacks); 10.9% flip the mirror; **the refreshes' threat rows are 6.4% of
all rows the search applies.** The ceiling: about 5.7% of the rows (the 89% that keep the mirror),
before B's own cost (the old entry brought up, about as many piece rows again, two whole-width
passes, the move's threat delta), which eats most of it. Speed baseline at shift 0: 1,510,467,
1,518,434, 1,514,634 nodes a second (mean 1,514,512).

## Option A: Reckless's two accumulators

Each perspective keeps two sums: pieces and state (refreshed through the cache), and threats
(updated incrementally always, refreshed from scratch only on a mirror flip). The transform reads
their sum.

- Gain: no threat rows on a bucket change.
- Cost: every update loads and stores two parents' and children's sums instead of one (the update's
  base traffic doubles: 2 x 512 lanes a perspective for halfk), and every evaluation adds them.
  Twice the accumulator stack's memory.

## Option B: Stockfish's carry-over, one accumulator

On a bucket change with the mirror kept, the child is

    child = new view's entry (child's pieces) + parent - old view's entry (parent's pieces)
            + state delta + threat delta

`parent - old entry` is the parent's state and threat rows, carried over. Both entries are brought
to their boards through the cache (a few piece rows each), then two whole-width passes beside the
usual update.

- Gain: as A, on the refreshes that keep the mirror.
- Cost: only on those refreshes, two extra whole-width passes and the old entry brought up to date;
  every other update and every evaluation unchanged.
- Exact: integer sums, wrapping, so the carried sum equals the from-scratch one (tested against a
  refresh).

## Expected choice

B unless the measurement says otherwise: it costs nothing outside the refreshes, while A taxes every
update and every evaluation to save on 6% of them. A is tried as well, as decided, if B's gain is
smaller than its estimate.

## Tests

- Random games with king moves (bucket changes with and without a mirror flip): after every push,
  the sums equal a refresh from scratch, on every variant; the existing update-against-refresh and
  cache-against-scratch tests unchanged.

## Measured by

node-stats' rows a perspective and refreshes, `network_bench --search 12 halfk` three runs a side
(random network pinned at shift 0, 2026-12-04), a samply profile.
