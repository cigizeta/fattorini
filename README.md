# Fattorini

<div align="center">

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/logo/logo-dark-large.svg">
  <img src="docs/logo/logo-light-large.svg" alt="Fattorini's logo: two clocks on a tilting beam, a tumbling chess clock" width="240">
</picture>

<br>
<br>

</div>

Fattorini is a UCI chess engine written in Rust. It is named after Antonio Fattorini, an Italian
immigrant to Yorkshire whose [family's business](https://en.wikipedia.org/wiki/Fattorini_%26_Sons)
is credited with making the first chess clock in 1883. Its evaluation networks are trained on a
limited compute budget. Each release ships as a single Windows `.exe` with the network embedded:
about <ESTIMATE> on CCRL 40/15's scale, by Fattorini's own estimate from games at Blitz (below).

How Fattorini works, technique by technique, from its networks and their training to its search, is
explained on [Fattorini's homepage](https://cigizeta.github.io/fattorini/).

To build Fattorini or train its networks, see [DEV.md](DEV.md).

Fattorini's account on Lichess is [fattorini-bot](https://lichess.org/@/fattorini-bot). Its Lichess
ratings are on Lichess's scale, against bots and people there: they are not comparable with the
CCRL estimate below.

## Strength

Version 2026.11.0, on one CPU, is rated **<NNNN> on CCRL 40/15** (list of <YYYYMMDD>).

Version 2026.12.0, on one CPU, is estimated at **<ESTIMATE> on CCRL 40/15**. The estimate comes
from a double gauntlet at CCRL Blitz's control: 2026.12.0 and 2026.11.0 each played full matches against the same six
engines, at their one-CPU entries on CCRL 40/15 (list of <LIST DATE>), their official Windows
builds. Version 2026.12.0's precise rating is for the CCRL testers to give.

| Anchor | CCRL 40/15 | Version | Games | Wins - Losses - Draws | Score | Elo vs anchor | Estimate |
|---|---|---|---|---|---|---|---|
| <ANCHOR 1> | <RATING ± ERROR> | 2026.12.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| | | 2026.11.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| <ANCHOR 2> | <RATING ± ERROR> | 2026.12.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| | | 2026.11.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| <ANCHOR 3> | <RATING ± ERROR> | 2026.12.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| | | 2026.11.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| <ANCHOR 4> | <RATING ± ERROR> | 2026.12.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| | | 2026.11.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| <ANCHOR 5> | <RATING ± ERROR> | 2026.12.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| | | 2026.11.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| <ANCHOR 6> | <RATING ± ERROR> | 2026.12.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |
| | | 2026.11.0 | 200 | <W - L - D> | <SCORE> | <ELO ± ERROR> | <ESTIMATE ± ERROR> |

How it was measured:

- **Time control:** CCRL Blitz's 2'+1" on an Intel i7-4770K, scaled to the machine by Stockfish 10's
  `bench`, 2,054 ms on that reference. Here it took 1,052 ms (the official `sf_10` popcnt build,
  five runs on an idle machine, the bench run alone), so the clock was 1'+0.5".
- **Why Blitz, against 40/15 ratings:** the anchors' ratings come from CCRL 40/15, where 2026.11.0
  is rated, but the games were played at Blitz, because Fattorini is developed on a limited compute
  budget: full 40/15 games would take too long. Engines gain and lose a
  little relative strength between controls, so the figure is an estimate on 40/15's scale, not a
  40/15 rating.
- **Conditions:** 128 MB hash and one thread each, pondering off, 6-piece Syzygy tablebases for
  both sides, openings from the UHO book in colour-reversed pairs, every game played to its end,
  <GAMES AT ONCE> games at once, each pair on its own physical core, every pairing's games
  interleaved: a gauntlet of the repository's `arena tournament` (DEV.md, "Tournaments").
- **The estimate:** each match's score turned into an Elo difference and added to the anchor's
  rating; the six combined weighted by the inverse of their variance. Margins are 95% and count
  each anchor's own CCRL error.
- **Why double:** both versions faced the same anchors on the same machine, so their difference,
  <GAIN ± ERROR> Elo, is free of what the matches share (the machine, the book, the load). For
  2026.11.0 the same gauntlet gives <OLD ESTIMATE ± ERROR>, against its CCRL 40/15 rating above.

## Running Fattorini

Download the latest `.exe` from this repository's Releases and add it to any UCI GUI, such as
Cute Chess, Arena or BanksiaGUI. The network is inside the `.exe`: there is nothing else to
install or set.

The `.exe` is not code-signed, so Windows SmartScreen may warn the first time it runs, and some
antivirus programs may flag it. Choose "More info", then "Run anyway", or build it from source.

Requirements:

- Windows, 64-bit.
- A CPU of the x86-64-v3 level, which Fattorini is compiled for (`-C target-cpu=x86-64-v3`: AVX,
  AVX2, BMI1, BMI2, F16C, FMA, LZCNT, MOVBE): Intel Haswell (2013) or later, AMD Excavator (2015) or
  later. AMD CPUs before Zen 3 run it slowly, since they execute BMI2's PEXT, which move generation
  relies on, in microcode. There is no build for older CPUs; on one, Fattorini says so and exits.

### UCI options

| Option | Default | Range | |
|---|---|---|---|
| `Hash` | 16 | 1 to 1024 | Transposition table size, in MB. |
| `Threads` | 1 | 1 to 128 | Search threads. |
| `MultiPV` | 1 | 1 to 500 | Lines to report. |
| `Ponder` | false | | Think on the opponent's time. |
| `SyzygyPath` | empty | | Syzygy tablebase folders. |
| `Move Overhead` | 100 | 0 to 5000 | Milliseconds kept back from each move for lag. |

## How Fattorini learns

Fattorini improves one generation at a time. The teacher, at first the PeSTO evaluation, then each
generation's network, plays games against itself, searching every position, and those searches
become the training labels. One network is trained on them, and it replaces the teacher only if it
beats it over the board.

There is a second route: the first generation trains on Leela Chess Zero's published training
games, from its test91 run, each position with the score of Leela's search; its winner must beat
the PeSTO evaluation over the board, and from there on it teaches the next generation as above.

### Lambda by progress

Each label blends two opinions about a position: `s`, the teacher's search score, and `z`, the game's
result, with a weight lambda on the teacher, as Stockfish's trainer has it:

```text
label = lambda * s + (1 - lambda) * z
```

How much should the result count? It depends on how far through the game the position is, and on
how good the teacher is. So Fattorini does not pick a lambda: it measures one from the teacher's own
games, before training.

Think of `s` and `z` as two witnesses to the position's true value, each with its own errors, and
trust each in inverse proportion to how noisy it is. Neither error can be seen directly, but what
`s` and `z` have in common can only be the true value, so whatever `s` does not share with `z` is the
search's noise. That gives the best weight:

```text
lambda* = (Var(z) - Cov(s, z)) / (Var(s) + Var(z) - 2 * Cov(s, z))
```

It is measured in ten stages of the game, by progress from the first position to the last, and
each position takes its lambda from a line through the ten, never below 0 or above 1.

The shape belongs to the teacher:

- **A weak teacher,** such as PeSTO, stays about equally wrong all game, while the result gets more
  certain as the game ends. Lambda falls from 0.89 to 0.03: early the search is trusted, late the
  result.
- **A strong teacher,** such as Leela Chess Zero, is already accurate. Lambda stays near 0.97, and
  from mid-game it is 1: the formula finds no noise left to correct, the scores being right about who
  is winning and only a little timid about how much.

So as Fattorini's own networks improve, their lambda is measured afresh each generation and should
move from the first shape toward the second, with no schedule to design.

## Inside

- **Search:** alpha-beta with iterative deepening, aspiration windows, a transposition table, null
  move pruning, late move reductions, futility pruning, razoring, SEE pruning, killer and history
  heuristics and quiescence search. Several threads share one table.
- **Evaluation:** an NNUE in integer arithmetic with AVX2, embedded in the `.exe`. The network,
  `lc0-halfk-v1` generation 1, has 65,452 inputs per side: 8 king buckets of 704 piece-square
  inputs each, so the pieces are read relative to where the own king stands; 12 for the castling
  rights and the en passant file; and 59,808 typed threats, one for each kind of piece attacking
  each kind of piece from one square to another, following Stockfish's set. Both sides' inputs feed
  512 neurons each, squared after clipping (SCReLU), then two dense layers of 16 and 32 neurons
  before the output. It was trained on Leela Chess Zero's data (see Acknowledgments), the likely
  main source of its strength. Every input, threats included, is updated incrementally move by
  move; a king changing bucket rebuilds that side from a cache. Written as Fattorini writes every
  network: `(65,452 +> 512) * 2 -> 16 -> 32 -> 1`, where `+>` is the sparse first layer, the rows
  of a position's active inputs summed into each side's 512 values, and `->` a dense layer. The
  first release's network, for comparison, was `(4,876 +> 256) * 2 -> 1`.
- **Search and time parameters:** the pruning and reduction margins, and the time management's
  parameters, tuned by SPSA with the network they ship with.
- **Endgames:** Syzygy tablebases, both WDL and DTZ.

## Acknowledgments

Some of Fattorini's networks, the first release's among them, are trained with the self-play games
of [Leela Chess Zero](https://lczero.org), from its test91 run's training data
(storage.lczero.org), made available under the
[Open Database License (ODbL) 1.0](https://opendatacommons.org/licenses/odbl/1-0/), its contents
under the [Database Contents License (DbCL) 1.0](https://opendatacommons.org/licenses/dbcl/1-0/).
The conversion of that data into Fattorini's training positions is Fattorini's own, in
`crates/smithy/src/lc0/`.

## License

Copyright (C) 2026 Calogero Zarba

This program is free software: you can redistribute it and/or modify it
under the terms of the GNU Affero General Public License as published by
the Free Software Foundation, version 3.

This program is distributed in the hope that it will be useful, but
WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY
or FITNESS FOR A PARTICULAR PURPOSE. See the GNU Affero General Public
License for more details: the full text is in `LICENSE`.

As an additional term under section 7(e) of the license, no right is granted to use the name
"Fattorini" or its logo (the files in `docs/logo/`) for a modified version. Forks are welcome, under
another name and without the logo: the engine's UCI name (`id name`) and the `.exe`'s icon
included. Unmodified copies of this repository and of its releases may of course keep both.
