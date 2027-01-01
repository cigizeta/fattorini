# libtorch 2.16 without Python

**Status: agreed 2027-01-01. Step 0 done; step 1's two bridges gave equal bits over 20 steps, and
TorchScript is removed; step 2 done and checked on the GPU; step 3, the logo, written; then step 4,
`.fattorini` deleted on each machine.** The "before", a full
attempt of `lc0-halfk-v1` on PyTorch 2.11 with the C++ call (2027-01-01), 4,096 steps a round:

| Round | Training | Test  | Forward | Backward | Optimizer | Other | Test loss |
|-------|----------|-------|---------|----------|-----------|-------|-----------|
| 1     | 82.5 s   | 2.7 s | 23%     | 57%      | 20%       | 0%    | 0.631452  |
| 2     | 81.7 s   | 2.6 s | 23%     | 55%      | 20%       | 2%    | 0.627005  |
| 3     | 81.5 s   | 2.7 s | 23%     | 55%      | 20%       | 1%    | 0.625250  |

The "after", a new full attempt on libtorch 2.16 and `tch` 0.28 the same day: the same speed.

| Round | Training | Test  | Forward | Backward | Optimizer | Other | Test loss |
|-------|----------|-------|---------|----------|-----------|-------|-----------|
| 1     | 82.3 s   | 2.7 s | 23%     | 54%      | 20%       | 3%    | 0.630991  |
| 2     | 81.5 s   | 2.7 s | 23%     | 54%      | 20%       | 2%    | 0.626597  |
| 3     | 81.5 s   | 2.7 s | 23%     | 55%      | 20%       | 1%    | 0.625051  |

The first attempt, stopped in round 4 on 2.11, resumed on 2.16 with its weights and optimizer state: test
loss 0.624140 after round 4, 0.623614 after round 5. cuSPARSELt was never asked for.

This plan replaces torch-2.15.md, which stopped at PyTorch 2.15 to keep TorchScript.

## Why

- **The developer wants no Python run by this project** (2027-01-01). `.fattorini` was an easy way to
  install PyTorch, nothing more. The book's Python snippets are didactic, never run, and stay.
- **We need PyTorch's C++ library alone.** PyTorch publishes it by itself, as a zip: libtorch.
- **TorchScript is on its way out:** PyTorch 2.16 removed the `torch.jit.script` that `build.rs`
  compiles the fused AdamW with. Its C++ operation, `at::_fused_adamw_`, stays.
- **No old version to be stuck with:** `tch` 0.28, the newest, wants libtorch 2.16.0 exactly.

Python is run in three places today: uv's environment holding PyTorch, which `torch-sys`'s build
script questions; `fused_adamw.py`, run by `build.rs`; and `bin/logo.sh`, which packs the icon.

## Decided

- **The fused AdamW through a C++ function** (the developer, 2027-01-01),
  `crates/smithy/src/fused_adamw.cpp`: one function of about 30 lines, no state. Rust keeps the
  tensors, the step count, the rate, the bounds and the checkpoints, unchanged. Every exception is
  caught in C++ and returned as text, on which Rust panics, since one must never cross into Rust.
  Built by `build.rs` with the `cc` crate, as `torch-sys` builds its own C++, in the C++ version
  libtorch asks for.
- **Meant to last:** `tch`'s generator skips every `_fused_*` operation on purpose, so nothing says it
  will ever bind this one. If it does, the file can go, and its header says so.

## Plan

0. **The check: done 2027-01-01.** The Windows zip of libtorch 2.16.0 with CUDA 13.2 (1.00 GB) holds
   PyTorch's DLLs (`c10`, `torch_cpu`, `torch_cuda`) and none of CUDA's, so the script of step 2 also
   fetches NVIDIA's archives ("CUDA's DLLs", below).
1. **The C++ bridge, on PyTorch 2.11.** For one commit both bridges exist, and a test steps the same
   weights and gradients through both, expecting equal bits on the CPU. Then `fused_adamw.py`, the
   TorchScript module and its part of `build.rs` go. The tests against the plain formula and against
   `tch`'s own AdamW stay. A short training run on the GPU is the "before" of step 2.
