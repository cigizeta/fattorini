# PGO in `arena release`: implementation

**Status:** applied (2026-12-17), then changed by pgo-release.md's Verdict: the plain build ships,
the PGO build is `fattorini-<tag>-pgo.exe` in `target/release-pgo`, measured only; slower PGO warns;
`--profile` and steps 3 and 8 below dropped. **Done 2026-12-17:** the final dry run passed, PGO
-1.2% and warned, equal nodes, the same fingerprint a third time. The plain build has its own target directory
(`target/release-plain`), so the plain and the PGO build, whose flags differ, do not rebuild each
other on every run. Snapshots now remove an inherited `RUSTFLAGS`, which would replace the config's
CPU level. Implements pgo-release.md.

## Steps

1. **`snapshot.rs`, the PGO pass of a build.** `EmbeddedBuild` gains `pgo: Pgo`, an enum: `None`,
   `Generate(&str)` (the directory for `.profraw`), `Use(&str)` (the `.profdata`). `plain()` sets
   `None`. The flags become a function, `rustflags(static_runtime, pgo) -> Option<String>`:
   `None` when neither is set (the config's flags stay), otherwise the CPU level, `+crt-static` if
   static, and `-Cprofile-generate=<dir>` or `-Cprofile-use=<file>` (no `-pgo-warn-mismatch`: LLVM
   has none, and warns by default),
   paths absolute. `STATIC_RUSTFLAGS` goes. Unit tests for `rustflags`.
2. **`release.rs`, the tools.** Step 3 finds `llvm-profdata.exe` under `rustc --print sysroot`'s
   `lib/rustlib/x86_64-pc-windows-msvc/bin/`; missing, the error says
   `rustup component add llvm-tools`.
3. **`release.rs`, the option.** `arena release <player> [--dry-run] [--profile <sha256>]`. On a
   final tag (`v<version>`, not `-rc.<n>`), `--profile` is required; on a candidate or a dry run it
   is optional and, when given, still checked.
4. **`release.rs`, the builds** (step 5 today):
   - **Plain:** `target/release-build`, copied to `fattorini-<tag>-plain.exe`.
   - **Instrumented:** `target/release-pgo-generate`, `Pgo::Generate`, to
     `target/release-pgo-generate/fattorini-pgo-generate.exe`. Its `bench` runs once with
     `LLVM_PROFILE_FILE=<dir>/fattorini-%p.profraw`, the directory
     (`target/release-pgo-generate/profraw`) emptied first; at least one `.profraw` there after,
     otherwise the release fails.
   - **Merged:** `llvm-profdata merge -o target/release-build/fattorini-<tag>.profdata <dir>`.
   - **Fingerprint:** `llvm-profdata show --all-functions --counts <profdata>`'s stdout written
     to `fattorini-<tag>.counts.txt` beside it, then hashed by Windows' own
     `certutil -hashfile <file> SHA256` (System32, no new dependency; the developer, 2026-12-17);
     its hex line read from the output, spaces removed, lower case. Printed as `profile <hex>`.
     Compared with `--profile` if given, refusing on a difference. Unit test for reading
     certutil's output.
   - **PGO:** `target/release-build`, `Pgo::Use`, to `fattorini-<tag>.exe`.
5. **`release.rs`, the checks** (step 6 today): on the PGO `.exe`, today's checks. Then both `.exe`s
   bench three times, alternating plain and PGO; `parse_bench_line` reads `<n> nodes <n> nps`
   from each last line. Every run of both must give the same node count, otherwise "PGO changed
   the search". The best nps of each printed, with the gain in percent; the PGO's best below the
   plain's refuses the release, telling the developer to check the machine is idle. Unit tests for
   `parse_bench_line`.
6. **`release.rs`, the module comment,** the dry run's last message (adding the fingerprint, and
   the plain `.exe` as not uploaded), and the usage line.
7. **DEV.md, "Releases":** `rustup component add llvm-tools` with the once-only tools; step 5
   says the machine idle, the fingerprint printed, and `--profile` on the final tag.
8. **release-2027-1-0.md:** step 12 gives `--profile <sha256>`; step 10 records the passing
   candidate's fingerprint there.

## Test

- `cargo test -p arena`.
- `./bin/arena release lc0-halfk-v1-g1-a1@search-time-tuned --dry-run`, twice, on an idle
  machine: equal nodes, a gain printed, **the same fingerprint both times.** The second run's
  description differs in time, so this is the check that the regenerate-and-compare decision
  rests on; if the fingerprints differ, the design comes back to the developer.
- A dry run with a wrong `--profile`: refused.

## If something fails

- `-Cprofile-generate` does not link with `+crt-static`: the instrumented build drops
  `+crt-static` (it never ships), and the design notes it.
- No `.profraw` from `bench`: the engine may exit through `process::exit`, which skips the
  profiler's write; then a normal return from `main` in the bench path.
