# Task: add the Introduction and Board chapters to the Fattorini docs

**Archived (2026-12-17):** the book's writing now follows docs-editing.md.

**Superseded in part (the developer, 2026-12-07):** the Introduction is one page,
`docs/introduction.md`, outside any chapter (an Overview chapter of four pages was tried first and
dropped), and no Board chapter was added. The developer writes every page
(docs-editing.md); the per-page notes below are background, not text to use. The site's build and
look are in site-from-markdown.md.

## Context

`docs/` is the source of Fattorini's documentation site: a "mini Chess Programming Wiki"
restricted to the techniques Fattorini actually uses. The readers are people who want to build
their own chess engine. Each page explains one technique briefly and in plain terms.

The site has five chapters: Evaluation, Training, Search, Tuning and Trials. Two chapters are
missing at the start: an **Introduction**, which gives the big picture, and a **Board** chapter,
which covers the groundwork every engine needs before evaluation and search.

After this change the order is:

**Introduction → Board → Evaluation → Training → Search → Tuning → Trials**

## Before writing

1. Read `docs/index.html`, `docs/style.css` and several existing pages, for example
   `docs/search/transposition-table.html`, `docs/search/alpha-beta.html` and
   `docs/evaluation/accumulator.html`. Match their HTML structure, head metadata, navigation,
   tone, length, heading levels, link style and footer exactly.
2. Read `CLAUDE.md` and `DEV.md`, and follow any documentation conventions they set.
3. Base every claim about Fattorini on the source code in `crates/fattorini/src`, especially
   `board/`, `movegen/`, `perft.rs`, `uci.rs`, `tt.rs` and `search.rs`. Describe what the code
   does, not what engines usually do. If the code and these notes disagree, the code wins:
   flag the disagreement in your summary.

## Chapter 1: Introduction (`docs/introduction/`)

| File | Title | One-line description for the index |
|---|---|---|
| `chess-engine.html` | What a chess engine is | Given a position, a move, a score and the line it expects. |
| `choosing-a-move.html` | How an engine chooses a move | From the GUI's position to `bestmove`, and the parts on the way. |
| `improving.html` | How an engine improves | Training networks, tuning constants, proving changes in games. |
| `fattorini-in-brief.html` | Fattorini in brief | What it uses, what it leaves out, and what this site covers. |

Page notes:

- **What a chess engine is:** what an engine does, and how it differs from the GUI that
  displays the board.
- **How an engine chooses a move:** the central page of the chapter. Walk through a single move
  and introduce each part of the engine at the moment it is used. The GUI sends a position over
  UCI. The board generates the legal moves. The search explores the tree of moves. The
  evaluation (the network) scores the positions at the end of each line. The scores are backed
  up the tree, and the best move is returned as `bestmove`. Link each part to its chapter. Do
  not describe the parts in a separate list before the walk-through: the parts only make sense
  while the reader watches them work.
  Include a small inline SVG diagram of the flow: GUI → UCI → search tree → leaves → network →
  score → `bestmove`. Use the colours defined in `style.css`, and make sure it is readable in
  both light and dark mode.
- **How an engine improves:** network training, then constant tuning, then games against the
  previous version. Point ahead to Training, Tuning and Trials.
- **Fattorini in brief:** the main techniques in a few sentences, notable things it leaves out
  (check the code), and a statement that the site covers only Fattorini's own techniques.

## Chapter 2: Board (`docs/board/`)

| File | Title | One-line description for the index |
|---|---|---|
| `bitboards-and-mailbox.html` | Bitboards and the mailbox | Pieces as 64-bit sets, plus an array for what stands on each square. |
| `attacks.html` | Attacks | Precomputed tables, magic bitboards and PEXT for sliding pieces. |
| `zobrist-hashing.html` | Zobrist hashing | A 64-bit key for each position, updated move by move. |
| `legal-move-generation.html` | Legal move generation | Pins, checks, castling and en passant, without trying moves first. |
| `make-and-unmake.html` | Making and unmaking moves | Updating the board, its key and the history used for repetitions. |
| `perft.html` | Perft | Counting move-tree leaves to prove move generation correct. |
| `uci.html` | UCI | The protocol between engine and GUI. |

Page notes:

- **Bitboards and the mailbox:** why Fattorini keeps both representations, and what each is
  used for.
- **Attacks:** leaper tables for knights, kings and pawns. Sliding-piece lookup with magic
  bitboards, and PEXT where the CPU supports it. Explain how Fattorini chooses between them.
