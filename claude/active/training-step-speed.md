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
- **Python, a future possibility, not taken now** (the developer, 2026-12-01): smithy already runs
  on the `.fattorini` venv's libtorch (`bin/smithy` puts its `torch/lib` on PATH), so an embedded
  interpreter (`pyo3`, with `pyo3-tch` for tensors) could run `torch._fused_adamw_` on the same
  tensors, without copies, the rest of the trainer staying in Rust and the checkpoint format
  unchanged. Its costs: a new dependency, versions to match (`pyo3-tch`, `tch`, the venv's
  `torch`), the venv needed by the tests too. Rewriting the trainer in Python was set aside as far
  too large for the gain. To weigh only if, after option 1, the GPU timing still shows the optimizer
  a large share and sparse Adam is ruled out.

## Before choosing

Measure on the training machine: a profile of one step of the typed-threat network, or 100 steps
timed with and without option 1, so the split between optimizer, transpose and gradient is known.
The existing AdamW tests (closed form at t = 1, against tch's, save and restore, the bound) must
pass unchanged under option 1, plus a test that the in-place step equals the current one on random
tensors within float tolerance.

## Not now

The running attempt is not touched for this: the trainer picks up code only at a restart. Its
loss decides first whether typed threats stay (full-threats.md, round 40 to 80).
