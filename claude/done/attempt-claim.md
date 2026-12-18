# A new attempt claims its number on Drive

**Status:** implemented in `smithy.rs` (2026-12-10: `claim_attempt`, `check_same_attempt`, the
checks in `sync_down`, `copy_up` and `mirror_living`); its tests and clippy passed (the developer,
2026-12-10). The backfill by hand pending on the training machine; moved to `done/` once it is
run.

## The bug

Two smithies can start two attempts under one name, and Drive then holds a mix of both
(seen 2026-12-10: a scaled `lc0-halfk-v1-a1` started on one machine, a full `lc0-halfk-v1-a1` on
the training machine, both mirrored into Drive's `data/networks/lc0-halfk-v1/attempt-1`).

- A new attempt's number is the next after every number seen here or on Drive
  (`next_attempt_number`), but nothing reaches Drive then: the attempt's directory and its frozen
  `config.yaml` are written locally (`create_dir_all`, `freeze_attempt_config`), and Drive first
  sees the attempt at its first phase boundary (`Attempt::mirror_living`), hours later for a full
  attempt's training. Any new attempt of the same config started meanwhile, anywhere, takes the same
  number.
- The lease does not catch it: it is keyed on the name already chosen, and refuses only while the
  other smithy holds the job.
- `mirror_living` then copies each attempt's `state.txt`, `config.yaml` and records over the other's
  (`remote::copy_replacing`), without a word.

## The decision (the developer, 2026-12-10)

Drive is the source of truth of attempts, and a new attempt **claims its number on Drive** as it is
made, before anything else is written for it. At the very least: the other faults (below) are kept
apart.

## The claim

In the forge's start (`smithy.rs`, the `"new"` branch, after `remote::check_mounted`):

1. Candidate `n`: the next after the attempts **on Drive alone** (`attempts_in` of Drive's
   `data/networks/<config>`); the local folders no longer count (the developer, 2026-12-10).
2. Claim it: `std::fs::create_dir(remote attempt dir)`, not `create_dir_all`, its parent
   (`data/networks/<config>` on Drive) made first with `create_dir_all`. `create_dir` fails with
   `AlreadyExists` when the directory is there: that number is taken, try `n + 1`. Any other error
   refuses the attempt, no local directory made.
3. Write the attempt's **id** (below) and its frozen config straight into the claimed Drive
   directory (`id.txt` first, then `config.yaml` with `scale:` appended as `freeze_attempt_config`
   does now). The attempt's identity is on Drive from its first second.
4. The local folder is made **from Drive**: missing, Drive's claimed directory copied down into it
   (the developer, 2026-12-10). Present, its id cannot be the one just drawn, so it is another
   attempt's stale copy: refused, with its path named, to delete by hand (nothing deleted quietly),
   and the claim on Drive undone (`remove_dir_all` of the directory just made, which holds only
   its two files).
5. Only then take the lease and go on as today.

**Resuming follows the same rule:** an attempt whose local folder is missing has its Drive directory
copied down first, which `sync_down` already does when this machine holds no `state.txt`.

## The attempt's id (the developer, 2026-12-10)

Each attempt owns an id, so that a Drive copy and a local copy are known to be the same attempt,
not two attempts under one name.

- **What:** 128 random bits, as 32 lowercase hex digits, drawn once at the claim from `rand`
  (already a dependency of `smithy`). Random rather than a hash of the attempt's content: its
  content changes along it, and two attempts of one config at one scale have the same config.
- **Where:** its own file, `id.txt`, in the attempt's directory, written once and never changed;
  kept out of `config.yaml`, which is the config's own text and parsed as a config.
- **Checked** wherever a copy meets the other, each mismatch refused with both paths named, never
  overwritten:
  - `sync_down`, before copying Drive's files over the local ones;
  - `mirror_living` and `copy_up`, before copying the local ones over Drive's (this replaces the
    `config.yaml` comparison once kept for later);
  - the claim's step 4, above.
- **Attempts from before the id are given one by hand, once (the developer, 2026-12-10),** before
  this change is built: an id drawn into each attempt on Drive, then Drive's `id.txt` copied into
  every local copy on each machine. The code then knows no attempt without an id: a missing
  `id.txt`, on either side, is refused like a mismatch, naming the path to fix. The file is read
  trimmed, so the hand-written one's trailing newline is no difference.

With the id checked at every copy, the sync window below no longer corrupts silently: the second
machine to mirror under a doubled name is refused.

`freeze_attempt_config` keeps its rule (a copy already there is kept) for an attempt resumed from
before this change.

## The backfill, by hand

Run from the repository root in Git Bash; today's code ignores `id.txt`, so any step may run before
or after the others are built. A machine running the new code before its step 3 has its local
attempts refused, each naming its missing `id.txt`, so nothing is mixed, only blocked until step 3.

1. Once, on any machine: an id into each attempt on Drive, one already there kept.

   ```
   for d in "/g/My Drive/fattorini/data/networks"/*/attempt-*; do [ -e "$d/id.txt" ] || openssl rand -hex 16 > "$d/id.txt"; done
   ```

2. Checked: one id per attempt.

   ```
   head "/g/My Drive/fattorini/data/networks"/*/attempt-*/id.txt
   ```

3. On every machine holding local attempts, once Drive has synced the ids there, and only after
   checking that each local copy is Drive's attempt (its `state.txt` compared with Drive's): Drive's
   id copied into each local copy. It says which it copied, and which it could not (Drive's not yet
   synced, or the attempt not on Drive): run it again later for those.

   ```
   for d in data/networks/*/attempt-*; do r="/g/My Drive/fattorini/$d/id.txt"; if [ -e "$r" ]; then cp "$r" "$d/id.txt" && echo "copied: $d"; else echo "NOT copied, no id on Drive: $d"; fi; done
   ```

   To compare the states first:

   ```
   for d in data/networks/*/attempt-*; do diff -q "$d/state.txt" "/g/My Drive/fattorini/$d/state.txt" >/dev/null && echo "same: $d" || echo "DIFFERENT: $d"; done
   ```

## What it does not close

Drive for desktop syncs between machines with a delay: two machines claiming the same number within
that delay both succeed, each on its own copy of `G:`, and Drive keeps one folder or makes a
duplicate. The window shrinks from hours to the sync delay, seconds to minutes; two new attempts of
one config that close together are rare. Accepted, unless the developer decides otherwise: the id
turns what gets through into a refusal at the next copy, not a mix.

## Kept apart, for later

- **Reading Drive first:** `load_attempt_config` and `attempt_home` prefer the local copy today;
  with Drive the source of truth they would read Drive's, the local one a cache.

## Tests

- A new attempt with `attempt-1` on the remote alone gets `attempt-2`, its `config.yaml` on the
  remote before the job starts and copied down into a local folder that did not exist (remote root
  set to a scratch folder, as the existing remote tests do).
- A local `attempt-3` with no remote twin is ignored by the numbering: with `attempt-1` and
  `attempt-2` on the remote, the claim is `attempt-3`, refused for the stale local folder, and the
  remote left without an `attempt-3`.
- A claim whose remote directory appears between the listing and `create_dir` (made by the test)
  moves on to the next number.
- A remote that refuses the directory leaves no local attempt behind.
- The id: drawn once, the same in both copies after the claim; `sync_down` and `mirror_living`
  refuse a local copy whose `id.txt` differs from the remote's, and leave both untouched; a
  missing `id.txt`, on either side or both, is refused too; an id with a trailing newline matches
  the same id without.
