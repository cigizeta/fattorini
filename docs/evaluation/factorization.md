---
title: Factorization
---

King-relative and threat inputs split one idea into many rows. The same piece on the same square has a row for each bucket of the perspective's king, and the same attack between two squares has a row for each pair of piece types. Each of those rows learns only from the positions where it is active, and some are active rarely. Factorization lets rare rows learn from common ones, during training only.

## Factors and residuals

In training, each row is the sum of two parts: a factor, shared by all the rows that split one idea, and a residual.

Each kind of input can have its own factors:

- **King-relative inputs:** one factor for each piece on each square, whatever the bucket of the perspective's king. The factor learns from every position where the piece stands on that square, before the residual for a rare bucket learns anything of its own.
- **Threat inputs:** one factor for each pair of squares and pair of colors, whatever the types of the two pieces. The factor learns from every position where the attack is made, before the residual for a rare pair of types learns anything of its own.

Factors start at random values, like every other weight; residuals start at zero. This way, each row starts as exactly its factor, and its residual learns only how the row differs.

## Folded at export

When training ends, each row's factor is added to its residual, and the factors are dropped. The engine reads only the rows: it sums the same rows, at the same cost, as for a network trained without factorization.
