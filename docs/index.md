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

What follows explains the techniques of a modern chess engine, for anyone wishing to build one of their own. The techniques Fattorini uses are described in full detail; a few others, kept for their history, in lesser detail.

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
- [Move generation](playing-chess/move-generation.md)
- [Making and unmaking moves](playing-chess/making-moves.md)
- [Zobrist hashing](playing-chess/zobrist-hashing.md)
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
- [Alpha-beta](search/alpha-beta.md)
- [Iterative deepening](search/iterative-deepening.md)
- [The transposition table](search/transposition-table.md)
- [Quiescence search](search/quiescence-search.md)
- [Move ordering](search/move-ordering.md)
- [History heuristics](search/history-heuristics.md)
- [Correction history](search/correction-history.md)
- [Null windows](search/null-windows.md)
- [The null move](search/null-move.md)
- [Pruning](search/pruning.md)
- [Static exchange evaluation](search/static-exchange-evaluation.md)
- [Reductions and extensions](search/reductions-and-extensions.md)
- [Lazy SMP](search/lazy-smp.md)
- [Endgame tablebases](search/endgame-tablebases.md)
- [Time management](search/time-management.md)

### Tuning

- [Texel tuning](tuning/texel-tuning.md)
- [SPSA](tuning/spsa.md)

### Trials

- [Matches](trials/matches.md)
- [Duels](trials/duels.md)
- [SPRT](trials/sprt.md)

:::

::::
