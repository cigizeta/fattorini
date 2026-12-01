# Fused AdamW through Python: implementation plan

Design: fused-adamw-python.md, agreed by the developer 2026-12-01.

The order puts the risk first: step 1 proves, in a test, that the embedded interpreter finds the
venv's `torch` and sees a `tch` tensor's storage without a copy. If it fails, nothing else is
written and the design is revisited.

## Step 1: Python in smithy, and one tensor across

1. **Dependencies,** `crates/smithy/Cargo.toml`: `pyo3` with the `auto-initialize` feature (the
   interpreter starts on first use), at the version `pyo3-tch` 0.24.0 pins (read from its
   `Cargo.toml` when added, so one `pyo3` in the tree), and `pyo3-tch = "0.24"`, each with a comment
   saying why, as the file's others. At build time `pyo3` finds the interpreter through the active
   venv (`VIRTUAL_ENV`), which `bin/smithy` already requires: no `PYO3_PYTHON` needed unless the
   build shows otherwise.
2. **Finding Python at run time.** A Windows venv holds no Python DLL: it lives in the base install,
   which the venv's `pyvenv.cfg` names (`home = ...`). Both launchers, `bin/smithy` and
   `.cargo/config.toml`'s `runner` (for `cargo test`), add, beside torch's lib directory:
   - that `home` directory to `PATH` (the DLL),
   - `PYTHONHOME` set to it (the standard library),
   - `PYTHONPATH` set to the venv's `Lib/site-packages` (`torch`),
   each converted with `cygpath`, the `home` read with `sed` from `pyvenv.cfg`. The `runner` is one
   line of Bash already; if it grows unreadable, it moves to a script in `bin/` that both call.
3. **The module,** `crates/smithy/src/fused_adamw.rs`: the Python side as a short string in the
   Rust source (no `.py` file to ship or find), loaded once with `PyModule::from_code`. It defines
   one function, `step(params, grads, exp_avgs, exp_avg_sqs, steps, lr, beta1, beta2, wd, eps)`,
   calling `torch._fused_adamw_` with `max_exp_avg_sqs = []`, `amsgrad = False`,
   `maximize = False`. The module's doc comment says why Python at all (`tch` binds no fused
   optimizer, C++ refused), inline, no reference to `claude/`.
4. **The test,** first of the file: an embedded `import torch` reports version 2.11, and a `tch`
   tensor passed through `pyo3-tch` and written by Python (`t.add_(1)`) is changed on the Rust side:
   the same storage, no copy.
5. **Checks:** `cargo test -p smithy fused_adamw`, then the whole crate and clippy. `bin/smithy`
   starts (the `.exe` finds the DLL).

## Step 2: `AdamW::step` through it

1. **State,** in `AdamW`: the scratch map goes (the fused kernel needs none); new, made at the first
   step and kept: the Python lists of parameters, `m` and `v` (`Py<PyList>`, built in one fixed order
   of names, the map's order sorted), and one step tensor, `float32`, shape `[]`, on the parameters'
   device, passed once per parameter in `state_steps` (the kernel only reads it, so one tensor
   serves all). Nothing new is saved: `save` and `load` unchanged.
2. **`step`:** `next_step` as today (the rate, `t`); the step tensor filled with `t`; the gradients'
   list built afresh each step (a `grad()` handle is cheap, and rebuilding never holds a stale
   one); the GIL taken, the Python `step` called; then the clamp on the bounded parameters, as
   today. The assert on an undefined gradient kept. The lr > 0 assert goes with the folded divisor
   that needed it, unless the kernel misbehaves at 0 (a test says).
3. **Device check:** every parameter on one device, asserted at the first step (the kernel groups
   by device anyway, but a mixed network is a bug here).
4. **Doc comments** of `AdamW` and `step` brought up to date: fused, one pass, why Python.

## Step 3: tests

`adamw.rs`'s tests all run the new `step` on the CPU (fused AdamW runs there since PyTorch 2.4):

- `the_in_place_step_matches_the_reference_over_many_steps` renamed
  `the_fused_step_matches_the_reference_over_many_steps`, unchanged otherwise: 20 random steps,
  three shapes, one clamped, weights and both moments at every step, the same tolerances. If the
  last bit differs beyond them, the tolerance is widened and the reason written beside it.
- The closed form at `t == 1`, the cross-check against `tch`'s `nn::AdamW`, the save and load
  round trip (now: saved after fused steps, resumed, the next fused step equal), warmup, the rate
  change and the bound: unchanged, they now exercise the fused step.
- New: a checkpoint written by `step_reference`'s optimizer and loaded into a fused one gives the
  same next step as the reference: the format is truly unchanged across the switch.
- `cargo test -p smithy` and clippy clean (the developer).

## Step 4: on the GPU

1. A scaled attempt of the typed-threat config end to end on the training machine (the fused path
   on CUDA, export included).
2. The typed-threat attempt stopped, the training machine updated, resumed on the new build. Round
   time and the step split of two or three clean rounds (not the resumed one) against round 4's
   174.9 s and its optimizer 49%, in this plan's run log. Expected, unmeasured: about 115 s.
3. DEV.md's "Setting up a machine": the Python variables, and that smithy now embeds the venv's
   Python.

## Run log

- 2026-12-01: `pyo3-tch` 0.24.0 read: it depends on `pyo3` 0.24 with `extension-module` (for a
  Python extension, not an embedded interpreter) and on `tch`'s `python-extension` feature, its
  one conversion `Tensor::pyobject_wrap`. So no `pyo3-tch`: `tch` with `python-extension` and
  `pyo3` 0.24 with `auto-initialize`, the conversion ours (`fused_adamw::to_python`).
- 2026-12-01: step 1 written: the two dependencies, `fused_adamw.rs` (the Python module as a
  string, `to_python`, two tests), the Python variables in `bin/smithy` and the cargo runner.
  Not yet built or run.
- 2026-12-01: the build refused `pyo3` 0.24: the venv's Python is 3.14, its maximum 3.13. Moved to
  `pyo3` 0.27 (free to, without `pyo3-tch`), its names `Python::attach` and `PyOnceLock`.
- 2026-12-01: step 1's two tests pass (the developer).
- 2026-12-01: steps 2 and 3 written: `FusedStep` and `Hyperparameters` in fused_adamw.rs,
  `AdamW::step` through it (the scratch map gone, the lists made at the first step, the parameters
  in sorted name order, the clamp after); the equivalence test renamed for the fused step; new, a
  reference checkpoint resumed under the fused step. Not yet built or run.
- 2026-12-01: four `round.rs` tests panicked, "a fused step over no parameters": they build the
  optimizer before the network adds its variables, so it tracks none (the old loop did nothing).
  `step` now returns at once over no parameters, as before. Those tests never trained anything,
  before or after: noted, not changed. Then the whole crate's tests and clippy clean (the
  developer, 2026-12-01). **Next:** step 4, on the training machine.
