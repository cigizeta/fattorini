---
title: Hidden layers
---

After the activation, a few small dense layers turn the accumulator's outputs into an evaluation. Each is a matrix multiplication followed by a bias, computed with scalar multiplications; each but the last is followed by a clipped ReLU. The last gives one number: the evaluation.

## Small by design

The accumulator is updated move by move, but the layers after it are computed in full at every evaluation. They must therefore stay small. With D = 512 and a squared clipped ReLU, the first hidden layer reads 2 × D = 1,024 values; at a width of 16 it takes 1,024 × 16 = 16,384 scalar multiplications, while the layers after it take a few hundred. The first hidden layer is where the cost lies, and why its width is small.

Small layers are enough because the accumulator has already done most of the work. Nearly all the network's weights sit in its rows; the hidden layers combine the outputs, they do not read the board.

## In Fattorini

Fattorini uses king-relative inputs, with two hidden layers of 16 and 32 values:

```
(N +> D) * 2 -> 16 -> 32 -> 1
```

Networks with piece-square inputs often have no hidden layer at all, the activation's output going straight to the evaluation:

```
(N +> D) * 2 -> 1
```
