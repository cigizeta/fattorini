---
title: Loss and optimizer
description: TO BE FILLED
---

TO BE FILLED

## Bounding the accumulator

The engine runs the network on small integers, and a weight too large for its integer type at the smallest usable scale cannot be quantized at all. Training rules this out by construction: after every optimizer step, each weight of the accumulator is clamped within a bound. The bound is chosen far above what trained weights reach, so it constrains nothing in practice: it is a guarantee, not a regularizer. With factorization, a row is the sum of its factor and its residual, so each part is clamped within half the bound, and the sum stays within it. The hidden layers need no bound: each gets a scale of its own, from its largest weight.

In Fattorini, the accumulator's bias and rows are clamped within ±1.5. Threat rows are stored in 8-bit integers at a fixed scale, where 255 stands for one, so each threat residual and factor is clamped within 127/510, and their sum within 127/255 always fits. A weight that still ends up out of range makes the engine refuse the network, never clip the weight.
