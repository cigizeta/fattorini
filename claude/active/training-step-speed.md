# Training step speed on wide transforms: design notes

Status: proposed (2026-11-30), not designed in full, nothing applied. Raised by full-threats.md's
attempt.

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

## Before choosing

Measure on the training machine: a profile of one step of the typed-threat network, or 100 steps
timed with and without option 1, so the split between optimizer, transpose and gradient is known.
The existing AdamW tests (closed form at t = 1, against tch's, save and restore, the bound) must
pass unchanged under option 1, plus a test that the in-place step equals the current one on random
tensors within float tolerance.

## Not now

The running attempt is not touched for this: the trainer picks up code only at a restart. Its
loss decides first whether typed threats stay (full-threats.md, round 40 to 80).
