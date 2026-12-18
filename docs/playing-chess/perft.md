---
title: Perft
---

A move generator is hard to check by reading it. Its bugs hide in rare cases, an en passant capture that uncovers the king or a promotion that gives check, which a test written by hand rarely thinks of. [Perft](https://www.chessprogramming.org/Perft), short for performance test, checks the generator against every case at once: from a position, it counts the ways the game can go on for a given number of plies, and compares the count with the one other programs agree on. A single move generated wrongly, or missed, anywhere in the tree changes the count.

## Counting the leaves

Perft walks the tree of legal moves to a fixed depth and counts the leaves of the tree, the nodes at that depth. Each leaf is one way the game can go on, not one position: 1. Nf3 Nf6 2. Nc3 and 1. Nc3 Nf6 2. Nf3 reach the same position, but are two leaves.

```python
def perft(position, depth):
    if depth == 0:
        return 1
    count = 0
    for move in legal_moves(position):
        position.make_move(move)
        count += perft(position, depth - 1)
        position.unmake_move(move)
    return count
```

The Chess Programming Wiki numbers a [list of test positions](https://www.chessprogramming.org/Perft_Results), which this chapter follows; the starting position is its position 1. From it, engines agree on these counts:

| Depth | Leaves |
|---:|---:|
| 1 | 20 |
| 2 | 400 |
| 3 | 8,902 |
| 4 | 197,281 |
| 5 | 4,865,609 |
| 6 | 119,060,324 |

The programs that agree were written independently, so a count that differs is almost surely a bug in the engine being tested, not in the table. Perft tests more than the generator: every move is made and unmade, so a `make_move` that corrupts the position, or an `unmake_move` that restores it slightly wrong, changes the moves generated afterward, and the count with them.

## Positions for the rare cases

Position 1 tests the common moves well and the rare ones badly. Its first en passant captures appear only at depth 5, and its first castling and its first promotion deeper than depth 6. Engines therefore also run perft from the next positions of the list, built to hold the rare cases early. Their FENs are:

```
2  r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1
3  8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1
4  r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1
5  rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8
```

and engines agree on these counts:

| Position | Depth | Leaves |
|---|---:|---:|
| Position 2, Kiwipete | 5 | 193,690,690 |
| Position 3 | 6 | 11,030,083 |
| Position 4 | 5 | 15,833,292 |
| Position 5 | 5 | 89,941,194 |

Position 2, known as Kiwipete, holds castling on both sides, pins, and captures of every kind. Position 3 holds en passant captures that uncover a king along the rank, the case most generators get wrong. Position 4 holds promotions, by a push and by a capture, beside castling rights. Position 5 holds promotions by capture. The wiki's list holds these positions, and a sixth, with their counts at every depth.

## Finding the bug

A wrong count says that a bug exists, not where. Divide finds it: perft for each move from the root, so that the counts below each move add up to the whole.

```python
def divide(position, depth):
    counts = {}
    for move in legal_moves(position):
        position.make_move(move)
        counts[move] = perft(position, depth - 1)
        position.unmake_move(move)
    return counts
```

Divide is compared with the divide of a trusted engine, on the same position and depth. Most moves agree; the moves whose counts differ lead to the bug, and a move missing from one list, or present in one only, is the bug itself. Playing one differing move and dividing again, one ply shallower, narrows the search, until the depth is 1 and the two lists differ by the very moves generated wrongly. Many engines accept `go perft` followed by a depth, outside the UCI protocol, and print their divide, which makes the comparison quick.
