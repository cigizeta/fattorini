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

## Part 4: the transform as a table (option 2)

Design: training-step-speed.md, "Option 2's design", accepted 2026-12-01 (the developer: older
binaries unable to read new checkpoints is accepted; the name `transform.table` kept).

1. **nnue_network.rs.** `NetworkPsq::transform` becomes `table: Tensor` (`vs / "transform"`,
   `"table"`, `[rows, embedding]`, `Init::Uniform` at `+/- sqrt(6 / rows)`) and `bias: Tensor`
   (`"bias"`, `[embedding]`, `+/- 1 / sqrt(rows)`), as `nn::linear` drew them. `TRANSFORM_BOUNDS`
   names `transform.table`. `sparse_transform` hands the table to `embedding_bag` as it is.
   `start_factorised` zeroes rows (`narrow(0, ..)`). `dense_pawns` multiplies by the table.
2. **The upgrade, one function** (`nnue_network::upgrade_transform`, over a loaded file's named
   tensors): `transform.weight` to `transform.table`, transposed and made contiguous; for an
   optimizer file, `m.transform.weight` and `v.transform.weight` likewise. Both names present: an
   error. Unit tests: an old store upgraded equals the transposed weight; a new one passes
   untouched; both names refused.
3. **Every load through it.** A helper `load_store(vs, path)` (`Tensor::load_multi`, the upgrade,
   then each of `vs`'s variables copied from its name, a missing or misshapen one an error, as
   `VarStore::load` does) replaces `vs.load` in training.rs (resume), candidates.rs (export) and
   smithy.rs (`seed`). `AdamW::load` upgrades its file the same way.
4. **export.rs.** Each reader of `transform.weight` reads `transform.table`, its shape check now
   `[rows, embedding]`, without the transpose; the halfk merging narrows rows (`narrow(0, ..)`).
   The transpose tests replaced: the table exported row for row, and an old-layout store (written
   with `transform.weight`) exports the same `.nnue` bytes as its upgraded twin.
5. **Tests** reading `transform.weight` (nnue_network.rs's gradient and bound tests) read
   `transform.table`, transposed where they compare with a dense matmul.
6. **Checks:** `cargo test -p smithy`, clippy; then, on the training machine, the step split before
   and after (part 3's line).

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
- 2026-12-01: this machine has no Lc0 buckets (`data/buckets/lc0 holds no buckets`) and the
  training machine is not available, so `batch-rows --test-set` added: Lc0's frozen test set on
  the remote, read only, batches drawn at random under a fixed seed (the set is stored game by
  game, whose neighbouring positions would understate the count). A proxy for the buckets' batches,
  the same corpus. Tests and clippy clean (the developer, 2026-12-01).
- **2026-12-01, `batch-rows --test-set`, `lc0-halfk-full-threats-screlu-hidden-512-8-budget`**
  (4,194,304 test positions, 64 batches of 8192):
  - transform rows 117,212; lookups 1,453,502 a batch (about 177 a position, both perspectives);
  - rows touched a batch: mean 33.6%, min 33.1%, median 33.6%, max 34.0%;
  - rows touched by any of the 64 batches: 85,722 (73.1%).

  **Reading (estimates, not measured):**
  - Option 3 falls in the grey zone (25% to 75%). A lazy update over a third of the rows saves at
    most about two thirds of the optimizer's traffic, less after the cost of gathering and
    scattering by index. It would also change the optimizer: a quarter of the rows go 64 batches
    untouched, skipping weight decay and moment decay meanwhile. Not designed until the GPU split
    says the optimizer is still a large share after option 1.
  - The lookups were missing from the earlier traffic estimate. Each reads one 512-float row
    forward and scatter-adds one backward: about 3 GB each way a step, about 12 transforms' worth.
    So about 19 GB a step, not 13, a large share in `embedding_bag`, which no optimizer change
    touches. It scales with the features a position has, the price of typed threats. If the split
    shows forward and backward dominating, the lever is fewer lookups a position, a feature design
    question (full-threats.md), measured against defence's count with the same command.
- 2026-12-01: part 4 written: `transform.table` and `transform.bias` in nnue_network.rs,
  `upgrade_transform` and `load_store` there, the three loads and `AdamW::load` through them;
  export.rs's seven readers one helper, `transform_from`, no transpose. New tests: the upgrade (a
  transposed table, the moments by prefix, both names refused), an old checkpoint loaded equal to
  its twin, an old-layout checkpoint exporting the same `.nnue` bytes. The scrambled-transform
  check now reads the table transposed. All 504 tests pass, clippy clean after one fix
  (the developer, 2026-12-01).
- **2026-12-01, the training machine, `lc0-halfk-full-threats-screlu-hidden-512-8-budget` attempt 1,
  resumed on the new build (parts 1 to 4) in round 3:**
  - old build, rounds 1 and 2: 231.8 s and 230.5 s a round (training 226.6 s and 225.2 s, test about 5.2 s);
  - round 3, mixed: resumed 2,702 steps into it, so its 211.9 s and its split (other 75%, 21 steps
    sampled) mix the two builds and the resume; not a reading;
  - **round 4, the first clean one: 174.9 s a round (training 169.3 s, test 5.6 s), about 24% faster;
    step time forward 14%, backward 32%, optimizer 49%, other 5%** (64 steps sampled).

  **Reading:** near the estimate of about 160 s. The optimizer is still half of the step, about
  83 s a round, so the fused optimizer ("To design", Python) is the next lever; forward and backward
  together about 78 s. One round only: to confirm on rounds 5 and 6. The acceptable round time is
  still the developer's to set (Claude proposed about 120 s).
