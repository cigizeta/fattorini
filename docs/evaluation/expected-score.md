---
title: Expected score, payoff, and centipawns
---

An evaluation says who stands better, and by how much. There are three common ways to say it.

## Three ways to say who stands better

The expected score is the result a side can expect from a position: a win counts 1, a draw 1/2, and a loss 0, so the expected score lies between 0 and 1. It is the measure of the [Elo rating system](https://en.wikipedia.org/wiki/Elo_rating_system), and of every match between two engines.

The expected payoff counts the same results differently: a win 1, a draw 0, and a loss -1, as game theory counts the payoff of a [zero-sum game](https://en.wikipedia.org/wiki/Zero-sum_game), so the expected payoff lies between -1 and 1. It says the same as the expected score, on another scale: the expected payoff is twice the expected score, minus 1. It is the measure of engines that search with MCTS, such as Lc0.

Centipawns are hundredths of a pawn: an evaluation of +1.00 says that the side to move stands as well as if it had an extra pawn. They are the unit chess players read, and the unit the search works in.

Since NNUEs were introduced, though, nobody knows anymore what a centipawn is. A hand-crafted evaluation is a linear combination of terms, and one of them is material: a pawn is worth 100 by definition, and every other weight is measured against it. A network has no such term. Its evaluation is a single number learned from data, and a centipawn is whatever the network says it is: engines differ, and so may two networks of the same engine, unless their training ties the number to something that can be measured.

## The logistic curve in Elo's unit

Fattorini ties centipawns to expected score with the Elo formula. A rating gap of d points gives the stronger player the expected score

```
E = 1 / (1 + 10 ** (-d / 400))
```

and Fattorini applies the same formula to an evaluation of d centipawns. Intuitively, we assume that an advantage of d centipawns implies a rating gap of d points.

Notice that the formula can be rewritten:

```
E = 1 / (1 + 10 ** (-d / 400))
  = 1 / (1 + (e ** (log 10)) ** (-d / 400))
  = 1 / (1 + e ** (-d × log 10 / 400))
  = 1 / (1 + e ** (-d / S))
```

where [e](https://en.wikipedia.org/wiki/E_(mathematical_constant)) is Euler's number and `S = 400 / log 10`, about 173.7 centipawns. The last line is the [logistic function](https://en.wikipedia.org/wiki/Logistic_function) of d / S.

The expected score corresponding to d = 100 centipawns is approximately 64%:

```
E = 1 / (1 + 10 ** (-100 / 400))
  = 1 / (1 + 10 ** (-1 / 4))
  ≈ 1 / (1 + 0.562)
  ≈ 0.640
```

The choice of S is a convention, not a measurement. A different value of S would give an equally good network, only with its evaluations in a different unit. Elo's unit was chosen because it gives centipawns a meaning chess players already know. Playing strength does not depend on it: the search's parameters measured in centipawns, such as its pruning margins, are tuned afterwards, in whatever unit the network speaks.

No finite evaluation gives an expected score of 1: a won position is worth a very large evaluation, never an infinite one. The engine clamps a network's evaluation to 128 pawns, above the largest material advantage chess allows (103 pawns: nine queens, two rooks, two bishops, and two knights against a bare king) and far below the evaluations of a forced mate or a tablebase result, so that no evaluation is mistaken for a proven one.
