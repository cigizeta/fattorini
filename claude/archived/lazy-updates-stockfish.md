# Lazy accumulator updates as Stockfish, the design

**Status: reverted 2026-12-04, lazy updates closed for good.** Exact (85,423,808 nodes both sides),
but slower: `network_bench --search 12 halfk`, random at shift 0, 1,423,314, 1,458,964, 1,461,579
nodes a second (mean 1,447,952) against the baseline's 1,514,512, **-4.4%**, every run below every
baseline run. Most likely the per-ply row lists (about 8.7 KB a ply, written at the push and read
later) leave the cache, where the one shared `Scratch` stayed hot; the arithmetic saved (4.6% of
updates) cannot pay for it. Both tries lost: the eager update is kept. Was: written 2026-12-04 (the developer: "Proceed, 1% is not much, but if
it is stable, it is worth trying"). As written: `accumulator::update` split into `prepare` (steps 1
to 4, refreshes at once) and `apply` (the kernel, a perspective), `update` kept as both for the
tests; `Scratch` gains `wide_counts` and `refreshed`; `Evaluator` keeps a `Scratch` and a
`computed: [bool; 2]` a ply, `push` runs `prepare`, `evaluate` (and the tests' `matches_scratch`)
run `compute` first. New test: `lazy_plies_evaluated_late_or_never_equal_the_network_from_scratch`.
The plan is this section: small enough not to need its own document. Was: designing, 2026-12-04 (the developer: "(2) lazy updates following Stockfish", after
item 3, threat-refresh.md, closed). The second try: lazy-updates.md (archived) was about 8% slower.

## Why the first try lost

It deferred everything: each push copied the board (about 200 bytes) so that the changes could be
found later, at the evaluation. What it could save was the never-read share of the updates, 7% then,
4.6% now (node-stats, 2026-12-04).

## What Stockfish defers

Stockfish finds a move's changes when the move is made (its `do_move` collects the dirty pieces and
threats), stores them in the ply's slot, and defers only the arithmetic: an evaluation walks back,
per perspective, to the last computed slot, then applies the stored changes forward. No board is
kept.

## The design

Split `update` in two:

- **`push` (eager, as today up to the kernel):** the king views; a perspective whose view changed is
  refreshed through the cache at once (the cache needs the board) and marked computed; for the
  others, the rows added and removed (pieces, state, threats) are written into the child slot's own
  lists instead of the shared `Scratch`, and the perspective is marked not computed. No board copied.
- **`evaluate` (lazy):** for each perspective, walk back from `ply` to the nearest computed slot
  (ply 0 always is), then `update_avx2` forward slot by slot from its parent, marking each computed.

A slot gains, per perspective: `computed: bool`, the row lists (`u32`, `MAX_ROWS` each, added and
removed) and their wide counts. The lists are what `Scratch` holds today, so no extra work is done
at the push: only where they live changes.

**Exact:** the same rows applied to the same parent sums, in wrapping `i16`, whenever applied: node
counts equal before and after on one thread.

## Expected

The arithmetic of the never-read updates: the apply step is about 20% of a search, 4.6% of it never
read, so **about 1%**, against the cost of a flag test an evaluation and the lists' memory (about
4 KB a slot). Close to the bench's noise (about 0.5% between runs). Stockfish's fused double update
(two plies in one pass) would add little: nearly every update is read, by the next ply.

If the three runs a side do not show a gain beyond the noise, reverted, and lazy updates closed for
good.

## Tests

- Random games with plies skipped by evaluations (several in a row, a king move among them, a null
  move), evaluating at random plies: sums equal a refresh from scratch, evaluations equal
  `Network::evaluate`'s.
- Backtracking: push to ply 5 unevaluated, back to ply 2, another line, evaluate at 4: equal to
  scratch; stale slots never read.
- The existing update-against-refresh and cache tests, unchanged.

## Measured by

`network_bench --search 12 halfk` (random, shift 0), node counts equal, three runs a side against
the baseline 1,514,512 nodes a second (2026-12-04); node-stats updates applied before and after.
