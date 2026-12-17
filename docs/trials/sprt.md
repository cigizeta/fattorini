---
title: SPRT
---

A duel asks which engine is stronger. The [sequential probability ratio test](https://en.wikipedia.org/wiki/Sequential_probability_ratio_test), SPRT, asks a narrower question, chosen before the games start: is the challenger at least some number of Elo stronger, or is it not? Like a duel, it checks after every game or pair and stops as soon as the evidence is enough. Unlike a duel, it never ends undecided: it always accepts one answer or the other, and it can say in advance how often each answer will be wrong.

## Two hypotheses

An SPRT assumes, in turn, two hypotheses about the challenger:

- H0: it is elo0 stronger than the champion, often 0: the two engines are equally strong.
- H1: it is elo1 stronger, the smallest gain worth having, such as 2 or 5 Elo.

Differences between elo0 and elo1 matter little to the test: it answers which of the two the games are closer to. A challenger that is truly 1 Elo stronger, with elo0 at 0 and elo1 at 2, may be accepted or rejected, and either answer is acceptable, since the gain is too small to care about.

Two error rates are chosen with the hypotheses: α, the chance of accepting H1 when H0 is true, and β, the chance of accepting H0 when H1 is true. Values of 5% for both are common.

## The log-likelihood ratio

After each pair, the test computes the log-likelihood ratio, or LLR, of the games played so far:

```
LLR = log(P(games | H1) / P(games | H0))
```

P(games | H1) is the probability of those exact games if H1 holds, and P(games | H0) the same if H0 holds. Neither is the probability of a hypothesis: the test never says how likely H1 is, only how much better it explains the games than H0. The ratio grows when the games favor H1 and shrinks when they favor H0. Each pair multiplies both probabilities by its own, so the logarithm turns the product into a sum, and the test keeps a running total.

The exact likelihood of a sequence of pairs depends on how often each of the five pair results occurs, which neither hypothesis says. A common approximation treats the mean pair score as normal, with the variance measured from the pairs themselves. The LLR is then a simple function of the mean, the variance, and the champion's expected scores under the two hypotheses:

```python
def expected_score(elo):
    return 1 / (1 + 10 ** (-elo / 400))

def llr(pair_points, elo0, elo1):
    scores = [points / 2 for points in pair_points]  # the champion's
    n = len(scores)
    mean = sum(scores) / n
    variance = sum((s - mean) ** 2 for s in scores) / n
    s0 = expected_score(-elo0)  # the champion's score under H0
    s1 = expected_score(-elo1)  # the champion's score under H1
    return (s1 - s0) * (2 * mean - s0 - s1) * n / (2 * variance)
```

The champion's expected scores take the hypotheses' Elo with a minus sign, since each hypothesis says how much stronger the challenger is. The LLR is positive when the mean lies closer to s1 than to s0, and it grows with the number of pairs and with how far the mean is from the midpoint.

## The two bounds

The test stops when the LLR leaves a band between two bounds, fixed by the error rates:

```
lower = log(β / (1 - α))
upper = log((1 - β) / α)
```

Above the upper bound, the test accepts H1: the challenger is elo1 stronger. Below the lower bound, it accepts H0. With α and β both 5%, the bounds are about -2.94 and +2.94.

Unlike the duel's bar, these bounds account for checking after every pair: the error rates hold for the test as a whole, however long it runs. That is the point of a sequential test built on the likelihood ratio. Neither does the test need a cap: it ends with probability one, though a challenger lying between elo0 and elo1 can take many games to decide.

## Choosing the hypotheses

The hypotheses set what a test costs. A test runs longest when the truth lies between elo0 and elo1, and the closer the two hypotheses are, the longer that is: halving the gap between them roughly quadruples the games. Testing for gains of 2 Elo against 0 takes tens of thousands of games, while 0 against 10 takes a few thousand.

So the hypotheses follow what is expected and what is affordable. A mature engine, whose changes gain a few Elo at most, needs a narrow gap and many games. A young engine, whose changes often gain dozens of Elo, can test against a wide gap and decide quickly, at the price of rejecting smaller real gains.

## Compared with the duel

Both trials stop as soon as the evidence allows. The duel needs no margin, but it may end drawn, and its error rate over the whole duel comes from simulation. The SPRT needs a margin chosen in advance, but it always decides, and its error rates follow from its bounds, closely if not exactly. The duel answers which engine is stronger; the SPRT answers whether the challenger gained at least what was asked of it.