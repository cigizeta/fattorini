---
title: Bootstrapping from PeSTO
---

A network learns from labeled positions, and a label needs an evaluation to come from. Before its first network exists, the only evaluation an engine has is a hand-crafted one, such as PeSTO. The engine plays games against itself with that evaluation, and trains its first network on them: no outside data, nothing but its own search and a hand-crafted evaluation.

The network does not merely learn the hand-crafted evaluation, which the engine can already compute. It learns the engine's search: each label is the evaluation of a search several plies deep, which sees tactics and consequences that the hand-crafted evaluation alone misses. A network that matches those evaluations without searching, and then searches on top of them, sees further than the hand-crafted evaluation it started from.

## Playing the games

The engine plays itself: each move comes from a search on a fixed budget, a depth or a number of nodes, and its evaluation becomes the position's label. A position the [endgame tablebases](https://en.wikipedia.org/wiki/Endgame_tablebase) rank can be played and labeled from them, without a search: the tables give the proven result that the search would only approximate.

An alpha-beta search on one thread, on a fixed budget, is deterministic: from the same position it returns the same move, every time. Left to itself, self-play would play one game over and over. (MCTS engines build randomness into self-play: noise added at the root, and moves drawn in proportion to their visits.) Games are made to differ in a few ways, often combined:

- **An opening book:** each game starts from a position of the book, drawn at random.
- **Random moves:** a few moves of each game are drawn at random among the legal ones. They can come at any stage of the game, but most often at its beginning.
- **Moves close to the best:** for a few moves, the search returns several best moves, and the game plays one of those within a margin of the best, such as 50 or 100 centipawns.
- **Other starting positions:** some games may start from a position of [Fischer Random Chess](https://en.wikipedia.org/wiki/Chess960), Double Fischer Random Chess (DFRC), or Chess324. Their games reach placements of pieces that standard chess rarely or never does, and the network still learns from them: the value of material, king safety, and threats stay the same. In DFRC and Chess324, each side is shuffled on its own and can start far behind, so a starting position whose evaluation by a search is beyond a margin is better dropped: its games are decided from the first move, and teach little.
- **A varying budget:** instead of a fixed budget, each search gets its own depth, or its own number of nodes.

Random moves set the games apart, but they are not good moves: a position's label is still its best move's evaluation, the position's own, not that of the move played. Some generators also discard the positions before the last random move, whose games were not played in earnest.

An opening book is better unbalanced: each of its positions gives one side a clear but not decisive advantage. From balanced openings, an engine playing itself draws most of its games, and most of their positions sit near equality. A draw's result says little about the positions before it, and a network that sees mostly level positions learns little of what an advantage is worth. Unbalanced openings give more decisive results, and positions spread over the whole range of advantages, which the network must learn to tell apart.

## What a game records

Every move carries the evaluation of the search that chose it, and the search's best move. Every position past the book is kept, with its evaluation and the game's result, except the final one, from which no move was played and no search ran. How the evaluations and the results become labels is the subject of the chapter on labels.

The test games are played apart from the training games, so that no game has positions in both the training set and the test set.

## In Fattorini

Fattorini can bootstrap a network from PeSTO, but its shipped network learns from Lc0 instead.

- **The book:** a large book of unbalanced openings, taken from human games. Standard chess only: no Fischer Random Chess, DFRC, or Chess324.
- **Exploration:** for the first six plies past the book, the search returns one, two, or three best moves, their number drawn at random, and the game plays the lowest-ranked of them within 50 centipawns of the best.
- **The search:** depth 9, with search parameters tuned for PeSTO beforehand.
- **The end of a game:** no adjudication; a position repeated once ends the game as a draw, where the rules ask for three occurrences.