- **Zobrist hashing:** move the Zobrist explanation out of
  `docs/search/transposition-table.html` into this page. Replace it there with a short sentence
  that links here. Cover how the key is updated incrementally, including side to move, castling
  rights and en passant, exactly as the code does it.
- **Legal move generation:** confirm in `movegen/` that Fattorini generates legal moves
  directly, then explain how it handles pins, check evasions, castling through attacked
  squares, and the en passant edge cases.
- **Making and unmaking moves:** whether Fattorini copies the board or undoes moves (check the
  code), what it updates, and how the repetition history is kept. Link to the existing
  "Terminal positions" page for the rules themselves.
- **Perft:** what it counts, the standard test positions and their known totals (use the ones in
  `perft.rs`), and how to use divide output to find a bug.
- **UCI:** the commands Fattorini handles (`uci`, `isready`, `ucinewgame`, `position`, `go`,
  `stop`, `setoption`, `quit`) and what it reports (`id`, `option`, `info`, `bestmove`). List
  only what `uci.rs` actually implements.

## Index changes (`docs/index.html`)

- Add the two chapters before Evaluation, using the same markup as the existing chapters:
  `<h3 id="introduction" class="chapter">` and `<h3 id="board" class="chapter">`, each with its
  "Top" link and a `<ul class="contents">` of entries with `title` and `what` spans.
- Add both chapters to the top of the Contents list.
- In the second lead paragraph, add a sentence on how to read the site: newcomers should start
  with the Introduction, the chapters build on one another, and engine authors can jump straight
  to the technique they need.
- Update the "Last revised" date in the footer.

## Cross-links

- Link from existing pages to the new ones wherever a concept is now explained there, for
  example "Terminal positions" → "Making and unmaking moves", and "Transposition table" →
  "Zobrist hashing".
- Check that every link on the site resolves, including relative paths from the new folders.

## Finishing

- Do not change any engine code.
- Check every new page in a browser, in both light and dark mode, if you can.
- Work on a new branch from `bartolomeo`, and commit with a clear message.
- End with a summary that lists the new files, the changed files, and any place where these
  notes disagreed with the code.

## Amended by the repository's rules (Claude Code, 2026-12-07)

The brief above was written by Claude.ai, outside the repository. Where it meets the repository's
rules, the rules win:

- **No git for Claude:** Claude gives the developer the commands; one commit at the end of the
  session (docs-editing.md).
- **No template** (docs-editing.md): only the shared frame (head, navigation, footer, link style,
  tone) is matched; each page gets the sections its content needs.
- **No promise about the pages** on any page or in the index lead: "briefly and in plain
  terms" describes the reader to the writer, not the page to the reader. The index's reading
  sentence states the chapter order and no more.
- **The browser check is the developer's,** light and dark, the SVG first.
- **Timing against 2026.12.0:** open; the developer decides.

## Checked against the code (Claude Code, 2026-12-07)

What each Board page will claim, and where the brief is wrong. The code wins.

### Bitboards and the mailbox (`board/mod.rs`, `board/make_move.rs`)

- Twelve bitboards, one per piece (colour and type), plus a 64-entry mailbox of `Option<Piece>`.
  Occupancy, by colour or in all, is not stored: it is ORed from the twelve on demand.
