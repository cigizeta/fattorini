---
title: The accumulator
---

The accumulator is the first layer of an [NNUE](https://en.wikipedia.org/wiki/Efficiently_updatable_neural_network), and what makes the network fast. The accumulator turns the position into a vector of a few hundred numbers using only additions and subtractions, without a single scalar multiplication.

## A sum of rows

The network describes a position by its features: in the simplest case, one feature for each piece on each square, such as "white knight on f3". A position has a few dozen active features out of hundreds or thousands possible.

Thus, the input vector is (1, N): one entry for each possible feature, 1 if the feature is active in the position and 0 if not, a few dozen ones among hundreds or thousands of zeros.

In a traditional neural network, this input vector would be multiplied by an (N, D) matrix of weights learned in training (D is the layer's width, a design choice such as 512), obtaining a (1, D) result, to which a bias is added. Computing that product takes N × D scalar multiplications, one for each entry of the matrix.

Instead, an NNUE does not compute the multiplication in the naive way: it exploits the many zeros. The same product can be computed by summing the rows of the matrix that correspond to the active features. That sum, plus the bias, is the accumulator's output, a vector of `D` numbers. Fattorini writes the layer as

```
N +> D
```

where `+>` stands for this sum: a table of `N` rows, of which the active ones are summed into `D` numbers. `N` costs memory, not time: an evaluation pays only for the rows it adds.

## Updated move by move

A move changes few features. A quiet move removes one (the piece on its old square) and adds one (the piece on its new square); a capture also removes the captured piece; castling moves two pieces. So the output after a move is the output before it, plus the new rows, minus the old ones: two to four rows, instead of the few dozen that a computation from scratch would sum. This is the "efficiently updatable" of the name.

Search keeps a stack of outputs, one for each position on the line it is exploring, from the root down to the current position. At the root there is no previous output, so the first one is computed from scratch: the bias plus the rows of every active feature. Making a move writes a new output one level down the stack, updated from the previous one. The previous output is left untouched, so when the search goes back to try another move, it simply starts again from it.

## Two perspectives

The accumulator is applied twice, once for each side, each time describing the board as that side sees it: the same table, read with the colors swapped and the board flipped for Black. Before the next layer, the two outputs are concatenated into one vector of 2D numbers, the side to move's first. Fattorini writes this as

```
(N +> D) * 2 -> ...
```

where `* 2`, outside the parentheses, means the same table summed twice, once for each side, and `->` is the next layer. The network then always evaluates from the side to move's point of view, and learns one set of weights for both colors.
