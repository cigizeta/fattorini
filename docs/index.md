---
pagetitle: Fattorini
toc: false
---

<!-- In the EPUB and PDF this page is the Preface (the developer, 2026-12-09): a heading for them
only, else Quarto names the page after the site's "Contents" below. -->
::: {.content-visible unless-profile="website"}
# Preface
:::

<!-- On the site only: the book has the logo on its cover (typst-show.typ, cover-image). By
profile, not by format: Quarto counts the EPUB as an html format. -->
::: {.content-visible when-profile="website"}
![](logo/logo-light-large.svg){fig-alt="Fattorini's logo: two clocks on a tilting beam, a tumbling chess clock" fig-align="center" width="240"}
:::

Fattorini is a chess engine named after Antonio Fattorini, an Italian immigrant to Yorkshire whose [family's business](https://en.wikipedia.org/wiki/Fattorini_%26_Sons) is credited with making the first chess clock in 1883. Its evaluation networks are trained on a limited compute budget.

This book was written alongside Fattorini, as its author learned how to build a chess engine. It explains the techniques he met along the way. Each technique is described in its common form, rather than as Fattorini implements it. The book is meant for anyone wishing to build an engine of their own.

<!-- The site's contents only: the EPUB and PDF have their own, generated, and would list this one
as a chapter of the book. -->
:::: {.content-visible when-profile="website"}

## Contents {.no-top}

<!-- A printed book's contents: the introduction flush left as front matter, then each part a
small-capitals label with its chapters indented under it, no bullets (theme-light.scss). -->
::: {.book-contents}

[Introduction](introduction.md)

### Playing chess

- [Board representation](playing-chess/board-representation.md)
- [Attacks](playing-chess/attacks.md)
- [Sliding attacks](playing-chess/sliding-attacks.md)
- [Move generation](playing-chess/move-generation.md)
- [Zobrist hashing](playing-chess/zobrist-hashing.md)
- [Making and unmaking moves](playing-chess/making-moves.md)
- [Perft](playing-chess/perft.md)
- [The Universal Chess Interface](playing-chess/uci.md)

### Evaluation

- [Evaluation functions](evaluation/evaluation-functions.md)
- [Hand-crafted evaluation](evaluation/hand-crafted-evaluation.md)
- [NNUE](evaluation/nnue.qmd)
- [The accumulator](evaluation/accumulator.md)
- [Piece-square inputs](evaluation/piece-square-inputs.md)
- [King-relative inputs](evaluation/king-relative-inputs.md)
- [Threat inputs](evaluation/threat-inputs.md)
- [Factorization](evaluation/factorization.md)
- [Activation](evaluation/activation.md)
- [Hidden layers](evaluation/hidden-layers.md)
- [Quantization](evaluation/quantization.md)
- [Expected score, payoff, and centipawns](evaluation/expected-score.md)

### Training

- [Bootstrapping from PeSTO](training/bootstrapping-from-pesto.md)
- [Learning from Lc0](training/learning-from-lc0.md)
- [Labels](training/labels.md)
- [Loss and optimizer](training/loss-and-optimizer.md)

### Search

- [Terminal positions](search/terminal-positions.md)
- [Endgame tablebases](search/endgame-tablebases.md)
- [Alpha-beta](search/alpha-beta.md)
- [Iterative deepening](search/iterative-deepening.md)
- [The transposition table](search/transposition-table.md)
- [Static exchange evaluation](search/static-exchange-evaluation.md)
- [Move ordering](search/move-ordering.md)
- [Move histories](search/move-histories.md)
- [Quiescence search](search/quiescence-search.md)
- [Null windows](search/null-windows.md)
- [The null move](search/null-move.md)
- [Pruning](search/pruning.md)
- [Reductions and extensions](search/reductions-and-extensions.md)
- [Correction history](search/correction-history.md)
- [Lazy SMP](search/lazy-smp.md)
- [Time management](search/time-management.md)

### Tuning

- [Tuning hand-crafted evaluations](tuning/hand-crafted-evaluations.md)
- [SPSA](tuning/spsa.md)

### Trials

- [Games between engines](trials/games-between-engines.md)
- [Matches](trials/matches.md)
- [Duels](trials/duels.md)
- [SPRT](trials/sprt.md)

:::

::::
