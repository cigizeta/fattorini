---
title: Learning from Lc0
---

Lc0 trains its networks on self-play games, and publishes the games with what its search found in every position, under an open license. They are games of a strong engine, searched with a strong evaluation network, a transformer far larger than a small engine could afford, and an alpha-beta engine can train its network on them instead of playing games of its own.

Lc0's records were made for Lc0's own networks, which predict a move as well as evaluate a position. Each record holds much more than an evaluation: the search's probabilities for every move, the chances of a draw, the plies left until the game ends. A network that only evaluates needs one number of all these, Q.

## Q

Lc0's networks and search do not return centipawns, but an expected payoff, which Lc0 calls Q: from -1, a certain loss for the side to move, to 1, a certain win.

A record holds four Qs for its position:

- **The original Q:** the network's evaluation alone, before any search.
- **The root's Q:** the search's average over everything it visited from the position, including moves it rejected.
- **The best move's Q:** the search's Q for the move it found best.
- **The played move's Q:** the search's Q for the move actually played, which differs from the best when Lc0 plays another move to make its games differ.

The label is taken from the best move's Q, the counterpart of an alpha-beta search's evaluation.

Each record also holds the game's result, from the same side's view, which labels the position together with Q. How the two are combined, and how Q is read in centipawns, is the subject of the chapter on labels.

## The positions

A record exists only for a position Lc0 searched. The moves of Lc0's opening book have no record, and neither has a game's final position, where no search ran: those positions are out of the dataset, by Lc0's choice rather than the trainer's.

Lc0's games include other starting positions besides standard chess, such as Fischer Random Chess, and games that end early, when one side resigns. Both can be used, or left out.

## In Fattorini

Fattorini's shipped network learns from Lc0's data. Its games are converted into the same format as Fattorini's own self-play, an evaluation in centipawns and a best move after every move, so that both are read by one trainer.

- **The games:** standard chess only; games starting from other positions are skipped.
- **The test set:** the earliest games, kept apart; every later game is training data.
