---
title: Quantization
---

A network is trained with floating-point numbers. An engine runs it faster with small integers: vectorized code applies one instruction to a whole register of numbers. A 256-bit register holds 8 floating-point numbers of 32 bits, 16 integers of 16 bits, or 32 integers of 8 bits. Quantization converts the trained weights into small integers, at the cost of a little precision.

## Scales

A floating-point weight is quantized by multiplying it by a scale and rounding the result to an integer. The scale is chosen as large as possible, for precision, but small enough that every value the network computes still fits its integer type. The clipped ReLU makes this possible: every value it gives lies between zero and one, so its integer range is known in advance.

## Layer by layer

- **The accumulator:** its rows, bias, and outputs are integers, the outputs at least as wide as the rows, since a sum of many rows needs room to grow. Its scale must keep every sum of active rows within the outputs' range, for every position the engine may meet.
- **The activation:** each value is first clipped to the range from zero to the integer that stands for one. It is then squared, or multiplied by the value paired with it, and the product scaled back down into the smaller integers the next layer reads.
- **The first hidden layer:** its weights are small integers, multiplied by the outputs of the activation. This is where the integers matter most, since this layer does nearly all the scalar multiplications.
- **The later layers:** the integers become floating-point numbers again at some point, by dividing by their scale. Either right after the first hidden layer, with the later layers in floating point, which cost little in layers this small; or only at the very end, with every layer quantized.

## In Fattorini

The engine reads a network in floating-point numbers and quantizes it when it loads it.

- **The accumulator:** its bias and outputs are signed 16-bit integers, from -32,768 to 32,767. Its piece, castling, and en passant rows are 16-bit integers too; its threat rows are 8-bit integers, at half the memory, since an update loads more of them than of any other kind.
- **The activation:** each value is clipped to the range from 0 to 255, where 255 stands for one. The product is scaled back down into an unsigned 8-bit integer from 0 to 127, where 127 stands for one.
- **The first hidden layer:** its weights are 8-bit integers.
- **The later layers and the output:** in floating-point numbers.
