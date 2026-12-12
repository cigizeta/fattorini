---
title: Lazy SMP
description: TO BE FILLED
---

<!-- To cover, from the chapter on the transposition table (2026-12-12): the table already makes
results hard to reproduce, and a table shared by several threads makes them harder still. The threads share the table without locks: each slot is two atomic
words, the key and the data, so a reader gets either the whole old data or the whole new; a tear
between two positions sharing a slot is caught, nearly always, by the key check. -->

TO BE FILLED
