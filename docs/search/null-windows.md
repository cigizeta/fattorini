---
title: Null windows
---

## Principal variation search

With good move ordering, the first move searched at a node is usually its best. The other moves then need only to be shown worse, which is cheaper than finding out by how much. Principal variation search searches each of them with a null window, from alpha to alpha + 1: so narrow that no evaluation can fall inside, and every move fails high or low at once.

- **A fail low** shows the move no better than alpha, and the search moves on.
- **A fail high** shows the move better than expected. It is then searched again, with the full window, to learn its evaluation.

A re-search costs a second search of the same move, so the scheme pays only while the first move is usually best, which is what good move ordering provides. The moves of the principal variation, the line both sides are expected to play, are the ones searched with a full window, which gives the technique its name.

## The transposition table at principal variation nodes

Most engines end a node's search with an entry of the transposition table only at a node searched with a null window, and never at a node of the principal variation. A cutoff there would end the search of the very line the engine plays, and leave the line it reports cut short at that node. An entry found at such a node still gives its best move, which is then searched first, and usually confirmed.
