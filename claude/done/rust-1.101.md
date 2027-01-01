# Rust 1.101.0

**Status: done, 2027-01-01, on the branch `ettore`.** Clippy's findings (12 of style, 3 unused
dependencies of `arena`) were fixed in a commit of their own. The method is rust-1.99.md's.

## Why

Rust 1.101.0 is out (2026-12-22), and Fattorini is pinned to 1.99.1. The toolchain moves before any
other work on 2027.2.0 (TODO.md), and alone: the crates, then `tch` and libtorch, follow in their
own commits, so a slowdown or a failure has one possible cause. The pin stays: an upgrade is always
a deliberate change, measured.

## Plan

1. **Bench before, on 1.99.1,** with the Build Tools already updated, so that only Rust differs: one
   idle machine, plugged in, the same command twice in a row, so the machine shows steady:

   ```bash
   cargo bench -p fattorini --bench network_bench -- --search 10 --repeat 9 halfk
   ```

   It searches the bench positions with a random network of the released one's shape. Kept: the
   nodes, and the best and the median nodes a second.
2. **The pin:** `channel = "1.101.0"` in `rust-toolchain.toml` and `rust-version = "1.101.0"` in the
   workspace's `Cargo.toml`. Nothing else in that commit. rustup downloads the toolchain at the next
   `cargo` command; `llvm-tools` (for PGO) is added to it by hand.
3. **Build and test:** `cargo test --workspace`, then `cargo clippy --workspace --all-targets`. New
   lints are fixed in a commit of their own, after the pin's.
4. **Bench after, on 1.101.0:** step 1's command, twice, on the same machine. The nodes must be the
   same: another count means the compiler changed what the engine does. A slowdown beyond the noise
   between runs is looked into before the upgrade is kept; rolling back is reverting the pin.
5. **Docs:** no other file outside `claude/done/` names 1.99 (searched 2027-01-01). TODO.md.

## Bench

Nodes a second, nine searches in one run. On 1.99.1 they stayed within about 2.5% of each other
(1,403,812 to 1,438,227), so the second run was skipped:

| | 1.99.1 | 1.101.0 |
|---|---|---|
| nodes | 21,851,355 | 21,851,355 |
| best | 1,438,227 | 1,539,748 |
| median | 1,428,793 | 1,529,793 |

**About 7% faster, kept:** the slowest search on 1.101.0 (1,491,997) beats the fastest on 1.99.1.
One run a side, so the exact gain is uncertain; that it is no slowdown is not.

**Afterwards, with the compatible crate updates (`cargo update`) and clippy's fixes:** the same
nodes, best 1,484,109, median 1,470,289, so 3.9% below the median above and 2.9% over 1.99.1's. Not
repeated, so the cause is unknown: the crates, the fixes or the machine's state. Kept all the same
(the developer, 2027-01-01). The next comparison measures its own "before".

**Settled later the same day:** this commit benched again gave a median of 1,477,814, and the branch's
latest 1,472,824, minutes apart with Google Drive no longer syncing. So neither the crates nor the
fixes cost anything: the 1,529,793 above was the machine's state. 1.101.0's gain over 1.99.1, never
measured side by side again, is therefore uncertain too: about 3% against that day's 1.99.1 median.
