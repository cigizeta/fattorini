---
title: Expected score, payoff, and centipawns
---

An evaluation says who stands better, and by how much. There are three common ways to say it.

## Three ways to say who stands better

The expected score is the result a side can expect from a position: a win counts one, a draw one half, and a loss zero, so the expected score lies between zero and one. It is the measure of the [Elo rating system](https://en.wikipedia.org/wiki/Elo_rating_system), and of every match between two engines.

The expected payoff counts the same results differently: a win one, a draw zero, and a loss minus one, as game theory counts the payoff of a [zero-sum game](https://en.wikipedia.org/wiki/Zero-sum_game), so the expected payoff lies between minus one and one. It says the same as the expected score, on another scale: the expected payoff is twice the expected score, minus one. It is the measure of engines that search with MCTS, such as Lc0.

Centipawns are hundredths of a pawn: an evaluation of +1.00 says that the side to move stands as well as if it had an extra pawn. They are the unit chess players read, and the unit the search works in.

## The logistic curve in Elo's unit

Fattorini ties centipawns to expected score with the Elo formula. A rating gap of d points gives the stronger player the expected score

```
E = 1 / (1 + 10 ** (-d / 400))
```

and Fattorini applies the same formula to an evaluation of d centipawns. Intuitively, we assume that an advantage of d centipawns implies a rating gap of d points.

Notice that the formula can be rewritten:

```
E = 1 / (1 + 10 ** (-d / 400))
  = 1 / (1 + (e ** (ln 10)) ** (-d / 400))
  = 1 / (1 + e ** (-d × ln 10 / 400))
  = 1 / (1 + e ** (-d / S))
```

where [e](https://en.wikipedia.org/wiki/E_(mathematical_constant)) is Euler's number and `S = 400 / ln 10`, about 173.7 centipawns. The last line is the [logistic function](https://en.wikipedia.org/wiki/Logistic_function) of d / S.

The expected score corresponding to d = 100 centipawns is approximately 64%:

```
E = 1 / (1 + 10 ** (-100 / 400))
  = 1 / (1 + 10 ** (-1 / 4))
  ≈ 1 / (1 + 0.562)
  ≈ 0.640
```

The choice of S is a convention, not a measurement. A different value of S would give an equally good network, only with its evaluations in a different unit. Elo's unit was chosen because it gives centipawns a meaning chess players already know. Playing strength does not depend on it: the search's parameters measured in centipawns, such as its pruning margins, are tuned afterwards, in whatever unit the network speaks.

No finite evaluation gives an expected score of one: a won position is worth a very large evaluation, never an infinite one. The engine clamps a network's evaluation to 128 pawns, above the largest material advantage chess allows (103 pawns: nine queens, two rooks, two bishops, and two knights against a bare king) and far below the evaluations of a forced mate or a tablebase result, so that no evaluation is mistaken for a proven one.
