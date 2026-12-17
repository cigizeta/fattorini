---
title: Matches
---

A match is the simplest trial: two engines play a number of games fixed in advance. Its score, read in Elo with its error, says which is stronger. A result of +12 ± 5 says that the difference lies between +7 and +17 Elo: both ends are above zero, so the first engine is stronger. A result of +3 ± 5 says that it lies between -2 and +8: zero is inside, so the match cannot tell the engines apart.

## Choosing the length

The length of a match decides the smallest difference it can see. The error shrinks with the square root of the games: a few hundred games leave an error of dozens of Elo, and only thousands bring it down to a few. Most changes to a mature engine are worth a few Elo, so a match of a few hundred games, however carefully played, proves almost nothing about them. The length must be chosen before the games start, from the smallest difference worth detecting, and not extended or cut short by looking at the score as it goes: a match stopped when the score looks good finds winners that luck made.

## Its cost

A match of fixed length plays on after its answer is clear: a change that loses 50 Elo shows it within a few hundred games, and the remaining thousands only confirm it. Sequential trials instead watch the score as it goes, with rules built so that stopping early does not let luck decide, and stop as soon as the evidence is enough, in either direction. The next two chapters describe two of them.
