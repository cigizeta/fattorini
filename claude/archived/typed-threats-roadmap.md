# Typed threats: the plan, step by step

**Superseded (2026-12-17): Stockfish's threat set replaced typed threats, see stockfish-threats.md.**

Status: agreed 2026-12-01 (the developer). The order of work from today until typed threats are
either dropped or fast enough to play. Each step's design and run log live in its own document;
this one holds the order and the gates between steps.

Why typed threats: simplified threats compressed the threat inputs on the belief that `N` costs an
evaluation. It does not: rows are summed, so only the active count `k` and the table's memory cost
anything (full-threats.md). The developer expects a large loss drop from undoing that compression.
The risk is speed: the threat table bench (threat-table-bench.md) put summing typed threats' rows
from scratch at about 519 ns an evaluation over the champion's.

## Step 1: measure training time as it is now

(training-step-speed-implementation.md, its run log's "Next.")

On the training machine, when free: `git pull`, every smithy and arena restarted on the new build
together (older builds cannot read a checkpoint in the table's layout). Restart the typed-threat
attempt (its backup is upgraded on load), or run a short attempt of its config. Record the round
time against round 1's 226.6 s, and the step-time split (forward, backward, optimizer, other).

**Gate, acceptable round time:** about 120 s or less, so a full attempt (592 rounds) takes about
20 hours, twice the champion's 9.5. The threshold is Claude's proposal, **to be confirmed by the
developer.** For scale: 226.6 s is about 37 hours a full attempt, the estimate of 160 s about 26.

## Step 2a: acceptable, so train and judge the loss

Train `lc0-halfk-full-threats-screlu-hidden-512-8-budget` as it is. Stop before its round robin
(the engine has no typed threats, so the round robin fails by design).

## Step 2b: not acceptable, so the fused optimizer in Python, then train and judge the loss

Only if step 1's split shows the optimizer as the main cost; if "other" dominates, the upload
pipeline instead (training-step-speed.md). The fused AdamW (`torch.optim.AdamW(fused=True)`) is
not bound by `tch` in any version. Its design is still open (TODO, "To design"): the optimizer step
alone in Python embedded in smithy through `pyo3`, or the trainer rewritten in Python. First check
that the venv's `torch` has the fused kernel. A design document, then its implementation plan,
then the code; tests and a scaled attempt before the full one.

## The loss gate (both 2a and 2b)

Test loss compared round by round with the champion's, defence's and the count network's
`history.tsv`. Set 2026-12-01, before the numbers, from the one calibration there is (pairwise's
0.00066 behind was about -19 Elo at depth 9, trial 21):

- **A huge drop: at least 0.0015 ahead of the champion by round 80.** Go to step 3.
- **Not enough: under 0.0008 ahead. Investigate, never drop** (the developer, 2026-12-01: "Typed
  threats cannot fail! If they do, we are doing something wrong. Everybody uses them"). A weak
  result is a signal that something of ours is wrong, looked for in this order:
  1. **The features:** the trainer's computed against an independent computation (the engine's,
     through the agreement test every network has), and a few positions checked by hand.
  2. **Training for sparse rows:** rare threat types get few updates; more epochs, the factor rows'
     role, the table's learning rate.
  3. **The data:** about 5B positions for 117k rows; Lc0's 10B (lc0-ten-billion.md).
  4. **Other engines:** their feature counts, factorization and training, read from their code,
     for where ours differs.

  Two things temper the expectation all the same: the champion already has simplified threats, so
  typed threats add only what those lack, a smaller gain than others report over no threats; and
  others measure in Elo, from their own data and search, so a small loss gain here may still be
  worth real Elo.
- **In between:** the attempt runs on, the decision taken when the gap stops moving.

The prediction written in full-threats.md (at least 0.0002 more than defence's lead by round 80)
stays as stated, but is too low to justify step 3's cost on its own.

**Revised 2026-12-01 (the developer): the attempt runs all 592 rounds, the gap monitored, the
verdict at the end.** Why: threat features learn late. Defence's lead over the champion was about 0
at round 20, 0.00014 at round 60, 0.00026 at round 80, 0.00045 from 140 to 165, so a verdict at
round 80 may drop a network that pulls ahead later. The thresholds above stay as written for now,
read at the end; to be revisited before the end if the trend says they no longer fit.

**Readings** (test loss against the champion, means over windows, single rounds noisy by about
±0.0001):

| Rounds | Typed threats | Defence |
|---|---|---|
| 8 to 12 | -0.00022 | about 0 |
| 13 to 17 | -0.00023 | about 0 |
| 18 to 21 | -0.00027 | -0.00002 |
| 22 to 25 | -0.00033 | -0.00007 |
| 26 to 29 | -0.00033 | -0.00002 |
| 30 to 33 | -0.00043 | -0.00001 |
| 34 to 38 | -0.00053 | -0.00001 |
| 41 to 45 | -0.00063 | not read |
| 46 to 51 | -0.00066 | not read |
| 52 to 56 | -0.00069 | not read |
| 57 to 62 | -0.00075 | not read |
| 63 to 68 | -0.00084 | not read |
| 69 to 74 | -0.00089 | not read |
| 75 to 80 | -0.00098 | not read |
| 81 to 88 | -0.00099 | not read |
| 89 to 94 | -0.00106 | not read |
| 95 to 100 | -0.00113 | not read |
| 101 to 106 | -0.00120 | not read |

**2026-12-02, round 106:** test 0.615998 against the champion's 0.617219; best single round 105
(-0.00129). Round 80: -0.00093, about twice full-threats.md's prediction (at least 0.00046). Past
the 0.0008 "investigate" line from rounds 63 to 68 on, growing about 0.00007 every six rounds. The
train-test gap about 0.0005, steady: no overfitting. Every 16 rounds a pause of about 11 s between
rounds (57, 73, 89, 105), the smithy's own, harmless.

Typed threats hold at round 25 the lead defence reached at round 80, and it is widening slowly.
To watch: their train loss leads by more than their test loss (0.00049 against 0.00023 at round
25); a widening train lead with a stalling test lead would be overfitting, not slow learning.
**Round 38:** test 0.618441 against the champion's 0.619139 (-0.00070, the largest single round
yet); the train lead (-0.00063) now below the test lead, so no sign of overfitting. The window
means grew from -0.00022 (rounds 8 to 12) to -0.00053 (34 to 38): the lead is widening, about
0.0001 every 4 to 5 rounds lately.

**After a success (the developer, 2026-12-01): Lc0's 10B positions expected to help too**
(lc0-ten-billion.md). Why it fits typed threats in particular: 117k rows, a third touched a batch,
so rare threat types are data-starved; twice the positions is twice the examples of each. To read
before deciding: the train-against-test gap at the end of this attempt (a test lead larger than
the train lead says data, not capacity, limits), and the cost, 4 passes over 10B about twice this
attempt's rounds, about 38 h at today's speed.

## Step 3: speed at inference

Only after the loss gate passes. The aim: nodes/s competitive with Stockfish's, search pruning set
aside. First reading, 2026-12-01, each engine's own bench, one thread: Stockfish 2.07M nodes/s, the
champion network 1.59M (Stockfish's version and its `universal` build's code path still to check).

1. **Know the gap today:** Stockfish's version; both engines on the same positions at equal time
   (run 2, the helper below); a profile of the champion halfk network, as speed-profile.md did for psq. Where the
   time goes decides what follows; nothing below is committed before it.
2. **The champion's own costs**, measured by the profile: finding threats, `ChangedRows::between`,
   move picking, accumulator refreshes; Stockfish's lazy accumulator updates and refresh cache as
   prior art, checked in its current source first.
3. **Typed threats in the engine:** incremental threat deltas derived from the move, not by diffing
   sets (defence's diffing attempt was slower and reverted); the table's misses (large pages, a
   smaller table) once real games' access pattern is measured; `i8` threat weights only with the
   rest, since alone they bought 25 ns in the bench.
4. **Then** `nnue_bench`, nodes/s, and the duels: depth 9, then 10+0.1, which is what decides.

**Run 2's helper** (Git Bash): one thread, 64 MB, 10 s on each of four positions (opening,
Kiwipete, a middlegame, an endgame), the last `nps` each search reports. Called as `nps "$SF"`
and `nps <the champion's snapshot .exe>`; not `bin/fattorini`, whose development build embeds no
network and so measures PeSTO.

```
nps() { for fen in "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1" "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1" "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP1B1PPP/R2QKB1R w KQ - 0 8" "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"; do (printf 'uci\nsetoption name Threads value 1\nsetoption name Hash value 64\nisready\nposition fen %s\ngo movetime 10000\n' "$fen"; sleep 11; echo quit) | "$@" | grep -o 'nps [0-9]*' | tail -1; done; }
```
