---
title: The Universal Chess Interface
---

An engine has no board on the screen and no clock of its own. Another program, the manager, keeps the game: a graphical interface, or a server that plays on the internet. The manager applies the rules, runs the clocks, and asks the engine for a move whenever its side is to move. It talks to the engine through the Universal Chess Interface, UCI for short, a protocol of plain text lines: it writes commands to the engine's standard input, and the engine writes its answers to its standard output.

UCI keeps the engine nearly stateless. Before each search, the manager sends the whole game again, and the engine needs no memory of the moves before; it never applies a rule of chess to end a game, and never keeps time on its own. Any engine that speaks UCI plays in any manager that does, which is why almost every modern engine speaks it.

## A session

A session starts with the manager's `uci`. The engine names itself, lists its options, and ends with `uciok`:

```
> uci
< id name Example 1.0
< id author A. Programmer
< option name Hash type spin default 16 min 1 max 65536
< option name Threads type spin default 1 min 1 max 256
< uciok
> isready
< readyok
```

Here `>` marks a line the manager sends, `<` a line the engine answers; neither is part of the protocol. `isready` asks the engine to finish whatever it is doing, such as loading a network, and to answer `readyok` once it can take commands; the manager sends it before it needs a prompt reply.

A game follows: `ucinewgame` tells the engine that the next position belongs to a new game, so that it may clear what it learned in the last one, such as its transposition table. Then, for each move the engine must play, a position and a search:

```
> ucinewgame
> position startpos moves e2e4 e7e5
> go wtime 60000 btime 60000 winc 1000 binc 1000
< info depth 1 score cp 32 nodes 21 nps 21000 time 1 pv g1f3
< info depth 2 score cp 18 nodes 120 nps 120000 time 1 pv g1f3 b8c6
< ...
< bestmove g1f3 ponder b8c6
```

`quit` ends the session, and the engine exits.

## The position

`position` gives the position to search in two parts: where the game started, either `startpos` or `fen` followed by a FEN, and the moves played since, after `moves`. The engine reads the start into its board representation and makes the moves one by one.

The moves matter, not only the position they reach. Repetitions need the positions that came before, as the chapter on making moves explains, and the engine finds them only by making the moves itself: its key history then holds the whole game since the start. A manager could send the current position as a single FEN, but the engine would then miss every repetition of the game so far.

A move is written by its origin and its destination, as move generation stores it: `e2e4`, `g1f3`. A promotion adds the piece promoted to, as a lowercase letter: `e7e8q`. Castling is the king's move, `e1g1` or `e1c1`, and en passant the capturing pawn's, `e5d6`. The engine turns such a text back into one of its moves by finding the legal move with the same origin, destination, and promotion: the text alone does not say whether e1g1 castles, but the position does.

## The search

`go` starts a search, and its parameters say when to stop. The manager gives either the clocks, and leaves the engine to decide how long to think, or a limit:

- `wtime` and `btime`: the time left on each side's clock, in milliseconds; `winc` and `binc`: the time each side gains a move; `movestogo`: the moves left before the next time control, when there is one. The engine divides its time itself, as the chapter on time management explains.
- `depth`: search this many plies.
- `nodes`: search this many nodes.
- `movetime`: search this many milliseconds.
- `infinite`: search until `stop`.

`stop` ends a search at once. The engine must keep reading commands while it searches, so engines read their input on one thread and search on another; the search checks a flag that the reading thread sets.

With `ponder`, the engine thinks on the opponent's time. Its `bestmove` names, after `ponder`, the reply it expects; the manager then sends `go ponder` on the position after that reply, and the engine searches while the opponent thinks. If the opponent plays the expected move, `ponderhit` turns the search into a normal one, already well advanced; otherwise `stop` ends it, and a new `position` and `go` follow.

## Reporting

During a search, the engine reports what it finds in `info` lines, one at the end of each iteration and more as it likes:

- `depth`: the depth of the iteration, in plies.
- `score cp`: the evaluation in centipawns, from the point of view of the side to move; or `score mate` followed by the moves, not plies, to a mate, negative when the side to move is mated. A mate in p plies is a mate in p / 2 moves, rounded up, as the chapter on terminal positions explains.
- `nodes`, `nps`, and `time`: the nodes searched, the nodes a second, and the milliseconds spent.
- `pv`: the principal variation, the line the search expects, as moves.

The search ends with exactly one `bestmove`, the move the engine plays. A position with no legal move gets `bestmove 0000`, but a manager rarely asks: it ends the game itself on checkmate or stalemate.

The manager reads the `info` lines only to show them; it plays the `bestmove`. An engine that reports nothing still plays.

## Options

`setoption` changes an option the engine listed after `uci`: `setoption name Hash value 256` gives the transposition table 256 MiB. A name may hold spaces, as `Move Overhead` does: it runs from the word `name` to the word `value`, or to the end of the line when no value follows. A few names are shared by most engines, and managers know them:

- `Hash`: the size of the transposition table, in MiB.
- `Threads`: the number of search threads.
- `MultiPV`: the number of best lines to report, each with its own `pv`, for analysis.
- `Ponder`: whether the manager will let the engine ponder.
- `SyzygyPath`: where the endgame tablebases are.
- `Move Overhead`: the milliseconds the engine keeps back from each move's time, for the delay before its move reaches the clock, as over a network.

An option has a type, which tells the manager how to present it: `spin` for an integer between bounds, `check` for true or false, `string` for text such as a path, `combo` for a choice among values, and `button` for an action with no value: an engine that lists `option name Clear Hash type button` empties its transposition table when the manager sends `setoption name Clear Hash`. An engine may define any option of its own, and managers show it without knowing what it does.
