---
title: Lazy SMP
---

A computer has many cores, and a search on one core leaves the others idle. Alpha-beta is hard to split among them: each move is searched with the bounds the moves before it left, so the moves of a node are best searched one after the other. [Lazy SMP](https://www.chessprogramming.org/Lazy_SMP) does not split the search. It runs the whole search on every core at once, each core in a thread of its own, and the threads share one thing: the transposition table.

## Many threads, one table

Every thread runs iterative deepening on the same position, from the root, as if it were alone. What one thread learns, it stores in the transposition table, and every other thread finds it there. A thread that reaches a position another thread has already searched takes the entry and skips the work, or at least tries the stored move first.

The threads would duplicate one another's work if they searched the same tree in the same order. They do not, because timing pulls them apart: a thread that finds an entry another has just stored takes a shortcut the other did not, and from then on the two search different nodes. Engines also push the threads apart on purpose: each thread starts its aspiration window at a slightly different width, so that the threads fail and search again at different moments.

The threads together search more nodes and fill the table with more entries. Each iteration therefore finishes sooner, since every thread finds part of its work already done, and the search reaches greater depths in the same time. Doubling the threads gains less than doubling the speed of one thread, but it still gains.

## What each thread keeps

Each thread keeps its own copy of everything else: the position it is searching, the stack of its current line, its killers, and its move histories. These change at every node, and sharing them would cost more than it saves. Some engines share a few of the histories as well, such as correction history, where every thread's errors teach the same averages.

## Sharing the table without locks

Two threads may write the same slot at once, or one may read a slot while another writes it. Such a race is rare, but a search touches the table millions of times a second, and over a game races do happen. A lock around each slot would prevent them, at a cost on every access; engines instead share the table without locks, and make sure that a race is harmless.

Each slot holds the entry in two machine words, the key and the data, and the processor reads and writes each word whole. A reader of the data therefore sees either the whole old data or the whole new, never half of each. The two words, though, are written one after the other, and a reader may see the key of one entry beside the data of another: a torn entry. A torn entry carries the key it is looked up by, so the key check alone does not catch it. Some engines store the key combined with the data, by an exclusive or, so that a torn entry fails the key check; others accept the rare tear, since the search checks the entry's move for legality before playing it, and a wrong evaluation in one node seldom changes the result.

## Choosing the move

One thread, the main thread, watches the clock. When time runs out, it stops the others and returns a move. The simplest choice is the main thread's own best move, but engines usually let the threads vote: each thread votes for the best move of its last completed iteration, and the votes for each move add up. How much a vote counts, and which threads may vote, varies from engine to engine; most weigh the evaluation each thread found, and account for the depth it completed.

Lazy SMP makes the search impossible to reproduce. The transposition table already makes results depend on the order in which positions are searched, as the chapter on the transposition table showed, but one thread searches them in the same order every time. With several threads, that order depends on timing, which no engine controls, and two searches of the same position on the same computer may return different moves.
