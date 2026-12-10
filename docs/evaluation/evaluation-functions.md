---
title: Evaluation functions
---

A chess engine cannot search to the end of the game. It stops at some depth and asks an evaluation function how good the position it reached is. The answer is a single number, from the side to move's point of view, traditionally in centipawns: hundredths of a pawn, a pawn being worth 100 by convention. Search then backs these numbers up the tree to choose a move.

Evaluation functions come in three kinds:

- [Hand-crafted functions](https://en.wikipedia.org/wiki/Evaluation_function#Handcrafted_evaluation_functions), whose terms people write from chess knowledge.
- [NNUEs](https://en.wikipedia.org/wiki/Efficiently_updatable_neural_network) (efficiently updatable neural networks, the acronym spelled backward), designed for fast inference on a CPU and used with alpha-beta search.
- [Convolutional](https://en.wikipedia.org/wiki/Convolutional_neural_network) or [transformer](https://en.wikipedia.org/wiki/Transformer_(deep_learning)) networks, highly accurate but slow to evaluate, run on a GPU and used with Monte Carlo tree search.

## Hand-crafted evaluation

For most of computer chess's history, from the first programs to [Deep Blue](https://en.wikipedia.org/wiki/Deep_Blue_(chess_computer)) and beyond, evaluation functions were written by people. Each term encodes a piece of human chess knowledge (material, where the pieces stand, mobility, pawn structure, king safety), and the evaluation is their weighted sum. The weights were first set by intuition, later tuned automatically on games. A hand-crafted evaluation is fast and every term can be read and understood, but it sees only what its authors thought to write down.

## NNUE

An NNUE replaces the hand-written terms with a network learned from data. It was invented for shogi in 2018 and reached chess with [Stockfish](https://en.wikipedia.org/wiki/Stockfish_(chess)) 12 in 2020, which it made much stronger. Its first layer is designed so that a move updates it cheaply instead of recomputing it, and the rest of the network is small. Trained on GPUs, it runs fast on an ordinary CPU, fast enough for the millions of positions a second that alpha-beta search visits. Almost every strong engine today, Fattorini included, evaluates this way.

## Networks for MCTS

[AlphaZero](https://en.wikipedia.org/wiki/AlphaZero) (2017) took another road: a large deep network, convolutional at first, trained by self-play alone, guiding a Monte Carlo tree search. Besides an evaluation, the network gives a policy, the probability of each move being best, which tells the search where to look. Each evaluation is far slower than an NNUE's, too slow for alpha-beta, but each one is far more accurate, so the search needs far fewer of them. [Leela Chess Zero](https://en.wikipedia.org/wiki/Leela_Chess_Zero), its open-source successor, has since moved from convolutional networks to transformers and plays at the very top, on GPUs.
