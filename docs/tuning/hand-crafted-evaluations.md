---
title: Tuning hand-crafted evaluations
---

A hand-crafted evaluation has hundreds of weights, and nobody can set them all by hand. Its weights could be tuned by playing games, as the chapter on SPSA does for the search, but every step would then cost thousands of games. An evaluation allows something much cheaper: it makes a claim about each position, and a claim can be checked against what happened in the game the position came from. Tuning then becomes a fit: choose the weights whose evaluations best predict the results of a large set of games. The method is widely known as Texel tuning. Texel is a chess engine, and its author first described the method.

## The problem

Take many positions from games, each labeled with the result of its game: 1 if White won, 1/2 for a draw, and 0 if Black won. The evaluation, from White's side, turns into an expected score through the Elo formula, as in the chapter on expected score. The error of a set of weights is the mean of the squared differences between expected scores and results, the [mean squared error](https://en.wikipedia.org/wiki/Mean_squared_error):

```python
def expected_score(evaluation):
    return 1 / (1 + 10 ** (-evaluation / 400))

def error(weights, data):
    total = 0.0
    for position, result in data:
        evaluation = evaluate(weights, position)
        total += (result - expected_score(evaluation)) ** 2
    return total / len(data)
```

Here `evaluate` is the hand-crafted evaluation, with its weights passed in, so that the tuner can change them. Tuning means finding the weights with the smallest error. The formula fixes the unit, so no weight is held at 100: a pawn ends worth whatever the data says, near 100 since the unit is Elo's. The problem has no single solution method; the rest of this chapter covers the choices that a solution must make, and two ways to solve it.

## Quiet positions

A static evaluation cannot see a piece about to be captured. A position taken in the middle of an exchange is labeled with a result that the evaluation cannot explain, and the fit bends the weights to explain it anyway. Tuners therefore keep only quiet positions. Definitions vary; a simple and precise one uses the game itself: a position is quiet when its side to move is not in check and the next move of the game is not a capture.

The positions should also be varied. A million positions from a few openings teach the weights about those openings, not about chess. Tuners take a few positions from each of many games, played by engines of similar strength, and skip the opening moves, which come from books rather than from play.

## Results as labels

A result labels every position of its game, including the early ones that barely decided it. A position from the opening of a game that White won is labeled a win, though it may have been equal. The labels are therefore noisy, and only a large number of positions averages the noise out.

The alternative is to label each position with the score of a deeper search, turned into an expected score through the same formula. Each position then gets a label of its own, closer to its true worth, though still only as good as the search that gave it. Many tuners blend the two. The same choice returns, with more at stake, when networks are trained, as the chapter on labels explains.

## Coordinate descent

The first solver was [coordinate descent](https://en.wikipedia.org/wiki/Coordinate_descent) in its simplest form, one weight at a time with a step of one. It tries to move each weight by one in either direction, keeps any move that lowers the error, and sweeps through all the weights again until no move helps:

```python
def coordinate_descent(weights, data):
    best = error(weights, data)
    improved = True
    while improved:
        improved = False
        for i in range(len(weights)):
            for step in (1, -1):
                weights[i] += step
                e = error(weights, data)
                if e < best:
                    best = e
                    improved = True
                    break
                weights[i] -= step
    return weights
```

Here `error` is the function above. Coordinate descent needs nothing from the evaluation but its value, so it tunes any evaluation, and it needs no mathematics. It is slow, though: every try evaluates every position again, and a sweep makes two tries for each weight.

## Gradient descent

Coordinate descent learns about one weight at a time. [Gradient descent](https://en.wikipedia.org/wiki/Gradient_descent) learns about all of them at once: one pass over the positions gives the gradient, the slope of the error with respect to each weight, and every weight then moves a little against its slope:

```python
def gradient_descent(weights, data, rate, steps):
    for _ in range(steps):
        slopes = gradient(weights, data)
        for i in range(len(weights)):
            weights[i] -= rate * slopes[i]
    return weights
```

Here `gradient` is the hard part. The slope runs backward from the error, through the expected score and every term of the evaluation, to each weight: that is [backpropagation](https://en.wikipedia.org/wiki/Backpropagation). Developers either derive it by hand, a painful computation for any term more complex than a sum, or rewrite the evaluation in a framework such as PyTorch, which derives it for them. Either way, every term needs a slope, so a table lookup, such as a king safety table, must first become a smooth curve.

A pass costs about as much as one try of coordinate descent, but it moves every weight at once, so the fit takes far fewer passes. Tuners now use an optimizer such as AdamW instead of the fixed rate above, and the weights end as fractions, rounded to integers once the fit is done.

Mean squared error is not the only choice of error. Cross entropy, the loss of the chapter on loss and optimizer, fits as well, and its gradient is simpler.

## Overfitting

With enough weights, a fit learns its positions rather than chess. A rare piece-square entry, such as a king on a8 in the middlegame, may appear in a handful of positions, and the fit will set it to whatever explains those few results. This is [overfitting](https://en.wikipedia.org/wiki/Overfitting). Tuners hold out a set of positions that the fit never sees and watch its error: when the error on the held-out set stops falling while the error on the fitted set keeps falling, the fit has started to learn noise.

## Checking with games

A lower error does not prove a stronger engine. The fit measures how well the evaluation predicts results, while strength depends on how the search uses the evaluation. The tuned weights are therefore tested the same way as any other change: by playing games against the old weights, until a test such as SPRT decides.
