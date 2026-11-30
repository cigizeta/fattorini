# Threats in the piece accumulator: design

Status: proposed (the developer, 2026-11-30: "do what they do"), not yet planned. Follows the
reverted incremental threat sums (threat-defence.md, "Decided"; threat-defence-implementation.md,
run log).

## Why

The reverted attempt kept a separate `i32` threat accumulator beside the `i16` piece one. Every
node then paid a fixed cost, about 150 ns, of copying, writing and rereading it: about six row
additions' worth (call it c). Incremental only wins when the rows changed per move plus c are fewer
than the rows active, and with c about 6 it lost on both networks (champion 1.31M against 1.64M
nps, defence 0.81M against 0.92M).

Stockfish and Gaia fold the threat rows into the same `i16` accumulator as the pieces and update
them per move. Reckless keeps a separate accumulator, but in `i16`. None of the three checks for
overflow. All three rely on wrapping `i16` arithmetic, which is exact modulo 2^16 whatever the
order: Gaia's source says the result is "the from-scratch sum to the bit". Folding threats into the
same accumulator removes c: the threat deltas ride the pass that already updates the pieces.

## The change

- **One accumulator.** Threat and defence rows are added into the piece accumulator with wrapping
  `i16` adds, as the piece rows are. The evaluation's extra `i32` pass (`THREAT_SCRATCH`,
  `add_rows_saturating_i16_avx2`) goes.
- **Rows incremental, finding from scratch.** This is the first level of threat-defence.md: at
  each update, find the child's threat and defence rows with bitboards, as today, then diff them
  against the parent's list, kept per ply. The removed rows are subtracted and the added rows added,
  in the same pass as the piece deltas.
- **Refresh.** A king-bucket change or mirror refreshes from scratch, with the threat rows
  included, exactly where the pieces refresh today.
- **No overflow detection,** as in the three engines.

## What changes in the result

Today a lane whose true sum leaves `i16` saturates correctly, since the sum is taken in `i32`.
After the change it wraps, and the activation reads a wrong value. Order never matters, so
incremental and from scratch still agree to the bit.

Measure before deciding it is harmless: on trial 37's positions, with the champion and a defence
network, count the lanes whose `i32` sum (today's path) falls outside `i16`. Zero, or a negligible
count, means the change is invisible in practice. If not, the fallback is to make the bound real: the quantization or the
training clamp covering threat rows at a realistic count of active rows. That needs a design of
its own.

## How it is judged

- **Exactness test:** along random games, the incremental accumulator equals a from-scratch
  wrapping sum, bit for bit, on networks with threats and with defence.
- **Speed:** `bench-network` on the champion and on the defence network, against today's
  from-scratch path, on the same idle machine. As before, it is kept only if it is faster on both,
  and reverted otherwise.
- **Strength:** none needed when the overflow count is zero, since the evaluations are identical.

## Open

- Whether the per-ply row lists, two short sorted arrays, fit the existing accumulator stack or
  need their own.
- Whether the piece accumulator is updated eagerly at make or lazily at evaluation. The threat
  deltas follow whichever it is.