- The mailbox answers "what stands here" in one read (captures in `make_move`, move ordering);
  the bitboards answer "where are they all" (attacks, pins, the network's threat inputs).
- `place_piece` and `remove_piece` are the only two places both change, and with them the hash
  and the three correction keys: four structures kept in step by two functions.

### Attacks (`movegen/sliding.rs`, `bitboard.rs`, `main.rs`)

- **Brief wrong:** there are no magic bitboards and no choice between magics and PEXT. Sliders
  use PEXT only: the occupancy is masked by the square's relevant mask, PEXT packs those bits
  into an index, one table read gives the attack set. 102,400 rook patterns and 5,248 bishop
  patterns, one flat array each, built at compile time by `const fn` (the carry-rippler walks
  the mask's subsets in PEXT's order).
- The relevant mask leaves out each ray's edge square: whether it is occupied never changes the
  attacks.
- The release needs an x86-64-v3 CPU (BMI2 for PEXT, AVX2, FMA); `main` refuses an older one
  with one line on stderr, before any UCI exchange. The page says so instead of "where the CPU
  supports it".
- Leapers (knight, king, pawn) from step tables; to confirm in `knight.rs`, `king.rs`,
  `pawn.rs` when writing.

### Zobrist hashing (`board/zobrist.rs`)

- Keys from splitmix64 with fixed seeds, computed at compile time: 12 x 64 piece-square, 4
  castling (one per right, not 16 per combination), 64 en passant (by square, not by file), one
  for Black to move.
- En passant is hashed whenever the square is set, whether or not a capture is possible: a
  missed repetition at worst, never a false one.
- The halfmove clock is left out of the key.
- Castling and en passant update as "XOR the old contribution out, the new one in", not by
  diffing.
- Three more keys ride along (pawns; White's other pieces; Black's), for correction history:
  one sentence and a link to its page.
- Moved out of `transposition-table.html`, leaving a sentence and a link there.

### Legal move generation (`movegen/legal.rs`, `movegen/mod.rs`)

- **Brief wrong:** Fattorini does not generate legal moves directly. It generates
  pseudo-legal moves, then judges each legal on the board before it (`Legality`), without
  making it: king square, pinned pieces and checkers computed once a position.
  - Pins: an enemy slider that sees the king on an empty board, with exactly one piece between,
    of the king's colour. A pinned piece may move only along the line through king and pin.
  - Check: in double check only the king moves; in single check a move must capture the
    checker or land between it and the king.
  - King moves: attacked squares tested with the king lifted off the board, so it cannot step
    back along a checking slider's line.
  - Castling: the generator already tests every square of the king's path; legality passes it.
  - En passant: the one move made and tested the plain way, as two pawns leave one rank at once.
- Its tests compare it with make-and-test on hand-picked positions and random games.
- Title stays; the index line becomes "Pins and checks judged before a move is made, not after."

### Making and unmaking moves (`board/make_move.rs`, `search.rs`)

- Both, not either: `make_move` changes the board in place and returns an `UndoInfo` receipt
  (captured piece type, castling rights, en passant square, halfmove clock); `unmake_move` takes
  the receipt back. The board is also `Copy`, and some callers copy instead (UCI's divide,
  `Legality`'s en passant test). What search does: to confirm when writing.
- Castling rights cleared on a king move, a rook leaving its corner, and a rook captured on it.
- Null move: its own make and unmake, touching only side to move and en passant.
- Repetitions: search keeps the hashes of the ancestors and looks back only as far as the
  halfmove clock allows. A single earlier occurrence counts as a repetition, not three.
- **Aside, not for the page:** `is_repetition`'s comment (search.rs, around line 2834)
  justifies the single repetition "without a transposition table"; Fattorini has one. A stale
  comment for the developer to judge.

### Perft (`perft.rs`, `uci.rs`)

- **Brief wrong:** `perft.rs` holds only the start position (20, 400, 8,902 at depths 1 to 3).
  Kiwipete and the other standard positions appear only in `legal.rs`'s and `make_move.rs`'s
  tests, with no totals. The page quotes the start position's totals from the code and names
  Kiwipete with totals quoted from the Chess Programming Wiki, linked, or leaves them out:
  the developer decides.
- Bulk counting: at the last ply legal moves are counted, not made.
- `go perft <depth>` over UCI prints divide output (each root move and its count, then
  `Nodes searched`), the shape Stockfish prints: compare the two, move by move, and descend
  into the one that differs.
- Its comment cites "CLAUDE.md rule 2" and a `perft` dev binary; neither exists any more.
  Another stale comment, for the developer.

### UCI (`uci.rs`)

- **Brief incomplete:** also handled are `ponderhit` and `go perft`. `debug` and `register`
  are not.
- `go`: `depth`, `wtime`, `btime`, `winc`, `binc`, `movestogo`, `movetime`, `infinite`,
  `ponder`. Not `nodes`, `mate`, `searchmoves`.
- Options: Hash, Threads, SyzygyPath, MultiPV, Ponder, Move Overhead.
- Reports: `id name`, `id author`, `option`, `uciok`, `readyok`, a startup `info string`,
  `info depth ... seldepth ... [multipv] score ... nodes ... nps ... hashfull ... time ... pv`,
  `bestmove [ponder]`, and `bestmove 0000` when no legal move exists.

### Introduction

Not yet checked: `fattorini-in-brief.html` needs the list of what Fattorini leaves out, from
`search.rs` and the network code. Next pass.
