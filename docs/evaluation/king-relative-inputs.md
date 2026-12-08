---
title: King-relative inputs
description: TO BE FILLED
---

TO BE FILLED

## Refreshes

Some moves change too much to update. When the input features depend on where one's own king stands, a king move changes every row of that side's accumulator, and the accumulator must be recomputed from the board: a refresh.

A refresh need not start from zero. Fattorini keeps, for each side and each king placement the features distinguish, the last accumulator computed there and the pieces it was computed from. A refresh starts from that entry and applies only the pieces that differ since, usually few. Chess programmers call this cache the Finny table.
