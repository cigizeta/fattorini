# Training step speed on wide transforms: design notes

Status: proposed (2026-11-30), not designed in full, nothing applied. Raised by full-threats.md's
attempt. Plan for the measurements and option 1: training-step-speed-implementation.md
(2026-12-01).

## The observation

`lc0-halfk-full-threats-screlu-hidden-512-8-budget` attempt 1, round 1: 226.6 s of training,
against 68 s for the defence attempt and 56 s for the champion's, at the same batch (8192) and
steps a round (4096). About 38 hours for the 592-round budget instead of 11. Its round 1 test loss
was fine (0.629430, the best of the four), so the cost is speed alone.

## Why, read from the code (not measured)

The work that grew is per step and proportional to the whole transform, not to the active rows (a
position has about 50 of 117,212 training rows active):

- **AdamW** (`adamw.rs`, `step`): each parameter updated in full through about 15 separate tensor
  operations (new `m`, new `v`, `m_hat`, `v_hat`, the square root, the division, weight decay, the
  new weights, two `copy_` back, the clamp), most allocating a temporary of the parameter's size.
  The transform is 512 x 117,212, about 60M floats (240 MB), against about 7.4M for defence.
- **The forward pass** (`nnue_network.rs`, `sparse_transform`): `ws.tr().contiguous()` copies the
  whole transform each step for `embedding_bag`.
- **The backward pass:** `embedding_bag`'s gradient is dense, 240 MB written each step.

## Options, safest first