2. **libtorch 2.16.0 and `tch` 0.28:**
   - `bin/libtorch.sh cu132` or `cpu`: downloads the zip, tests it, unpacks it into
     `data/libtorch/`; for `cu132`, NVIDIA's archives too, each checked against its SHA-256, their
     DLLs alone copied beside torch's, in `lib/`, so one folder on `PATH` serves. The versions are in
     one list in the script; rerun, it skips what is there. The zips are deleted at the end.
   - `.cargo/config.toml`: `LIBTORCH`, relative to the repository, in place of
     `LIBTORCH_USE_PYTORCH`; the runner's `PATH` looks in `data/libtorch/`, with no search for a venv.
   - `bin/smithy` and `build.rs`: the same folder; no activation.
   - `tch = "0.28"`. DEV.md's "Setting up a machine" rewritten, and what it says of the venv removed.
   - Tests and clippy; then the short training run again: the first line `device = Cuda(0)`, the
     losses in the same range, `train_duration_secs` (`history.tsv`) no longer beyond the noise. If it
     is slower, `TORCH_CUBLAS_WORKSPACE_CACHE=1` first: since 2.15 cuBLAS allocates its workspace at
     every operation.
   - An existing run's weights and optimizer state loaded once under 2.16.
   - **Found 2027-01-01:** torch-sys 0.28 does not compile with MSVC in C++20, since it names a type
     `module` (tch-rs issue 1082, its fix in PR 1083, open). `_CL_ = "-experimental:module-"` in
     `.cargo/config.toml` turns modules off, and it compiles. To be removed with the first `tch` that
     carries the fix.
3. **The logo without Python:** `bin/logo.sh` writes the `.ico` itself, a header of 6 bytes, 16 bytes
   an image, then the PNG files as they are. Checked against today's icon, by eye and in
   `fattorini.exe`.
4. **`.fattorini` deleted** on every machine, with uv where nothing else uses it. The name leaves
   `.gitignore` and the docs. TODO.md; this document to `done/`.

Steps 1, 2 and 3 are commits of their own, each undone alone.

## CUDA's DLLs

The versions PyTorch 2.16.0+cu132's own package asks for on Windows: CUDA 13.2.2 and cuDNN 9.28.1.4.
NVIDIA publishes each library as a zip, listed with its SHA-256 in
`developer.download.nvidia.com/compute/cuda/redist/redistrib_13.2.2.json` and
`.../compute/cudnn/redist/redistrib_9.28.1.json` (read 2027-01-01, `windows-x86_64` entries):

| Archive | Version | MB | SHA-256 |
|---|---|---|---|
| cuda_cudart | 13.2.86 | 3 | `024e0c1055343d9d2a7d35c90fb7695db14cc2f05bb962198eb18b92c73b32be` |
| libcublas | 13.4.1.3 | 388 | `bc6f590490134f4dbe29672b72e536c44362cc5f738a0f7e48c8c3c141e9b24a` |
| libcufft | 12.2.0.57 | 216 | `ac7fbc47e3ed0954a50c3bb732ccfc60a7c60ae4b8ceb78debda57aa45e4533c` |
| libcurand | 10.4.2.66 | 55 | `9d05f9e79c1f124c9fd9e6d7692b59c27ee80a733f74e48bbc7b27283d07797f` |
| libcusolver | 12.2.0.11 | 217 | `d94126dc14375b561ccd72203565aa4fe69c3c22bc76fb0bc3ab0fcd7b857aa0` |
| libcusparse | 12.7.10.12 | 149 | `863c66a69af8608c55a4ea279790bdcae72190789f49b757bbb7e35ab2251b0a` |
| libnvjitlink | 13.2.86 | 272 | `e1e94fbb5bf45c3c148a34febb29ca5546c760ebfe8ceb6ecc949b0a4d836bd9` |
| cuda_nvrtc | 13.2.86 | 288 | `c8d4254c51bfa3fa982bd40bf36de9800d4c65211945e8393fbf4c310ef9232a` |
| cuda_cupti | 13.2.86 | 14 | `8b91f32f346a9e3d15d8d8fcba3c8fbf5e87c1aec448f0477e88ac36ef0a46b2` |
| cudnn (cuda13) | 9.28.1.4 | 1299 | `5963a8776803a2c3772a5b71ecbb27cba81977321612f5d794c0468af4e5e66b` |

About 2.9 GB to download once a machine, beside libtorch's 1 GB. Two doubts, both settled by the first
start of `smithy`, since Windows refuses to start a program that misses a DLL: PyTorch's package also
asks for cuSPARSELt 0.8.1, absent from the list its own loader reads; and for nvtx, whose DLL
libtorch's zip seems to bring (`nvToolsExt64_1.dll`). Either is one more line in the script.

These libraries are NVIDIA's, under its own licenses: used here, never committed nor shipped. A release
of the engine holds none of them.

## Requirements of 2.16

CUDA 13 wants NVIDIA driver 580 or newer, per the notes of 2.15. We run CUDA 13.0 today, so a machine
that trains now should serve.
