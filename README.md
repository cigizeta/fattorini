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
limited compute budget. Each release ships as a single Windows `.exe` with the network embedded.
We estimate version 2027.1.0 at 3423 ± 12 on CCRL 40/15's scale, from games at a short time
control ([below](#strength)).

The techniques behind Fattorini, from its networks and their training to its search, are explained
in the book [*Behind Fattorini: Techniques of computer chess programming*](https://cigizeta.github.io/fattorini/),
written alongside the engine.

To build Fattorini or train its networks, see [DEV.md](DEV.md).

Fattorini's account on Lichess is [fattorini-bot](https://lichess.org/@/fattorini-bot), which mostly
plays development versions. Its Lichess
ratings are on Lichess's scale, against bots and people there: they are not comparable with the
CCRL estimate below.

## Strength

We measured the last two versions in one double gauntlet, each on one CPU, and rated the games with
[Ordo](https://github.com/michiguel/Ordo):

| Version | Our estimate, on CCRL 40/15's scale |
|---|---|
| 2027.1.0 | **3423 ± 12** |
| 2026.11.0 | 3204 ± 13 |

Version 2027.1.0 thus gains **219 ± 17 Elo** over 2026.11.0. In the gauntlet, each version played
full matches against the same six engines, in their official Windows builds. Ordo
rated every game together, holding the six engines near their CCRL 40/15 ratings.

As a cross-check, CCRL itself rates 2026.11.0 at 3231 ± 54 (list of 2026-12-14, 68 games), which
agrees with our estimate within the error. Version 2027.1.0's own rating is for the CCRL testers to
give.

| Anchor | CCRL 40/15 | Version | Games | Wins - Losses - Draws | Score |
|---|---|---|---|---|---|
| Simbelmyne 1.10.0 | 3192 ± 8 | 2027.1.0 | 400 | 277 - 43 - 80 | 79.2% |
| | | 2026.11.0 | 400 | 167 - 152 - 81 | 51.9% |
| Princhess 0.22.0 | 3251 ± 15 | 2027.1.0 | 400 | 200 - 61 - 139 | 67.4% |
| | | 2026.11.0 | 400 | 77 - 219 - 104 | 32.2% |
| RubiChess 1.9 | 3316 ± 12 | 2027.1.0 | 400 | 220 - 62 - 118 | 69.8% |
| | | 2026.11.0 | 400 | 107 - 185 - 108 | 40.2% |
| Ethereal 12.75 | 3375 ± 9 | 2027.1.0 | 400 | 182 - 71 - 147 | 63.9% |
| | | 2026.11.0 | 400 | 68 - 219 - 113 | 31.1% |
| Tucano 12.00 | 3432 ± 10 | 2027.1.0 | 400 | 118 - 113 - 169 | 50.6% |
| | | 2026.11.0 | 400 | 35 - 236 - 129 | 24.9% |
| Seer 2.6.0 | 3487 ± 7 | 2027.1.0 | 400 | 41 - 193 - 166 | 31.0% |
| | | 2026.11.0 | 400 | 4 - 289 - 107 | 14.4% |

How it was measured:

- **Time control:** 10"+0.1", the short time control (STC) common in engine testing.
- **Why STC, against a 40/15 rating:** full 40/15 games would take too long on Fattorini's limited
  compute budget, and STC buys many more games in the same time. Engines gain and lose relative
  strength between controls, and games at STC are more
  decisive, so the gain measured here may overstate the gain at 40/15: the figure is an estimate on
  40/15's scale, not a 40/15 rating.
- **Conditions:** 128 MB hash and one thread each, pondering off, 6-piece Syzygy tablebases for
  both sides, openings from the UHO book in colour-reversed pairs, every game played to its end,
  as many games at once as half the logical cores, each pair on its own physical core, every pairing's games
  interleaved: a gauntlet of the repository's `arena tournament` (DEV.md, "Tournaments").
- **The ratings:** every game of both versions rated in one fit by
  [Ordo](https://github.com/michiguel/Ordo) 1.2.6, each anchor a prior at its CCRL 40/15 rating
  on the list of 2026-12-14, its standard error that list's error taken as a 95% interval (divided
  by 1.96), White's advantage and the draw rate fitted
  (`-y anchors.csv -W -D -s 1000`), the gain's error read from its error matrix (`-e`).
- **Why double:** both versions faced the same anchors under the same conditions, so their gain is
  free of what the matches share (the machine, the book, the load). A match between the two
  versions alone would overstate their gap.
- **The margins:** 95%, from 1,000 simulations, counting the anchors' own CCRL errors.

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

## Behind Fattorini

In short, with the chapters of [the book](https://cigizeta.github.io/fattorini/) for the details:

- **Evaluation:** an NNUE, `(65,452 +> 512) * 2 -> 16 -> 32 -> 1`, in integer arithmetic with
  AVX2 and embedded in the `.exe`. Its inputs are
  [king-relative](https://cigizeta.github.io/fattorini/evaluation/king-relative-inputs.html)
  piece-square inputs and
  [threat inputs](https://cigizeta.github.io/fattorini/evaluation/threat-inputs.html), updated
  incrementally move by move.
- **Training:** the network
  [learned from Leela Chess Zero](https://cigizeta.github.io/fattorini/training/learning-from-lc0.html)'s
  data (see Acknowledgments), the likely main source of its strength, with
  [labels](https://cigizeta.github.io/fattorini/training/labels.html) blending Leela's evaluation
  and the game's result by a weight measured along the game, and trained with the
  [loss and optimizer](https://cigizeta.github.io/fattorini/training/loss-and-optimizer.html) of
  Fattorini's own trainer. Fattorini's source code can also
  [bootstrap a network from PeSTO](https://cigizeta.github.io/fattorini/training/bootstrapping-from-pesto.html),
  with no outside data.
- **Search:** [alpha-beta](https://cigizeta.github.io/fattorini/search/alpha-beta.html) with
  [iterative deepening](https://cigizeta.github.io/fattorini/search/iterative-deepening.html),
  a [transposition table](https://cigizeta.github.io/fattorini/search/transposition-table.html),
  [static exchange evaluation](https://cigizeta.github.io/fattorini/search/static-exchange-evaluation.html),
  [move ordering](https://cigizeta.github.io/fattorini/search/move-ordering.html) by
  [move histories](https://cigizeta.github.io/fattorini/search/move-histories.html),
  [quiescence search](https://cigizeta.github.io/fattorini/search/quiescence-search.html),
  [null windows](https://cigizeta.github.io/fattorini/search/null-windows.html),
  [the null move](https://cigizeta.github.io/fattorini/search/null-move.html),
  [pruning](https://cigizeta.github.io/fattorini/search/pruning.html),
  [reductions and extensions](https://cigizeta.github.io/fattorini/search/reductions-and-extensions.html),
  [correction history](https://cigizeta.github.io/fattorini/search/correction-history.html), and
  [time management](https://cigizeta.github.io/fattorini/search/time-management.html); several
  threads share one table ([Lazy SMP](https://cigizeta.github.io/fattorini/search/lazy-smp.html)).
- **Tuning:** the search's margins and the time management's parameters, tuned by
  [SPSA](https://cigizeta.github.io/fattorini/tuning/spsa.html) with the network they ship with.
- **Endgames:** [Syzygy tablebases](https://cigizeta.github.io/fattorini/search/endgame-tablebases.html),
  both WDL and DTZ.

## Acknowledgments

Fattorini ships with a network trained on the self-play games of
[Leela Chess Zero](https://lczero.org), from its test91 run's training data
(storage.lczero.org), made available under the
[Open Database License (ODbL) 1.0](https://opendatacommons.org/licenses/odbl/1-0/), its contents
under the [Database Contents License (DbCL) 1.0](https://opendatacommons.org/licenses/dbcl/1-0/).
The conversion of that data into Fattorini's training positions is Fattorini's own, in
`crates/smithy/src/lc0/`.

## License

Copyright (C) 2026-2027 Calogero Zarba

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
