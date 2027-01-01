# A parallel Fattorini: a new search, grown from a skeleton

**Status:** agreed with the developer 2027-01-01; no code yet. **Where we are** is the next section, kept
up to date at the end of every sitting. The plan joins the developer's own five steps
(written by hand, then as a plan outside the repository) to engine-layout.md and stockfish-board.md, and
replaces TODO.md's "search rewritten". engine-layout.md keeps its module map; its order, a rewrite in
place from UCI up, no longer holds. stockfish-board.md is step 4 here.

## Where we are

**Step 1 (the skeleton), commit 1: negamax to a fixed depth with PeSTO's evaluation.** Nothing is written
in `crates/` yet. Claude showed the sketch below on 2027-01-01 and explained its three ideas: one function
for both sides, the child's score changing sign; mate scored by its distance from the root (`ply`), so the
faster mate wins; no legal move ends the game, checked before `depth == 0`.

**To resume:** Claude shows the sketch again and asks whether any line needs going through. Once the
developer is happy with it, we create the crate (`crates/fattorini-next`, a working name the developer has
not objected to) and write it there, with its tests.

```rust
/// The score of `board` for the side to move, every line searched `depth` plies deep.
fn negamax(board: &Board, depth: u32, ply: u32, nodes: &mut u64) -> i32 {
    *nodes += 1;
    let moves = legal_moves(board, board.side_to_move());
    if moves.is_empty() {
        let in_check = is_in_check(board, board.side_to_move());
        return if in_check { -(MATE_SCORE - ply as i32) } else { 0 };
    }
    if depth == 0 {
        return evaluate(board);
    }
    let mut best = -INFINITY;
    for mv in moves {
        let mut child = *board;
        child.make_move(mv);
        best = best.max(-negamax(&child, depth - 1, ply + 1, nodes));
    }
    best
}
```

It is slow on purpose, a new list of moves at every node and the board copied for every move: step 3
decides how to do better. `INFINITY` is private to the current engine's `search.rs`, so the crate defines
its own constants.

## Goal

A strong engine whose every part the developer understands and can explain. It starts small, plays from
its first days, and grows one feature at a time. When it beats the released 2027.1.0 in an SPRT, it takes
the old engine's place and its name.

## How we work (the developer, 2027-01-01)

- **Together, and slowly.** One feature at a time; we stop after each. Nothing is added that was not
  discussed. Claude asks one question at a time.
- **We choose each feature together,** and the developer never reads a large file whole. For each feature
  Claude gives links to its exact lines in the peers, and explains what they share and where they differ.
- **The peers, in reading order:** Ethereal (the idea, in commented steps), Reckless (the same in Rust),
  Stockfish when it adds something. Gaia and Tony only show how common a feature is. Tags are in
  CLAUDE.md.
- **Ideas, not code:** nothing is copied from a peer; a comment names the engine and tag an idea came from.
- **No invented reasons.** Many constants are only a tune's result: then we say so.
- **No Elo claimed without a match.** Ethereal's estimates in its comments are of an old version of that
  engine: they help choose the order, and promise nothing here.

## Where it lives

A crate of its own, `crates/fattorini-next` (a working name), with its own program and its own wrapper in
`bin/`. It uses `crates/fattorini` as a library for what it does not rewrite: the board, move generation,
SEE, the network, the tablebases, perft. All of these are public already (checked 2027-01-01).

Its files are those of engine-layout.md that belong to the search: `search.rs`, `movepick.rs`,
`history.rs`, `tt.rs`, `time.rs`, `thread.rs`, and a small `uci.rs`. Each is created when its first feature
needs it, not before.

The current engine stays in use: the smithy and the arena play through it until the end.

## Steps

### 1. The skeleton

It plays legal games. In this order, each a commit:

