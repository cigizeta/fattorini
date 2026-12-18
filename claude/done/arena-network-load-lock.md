# Arena: load networks without holding the networks lock

## Problem

`Arena::network` in `crates/arena/src/chores.rs` held the `networks` lock across
`Network::load`. On Drive, a file's entry appears before its contents have synced, so
`is_file()` passes and the load blocks on Drive I/O with the lock held. Every other worker then
blocks on the same lock, even those whose networks are already loaded: one unsynced network
froze a whole session (seen with three networks still syncing to one machine).

The same block also called `self.dealing()` while holding `networks`. No path takes the two
locks in the other order today, so it is no deadlock, but nesting them invites one.

## Fix

1. Load the network with no lock held.
2. Read the names the current chore uses from `dealing()`, its lock released at once.
3. Take `networks`: if another worker inserted the same name meanwhile, return its copy (this
   load is dropped: a few MB and a moment, now and then); else prune to the named networks and
   insert.

No per-name once-cell: a rare duplicate load is cheaper than the machinery.

## Check

- `cargo test -p arena` passes.
- On the stalled machine, after restarting its session: workers with loaded networks keep
  playing while another waits on a network still syncing.
