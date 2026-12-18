---
title: Duels
---

A duel asks the simplest question a trial can ask: which of two engines is stronger. It does not ask by how much, so it needs no difference in Elo set in advance. It plays pair after pair, checks the score after each, and stops as soon as one engine is clearly ahead; if neither pulls ahead within a cap on the number of pairs, the duel is drawn. This book calls it a duel to tell it apart from the match, which plays a fixed number of games, and from SPRT, the next chapter, which needs a margin in Elo.

## The rule

After P pairs, let S be the champion's score, the mean of its scores in the pairs, each from 0 to 1, and sigma the standard deviation of those scores. If the engines were equal, S would wander around 0.5, with a standard error of sigma / sqrt(P). The champion wins once its score is C standard errors above even:

```
S > 0.5 + C × sigma / sqrt(P)
```

The challenger wins by the same rule from its own side, once 1 - S is past the same bar. The constant C sets how far luck alone must carry an engine to win: the larger C, the rarer a false winner, and the longer a duel between engines that really differ.

```python
import math

def verdict(pair_points, c, max_pairs):
    n = len(pair_points)
    scores = [points / 2 for points in pair_points]
    mean = sum(scores) / n
    padded = scores + [0.0, 1.0]  # one pair lost 0-2, one won 2-0
    centre = sum(padded) / len(padded)
    variance = sum((s - centre) ** 2 for s in padded) / len(padded)
    bar = 0.5 + c * math.sqrt(variance) / math.sqrt(n)
    if mean > bar:
        return "the champion wins"
    if 1 - mean > bar:
        return "the challenger wins"
    if n >= max_pairs:
        return "drawn"
    return None  # play another pair
```

## Checking after every pair

A match checks its score once, at the end. A duel checks it against the bar after every pair, and every check is another chance for luck to cross it. Each check alone is unlikely to mislead, but the chances add up, and over enough checks a constant bar is crossed by luck alone, even between equal engines: however long a duel runs, the random wanderings of the score eventually reach any fixed number of standard errors.

The cap is what keeps the duel honest. With a cap on the pairs, the number of checks is bounded, and so is the chance that luck crosses the bar at one of them. The cap and C are therefore chosen together, and the chance of a false winner is measured over the whole duel, not over one check: simulated duels between equal engines show how often one of them wins anyway.

The cap also sets the cost of a duel between nearly equal engines, which plays to the cap and ends drawn. A duel between engines far apart ends long before.

## Two safeguards

Early in a duel, sigma rests on very few pairs. If the first three pairs all end 2-0, their spread is zero, and the bar falls to 0.5: three lucky pairs would win the duel. The snippet guards against this by adding two imaginary pairs to the spread, one lost 0-2 and one won 2-0, but not to the score. They keep sigma away from zero while the pairs are few, and their weight fades as real pairs accumulate. With them, a duel cannot be won in fewer than a handful of pairs, however one-sided.

The second safeguard saves time rather than accuracy. Late in a duel, the remaining pairs may be too few for either engine to reach its bar, even if it won every one of them. Playing them on cannot change the verdict, so the duel ends drawn at once. Nothing is estimated: the check asks whether any possible outcome of the remaining pairs would cross the bar, so it never stops a duel that could still be won.

## What a duel says

A duel's verdict is one of three: the champion is stronger, the challenger is, or the trial could not tell within its cap. It does not say by how much, though its score, read in Elo with its error as for any games, gives an idea. A drawn duel does not prove the engines equal: they may differ by less than the duel could see.

## In Fattorini

Fattorini decides between engines by duels. The cap is 400 pairs, 800 games, chosen for its cost: a drawn duel takes about as long as one is willing to wait.

C is derived from a chosen probability α: if the two engines were equally strong, the chance that one check would wrongly declare either engine the winner.

Notice that α is the false-positive probability of one check, not of the whole duel. The duel stops at the first check that declares a winner, so its verdict is wrong if any of its checks is, and over many checks the chances add up to more than α.

Between equal engines, the champion's score at a check is roughly normal around 0.5. A false win for the champion is a score more than C standard errors above 0.5, and a false win for the challenger one more than C below, since the challenger's score is 1 minus the champion's. Each has probability α / 2 when

```
C = Phi^-1(1 - α / 2)
```

where Phi is the standard normal's cumulative distribution. Fattorini chooses α = 0.002, so C = Phi^-1(0.999), about 3.09.