1. **An in-place AdamW:** the same update with `mul_`, `add_`, `addcmul_`, `addcdiv_` (or
   libtorch's fused AdamW if `tch` exposes it), no temporaries, a few passes. Same arithmetic, so
   the weights equal today's up to float rounding; checkpoints and optimizer state files unchanged.
   Helps every network, mostly the wide ones. The expected first step.
2. **The transform stored as `[rows, embedding]`,** so no transposed copy a step. Same results, but
   a new checkpoint layout: a conversion or a per-kind rule.
3. **Sparse or lazy Adam,** only the rows a batch touches. The largest gain, but a different
   optimizer (untouched rows skip weight decay and moment decay): it would have to prove itself on
   loss and in duels.

## Fused AdamW: out of reach for now (2026-12-01)

A fused AdamW does the update in one pass over the weights, gradient and moments (about 1.7 GB a
step on the typed-threat transform), against about 7 GB for option 1's in-place passes: by an
estimate from pass counts, not measured, 25 to 50 s of a 227 s round.

- **`tch` cannot give it, in any version.** Its generator (`gen/gen.ml`, read on `main` against
  PyTorch 2.15) skips every op whose name starts with `_foreach`, `_amp_foreach`, `_fused_adam`,
  `_fused_adagrad` or `_fused_sgd`, so `_fused_adamw_` and the `_foreach_*` kernels are never
  bound; checked in our 0.24 too. Upgrading `tch` (TODO.md, "To design") is wanted for its own
  sake, not for this.
- **No C++** (the developer, 2026-12-01): a shim calling libtorch's `_fused_adamw_` is rejected.
- **Python, decided later the same day, not immediately** (the developer, 2026-12-01: "we will
  move to Python"; TODO.md, "To design"): the optimization goes on in `tch` first. The first note: smithy already runs
  on the `.fattorini` venv's libtorch (`bin/smithy` puts its `torch/lib` on PATH), so an embedded
  interpreter (`pyo3`, with `pyo3-tch` for tensors) could run `torch._fused_adamw_` on the same
  tensors, without copies, the rest of the trainer staying in Rust and the checkpoint format
  unchanged. Its costs: a new dependency, versions to match (`pyo3-tch`, `tch`, the venv's
  `torch`), the venv needed by the tests too. Rewriting the trainer in Python was set aside as far
  too large for the gain. To weigh only if, after option 1, the GPU timing still shows the optimizer
  a large share and sparse Adam is ruled out.

## Decided (the developer, 2026-12-01)

- **Option 1, the in-place AdamW:** written (training-step-speed-implementation.md).
- **Option 2, the transform stored as `[rows, embedding]`:** adopted, the next step. Bullet's layout
  (below). Its design: "Option 2's design", proposed, to discuss before its plan.
- **Option 3, sparse or lazy Adam: dropped.** A batch touches about a third of the rows
  (`batch-rows`, training-step-speed-implementation.md's run log), and Bullet, a mature trainer for
  engines with large inputs, updates densely every step.

## Option 2's design (proposed 2026-12-01)

**Today.** `NetworkPsq::transform` is an `nn::Linear`: `transform.weight`, `[embedding, rows]`, and
`transform.bias`, `[embedding]`. `sparse_transform` copies the weight transposed every step
(`ws.tr().contiguous()`) for `embedding_bag`, which wants `[rows, embedding]`; the backward
transposes the gradient back. Each is a full pass over the transform's 240 MB on typed threats,
read and written.

**Proposed.** The transform becomes a plain table, `[rows, embedding]`, each row one feature's
vector, contiguous: what `embedding_bag` reads and what the engine stores (`row * embedding +
column`). No copy forward, and `embedding_bag`'s dense gradient lands in the table's own gradient
with no transpose back.

1. **A new name, `transform.table`.** The bias keeps `transform.bias`. A new name, not the old one
   with a new shape: a shape check alone cannot tell the layouts apart when rows equal embedding,
   and a misread transform is a well-formed file of scrambled weights (export.rs's own warning).
2. **Its starting weights unchanged in distribution.** `nn::linear` draws the weight by Kaiming
   uniform over its fan-in, the rows: `U(-sqrt(6 / rows), sqrt(6 / rows))`, and the bias
   `U(-1 / sqrt(rows), 1 / sqrt(rows))` (`tch` 0.24, `nn/init.rs`, `nn/linear.rs`). The table is
   drawn with those bounds explicitly, since Kaiming on `[rows, embedding]` would take the
   embedding as its fan-in. `start_factorised`'s zeroing moves from columns (`narrow(1, ..)`) to
   rows (`narrow(0, ..)`).
3. **Old checkpoints read, never rewritten.** Every `.vs` and `.opt` written before holds
   `transform.weight` (and `m.transform.weight`, `v.transform.weight`). One function upgrades a
   loaded file's tensors: `transform.weight` becomes `transform.table`, transposed, the moments the
   same. Every load goes through it: a training resumed (training.rs), a candidate exported
   (candidates.rs), a teacher's weights seeded (smithy.rs), and `AdamW::load`. A file with both
   names, or neither, is refused. A resumed attempt reads its old files and writes new ones at its
   next backup, so the running typed-threat attempt can restart on the new build.
4. **The export reads the table as the engine lays it out.** Its seven readers of
   `transform.weight` and the halfk factor merging (`narrow(1, ..)` on the weight) read
   `transform.table` instead, without the transpose they do today. The `.nnue` files do not
   change, so the engine and the arena are untouched. export.rs's transpose tests become tests of
   the upgrade: an old-layout store exports the same `.nnue` bytes as its upgraded twin.
5. **The tests' dense reference** (`dense_pawns`, `apply(&network.transform)`) becomes a matmul
   with the table, `dense.matmul(table) + bias`.
6. **Not for other kinds.** The transformer network has no such transform and is untouched.

**What it costs:** a binary older than this change cannot read a checkpoint written by it. Only
smithy reads checkpoints, so every smithy that trains or exports moves to the new build together.

**Expected gain** (an estimate): about 2 GB a step on typed threats, of about 19, so about a tenth
of a round; little on the champion's smaller transform.

## Bullet, for comparison (read 2026-12-01)

Bullet (https://github.com/jw1912/bullet, `main`), the Rust NNUE trainer many engines use, read
for inspiration. Read from source unless marked inferred.

- **No libtorch.** Its own tensor IR with autograd (`crates/compiler`); kernels generated as CUDA
  or HIP C source and compiled at run time (NVRTC, HIPRTC, inferred from the link flags), cuBLAS or
  rocBLAS for the dense layers (`crates/gpu/build.rs`). No CPU training backend.
- **The transform.** Active features an `i32` index list a position, padded with `-1` to
  `max_active`, expanded on the CPU by loader threads (`crates/bullet_lib/src/value.rs`). Weights
  `hidden x inputs`, column-major, so a feature's hidden vector is contiguous (inferred from the
  strides and `docs/4-saved-networks.md`): the forward gathers with no transposed copy, our option
  2. The backward writes a dense gradient of the whole matrix by scatter-add
  (`SparseMatmulBwd`, `crates/compiler/src/tensor/operation/linear/sparse.rs`), as our
  `embedding_bag` does. The GPU kernels themselves were not read.
- **The optimizer** (`crates/trainer/src/optimiser/adam.rs`): one generated kernel a tensor, one
  pass over weight, gradient and both moments, the clip inside:

  ```
  weight = weight * (1 - decay * rate)
  momentum = beta1 * momentum + (1 - beta1) * grad
  velocity = beta2 * velocity + (1 - beta2) * grad * grad
  weight = clamp(weight - rate * momentum / (sqrt(velocity) + 1e-8), min, max)
  ```

  No bias correction. Dense: every row decayed and updated every step, nothing lazy. Defaults decay
  0.01, betas 0.9 and 0.999 (ours), clip +/-1.98. Also RAdam and Ranger (RAdam with a lookahead
  every 6 steps).
- **The data pipeline** (`crates/trainer/src/run.rs`, `dataloader.rs`): loader threads into a
  bounded channel, reused pinned host buffers, double buffering on the device with separate copy
  and compute streams, so the upload overlaps compute. Batch 16,384 in the example, a "superbatch"
  of 6,104 batches the unit of checkpoints and schedules.
- **Large inputs:** nothing threat-specific; more inputs are more columns and a wider `max_active`.
  Factoriser features double `max_active` and are merged into the real rows at save, as ours are.
  No throughput figures published.

What it tells us: the fused optimizer is Bullet's one real advantage over our step, obtained by
compiling its own CUDA, which is no route for us; option 2 is its layout; sparse Adam is not used
even there; its pinned, double-buffered upload is to compare with ours if the step split's "other"
share is large. Nothing in it makes the lookups cheaper: about 3 GB each way a step on typed threats
is a feature-design question.

## Before choosing

Measure on the training machine: a profile of one step of the typed-threat network, or 100 steps
timed with and without option 1, so the split between optimizer, transpose and gradient is known.
The existing AdamW tests (closed form at t = 1, against tch's, save and restore, the bound) must
pass unchanged under option 1, plus a test that the in-place step equals the current one on random
tensors within float tolerance.

## Not now

The running attempt is not touched for this: the trainer picks up code only at a restart. Its
loss decides first whether typed threats stay (full-threats.md, round 40 to 80).
