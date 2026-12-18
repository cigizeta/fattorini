# Scaled attempts in 16 rounds, candidates named by round

**Status:** decided 2026-12-03 (the developer), a detour before step 1a of
network-simplification-rows-implementation.md. Design and plan together: the change is small.

## Why

A scaled attempt (`scale: 1024`) exists to run the whole pipeline end to end, labels, training,
export, round robin, gate, quickly and on any machine. Today it does not: `scaled_epochs` keeps the
full attempt's count of rounds (about 592), each of about 1,000 positions (batch 256, the floor; 4
steps a round), so its training is hours on a CPU; and its training set is 1/1024 of the corpus,
about 4.9M positions of Lc0's 5B and 9.8M of a 10B corpus, converted, labelled and scattered before
the first round.

## Decided

1. **A scaled attempt trains exactly 16 rounds,** whatever its data. The budget's candidates,
   every sixteenth of it from its half to its end (`Budget::candidates`, unchanged), then fall on
   rounds 8 to 16: the last nine rounds are the round robin's players, with no new rule.
2. **Every candidate is named by its round, `rN`, in every attempt,** scaled or not: `r8` to `r16`
   in a scaled one, `r296` to `r592` in a full one of 592 rounds. Epoch names (`2.250`) go: a
   scaled attempt's epochs are tiny fractions, all `0.000` at three decimals, and one naming for
   both kinds is simpler. Old attempts' `epoch-*.nnue` and `candidates.txt` are not read any more;
   every old network is deleted anyway (network-simplification.md).
3. **A scaled attempt's training set is 1/1024 of the configured one, capped at
   `scale::MAX_POSITIONS`, 1,048,576 (2^20)**, so a 10B corpus scales to about a million positions,
   not ten. Sixteen rounds of 4 steps of 256 read 16,384 of them; the rest keeps the bucket scatter,
   the stream and the test set meaningful. For generation 1, whose share is whole files of the
   corpus (`scaled_share`), the cap applies to the positions wanted; at least one file is still
   taken, so a single file larger than the cap is used whole.

## The changes

**`scale.rs`:** `pub(crate) const ROUNDS: u64 = 16`, a scaled attempt's budget; `pub(crate) const
MAX_POSITIONS: u64 = 1 << 20`; `positions(value, s)`: `volume(value, s, MIN_POSITIONS)` capped at
`MAX_POSITIONS` (never above `value` itself).

**`net_config::Training`:** `rounds: Option<u64>`, set only by `scale_forge` (not a config key: a
config writing it is refused as any unknown key). `scale_forge` sets `rounds = Some(scale::ROUNDS)`
and drops `scaled_epochs`; the training positions and the corpus share go through
`scale::positions`.

**`budget.rs`:** `Budget::checked` takes `rounds: Option<u64>`: with it, `total_steps = rounds *
steps_per_round` and `epochs` becomes the fraction that covers, `total_steps / steps_per_epoch`,
for the page alone; without it, as today. `candidates()` returns `(round, step)`; `epoch_label`
becomes `round_label(round) -> "r{round}"`. Every caller passes the config's `rounds`
(`training::budget_of`, the page's `budget` in `smithy.rs`, the tests).

**`candidates.rs`:** `BudgetCandidate::round` (was `epoch`), `candidates/r{N}.nnue`,
`candidates.txt` as `round<TAB>step<TAB>test_loss`; the export's line says "rounds r8 to r16".

**`smithy.rs`:** the round robin's labels and its winner's line by round ("round robin: r14 wins");
`epoch_label` there becomes the same `round_label`.

**`page.html`:** a candidate's label is its round; the budget line shows rounds, and epochs only for
an attempt that has them, not for a scaled one.

## Tests

- `budget.rs`: a scaled budget is 16 rounds whatever its training rows (a thousand rows and a
  billion), its candidates rounds 8 to 16, labelled `r8` to `r16`; a full budget's nine candidates
  keep their steps (today's tests, relabelled by round: `r296` ... `r592` for the 1.2G-row
  budget's rounds, whatever they are).
- `scale.rs`: `positions` caps 10G / 1024 at 2^20, keeps 4M / 1024, floors at `MIN_POSITIONS`.
- `scaled_share`: a 10B-position corpus of small files gives files holding about 2^20; a single file
  above the cap is taken whole.
- `candidates.rs`: the record round-trips by round.

## Checks

Tests and clippy clean; then a scaled attempt of any config, on a CPU machine, end to end: 16
rounds, nine candidates `r8` to `r16`, the round robin and the gate run. Its time goes into the run
log.

## Run log

**2026-12-03:** the typed threats attempt running on the old build will not be continued (the
developer): nothing on disk needs the epoch names any more.

**2026-12-03, written** (not yet compiled). As planned, with these details settled while writing:

- `Budget::candidates` now computes in whole rounds, `ceil(rounds * k / 16)` for k = 8 to 16,
  rather than through epochs in floating point: exactly rounds 8 to 16 at 16 rounds, no edge at a
  round boundary. A full budget's candidates may move by at most one round against the old rule
  (287 rounds: r144, r162, ..., r287).
- **A scale of 1 stays the config itself:** the 16 rounds and the cap apply from a scale of 2, so
  the existing test that a scale of 1 changes nothing still holds.
- **The scaled corpus's bucket cache is renamed** `-s1024-capped`: an older `-s1024` holds the
  uncapped share and would otherwise be reused for the smaller one. The old directory can be
  deleted by hand.
- `scaled_epochs` and its test (a scaled budget keeping the full run's rounds) are gone, replaced by
  a test that a scaled budget is 16 rounds at 1/16 and 1/1024, on 1G and 10G positions alike.
- The page says "over 16 rounds (a scaled attempt)" in place of the epochs.

**Seen working (the developer, 2026-12-17):** many scaled runs since the simplification's step 2.

Tests and clippy clean, committed and pushed (the developer). **The end-to-end check waited for the
simplification's step 2:** `configs/` now holds only `lc0-psq-v1` and `lc0-halfk-v1` in the new
keys, which this build cannot read, so no forge config is left to scale. The smithy tests that read
the deleted configs now write their own (`PESTO_FORGE`, `LC0_FORGE`, `scratch_config`).
