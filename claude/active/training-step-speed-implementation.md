# Training step speed: implementation plan

Status: written 2026-12-01, not applied. Design: training-step-speed.md. Three parts, in this order;
parts 1 and 2 are written and tested on a machine without a GPU, part 3's numbers come from the
training machine when it is free. The running typed-threat attempt is not touched: the trainer
picks up code only at a restart.

## Part 1: rows touched by a batch (`smithy batch-rows`)

**Why:** sparse or lazy Adam (option 3) pays only if a batch touches a small share of the
transform's rows. About 8192 positions x about 50 features x 2 perspectives is about 800k lookups
over 117,212 rows, which may cover most of them. The count needs no GPU.

**What:** a hand-run, read-only command, in no usage line, as `king-buckets` (census.rs):

```
smithy batch-rows <config> [--batches N]
```

- Opens the config's training buckets as training does (`BucketStream::open` from step 0,
  smithy.rs's training setup), the config's batch size and feature set (`feature_set_for`).
- For each of N batches (default 64), builds the host batch (`batch::host_batch`) and counts the
  distinct feature indices across both perspectives, plus each row's lookups.
- Prints: the transform's rows; per batch the distinct rows touched, as a share, mean, min, p50,
  max; and the share of rows touched at least once over all N batches, so rows never seen are
  told from rows rarely seen.
- Labels are never read for a decision; any labelling the stream needs is the config's.
- A new module `batch_rows.rs`, its counting a pure function over feature indices with a unit test
  (a hand-made batch: known distinct count and shares).

**Needs:** the typed-threat config's buckets present locally on the machine running it. If they
are not, a smaller halfk config's buckets show the method; the typed-threat number is the one that
decides.

**Reading it:** below about 25% a batch, option 3 is worth designing; above about 75%, it is
dropped, and the Python route (training-step-speed.md) becomes the only further optimizer gain.

## Part 2: an in-place AdamW (option 1)

**What:** `AdamW::step` rewritten with in-place ops `tch` 0.24 has (`g_mul_scalar_`, `lerp_`,
`addcmul_`, `addcdiv_`, `sqrt_`, `g_div_scalar_`, `g_add_scalar_`, `copy_`, `clamp_`), one scratch
tensor per parameter, made at the first step and reused. The scratch is never saved: `save`/`load`
and the `.opt` format are unchanged.

Per parameter, with `lr` the step's rate:

```
param *= 1 - lr * wd                 # decoupled weight decay, on the old weights as today
m.lerp_(grad, 1 - beta1)             # m = beta1 * m + (1 - beta1) * grad
scratch = grad * (1 - beta2)         # copy_, then mul in place
v *= beta2; v.addcmul_(scratch, grad)
scratch = sqrt(v) / sqrt(bc2) + eps  # copy_, sqrt_, div, add in place
scratch *= -bc1 / lr                 # folds the step size into the divisor
param.addcdiv_(m, scratch)           # param -= (lr / bc1) * m / (sqrt(v_hat) + eps)
clamp_ if bounded
```

The same update as today, up to float rounding: weight decay first equals today's `param - lr *
(update + wd * param)`. `lr` must be positive (a budget's rate always is); asserted, since the
divisor folds it in.

**Tests:**

- Every existing AdamW test unchanged and passing (closed form at t = 1, `tch`'s built-in AdamW,
  save and restore, warmup, rate change, the bound).
- New: today's `step` kept as a test-only reference (`step_reference`, under `#[cfg(test)]`); two
  optimizers on identical random parameters of several shapes, one bounded, fed identical random
  gradients for 20 steps; weights and moments equal within `rtol 1e-5, atol 1e-6` at every step.
- New: a save after in-place steps restores into an optimizer whose next step matches (the scratch
  plays no part in the state).

**Expected gain** (an estimate from pass counts, training-step-speed.md): AdamW from about 10.5 GB
to about 7 GB a step on the typed-threat transform; a few seconds a round on the champion's.

## Part 3: the step's time split

**What:** the trainer reports where a round's step time goes: forward (`training_loss`), backward,
optimizer, the rest (batch upload, stream). Timing a CUDA phase needs a synchronize before each
clock read, which stalls the pipeline, so only one step in 64 is timed (`OneArm::train_step`, a
step counter); the totals scale up by 64. One log line a round, beside the round's existing one:

```
training: round 12, step time: forward 18%, backward 31%, optimizer 44%, other 7% (sampled 1 in 64)
```

On the CPU the synchronize is a no-op and the line still appears, so the tests cover it.

**Then, on the training machine:** a scaled or short attempt of the typed-threat config before and
after part 2, the round time and the split compared; the result in this plan's run log. It decides
option 2 (no transposed copy) and, with part 1, option 3.

## Order and checks

1. Part 1, then its run here on what buckets exist.
2. Part 2 with its tests; `cargo test -p smithy` and clippy clean.
3. Part 3; the same checks.
4. Committed by the developer; the GPU measurement when the training machine is free.

## Run log

- 2026-12-01: part 1 written (`batch_rows.rs`, `--buckets DIR` added, `data/buckets/lc0` by
  default; it reports the mean, min, median and max share a batch, no p-percentiles beyond the
  median). Its tests pass (the developer, 2026-12-01).
- 2026-12-01: part 2 written: `step` in place, the old one kept as `step_reference` under
  `#[cfg(test)]`, the shared rate and bias corrections in `next_step`. One new test (20 random
  steps, three shapes, one bounded and clamped). The planned save-after-in-place-steps test is the
  existing `save_and_load_round_trips_optimizer_state`, which now runs the in-place step on both
  sides. Its tests pass (the developer, 2026-12-01), the equivalence over all 20 steps.
- 2026-12-01: part 3 written in training.rs: `StepSplit` in `OneArm`, every 64th run step timed
  with `tch::Cuda::synchronize` before each clock read, its line logged after the round's timing
  line; "other" is the round's training time less the three scaled phases. One unit test of the
  line. Tests and clippy clean, the whole crate, 2026-12-01 (the developer).
- **Next:** `batch-rows` on the typed-threat config, where Lc0's buckets are; then, on the
  training machine when free, a short attempt of the typed-threat config on the old and new
  builds, round time and split compared, here.
