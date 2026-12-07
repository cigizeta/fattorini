---
title: Introduction
---

[Chess](https://en.wikipedia.org/wiki/Chess) is a timeless board game older than its own history. It is a perfect-information zero-sum game where luck plays no role. A [chess engine](https://en.wikipedia.org/wiki/Chess_engine) is a computer program that chooses its own chess moves. We assume the reader knows the rules of the game, and focus only on how to develop a chess engine.



<!--
To choose a move, an engine looks ahead. It tries each legal move, then each reply, then each reply to the reply, growing a [game tree](https://en.wikipedia.org/wiki/Game_tree) rooted at the current position. If both sides play their best, a position is worth the best of what its moves lead to, for the side to move: this is [minimax](https://en.wikipedia.org/wiki/Minimax). [Alpha-beta](search/alpha-beta.md) reaches the same answer while skipping every line that cannot change it. Another family, [Monte Carlo tree search](https://en.wikipedia.org/wiki/Monte_Carlo_tree_search), grows the tree unevenly, where its statistics look most promising; Fattorini uses alpha-beta.

The tree cannot be explored to its end. A position offers some thirty-five legal moves, and a game lasts dozens of moves a side: [Shannon](https://en.wikipedia.org/wiki/Shannon_number) put the number of possible games near 10^120^, far more than the atoms in the observable universe. The search must stop a few moves ahead, at positions where the game is far from over.

There, an [evaluation function](https://en.wikipedia.org/wiki/Evaluation_function) stands in for the rest of the game: given a position, it estimates who is better, and by how much. The search chooses which positions to look at; the evaluation judges them. The deeper the one and the sharper the other, the stronger the engine. The chapters that follow take each in turn: how Fattorini's network evaluates a position, how it is trained, how its search chooses a move, and how the engine is tuned and tested.
-->
