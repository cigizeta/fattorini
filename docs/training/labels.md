---
title: Labels
---

A network learns to predict a number for each position: its label. In Fattorini, as in Lc0, the label is an expected payoff for the side to move, from -1 to 1. A game offers two estimates of it: the evaluation the teacher's search gave the position, and the payoff the game actually ended with. Neither is the truth, and the label blends the two.

## Reading a teacher

The teacher must provide an expected payoff Q. Lc0 provides it already. PeSTO provides an evaluation in centipawns, and Q is computed from it. An evaluation of d centipawns has the expected score E and the expected payoff Q given by:

```
E = 1 / (1 + 10 ** (-d / 400))
Q = 2 × E - 1
```

## The two estimates

The teacher's evaluation is precise but biased: the search saw only so far, and its evaluation function errs in its own consistent ways. A network trained on evaluations alone learns those errors, and can be no better than its teacher.

The game's payoff is unbiased but noisy: it is the truth about one game, decided by every move played after the position, mistakes included. A position played from a fair start may be won, drawn, or lost, and a network trained on payoffs alone needs many games to average the noise away.

## Blending

Write z for the game's payoff. The label is a weighted mean of Q and z, with a weight λ between 0 and 1:

```
label = λ × Q + (1 - λ) × z
```

At λ = 1 the network learns its teacher's Q; at λ = 0, the game's payoff. Lc0 trains its own networks on the same blend.

A proven result is not blended. A forced mate the search found, or a position a tablebase solves, has a known game-theoretic value, and its label is that value, +1, 0, or -1: mixing a certainty with an estimate only adds noise.

## Choosing the weight

The best λ is the one whose blend lands closest to the truth. Suppose Q and z are each the truth v plus an error, the two errors independent of each other and of v. The blend is then closest to v when each estimate is weighted inversely to the variance of its error, and since the covariance of Q and z is the variance of v, that weight can be measured from the games alone:

```
λ = (Var(z) - Cov(Q, z)) / (Var(Q) + Var(z) - 2 × Cov(Q, z))
```

The best λ is not the same throughout a game. Early, the payoff is far off, many moves and mistakes away, while near the end it is close; and the teacher's evaluation, too, grows more reliable as positions simplify. So λ is measured separately by progress, the fraction of the game's searched positions played before the position, in ten buckets, and a position's λ is read off a polyline through the ten values. Each value is clamped to [0, 1]: above 1 the teacher's Q is squeezed toward 0, which no blend corrects.

The shape depends on the teacher. A weak, overconfident teacher, as PeSTO, gets a λ that falls toward the payoff as the game goes on; an accurate teacher, as Lc0, gets a λ that rises to 1, its late Q as good as the payoff and less noisy.

The measurement is a guide, not a proof. A game's length depends on its result, so buckets by progress are partly selected by the payoff; and the search and the game share errors, the same engine playing both. The values are a shape, judged in play.

## The side to move

Every input of the network is relative to the side to move: its own pieces and the opponent's, never White's and Black's. The label is too. The same game's payoff, +1 for White, is +1 in the positions where White is to move and -1 where Black is.

## In Fattorini

Lc0's Q is stored in the self-play format as centipawns, written through Lc0's own curve, an arctangent, `d = 90 × tan(1.5637541897 × Q)`, and read back through the same curve, so the label gets Q exactly. PeSTO's evaluations, and those of Fattorini's own networks, are read through the logistic in Elo's unit.

A tablebase labels every position with six pieces or fewer, under the fifty-move rule, whatever the search or the game said.

The polyline is measured once per corpus, on every position of its training set, and kept beside it. Positions whose evaluation is already a certainty, a mate or a tablebase win or loss that the game confirmed, are left out of the measurement.
