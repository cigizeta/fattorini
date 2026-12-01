# Fused AdamW through Python

**Status:** agreed by the developer 2026-12-01; its plan is fused-adamw-python-implementation.md.
**Revised the same day (below, "Revised: TorchScript"), agreed by the developer:** the embedded
interpreter is dropped; the sections after it record the first design.

## Revised: TorchScript, no Python at run time (2026-12-01)

**Why the embedded interpreter failed.** Built and tried (the plan's run log): the CPU tests passed
one at a time, but a scaled attempt on CUDA panicked at its first `backward` inside libtorch's
autograd engine, and the whole crate's tests, run in parallel, died without a message once every
optimizer started Python. Most likely cause, not proven: importing `torch` sets up `torch_python`,
whose autograd engine then serves every `backward` in the process, Rust's included, and assumes a
Python program around it. Any route that imports `torch` in smithy shares the problem.

**The design.** `crates/smithy/src/fused_adamw.py` holds a TorchScript module whose `forward` calls
`torch._fused_adamw_`. `build.rs` runs it with the venv's Python (already required to build), which
writes the compiled module to `OUT_DIR`; `fused_adamw.rs` embeds it (`include_bytes!`), loads it
once with `tch::CModule::load_data`, and calls it each step with the tensor lists (`IValue`), under
`no_grad`. Plain libtorch, no interpreter. Checked on the training machine before agreeing: the
scripted module runs the kernel on CUDA, 1.0 to 0.9990 as expected, and saves.

**Unchanged from the first design:** the arithmetic and the checkpoint format, `t` in Rust in one
shared step tensor, the clamp after, the CPU tests against `step_reference`.

**Removed:** `pyo3`, `tch`'s `python-extension`, the Python variables in `bin/smithy` and the
cargo runner. **Cost:** a module compiled by the venv's torch, rebuilt when torch is reinstalled;
TorchScript is in maintenance mode upstream, working in 2.11.

## The first design (superseded by the revision above)

## Why

On the new build (training-step-speed-implementation.md, its run log), a round of
`lc0-halfk-full-threats-screlu-hidden-512-8-budget` takes 174.9 s, and the optimizer is 49% of the
step: about 83 s a round. The in-place AdamW (`adamw.rs`, `step`) still makes about a dozen passes
over each parameter; libtorch's fused AdamW makes one. `tch` binds no fused optimizer in any version
(training-step-speed.md, "Fused AdamW: out of reach for now"), and C++ is ruled out. The developer
chose Python first (2026-12-01), ahead of judging the typed threats' loss.

**Checked on the training machine, 2026-12-01:** the `.fattorini` venv's `torch` is 2.11.0+cu130,
CUDA available, `torch._fused_adamw_` present, and `torch.optim.AdamW(fused=True)` steps on CUDA.

**Expected gain (an estimate from traffic, not measured):** one pass reads and writes weights,
gradient and both moments, about 1.7 GB a step on the typed-threat transform against about 7 GB
today, so the optimizer from about 83 s to about 20 to 25 s, a round about 115 s.

## The design: only the step in Python, embedded in smithy

Everything else stays in Rust: the network, the data, forward and backward, the budget's rate, the
bounds, the checkpoints. `AdamW::step` hands its tensors to one Python call and returns.

1. **The call.** `torch._fused_adamw_(params, grads, exp_avgs, exp_avg_sqs, max_exp_avg_sqs,
   state_steps, lr=, beta1=, beta2=, weight_decay=, eps=, amsgrad=False, maximize=False,
   grad_scale=None, found_inf=None)`, all parameters in one call (a multi-tensor kernel). Its
   signature in 2.11, read from the venv 2026-12-01: `aten::_fused_adamw_(Tensor(a!)[] self,
   Tensor(b!)[] grads, Tensor(c!)[] exp_avgs, Tensor(d!)[] exp_avg_sqs, Tensor(e!)[]
   max_exp_avg_sqs, Tensor[] state_steps, *, float lr, float beta1, float beta2, float
   weight_decay, float eps, bool amsgrad, bool maximize, Tensor? grad_scale=None, Tensor?
   found_inf=None) -> ()`. As planned: in place, the rate a plain float, `max_exp_avg_sqs` an empty
   list (no amsgrad), the step tensors read only (`Tensor[]`, not written: the kernel does not
   advance them, so setting them to `t` is ours to do).
2. **The same arithmetic, so the same state.** PyTorch's fused AdamW is the update `step` already
   computes: weight decay `param * (1 - lr * wd)` first, `m` and `v` as today, step size
   `lr / bias_correction1`, divisor `sqrt(v) / sqrt(bias_correction2) + eps`. So `m` and `v` are the
   same tensors with the same meaning: **the checkpoint format is unchanged**, and an attempt
   resumes across the switch in either direction.
3. **The step count.** The kernel reads one step tensor a parameter (float, on the device) for the
   bias corrections. `t` stays in Rust, the one persisted count; before each call every step tensor
   is set to `t`. Never saved.
4. **The rate.** Passed as a Python float each step, from `next_step` (the budget), as today.
5. **The bounds.** Unchanged: the clamp in Rust after the call, on the bounded parameters only.
6. **Tensors without copies.** `pyo3` embeds the interpreter; `pyo3-tch` turns a `tch::Tensor` into
   a `torch.Tensor` on the same storage. This works because smithy already runs on the venv's
   libtorch (`bin/smithy` puts its `torch/lib` on PATH), so Rust and Python share one libtorch in
   the process. The tensor lists are built once, at the first step, and kept as Python objects;
   each step passes them again with the new rate.
7. **The GIL.** Taken once a step, around the one call: microseconds, against a step of about 40 ms.

## What stays, what goes

- **`step_reference`** stays, under `#[cfg(test)]`, the reference both steps are tested against.
- **The in-place `step`**: replaced by the fused call, one path, no switch (a config key for a
  choice nobody would make is clutter). Kept only if the plan finds a case without Python.
- **Tests on a machine without a GPU:** fused AdamW also runs on the CPU since PyTorch 2.4, so the
  equivalence test (20 random steps, three shapes, one bounded) runs as it does today, the fused
  step against `step_reference`.

## Costs and risks

- **Two new dependencies,** `pyo3` and `pyo3-tch`. `pyo3-tch` releases follow `tch`'s; its version
  for `tch` 0.24 to be checked before the plan. If none exists, the conversion is a few lines of
  our own (`THPVariable_Wrap` through `torch`'s C API is what `pyo3-tch` does): to weigh then.
- **Smithy links Python.** The `.exe` needs the venv's Python DLL at start, and the build needs
  `PYO3_PYTHON` pointing at the venv's interpreter. `bin/smithy` already requires the venv, so it
  sets both; `cargo test -p smithy` needs the venv active too, as it already does for libtorch.
  The engine (`fattorini`) and the arena are untouched.
- **Versions to keep matched:** `tch` 0.24, the venv's `torch` 2.11, `pyo3-tch`. An upgrade of one
  is an upgrade of all three, checked by the equivalence test.
- **Nondeterminism:** the fused kernel may round differently from the in-place step in the last bit.
  The test's tolerance as today's.

## Alternatives set aside

- **The trainer rewritten in Python:** far too large for an optimizer that is half the step.
- **Sparse (lazy) Adam:** rows touched a batch are about a third (training-step-speed-implementation.md),
  in the grey zone, and it changes the optimizer's behaviour. Not before the fused step is measured.
- **A C++ shim:** ruled out by the developer.

## Checks

1. `cargo test -p smithy` and clippy clean, the fused step equal to `step_reference`.
2. A scaled attempt end to end, then a resume from a checkpoint written by the old build.
3. On the training machine: rounds of the typed-threat attempt, round time and the step split
   against round 4's 174.9 s (optimizer 49%), in this document's run log.

## Open, before the plan

- **`pyo3-tch`'s version for `tch` 0.24: found 2026-12-01.** `pyo3-tch` 0.24.0 is published,
  versioned with `tch`; `tch` 0.24.0 requires libtorch 2.11.0, the venv's `torch` (2.11.0+cu130),
  so all three match. Its docs.rs build failed (most likely libtorch missing on docs.rs, as for
  crates needing it), so its `Cargo.toml` (the `pyo3` version it pins) is read when the plan adds it.
- Whether the step tensors must be on the parameters' device (the signature does not say; PyTorch's
  own `AdamW(fused=True)` keeps them there, so the plan does too unless a test shows otherwise).
- How the embedded interpreter finds the venv's packages (`PYTHONHOME`, `sys.path`) under Git Bash.
