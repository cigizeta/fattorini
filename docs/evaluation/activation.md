---
title: Activation
---

Between two layers, every value goes through an activation function. An NNUE's activation functions are all built on the [rectifier](https://en.wikipedia.org/wiki/Rectifier_(neural_networks)), or ReLU, the most common activation function in neural networks, which keeps a positive value and turns a negative one into zero.

## Clipped ReLU

A clipped ReLU, or CReLU, also caps the value at one: below zero it gives zero, above one it gives one, and in between it keeps the value.

The cap is needed to enable fast inference with quantization: every value lies between zero and one, so the engine can store it as a small integer.

## Squared clipped ReLU

A squared clipped ReLU, or SCReLU, clips each value as a CReLU does, then squares it. The result still lies between zero and one, but it grows slowly near zero and fast near one, a curve where a CReLU has a straight line.

## Pairwise products

For pairwise products, each perspective's D values are split into two halves, and each value of the first half is multiplied by the value in the same place in the second half. The products are then D/2 for each perspective, D in all: the next layer reads D values instead of 2 × D, so it costs half as much.

The values are clipped before they are multiplied, as a CReLU does, so that the products lie between zero and one.

## In Fattorini

Every hidden layer's output goes through a clipped ReLU. The accumulator's output goes through a squared clipped ReLU; pairwise products are supported, but no current network uses them.
