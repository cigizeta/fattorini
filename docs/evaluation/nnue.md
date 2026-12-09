---
title: NNUE
---

An NNUE is a small neural network with one unusual layer. Its first layer is wide but cheap, its other layers are narrow but ordinary, and the whole network is built so that one evaluation takes about a microsecond on a CPU.

## From the board to a score

```{mermaid}
flowchart TD
  B[Board] --> FW[White's features]
  B --> FB[Black's features]
  FW --> AW[White's accumulator]
  FB --> AB[Black's accumulator]
  AW --> J[Concatenated, side to move first]
  AB --> J
  J --> A[Activation]
  A --> H[Hidden layers]
  H --> O[Score]
```

An evaluation goes through five steps.

1. **Features.** The position is described twice, once from the perspective of White, and once from the perspective of Black. An example of a feature is "white knight on f3". Out of thousands of possible features, a position activates a few dozen, and a move changes only a few of them.
2. **Accumulator.** The first layer, the accumulator, is a matrix multiplication computed without a single scalar multiplication, only additions. After a move, its output is updated from the previous one, using only the features that changed.
3. **Activation.** The two outputs are concatenated, the side to move's first, and every value goes through an [activation function](https://en.wikipedia.org/wiki/Activation_function): a nonlinear function, without which the layers after it would collapse into a single matrix multiplication.
4. **Hidden layers.** A few small dense layers take the output of the activation function. They are the only matrix multiplications computed with scalar multiplications.
5. **Score.** The last layer gives one number: how good the position is for the side to move.

Nearly all the network's weights sit in the first layer, and nearly all its knowledge of the board comes from them. The layers after it are small enough to be computed in full at every evaluation.

## Notation

Fattorini writes a network as

```
(N +> D) * 2 -> H1 -> H2 -> 1
```

which reads, step by step, as the diagram above:

- `N +> D`: the first layer, the accumulator, N rows, one for each possible feature, summed into a vector of D numbers, the accumulator's output. `+>` is a matrix multiplication computed as a sum of rows: N costs memory, but an evaluation pays only for the rows it adds.
- `* 2`: the same accumulator applied to both perspectives, the two outputs concatenated.
- `-> H1 -> H2`: the hidden layers, of H1 and H2 numbers, each a matrix multiplication computed with scalar multiplications. Their number and widths are design choices, as D is.
- `-> 1`: the score.

## Quantization

The network is trained with floating-point numbers, on a GPU. The engine runs it with small integers instead, which a CPU adds and multiplies many at a time with [SIMD](https://en.wikipedia.org/wiki/Single_instruction,_multiple_data) instructions (single instruction, multiple data): one instruction applies the same operation to many numbers at once, and code written this way is called vectorized. Converting the weights from floating-point numbers to small integers is called quantization.
