# Arena tournaments: implementation plan

**Status: steps 1 to 5 done and tested (2026-12-05); step 6 written (`arena tournament` in
`main.rs`, DEV.md's "Tournaments"), compiled and unit-tested; step 7, the checks, to run once
the tunes have ended:** the three configs in `data/tournaments/check-*` (gauntlet stopped and
resumed, its `--report`, round robin, knockout, a changed config refused). `--report` on an
unfinished knockout refuses: its rounds depend on results not yet played. A knockout pairing plays all its games
(no early stop at a clinched majority: simpler, resumable as is), then tie-break pairs, each
recorded as round `1000 r + k`. The design is arena-tournaments.md, its four questions decided.
**Not to be built while a tune or a release measurement runs:** a build loads the machines.

## The survey (2026-12-05)

**Removed, used by the old `arena <tournament-id>` alone:**

- `main.rs`: `run_tournament`, the bare `arena <id>` form and its usage line, the `--help` guard's
  comment about tournament ids.
- `config.rs`: `TournamentConfig`, `MatchSpec`, `default_best_of`, `tournament_dir`, `config_path`,
  `win_threshold`, and their tests (`the_committed_ladder_example_loads`,
  `a_tournament_still_configured_as_a_gate_is_refused`, `a_tournament_without_a_tiebreak_is_refused`,
  `win_threshold_is_strictly_more_than_half`). `Rule`, `SprtSpec`, `ControlSpec`, `MAX_DEPTH` stay.
- `bracket.rs`: rewritten (below), its round-1 seeding kept if sound.
- `pairing.rs`: `play_pairing`, `play_pairing_unannounced`, `MatchOutcome`, `MatchScore`,
  `pairing_score`, `score_of`, `record_fault`, `standings`, `fault_winner`, `decide` and their tests.
- `engines.rs`: `EngineRegistry::load` (the panicking reader; `read_registry` stays, the one reader
  of `data/engines.yaml`); doc lines naming a tournament's `participants`.
- `results_db.rs`: `pairing_games` and `is_fault_termination`, if nothing else calls them once the
  above is gone.
- `examples/tournament.yaml`: rewritten for the new shape.

**Kept, shared with `match`, `sprt`, `duel` and the chores:** `pairing::start_player`,
`load_tablebase`, `pgn_result`, `last_starting_fen`, moved to a module named for what they are,
`players.rs`, `pairing.rs` then deleted; `runner.rs`'s `Recording`, `play_games`, `write_pair`,
`append_pgn`, `Placement`, `Tally`; `results_db.rs`'s schema and `insert_pair`, `pairing_game_rows`.
`Run::report` and the comments naming "the round robin's interleaved schedule": checked; removed if
nothing reports through them any more (the smithy's round robin is dealt as chores now).

**Not shared:** the smithy's `round_robin.rs` (standings, the pentanomial error) lives in the other
binary; the two share only `fattorini`. Copied where needed, as `trials.rs` copies the duel, or
moved into `fattorini::pipeline` if the copy would be large: decided while writing step 3.

## Steps

1. **The move:** `pairing.rs`'s kept functions to `players.rs`, every caller updated; the removals
   above; `cargo test -p arena`, clippy. Nothing new yet: `match`, `sprt`, `duel` unchanged.
2. **The config,** `tournament.rs`: `TournamentConfig` anew, `format: gauntlet | round-robin |
   knockout`, players (each with an optional `rating`, `error`, `list`), `anchors` for a gauntlet,
   `games`, `time` or `depth`, `hash`, `tiebreak` for a knockout; the clock played as written, never
  scaled by a bench (the developer, 2026-12-05: one machine, the release's 60+0.5 set in the
  config); `deny_unknown_fields`; every player
   resolved before any game (`match_player`'s resolution, snapshots built first). Tests: each format
   loads, the example loads, each mistake is refused with its reason.
3. **The schedule,** `schedule.rs`: the pairings of a format (a gauntlet's players by anchors, a round
   robin's every two, a knockout's round by round), and a dealer handing out the next pair from the
   pairing with the fewest dealt, so all advance together. Workers as `runner::play`'s, under the
   same placement, each building the players of the pair it is handed (kept per worker while the
   pairing does not change). Each pair through `play_games` and `write_pair` into
   `data/tournaments/<id>/results.db`, `round` the knockout's round (1 otherwise), with one
   `games.pgn`. Resume: the record replayed per pairing (`pairing_game_rows`), dealing going on from
   each pairing's highest pair index. A copy of the config is kept beside the record at the start; a
   changed config is refused.
4. **The knockout:** round 1 pairs seed `s` with seed `size + 1 - s`, `size` the player count
   rounded up to a power of 2 (16 players: 1-16, 2-15, ..., 8-9); a missing seed is a bye, so the
   top seeds go through when the count is not a power of 2. Later rounds follow a **fixed bracket**
   (the developer, 2026-12-05): `bracket.rs`'s standard order, the 1-16 winner meeting the 8-9
   winner, seeds 1 and 2 meeting only in the final; never re-paired by seed. a round's pairings interleaved, a level pairing's tie-break pairs at `tiebreak` until
   one is ahead after a whole pair, the next round dealt once a round is decided.
5. **The reports,** `report.rs`: per pairing W-L-D, score and Elo with its 95% error (pentanomial,
   from the pairs); the gauntlet's estimates per anchor and combined by inverse variance, the anchor's
   error counted, and the players' differences; the round robin's standings and a maximum-likelihood
   fit under Elo's curve, fixed to the anchors when some carry a rating, else centred at 0; the
   knockout's bracket. A status line after every pair; at the end, and with `--report` on a stopped
   run, the Markdown. Tests on fixed records: known scores to known Elo, a combination, a fit.
6. **The command:** `arena tournament <id> [--report]`, its usage lines; DEV.md's "Matches" gains
   "Tournaments"; README's Strength section names the command its figures came from.
7. **Checks:** `cargo test -p arena`; clippy; a small gauntlet and round robin at depth 1 between
   PeSTO and a few Stockfish levels, stopped and resumed once; a four-player knockout at depth 1.

## Records

- **The developer, 2026-12-05:** gauntlet, round robin and knockout in one command; the old code
  removed or rewritten; interleaved; SQLite kept; the plain Elo curve; `--time`'s concurrency.
