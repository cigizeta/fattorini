---
title: Introduction
---

[Chess](https://en.wikipedia.org/wiki/Chess) is a timeless board game older than its own history. It is a perfect-information zero-sum game where luck plays no role. A [chess engine](https://en.wikipedia.org/wiki/Chess_engine) is a computer program that chooses its own chess moves. We assume the reader knows the rules of the game, and focus only on how to develop a chess engine.

To choose a move in a given position, an engine generates all legal ones. It then recursively searches the resulting positions, and continues until a terminal position is reached. There, the rules decide whether the game is won, lost, or drawn. At each step of the recursion, White maximizes its own score, while Black minimizes White's score. The resulting algorithm is known as [minimax](https://en.wikipedia.org/wiki/Minimax), and is the foundation of most chess engines.

The [game tree](https://en.wikipedia.org/wiki/Game_tree) of chess is far too large to explore fully. Therefore, chess engines search it only to a limited depth, and use optimizations and heuristics to reduce the search space. Engines follow one of two main search paradigms: [alpha-beta](https://en.wikipedia.org/wiki/Alpha%E2%80%93beta_pruning), which skips every branch that cannot change the result, and [Monte Carlo tree search](https://en.wikipedia.org/wiki/Monte_Carlo_tree_search), which follows one line at a time, where each move is chosen by a strong policy.

Either way, the search stops before the game ends, and the positions where it stops, the leaves of the tree, have no verdict from the rules: they must be judged. That is the job of an [evaluation function](https://en.wikipedia.org/wiki/Evaluation_function). Older engines used hand-crafted ones, encoding the knowledge of chess experts; newer engines use neural networks.

Fattorini is an alpha-beta engine with a neural network for its evaluation. The chapters that follow describe how it works under the hood: the architecture of its network, how the network is trained, how the underlying alpha-beta search algorithm is refined, how the search parameters are tuned, and how the engine's strength is measured.
