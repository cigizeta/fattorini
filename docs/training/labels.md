---
title: Labels
description: TO BE FILLED
---

TO BE FILLED

## Reading a teacher

A teacher has its own centipawns, and its own curve. Lc0 thinks in expected payoffs, and reports them as centipawns through a curve of its own, an arctangent: d = 90 × tan(1.5637541897 × q), with d in centipawns and q the expected payoff. Fattorini reads Lc0's evaluations back through the same curve, so a label gets Lc0's expected payoff exactly.

A teacher's centipawns need not mean what a network's do. In shallow self-play, a pawn up converts far more reliably than in strong play, so a self-play teacher's evaluations are read through a curve fitted on its own games: the arctangent whose expected payoff at one pawn best matches the games' results. A teacher that speaks a network's centipawns, as Fattorini's own networks and the hand-crafted evaluation PeSTO do, is read through the logistic in Elo's unit, with no fitting.

The arctangent has one property the logistic lacks: its tail falls slowly, so large advantages stay apart. Through the logistic, a queen up and a queen and a rook up are both nearly certain wins, and nearly the same label; through an arctangent, they remain distinct.
