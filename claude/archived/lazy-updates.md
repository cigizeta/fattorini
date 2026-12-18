# Lazy accumulator updates (3d's option B), the design

**Status:** reverted 2026-12-03, about 8% slower on a real network (the run log). Designed and written 2026-12-03 (the developer: "Yes", to B after D, then "Continue":
this document is its plan), not yet compiled. As written: `Evaluator::push(ply, child_board,
changes)` records into a `Recorded` beside each slot (the network and the parent's board no longer
passed), `Evaluator::compute(network, ply)` applies, `evaluate` and the test-only `matches_scratch`
call it first; `node_stats::updated` moved from the search's push into `compute`, so it counts
updates run, not pushes. `network_bench` times a push with its `compute`, as one eager push was.

## Why

Every move the search makes pushes its accumulators at once (`Search::update_accumulators`, called
at the null move, in the main search's move loop and in quiescence's), but a pushed ply is read only
by an evaluation at that ply. A child cut off by the table, by mate distance, by a repetition or a
fifty-move draw before its evaluation, or by a stop, never reads its push. Measured: 7.3% of the
updates never read by an evaluation (the typed graft, 2026-12-03, typed-threats-engine-implementation.md;
8.9% on 2026-10-07). Since D, a table hit that carries its evaluation also skips the evaluation, so
a push under such a node is read only if a child of it evaluates.

**Expected:** at least the never-read share of the push: about 7% of halfk v1's 290 ns, about 20 ns a
node, 2% to 3%. Small, as D's was; their sum about 5%. Stockfish does the same (its accumulators
carry a `computed` flag per perspective, and an evaluation walks back to the last computed one).

## The design

**The push records, the evaluation applies.** `Evaluator::push(ply, parent, child, changes)` no
longer calls `update`: it stores what `update` needs into the ply + 1 slot, and marks it not
computed. `Evaluator::evaluate(ply, board)` first makes ply `ply` computed: it walks back to the
nearest computed ply `c` (ply 0, refreshed at `new`, always is), then applies `update` forward for
`c + 1 ..= ply`, each from its parent, then evaluates as today.

What a slot holds, beside its sums:

- `computed: bool`.
- `board: Board`, the position at that ply: `update` reads both the parent's board and the child's
  (the king views, the castling and en passant rows, and the typed threats' changes, found from the
  two boards). The parent's board is the previous slot's. Ply 0's is the root. A `Board` is about
  200 bytes, copied once a push: a few nanoseconds against a 290 ns update.
- `changes: PieceChanges`, the move's pieces (`none()` for a null move), as passed today.

**Why per ply and not per perspective, as Stockfish:** our `update` handles both perspectives in one
call, each refreshed through the cache on its own king move. Per perspective would save nothing
unless a perspective could be computed while the other is not, which only an evaluation reading one
side would want, and ours reads both. Kept simple: one flag a ply.

**Plies beyond the stack** (`ply + 1 >= plies()`) are as today: no push, the evaluation from scratch.

**The refresh cache:** an update that crosses a king bucket refreshes through the cache, in whatever
order the plies are applied. The cache changes only how a refresh is computed, never its result, so
applying later, or skipping, cannot change a value.

## Exactness

An applied ply is the same `update` from the same parent sums and boards, so its sums are the same
integers, whenever they are computed. So **with one thread the tree is unchanged: node counts and
best moves equal before and after**, as for D.

## Tests

- **Random games, random evaluations:** a random halfk 8 network with threats (the existing test
  network), plies of random legal moves and null moves, each pushed, and an evaluation only at a
  random subset of plies (also several plies in a row skipped, and a king move in a skipped ply, so
  that a refresh is applied late). At every evaluated ply: the sums equal a refresh from scratch,
  and the evaluation equals `Network::evaluate`'s from scratch.
- **Backtracking:** push to ply 5 without evaluating, return to ply 2 (the search's way: a new push
  at ply 2 overwrites slot 3), push another line, evaluate at ply 4: equal to scratch. The stale
  slots 4 and 5 from the first line must never be read: the walk back stops at the nearest computed
  ply, and a push always marks its slot not computed.
- The search's existing incremental-against-scratch test, unchanged.

## Measured by

As D: `network_bench --search` on both v1 shapes, three runs a side, medians, on an idle machine,
node counts equal; `node-stats`' updates a node before and after (they should fall by about the
never-read share).

## Run log

**2026-12-03, written, tests and clippy clean** (the developer; two clippy warnings in the new test
fixed). **Exact:** `network_bench --search 8`, with B and without (D's commit, b1425b1): psq
1,335,607 nodes both, halfk 16,250,333 nodes both. **Speed, not a reading but a warning** (the
training machine while it trained, one run a side, B first): psq 1,122,024 against 1,222,600 nodes
a second (-8%), halfk 829,437 against 959,410 (-14%), where 2% to 3% was expected the other way.
Suspects if it holds: the board copied each push (about 200 bytes), the eager update's overlap with
the table's prefetch lost, `update` no longer inlined. **Next:** three runs a side, alternated, on an
idle machine, D's commit against B's; slower there too, B reverted with the reason here.

**2026-12-03, measured on halfk v1's round 40 network and reverted** (`network_bench --search` on
the exported `.nnue`, the training machine idle, alternated, D first each pair, node counts equal
on both sides: 623,965 at depth 8, 2,738,598 at depth 10). Depth 8, runs of 0.7 s, noise: D 927,744
and 905,424, B 894,503 and 917,527. Depth 10: D 1,140,355 and 1,176,944, B 1,042,500 and 1,086,718,
**B about 8% slower**, both its runs below both of D's, as the warning had it. **Reverted:** what
the push saves (the never-read 7%) is less than what recording costs, most likely the board copied
each push and the update no longer overlapping the table's prefetch. Not tried: a lighter record
(the move instead of the board), since the gain could not exceed the 2% to 3% expected.

## Order

After D's network reading (`network_bench --search`, before and after D), so each is measured alone.
