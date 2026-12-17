---
title: SPSA
---

A search has parameters too: pruning margins, reduction tables, the share of the clock to spend on a move. Unlike the weights of an evaluation, they make no claim about any single position, so there is nothing to fit them to. They matter only through the engine's strength, and only games measure strength. A game, though, is a poor measurement: its result is one of three values, and it depends on luck as much as on the parameters. [SPSA](https://en.wikipedia.org/wiki/Simultaneous_perturbation_stochastic_approximation), simultaneous perturbation stochastic approximation, tunes every parameter at once from such results, a pair of games at a time.

## One parameter at a time

The obvious method tunes one parameter at a time. Play a match between the engine with the parameter a little higher and the engine with it a little lower, and move the parameter toward the winner. Then do the same for the next parameter, and sweep again.

The method is sound but expensive. Two values a little apart differ by a few Elo at most, and a match needs thousands of games to tell a few Elo from luck. Each step of each parameter costs such a match. Worse, the parameters interact: a wider futility margin changes which nodes the null move sees, so the best value of one moves when another moves, and the sweeps must repeat.

## Every parameter at once

SPSA perturbs every parameter at once, each in a random direction. With theta the current values and Delta a random sign, +1 or -1, for each parameter, it builds two engines: one plays theta + `c` × Delta, the other theta - `c` × Delta, where `c` is a small perturbation. The two play a pair of games on one opening, each with White once. If the plus engine wins the pair, every parameter moves in the direction its sign pointed; if it loses, the other way; a drawn pair moves nothing.

A single pair says almost nothing, but the signs make the pairs add up. A parameter that does not matter receives pushes whose direction is random, and they cancel over many pairs. A parameter that matters wins more pairs on its better side, whatever the other signs, so its pushes lean one way and it drifts there. Every pair, however many parameters there are, estimates the slope of strength along all of them at once: this is the simultaneous perturbation of the name. The estimate is noisy, and the stochastic approximation of the name is the method that turns many noisy estimates into a steady approach to the best values: small steps, shrinking over the run.

A round, one pair of games and one update, uses two distances. The perturbation, written `c`, sets how far apart the two engines play: it serves the measurement. The step, written `a`, sets how far theta moves after the pair: it serves the update.

It would seem natural to move theta by `c` as well, all the way to the side that won. That fails because one pair is mostly luck. The better side of a few Elo wins a pair barely more often than it loses one, so a theta that jumped by `c` after every decisive pair would wander as far as the perturbation itself and never settle. The step `a` is therefore a small fraction of the perturbation `c`: no single pair moves theta far, and only the lean of hundreds of pairs, which luck does not share, adds up to a real move.

In code, a round is:

```python
import random

def spsa_round(theta, c, a, play_pair):
    signs = [random.choice((1, -1)) for _ in theta]
    plus = [value + c * sign for value, sign in zip(theta, signs)]
    minus = [value - c * sign for value, sign in zip(theta, signs)]
    result = play_pair(plus, minus)
    return [value + a * result * sign for value, sign in zip(theta, signs)]
```

Here `play_pair` plays the two games and returns the plus engine's wins minus its losses: 2, 1, 0, -1, or -2. Each parameter moves by the step `a`, times the result, in the direction of its sign. A run is many such rounds, each from the theta the last one returned.

For simplicity, the snippet keeps `c` and `a` fixed, and the same for every parameter. A real tuner does neither. It gives each parameter its own, since the parameters live on different scales: a margin in centipawns, a fraction of the clock. And it shrinks both as the run goes on, as the next section explains.

## Shrinking as the run goes on

The perturbation and the step both shrink as the run goes on, but not at the same rate. At round k, counted from 0 over a run of N rounds, they are

```
c_k = c / (k + 1) ** 0.101
a_k = a / (N / 10 + k + 1) ** 0.602
```

with exponents that the method's theory prescribes. The term N / 10 keeps the first steps from being much larger than the rest.

The perturbation shrinks slowly, by a factor of two or three over a whole run. It cannot shrink much: two engines that differ by too little play as equals, and their pairs measure only luck. It is therefore chosen so that the plus and the minus engines differ by a few Elo, enough to show in the results, too little to play much worse than theta.

The step shrinks faster, so that the run settles. Early steps are large, to cross the range of values quickly; late steps are small, so that theta stops wandering and settles where the pairs have led it. Each parameter's step is set in proportion to its own perturbation, so that the same proportion serves every parameter, whatever its scale.

## Ranges and integers

Each parameter has a range, and both the played values and theta are clipped to it, so that no engine plays a margin below zero or a fraction of the clock above one. The range also bounds what the tune can find, so it is set wide: a value that settles against an edge of its range means the range was too narrow.

Theta is kept as real numbers, since its steps are much smaller than one. A parameter that the engine needs as an integer, such as a margin in centipawns, is rounded when the engine plays it, and only then.

## The length of a run

The pairs are noisy, and most are drawn, so a run needs many of them: tens of thousands of games for a dozen parameters. The games are short, at a fast time control, to play that many; the parameters are then assumed to suit longer games as well. A run that ends with its values still drifting was too short, and the next run can start from where it ended.

Time management is tuned the same way, with its own run. Its parameters matter only under a clock, so its games must be played with a real clock, never at a fixed depth or a fixed number of nodes.

In principle, one run could tune the search and the time management together. In practice, they are tuned apart and in order: the search first, then the time management with the tuned search. They are tuned apart because every parameter adds noise to the others: the result of a pair reflects all the signs at once, so each parameter's lean is harder to see among more of them. They are tuned in that order because the two depend on each other mostly one way: when to stop depends on how the search behaves, through how quickly its best move settles, while how far to prune barely depends on how long the engine thinks.

## Checking with games

A tune's final values are an estimate, like the weights of the previous chapter. They are tested the same way as any other change: by playing games against the old values, until a test such as SPRT decides.