- 2026-12-01, step 4, a scaled attempt (`-a2`) on CUDA: panicked at the first `backward`, an
  internal assert in libtorch's autograd engine (`device_ready_queues_` empty, `engine.cpp`).
  Hypothesis, unconfirmed: `python-extension` links `torch_python`, whose engine replaces libtorch's
  and is not set up for CUDA until Python imports `torch`; the CPU tests need no device queues.
  Fix tried: `fused_adamw::initialize` (Python up, `import torch`, `torch.cuda.init()`) from
  `AdamW::new`, before any backward. If it fails, the fallback is to drop `python-extension` and
  hand tensors to Python another way (DLPack or `__cuda_array_interface__`).
- 2026-12-01: with `torch.cuda.init()` in the module, every adamw test passed but the test process
  died on exit (code 127), in parallel runs; one at a time it exited cleanly. CUDA now initialized
  only for a network on CUDA (`initialize(device)`), so the CPU tests leave it alone.
- 2026-12-01: the whole crate's tests then died mid-run, no message, in parallel. The embedded
  interpreter dropped (the design's "Revised: TorchScript"). A probe on the training machine
  (`data/fused_adamw_probe.py`, gitignored) scripted the module, ran it on CUDA (1.0 to 0.9990) and
  saved it.
- 2026-12-01: **the revision written:** `src/fused_adamw.py` (the module, compiled by `build.rs`
  with the venv's Python into `OUT_DIR`), `fused_adamw.rs` (embedded with `include_bytes!`, loaded
  by `CModule::load_data`, called with `IValue` lists under `no_grad`; one test, a step's closed
  form read back through the Rust tensors). `pyo3`, `python-extension`, `initialize` and the
  launchers' Python variables removed; `bin/smithy` and the runner as before. `AdamW::step` and its
  tests unchanged. Not yet built or run.
- 2026-12-01: the revision's test, the whole crate's tests (in parallel) and clippy pass (the
  developer). **Next:** the scaled attempt on CUDA, then the typed-threat attempt resumed.
- 2026-12-01: the scaled attempt (`-a2`, resumed) trains on CUDA through the fused step (the
  developer). Seen on its page: elapsed and ETA look wrong for a scaled attempt, not yet looked
  into. **Next:** the typed-threat attempt 1 resumed, two clean rounds.
- **2026-12-01, the training machine, typed-threat attempt 1 resumed on the fused step** (from
  `history.tsv`): round 10 mixed (resumed mid-round, 133.3 s training); **round 11, the first clean:
  training 110.9 s, test 4.3 s, between 1.8 s, 117.1 s a round** against rounds 4 to 9 on the
  in-place step, training 169.0 to 169.5 s, about 175 s a round: training a third faster, as
  estimated (about 115 s). A full attempt of 592 rounds about 19 h, against about 29 h. The loss
  goes on as before (0.621119 at round 11). Its step split not yet read; round 12 to confirm.
- **Round 12 confirms:** training 110.9 s, test 3.8 s, between 1.2 s, 115.9 s a round; test loss
  0.620732. Two clean rounds within 0.04 s of training time.
- **The step split, rounds 11 and 12:** forward 21%, backward 49%, optimizer 22% and 21%, other 8%
  (64 steps sampled each). In seconds of the 110.9 s, against round 4's split of 169.3 s: optimizer
  about 23 s (was about 83 s), forward about 23 s (about 24 s), backward about 54 s (about 54 s),
  other about 9 s (about 8 s). The fused step removed about 60 s of optimizer and touched nothing
  else, as designed. Backward, mostly `embedding_bag`'s scatter-add over about 177 lookups a
  position, is now half the step: the next lever, if any, is fewer lookups (a feature design
  question, full-threats.md), not the optimizer.
