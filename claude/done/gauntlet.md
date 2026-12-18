# The release gauntlet

**Decided (the developer, 2026-11-29):** development decisions are taken by duels; a release's
strength is measured by a double gauntlet against a pool of outside engines. Written down before
the release, so the setup is not forgotten. **First played 2026-12-18,** for 2027.1.0
(release-2027-1-0.md); this document goes to `done/` once that gauntlet ends.

## Why a gauntlet, and why only at a release

- **A duel** of two Fattorini versions is the most sensitive test per game, so it decides
  development questions (a search feature in or out, one network against another). It overstates
  the gain, often considerably: the two versions share their weaknesses, so a fix looks larger
  than it is against other engines. The inflation does not change which side wins, so duels stay
  right for decisions.
- **A gauntlet** measures against varied outside opponents, as CCRL does, with no self-play
  inflation, and gives a rating on CCRL's scale. It needs more games for the same precision and a
  pool to maintain, so it is run only at a release.

## Who plays

A **double gauntlet**: two gauntlets against the same pool.

1. **The candidate**, the release being measured, plays every engine of the pool.
2. **2026.11.0** (`lc0-psq-threats-screlu-g1-r1@tuned`, the previous release) plays the same pool,
   under the same conditions, on the same machine.
3. **The pool:** about 20 to 30 outside engines. They never play one another.

The two Fattorini versions do not play each other inside the gauntlets. Each gauntlet gives one
rating; **the release's gain is the candidate's rating minus 2026.11.0's.** At the next release,
the previous release takes 2026.11.0's place.

**Why 2026.11.0 is a subject, not an anchor:** an anchor needs a reliable rating, since the fit
pins it. 2026.11.0's CCRL rating is 3228 +/- 73 over 36 games, and on 40/15, not Blitz: far too
uncertain to pin. As a subject it needs no rating of its own: the pool sets the scale.

**Why 2026.11.0 is played again** instead of reusing its estimate of 2026-11-10 (about 3250,
ccrl-conditions.md): that estimate came from 3 anchors, in other conditions. Only the same pool,
machine and conditions make the two ratings comparable. It is also the setup's check: 2026.11.0
landing near 3250 says the pool and conditions are calibrated; far from it, the difference says how
far to trust the candidate's number.

**On the side, optional:** a direct duel of the candidate against 2026.11.0 at 10+0.1, the
self-play gain. Its gap from the gauntlet's gain shows how much Fattorini's duels inflate, which
helps read development duels. Its games are kept out of the gauntlet's fit, which would otherwise
take back some of the inflation the gauntlet exists to avoid.

## The pool

Chosen from the CCRL Blitz list, single CPU, current at the release; not chosen now, since the
list moves.

- **Range:** about 3150 to 3600, bracketing both 2026.11.0 (about 3250) and the candidate, expected
  well above it. No pairing should be a foregone conclusion: beyond about 85% or below 15%, a match
  says little.
- **Well rated:** each engine with hundreds of CCRL games and a small error.
- **Varied:** different authors and styles, so no one engine's weaknesses dominate.
- **Builds:** official Windows builds only, avx2 or popcnt, no pext (very slow on AMD before Zen
  3), as for the anchors of ccrl-conditions.md.
- **Continuity:** Weiss 1.3, Halogen 10 and Velvet 3.2.0, already set up, stay in the pool.
- **Registered** in `data/engines.yaml`, gitignored and per machine; committed files name the pool
  by engine and version only, never by local path.

## Conditions

CCRL Blitz, scaled here, as ccrl-conditions.md defines them:

- The control 2'+1" scaled by S = (Stockfish 10's bench time here) / 2,054 ms; on the machine of
  2026-11-10, S = 0.512, so 1'+0.5". Another machine is benched again first.
