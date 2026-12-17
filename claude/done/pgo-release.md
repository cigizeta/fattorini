# PGO in `arena release`

**Status:** done 2026-12-17 (pgo-release-implementation.md); **measured, not shipped.**
See "Verdict" at the end: the sections between describe the design as first planned, with PGO
shipping. PGO comes at release time, not during the speed work, where each A/B side
would need its own profile (TODO.md, decided 2026-12-04).

## The problem

The release `.exe` is built once, without profile-guided optimization. PGO lets the compiler lay out
the hot paths (the search, the accumulator update, the evaluation) from counts taken while the
engine runs. The release must also stay the engine the candidates proved: the release on main is
built with the candidate's own profile (release-2027-1-0.md, step 5).

## Decided (the developer, 2026-12-17)

1. **The workload is `bench` alone:** one thread, fixed depth, deterministic. Search and evaluation
   are the hot paths in games too.
2. **The profile is regenerated on main, then compared:** the same source and the same workload give
   the same counts, so nothing is stored. Main's counts must equal the candidate's.
3. **A PGO build slower than the plain one is refused:** no draft, a fault to look at.

## Design

`arena release` builds three times where it built once, all with the same embedded network,
parameters, notices and static runtime:

1. **The plain build,** as today, into `target/release-build`, kept beside the others as
   `fattorini-<tag>-plain.exe`: the speed and the node count the PGO build is checked against.
2. **The instrumented build,** with `-Cprofile-generate=<dir>`, into a target directory of its own
   (`target/release-pgo-generate`), so neither build makes the other rebuild. Its `bench` writes the
   `.profraw` files into a directory emptied first; `llvm-profdata merge` makes one `.profdata`.
3. **The PGO build,** with `-Cprofile-use=<file>.profdata` (LLVM warns of a mismatched function by
   default; there is no `-pgo-warn-mismatch` to pass, found 2026-12-17),
   into `target/release-build`, as `fattorini-<tag>.exe`: the `.exe` uploaded. Today's checks (no
   `VCRUNTIME140.dll`, `about`, `bench`) run on it.

`RUSTFLAGS` replaces `.cargo/config.toml`'s flags, so each build says the CPU level and
`+crt-static` again, as `STATIC_RUSTFLAGS` does now.

### The checks

- **`llvm-profdata` there,** in step 3 with the other tools: in the toolchain's sysroot
  (`rustc --print sysroot`, then `lib/rustlib/x86_64-pc-windows-msvc/bin/llvm-profdata.exe`), from
  `rustup component add llvm-tools`. Missing, the release fails, saying the command.
- **The same engine:** the PGO `.exe`'s `bench` counts the same nodes as the plain `.exe`'s. PGO
  changes speed, never behaviour.
- **Faster:** the plain and the PGO `.exe` each bench three times; the best of each is printed, with
  the gain. The PGO's best below the plain's best refuses the release. A noisy machine makes this
  check refuse; the machine must be idle, as for any speed measurement.
- **The profile's fingerprint:** the SHA-256 of `llvm-profdata show --all-functions --counts`, the
  counts as text, not the file, whose bytes may carry build IDs or paths. Printed by every run.
- **On the final tag** (`v<version>`, not a candidate): `--profile <sha256>` is required, copied from
  the candidate that passed; a different fingerprint refuses the release. Without the option, the
  release refuses, saying where the fingerprint comes from.

### What changes

- `crates/arena/src/snapshot.rs`: `EmbeddedBuild` gains the PGO pass (`None`, generate into a
  directory, or use a file), turned into `RUSTFLAGS` beside `+crt-static`.
- `crates/arena/src/release.rs`: the three builds, the profile merged and fingerprinted, the checks
  above, `--profile <sha256>`; the module comment.
- DEV.md, "Releases": `rustup component add llvm-tools` once; the fingerprint copied from the
  candidate to the final release; the machine idle during a release.
- release-2027-1-0.md: step 12 gives `--profile`; the passing candidate's fingerprint recorded there.

## Verdict (the developer, 2026-12-17)

Two dry runs of `lc0-halfk-v1-g1-a1@search-time-tuned`, one machine, idle:

- **The profile is stable:** both runs fingerprinted `b2d371a4...2a92cae`, their descriptions
  differing in time. Regenerating and comparing would work.
- **No mismatch warnings;** the instrumented build links with `+crt-static`; `bench` writes its
  counts on its normal exit.
- **The same search:** 4,415,727 nodes in all twelve benches, plain and PGO.
- **No gain:** over six benches each, the plain build about 1,456,000 nps, PGO about 1,446,000,
  about -0.6%; the best of three, -1.4% then -0.2%. Likely why, not measured: half the time is the
  accumulator update and a quarter the evaluation, hand-written SIMD kernels with few branches and
  bound by memory, which PGO cannot improve; it reaches only the search's quarter, which fat LTO
  with one codegen unit already serves. A samply comparison of the two builds would check it.

**Decided:** the plain build ships; PGO stays in `arena release`, measured at every release; a
slower PGO build is a printed warning, not a refusal; unequal nodes still refuse (a compiler
fault). `--profile` is removed, since the shipped `.exe` depends on no profile; the fingerprint is
still printed. Worth trying again after the search rewrite, if its code is branchier.

**If PGO wins one day (the developer, 2026-12-17):** the release ships the PGO build, and fails if
it is slower. `SHIP_PGO` in `release.rs` holds the decision, false today; set true, the PGO build
is the uploaded `fattorini-<tag>.exe`, a slower one refuses, and the release on main must print
the passing candidate's fingerprint (checked by eye, or `--profile` brought back).

## To check while implementing (settled 2026-12-17, see Verdict)

- That `-Cprofile-generate` links with `+crt-static` on MSVC (the profiler runtime is linked in).
- That `bench` writes its `.profraw` when it exits normally, and where (`LLVM_PROFILE_FILE`, set
  by the arena, names it).
- That two instrumented runs of the same source give the same fingerprint, and that the fingerprint
  ignores the description (tag and time), which differs between the candidate and the release.