1. The crate, and negamax to a fixed depth with PeSTO's evaluation (`eval::evaluate`).
2. Alpha-beta: the same score as negamax at every depth, with fewer nodes.
3. A `bench` command: the bench positions at a fixed depth on one thread, printing the nodes.
4. Quiescence search.
5. Captures first, the most valuable victim by the least valuable attacker.
6. Iterative deepening, and the principal variation.
7. Draws: repetition and the fifty-move rule.
8. UCI, and a simple clock: a fixed share of the time left.
9. The network's evaluation in PeSTO's place.

Done when:

- `bench` counts the same nodes on every run.
- The evaluation equals the current engine's on the bench positions.
- It plays a short match in the arena, as a `uci` entry of `data/engines.yaml`, with no crash, illegal
  move or loss on time.

### 2. The list of features

Claude compiles it from the code of the current engine and the five peers; every reference is opened and
checked, none given from memory. For each feature: its name, its idea in one sentence, where each engine
has it (file and line), and what it depends on. It covers the search, move ordering, histories, the
transposition table, time and threads.

- **Main list:** features of at least two engines. **Later list:** the rest.
- **Required,** whatever the peers do, because something of ours uses them: MultiPV (self-play),
  pondering (Lichess), Syzygy, and parameters given from outside (the tunes).

Done when the developer has approved both lists.

### 3. The data of each feature

For each feature of the main list: **which data do I need to store, and for how long?**

| Feature | Reads | Stores | For how long |
|---|---|---|---|
| Null move pruning | static evaluation, previous move | nothing | |
| Singular extensions | TT entry | the excluded move | one ply |
| Correction history | pawn key, static evaluation | its table | the game |

"Nothing" is a good answer: data is stored only when it is expensive to compute again, or needed after it
is gone. Grouped by lifetime, the answers give the structures: one position, one ply, one `go`, one thread
for the whole game, and what all threads share.

Settled here, since they are painful to change later: the encoding of a move, the TT entry's layout, the
hash keys kept up to date, copying the board or undoing moves, and the threads' model. History tables are
reached through small functions alone, so their layout can change without touching the search.

Done when every feature has its row, and the developer has approved the structures.

### 4. The board, improved in place

stockfish-board.md's steps, in `crates/fattorini`, with whatever step 3 asks beyond them. Both engines use
this board, so the current engine protects it: perft and the bench's nodes unchanged, nodes a second
never lower.

### 5. The boxes

The whole search seen from top to bottom before any detail: a box for every feature of the main list, in
its place before the move loop, inside it or after it. A box starts as a comment that names the feature
and says its idea; it is a function returning 0, or nothing, where step 3 has made its inputs clear.
`bench` counts exactly the nodes it did before.

### 6. Filling the boxes, one at a time

By dependency: the transposition table, move ordering and basic histories; then null move pruning and late
move reductions; then the other pruning rules; then singular extensions, correction history and the finer
terms of the reductions.

For each box:

1. We read it in the peers, and choose our form of it.
2. A few lines of pseudocode.
3. We write it.
4. We test it: a short match for a large, well-known feature, an SPRT for a small or doubtful one.
5. It stays only if it passes. Otherwise the box is emptied again, and the result kept.
6. One commit a box, its message giving the new `bench` count and the result.

A box is done when the developer can explain it without looking at the code. The record is a table, one
row a box: date, feature, bench, result, distance from 2027.1.0, notes.

**Tuning** waits until the main features are in: one tune is 64 x 1024 games today.

**At the end,** the doubtful features are removed one at a time and tested again: some gains of a weak
engine vanish in a strong one.

## The finish

The opponent is the released 2027.1.0 program, which nothing here can change. Once the new engine beats it
in an SPRT, its files move into `crates/fattorini` in place of the old search. The smithy and the arena
then play through it, which needs the required features of step 2. If it stalls before that, its best
boxes go into the current search instead.

The pawn scale (`network/pawn_scale.rs`) is not carried over: the new search's parameters are chosen in the
network's own unit from the start (expected-score-margins.md, search-defaults.md).

## Open

- The crate's name.
- The training code in a crate of its own, and the tests' place (engine-layout.md): after the finish.