- **Every engine over UCI, never in-process (the developer, 2026-11-29), for fairness:** both
  Fattorini versions too, each its own `.exe` (2026.11.0's released `fattorini-v2026.11.0.exe`,
  the candidate's release build) registered in `data/engines.yaml` like any pool engine, never the
  arena's in-process player (`in_process.rs`). So every side pays the same process and protocol
  costs and reads the same clock.
- Hash 128 MB, one thread, Syzygy, ponder off, the UHO book, paired openings with colours swapped.
- The machine idle (no build, training, self-play or replay beside it), plugged in, and both
  gauntlets on the same machine.

## Games and time

About 100 games a pool engine (50 openings, both colours). The full matches of 2026-11-10 took
about 2 hours for 400 games at 1'+0.5", so about 30 minutes for 100 games, and 12 to 13 hours a
gauntlet of 25 engines: about a day of the machine for both. Expected precision, roughly, one
sigma: about +/- 15 Elo on each rating, about +/- 20 on the gain.

## The rating

Either:

- **Inverse-variance**, as ccrl-conditions.md did for 3 anchors: each match's score to an Elo
  difference, added to the pool engine's CCRL rating, the results combined weighted by the inverse
  of their variance (the match's margin and the anchor's CCRL error both counted); or, better,
- **A joint fit** of all games in Ordo or BayesElo, the tools CCRL uses, the pool engines pinned
  to their CCRL ratings, both Fattorini versions fitted. It handles uneven scores and draws better
  than adding separate matches.

The release notes give both versions' ratings, the gain, the pool, the conditions and the method,
as 2026.11.0's did.

## What is missing in code

`arena match` plays one opponent at a time. First choice: a small Bash script in `bin/` looping
over the pool, calling `bin/arena match <engine> <fattorini-version> 100 --time 1+0.5 --full` for each
(`<fattorini-version>` the registered UCI name of either release, never a built-in player), the
matches landing in `data/matches/` as usual, then a second step combining the PGNs. An
`arena gauntlet` command (a pool file, resume after a stop, the combined rating at the end) only if
the script proves clumsy: a release is rare.

## Over the smithy and its arenas (the developer, 2026-11-29)

The gauntlet is to run on every arena the smithy can claim, to be faster: about a day on one
machine becomes a few hours. Not possible today: a chore's player is always a network played in
process (`Player`, in `protocol.rs`), against the UCI rule above. Needed:

1. **A UCI player in a chore:** a registered engine name in place of a network, played through
   `uci_client.rs` as `arena match` does. Every arena's `data/engines.yaml` holds the whole pool
   and both Fattorini releases under the same names; an arena missing one gives the chore back,
   as for a missing network.
2. **The clock scaled to each machine, CCRL's way:** each arena benches Stockfish 10 once (its own
   S, as ccrl-conditions.md) and plays 2'+1" times S, both sides of every game alike. Not the
   tunes' scaling, which benches Fattorini's network.
3. **A quad, not a pair, as the task:** one opening, one pool engine, both Fattorini versions, both
   colours, four games on one machine. Whatever a machine's speed or load, both versions meet it
   alike, so their difference stays fair (CLAUDE.md: every side of one comparison on the same
   machine).
4. **Idle machines only:** no gauntlet arena beside training, self-play or a build.

Order: the Bash script first, on one machine; the smithy's gauntlet once the script has worked and
the pool is set.

## Where the pool's binaries live: open

The developer, 2026-11-29: a `c:\dev\peers\...` folder for the pool's engines. To settle before
implementing: CLAUDE.md says nothing in this repository reads or writes anywhere outside the
repository and Drive, and today's anchors live in the gitignored `data/anchors/`. Either the peers
folder is only where the developer downloads engines by hand, `data/engines.yaml` pointing at it
(the arena then reads outside the repository, against that rule), or the binaries go in a
gitignored folder inside the repository, as `data/anchors/` (or a `data/peers/` beside it).

## The order, when the release is near

1. The pool chosen from the current CCRL Blitz list.
2. Its builds downloaded and registered in `data/engines.yaml`.
3. Stockfish 10 benched on the gauntlet's machine, for S.
4. A short scout of the candidate against the pool's top and bottom, to confirm it is bracketed.
5. Both gauntlets played.
6. The ratings fitted; the result, pool and method into `RELEASE-NOTES.md` and the README.
