---
title: Games between engines
---

Every change to an engine, whether to its evaluation, its search, or its clock, is judged the same way in the end: by games against another engine, often the same engine before the change. The engine to beat is the champion, and the engine under test is the challenger. The champion always comes first and the challenger second, and every score in this part is the champion's, so a positive difference in Elo means the champion is stronger. The next three chapters describe three trials, the match, the duel, and SPRT, which differ in when they stop and in what they conclude. They play their games the same way, though, and read the results on the same scale. This chapter describes what they share: how to make the games fair, and what their score means.

## Openings

An engine searching the same position with the same settings plays nearly the same move every time. Two engines that start every game from the initial position would replay a handful of games over and over, and the trial would measure those few games rather than the engines. Each game therefore starts from a different position, taken from an opening book: a list of positions a few moves into the game, each reached by play that humans or engines consider sound.

Balanced books, whose positions are roughly equal, produce many draws between strong engines. A draw says little about which engine is stronger, so a trial of mostly draws needs many games to decide anything. Unbalanced books instead start from positions that give one side a clear but not decisive edge. The side with the edge usually wins or draws, and what separates the engines is how often each converts the edge, and how often each holds the worse side. Fewer games end drawn, and each game says more.

## Pairs

A position from a book is never perfectly equal, and an unbalanced one is unequal by design. Each opening is therefore played twice, with the colors reversed: each engine plays both sides of it. The edge of the opening then cancels, and what remains is the difference between the engines.

The two games of a pair share an opening, so they are not independent: the side with the edge tends to win both times, and the pair ends one game each more often than two independent games would. A trial counts its result by pairs, not by games. A pair has five outcomes for the champion: 0, 1/2, 1, 3/2, or 2 points.

## Equal footing

Both engines must play under the same conditions, or the trial measures the conditions. They get the same time control, the same size of transposition table, and the same number of threads. They run on the same machine, and the machine runs nothing else: a build or a training job beside the games slows the engines unevenly, and their clocks punish it.

Fast time controls, a few seconds a game, make thousands of games affordable. The result is assumed to hold at longer time controls too, which is usually true but not always: a change that saves time helps most when time is short. The games can also replace the clock with a fixed depth or a fixed number of nodes. Such games are reproducible and independent of the machine's load, which suits a change to the search, but they cannot judge a change to time management, which matters only under a clock.

## Adjudication

Some games may end before checkmate or a draw by the rules, to save time. Common rules are: an endgame tablebase gives the result as soon as few enough pieces remain; a game is won when both engines report a score above some margin, say six pawns, for several moves in a row; and a game is drawn when both report a score near zero for many moves past the opening. Each rule assumes that the engines would have reached the predicted result, which is almost always true and occasionally not. Whether to adjudicate is a trade between the time saved and the games misjudged; the trials hold either way.

## The score in Elo

The score of a set of games is the share of the points the champion won: wins plus half the draws, divided by the games. The Elo formula, read backward, turns a score s into a rating difference:

```
d = -400 × log10(1 / s - 1)
```

A score of 0.5 gives 0 Elo, and a score of 0.64 gives about 100. Near an equal score, one Elo moves the score by about 0.0014, so the small differences that most changes make are small differences in score, which only many games can tell from luck.

## The error

A score is a measurement, and it comes with an error. The games are a sample of the games the two engines could play, and another sample would score differently. The sample is the pairs: each pair's points, from 0 to 2, halved into a score from 0 to 1. The standard error of the mean of those scores measures how far the score could be from the truth, and 1.96 standard errors on either side cover the truth 95% of the time. Divided by how much one Elo moves the score, that margin becomes an error in Elo, and the result reads as, say, +12 ± 5:

```python
import math

def elo(score):
    return -400 * math.log10(1 / score - 1)

def elo_with_error(pair_points):
    scores = [points / 2 for points in pair_points]
    n = len(scores)
    mean = sum(scores) / n
    variance = sum((s - mean) ** 2 for s in scores) / n
    error = 1.96 * math.sqrt(variance / n)
    score_per_elo = math.log(10) / 400 * mean * (1 - mean)
    return elo(mean), error / score_per_elo
```

Draws narrow the error: a drawn game scores 1/2, close to the mean, so games with many draws give pair scores that vary less. Counting by pairs keeps the error honest: pairs that split one game each vary less than two independent games, and counting games as independent would ignore that, giving an error larger or smaller than the truth depending on how the pairs behave.

The error narrows only with the square root of the games: half the error takes four times as many. With half the games drawn, an error of 5 Elo takes about ten thousand games.
