# Opening books leave Fattorini

**Status: decided by the developer 2026-12-16 and again 2027-01-01; done
2027-01-01, on the branch `ettore`.** After step 3 the bench counted the same 21,851,355 nodes, at a median
of 1,423,061 a second against 1,418,636 just before it. What remains is by hand (the last section), and a
line in 2027.2.0's release notes.

## Decided

Fattorini knows nothing of opening books: the engine reads none, and this repository makes none.
`../aio64` makes the Polyglot book lichess-bot plays, and lichess-bot reads it by itself, with Fattorini
unaware of it. The code removed stays in Git's history.

## What stays, despite the name

- **The UHO file:** `bin/uho-book.sh`, `data/books/UHO_Lichess_4852_v1.epd`, `random_book.rs` and
  `data_root::book_path`. Every match, gate, tune and self-play game draws its start from it.
- **`{ Book exit }`** in `game_labels.rs`, `cache.rs` and `polyline.rs`: where a game's training positions
  begin. No book is read there.
- **The book *Behind Fattorini*:** `bin/site --book`, `release.rs`.

## Steps, each a commit

1. **The smithy's Stockfish-grown book.** `crates/smithy/src/opening_book/` deleted (ten files);
   its four commands and their test leave `main.rs`, and DEV.md loses "The opening book", which
   documents them. Nothing else uses it.
2. **The book job and the scoring of a book's moves,** in one step since they share the page's screen and
   the chores' protocol:
   - `crates/smithy/src/book.rs` and `book_scores.rs` deleted; the child command and the usage's words
     leave `main.rs`.
   - `smithy.rs`: `--book`, `--score-book`, `Work::Score` with its dealing, records and job,
     `BOOKS_SCREEN`, the catalog's `books`, the page state's `book`, their tests. The source slot then
     holds Convert alone, so `SlotJob` and its two-way branches go, and the slot says "Convert".
   - `page.html`: the Books entry, its screen, its two progress sections and their buttons.
   - The arena: `score.rs` deleted; the `Score` branch of `chores.rs`, with the bench counts kept for it.
   - `protocol.rs`: `TaskKind::Score`, `ScoreRecord`, `BookScore`, the `SCORE_*` constants, their tests.
3. **What nothing uses any more,** in the `fattorini` crate: `polyglot.rs`; in `search.rs`,
   `choose_best_move_capped` and the node cap it sets, which only the scoring used;
   `remote::move_up_replacing` and the books in that file's header. Every dependency is still used
   (`pgn-reader`, `pgn-replay`, `shakmaty` and `ctrlc` by the training data and the smithy).
4. **The documents:** whatever comments still name the book job.
   `RELEASE-NOTES.md` for 2027.2.0, when it is written, says that Fattorini no longer makes opening books.
   TODO.md's item goes; this document to `done/`.

`docs/` needs no change: where it speaks of an opening book, it means the positions games start from.

## Checks

- After each step: `cargo test --workspace`, and `cargo clippy --workspace --all-targets` with no warning,
  unused code included.
- After step 2: the smithy's page opens, lists its configs and has no Books entry; a scaled attempt runs
  to its end with the arena, since the chores' code changed.
- After step 3: the bench counts the same nodes as before, at a speed within the noise, since `search.rs`
  changed.

## Compatibility

A smithy and its arenas exchange chores, and an older build still knows the `score` kind. No smithy will
deal it any more, so old and new builds still work together for every other job.

## Outside the repository, by hand

The old books, graphs, scores and fragments in Drive's `data/books/` are no longer read by anything here.
The developer keeps or deletes them. lichess-bot's `config.yml` must name a book from Aio64 before the
file it names today is deleted.
