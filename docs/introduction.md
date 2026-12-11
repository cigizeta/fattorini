---
title: Introduction
---

[Chess](https://en.wikipedia.org/wiki/Chess) is a timeless board game older than its own history. It is a perfect-information zero-sum game where luck plays no role. A [chess engine](https://en.wikipedia.org/wiki/Chess_engine) is a computer program that chooses its own chess moves. We assume the reader knows the rules of the game, and focus only on how to develop a chess engine.

To choose a move in a given position, an engine generates all legal ones. It then recursively searches the resulting positions, and continues until a terminal position is reached. There, the rules decide whether the game is won, lost, or drawn. At each step of the recursion, White maximizes its own payoff, while Black minimizes White's payoff. The resulting algorithm is known as [minimax](https://en.wikipedia.org/wiki/Minimax), and is the foundation of most chess engines.

The [game tree](https://en.wikipedia.org/wiki/Game_tree) of chess is far too large to explore fully. Therefore, chess engines search it only to a limited depth, and use optimizations and heuristics to reduce the search space. Engines follow one of two main search paradigms: [alpha-beta](https://en.wikipedia.org/wiki/Alpha%E2%80%93beta_pruning), which skips every branch that cannot change the result, and [Monte Carlo tree search](https://en.wikipedia.org/wiki/Monte_Carlo_tree_search), which follows one line at a time, where each move is chosen by a strong policy.

Either way, the search stops before the game ends, and the positions where it stops, the leaves of the tree, have no verdict from the rules: they must be judged. That is the job of an [evaluation function](https://en.wikipedia.org/wiki/Evaluation_function). Older engines used hand-crafted ones, encoding the knowledge of chess experts; newer engines use neural networks.

The parts that follow describe how a chess engine plays legal chess, how an evaluation function judges positions, how a neural network is trained, how the engine searches the game tree, how the internal parameters are tuned, and how the strength of the engine is measured. The algorithms are presented in Python, as this language is highly readable and very close to pseudocode.
