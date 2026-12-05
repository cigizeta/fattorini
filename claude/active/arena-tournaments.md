# Arena tournaments: gauntlet, round robin, knockout

**Status: design discussion (2026-12-05).** Nothing implemented. Built only once the machines are
free (release-2026-12-0.md: the tunes run first, the machines idle beside them).

## Why

A release's strength estimate is a double gauntlet (release-2026-12-0.md): two versions against the
same anchors, 2,400 games, about 10 hours on one machine. Typed as six `arena match` commands it
loses the interleaving, the resume across pairings and the arithmetic. The smithy's trials were
weighed and dropped (the developer, 2026-12-05): external engines in chores, a shared registry and
bench scaling are too much for a run made once a release. So a local command, on one machine,
reading a config file; and since the arena already holds a half-built knockout, one command for all
three formats (the developer, 2026-12-05), the old code removed or rewritten.

## The old code, to replace

- `arena <tournament-id>`: "fitness-selection phase 1", a knockout's single round-1 pairing; the
  bracket scheduler never built (`main.rs`, `run_tournament`).
- `config.rs`'s `TournamentConfig` (`data/tournaments/<id>/config.yaml`, `format:
  single-elimination`), `bracket.rs` (seeding, round 1), `pairing.rs`'s knockout parts
  (`play_pairing`, `MatchOutcome`, tie-break, `fault_winner`, `decide`).
- **Shared with `match`, `sprt`, `duel`, kept or moved:** `runner.rs` (pairs in parallel, resume by
  replaying `results_db`), `results_db.rs`, `pairing::start_player`, `load_tablebase`,
  `pgn_result`, `last_starting_fen`; `engines.rs`'s `EngineRegistry` beside `match_player::Engines`,
  two readers of `data/engines.yaml`: to merge into one if they duplicate.
- To check while planning: every other use of the removed parts (`chores.rs` and `self_play.rs`
  touch `pairing` and `EngineRegistry`).

## The command

```bash
./bin/arena tournament <id>
```

reads `data/tournaments/<id>/config.yaml` (gitignored, under `data/`), plays, and keeps its games and
results beside it: started again, it resumes. `examples/tournament.yaml` shows each format with
placeholders. The old bare `arena <id>` form goes.

## The config

Shared keys: `format`, `time` (or `depth`), `hash`, and the players, each any player `arena match`
accepts (an engine of `data/engines.yaml`, or a Fattorini player with its suffix, built as a
snapshot first). A player may carry a `rating` with its `error` and `list`: an anchor.

```yaml
format: gauntlet
players: [lc0-halfk-v1-g1-a1@search-time-tuned, fattorini-2026-11-0]
anchors:
  - { player: <engine>, rating: <NNNN>, error: <NN>, list: "CCRL 40/15, <date>" }
games: 400            # per pairing, all played
time: 60+0.5
hash: 128
```

```yaml
format: round-robin
players: [<a>, <b>, <c>, <d>]   # any may carry a rating
games: 200                      # per pairing, all played
time: 10+0.1
```

```yaml
format: knockout
players: [<seed 1>, <seed 2>, ...]   # in seeding order
games: 12                            # best of, per pairing
tiebreak: 1+0.1                      # a level pairing's tie-break pairs
time: 60+0.5
```

## How it plays

- **Every pairing's games interleaved** (gauntlet, round robin; a knockout's within each round): the
  pairs dealt in turn across the pairings, so load, heat and drift over hours hit them alike, and a
  difference between two players against the same opponents stays clean. This generalizes
  `runner.rs` from one pairing to several sharing its slots.
- **Colour-reversed pairs** on the book's openings, as `match`.
- **Resume:** each finished pair recorded at once; started again, the run replays the record and
  goes on. A config changed after the start is refused, the record naming the one it began with.
- **The knockout:** standard seeding (seed 1 meets seed 2 only in the final), byes to the top seeds
  when the count is not a power of 2, a level pairing settled by tie-break pairs at `tiebreak`, as
  `bracket.rs` and `pairing.rs` meant to.

## What it reports

Printed as it goes, and as Markdown at the end, ready for a README:

- **Every format:** each pairing's W-L-D, score, Elo with its 95% error.
- **Gauntlet:** each player's estimate from each anchor (the anchor's rating plus the Elo), the
  estimates combined by inverse variance, the anchor's own error counted; the players' differences.
- **Round robin:** standings by points, and ratings fitted to every game (maximum likelihood under
  Elo's curve), fixed to the anchors' ratings when some carry one, else centred at 0.
- **Knockout:** the bracket, each pairing's result, the winner.

## Decided (the developer, 2026-12-05)

1. **Interleaved:** `runner.rs` generalized from one pairing to several sharing its slots, not the
   pairings one after another.
2. **SQLite kept:** `results_db.rs`, as `match`, `duel` and `sprt` use it, one format.
3. **The plain Elo curve** for the round robin's fit, draws as half points; no draw model.
4. **Concurrency by `--time`'s rule:** half the logical cores in pairs, each on its own physical
   core; no config key. The README states the count used, not "10 games at once".

## Next

The implementation plan, `arena-tournaments-implementation.md`, after a survey of every use of the
removed parts; built once the machines are free.
