---
title: King-relative inputs
---

King-relative inputs see every piece relative to the perspective's king. Each square of that king has its own block of piece-square rows, so the same piece on the same square can mean something different depending on where that king stands.

## A block of rows for each king square

In principle, each of the 64 squares of the perspective's king gets its own block of the 768 piece-square rows: 64 × 12 × 64 = 49,152 rows.

One reduction is possible. The block already says where the perspective's king stands, so only the other king needs rows of its own: 64 × 11 × 64 = 45,056 rows.

## Mirroring

A second reduction exploits the left-to-right symmetry of chess, even though castling rights make it approximate. When the perspective's king stands on files e to h, the whole board is read mirrored, so that this king always stands on files a to d. Blocks of rows are then needed for only 32 king squares: 32 × 11 × 64 = 22,528 rows.

## Buckets

In games, the king stands on g1 or e1 much more often than on other squares, and rarely far from its first ranks. In training, the blocks for rare squares see few positions, and learn little. Such squares can be merged into buckets that share one block. Possible layouts include all 32 buckets or fewer, with details changing from engine to engine. Fattorini uses 8 buckets, numbered below on the files a to d left after mirroring:

```
8   6 6 7 7
7   6 6 7 7
6   6 6 7 7
5   6 6 7 7
4   4 4 5 5
3   4 4 5 5
2   2 2 3 3
1   0 0 1 1
    a b c d
```

The castling and en passant rows are not repeated in each block. With 8 buckets, the accumulator has 8 × 11 × 64 + 12 = 5,644 rows, and is written

```
(5,644 +> D) * 2
```

## Refreshes

Some moves change too much to update. When the perspective's king moves to another bucket, or crosses to the other half of the board, every row of that perspective changes, and the accumulator's output must be refreshed: rebuilt instead of updated.

A refresh costs far more than an update. The number of buckets is therefore a trade-off: fewer buckets mean fewer refreshes, and more positions for each block when training data is scarce. With plenty of data, 32 buckets give a stronger network, at the cost of more refreshes.
