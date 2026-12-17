---
title: Loss and optimizer
---

Training shows the network a position and its label, measures how far the network's output is from the label, and moves every weight a little in the direction that shrinks the error. The loss is that measure; the optimizer decides how far each weight moves.

## The loss

The network outputs an evaluation y, in centipawns, while its label t is an estimate of the expected payoff, from -1 to 1. The two are compared on the scale of expected scores, from 0 to 1: the evaluation through the logistic with scale S, the label through a shift.

```
E = sigma(y / S)
T = (t + 1) / 2
loss = -(T × log(E) + (1 - T) × log(1 - E))
```

This is binary cross entropy. Its gradient with respect to the evaluation is simple:

```
∂loss / ∂y = (E - T) / S
```

The push is proportional to the error in expected score, never larger than 1/S, and never zero while the prediction is wrong. A squared error on centipawns would push hardest on the positions that matter least, the lopsided ones, whose evaluations run into thousands of centipawns while their expected score barely moves. Cross entropy instead treats a lost position as lost, whatever its margin.

A decisive label, 1 or -1, has no finite optimum: E reaches 1 only as y grows without bound. The gradient fades as E approaches 1, so the network is pushed ever more weakly toward ever larger evaluations, and the push is soon smaller than that of any position still in doubt.

## The optimizer

Training uses [AdamW](https://en.wikipedia.org/wiki/Stochastic_gradient_descent#Adam), the most common optimizer for neural networks. Its learning rate follows a schedule over a budget fixed in advance. It rises linearly from almost zero during a short warmup, since the optimizer's first steps, taken before it has seen many gradients, would jolt every weight at once. It then falls geometrically, by the same factor each step, from a first rate to a final one at the last step. Early steps cross the landscape; late steps settle into a minimum.

Since the rate depends on where a step lies in the budget, the budget is fixed before training starts, and the network is not simply taken at the last step. Checkpoints are saved along the second half of the fall, and the best of them is chosen by playing them against each other in a round-robin tournament.

## Bounding the accumulator

The engine runs the network on small integers, and a weight too large for its integer type at the smallest usable scale cannot be quantized at all. Training rules this out by construction: after every optimizer step, each weight of the accumulator is clamped within a bound. The bound is chosen from the worst case: every active row at the bound, summed, must still fit the engine's integers. That worst case is far above what trained weights reach, so the bound constrains nothing in practice: it is a guarantee, not a regularizer. With factorization, a row is the sum of its factor and its residual, each clamped within the bound, so the worst case counts each row twice. The hidden layers need no bound: each gets a scale of its own after training, from its largest weight, and their sums have room to spare.
