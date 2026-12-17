# Editing docs/ (the developer, 2026-12-06)

Every page of `docs/` is checked against the code before 2026.12.0 (TODO.md).

**A collaborative effort (the developer, 2026-12-08):** the developer sets the content, as notes or
rough prose; Claude puts it into a first form, fixes the English, and drafts on request; the
developer decides what stays. Who typed a line does not matter. Claude still reviews against the
code and the repository's rules, and edits a page only when asked. (This replaces the rule of
2026-12-07, under which the developer alone wrote the prose.)

**Claude writes most of the book for now (the developer, 2026-12-14):** for 2026.12.0, or more
likely 2027.1.0, the developer accepts that Claude writes most of the prose, while the developer is
still learning the subject. In a later version, the developer rewrites the whole book line by line,
in their own style. Until then, a page is judged on being accurate and clear, not on being
the developer's own.

## How we work

- **The editor reads as the reader** and stops only where something feels wrong. A line that reads
  clearly and says something true stays, whoever wrote it: the editor's duty is that every line
  works, not that every line is theirs.
- **The writer reviews each of the editor's edits** (pasted as `git diff docs/`): accurate against
  the code, clear, within the repository's rules.
- **A fault met twice is a pattern:** the writer then looks for it on every page, not only the one
  being read.
- **One commit at the end of a session,** not one per edit.

## The source (the developer, 2026-12-07)

- **One paragraph, one line.** The Markdown is never wrapped or justified by hand: each paragraph
  is written on a single line, however long, and the editor wraps it. A list item likewise.
- **Written for humans:** terse and dense, every word doing work.
- **American English** (the developer, 2026-12-09): color, not colour; the serial comma in every
  list of three or more (a, b, and c); no genitive after a word ending in s (the color of both
  pieces, not both pieces' color).
- **Symbols in prose are plain letters** (the developer, 2026-12-09): N, D, 2 × D, never `D` or
  2D; code formatting only for notation quoted as such (`N +> D`, `* 2`).
- **Numbers as values are digits** (the developer, 2026-12-10): a value, a bound, or a payoff is
  written -1, 0, 1, 1/2, never "minus one", "zero", "one half". Counting words stay words ("one
  feature for each piece", "two hidden layers"), and so do names (zero-sum game).
- **Pseudocode is Python** (the developer, 2026-12-11), the language closest to pseudocode, never
  Rust: fenced as `python`, and it would parse, if a parser read it. No words in place of code ("for
  each child", "stop: no other child can matter"), no verbosity: a `max` over a generator rather
  than a loop where one line says it. Names the reader can follow without their definitions
  (`position.children()`, `evaluate`) are assumed, and so is `inf`, from `math`, unimported. Each
  snippet stands alone (the developer, 2026-12-11): a name means what its own block and the prose
  around it say, never what another snippet defined (`evaluate` judges from White's point of view
  in minimax, from the side to move's in negamax).
- **Rust after 2027.1.0** (the developer, 2026-12-16): the book moves from Python to Rust in a
  version after 2027.1.0, with the developer's own rewrite of the engine, in Rust from the first
  attempt (stockfish-board.md). 2027.1.0 ships with Python as above. The rules for Rust snippets
  (what they may assume, what they avoid) are written then.
- **Python's own names for math in a snippet** (the developer, 2026-12-15): `math.log` for the
  natural logarithm, never a bare `log` or `ln`; `ln` stays for formulas outside Python
  (expected-score.md, loss-and-optimizer.md).
- **At most 80 characters a line in a snippet** (the developer, 2026-12-15), for the PDF and the
  EPUB: a long condition or call is wrapped in parentheses, its continuation lines indented.
- **Never ^ for a power** (the developer, 2026-12-14): Python's `**`, as expected-score.md writes
  `10 ** (-d / 400)`.
- **log is the natural logarithm, never ln** (the developer, 2026-12-17): formulas write `log`, as
  Python's `math.log` does; base 10 is written `log10`.
- **Binary units for sizes** (the developer, 2026-12-14): KiB, MiB, GiB, TiB, PiB, never kB, MB,
  GB, TB, PB; a source's decimal figure is converted.
- **No inventors' names** (the developer, 2026-12-15): a technique is not tied to the person who
  introduced it ("ProbCut comes from Othello, in 1995", never "Michael Buro introduced it"). Where
  and when may stay, when they help the reader.
- **An engine's name never attributes a technique** (the developer, 2026-12-15): no engine can
  claim to own one. A technique or a variant is described by what it does, and "some engines"
  stands for whoever uses it. An engine may be named as a historical landmark (Deep Blue,
  AlphaZero) or as a source the book uses (Lc0's data).
- **No description in any chapter** (the developer, 2026-12-12): a chapter's front matter holds
  its title alone.
- **The book's divisions** (the developer, 2026-12-09): parts (Evaluation, Training, ...), each
  of chapters (one page each), each of sections (its headings).
- **The book's own terms** (the developer, 2026-12-09): consistent within the book, whatever other
  sources say. A feature is binary, something a position has or not, as the network's
  inputs. Correction history starts from a single number, a moving average of the errors,
  then keeps one average for each binary feature, the features grouped by aspect of the position
  (the pawns, the knights and bishops), the hash of the position seen through an aspect, modulo
  N, picking its one true feature; never "trait" (the developer, 2026-12-15). The accumulator is the first layer, a way to compute; the vector it computes is its
  output. Never "feature transformer". Training is an attempt, never a run (the developer,
  2026-12-10): "run" in the code is a leftover. A move is a thing, a ply is a unit (the developer,
  2026-12-10): a move is what a side plays (Nf3), what move generation generates and search
  makes; a ply counts them, one side's step down the game or the tree ("six plies", "depth 9").
  Counts are in plies, except those chess itself defines in pairs (move numbers, the fifty-move
  rule), named as chess names them. The Search part makes this clear to the reader, where depth
  first appears.
- **The en passant square** (the developer, 2026-12-17): a position has one only when a legal en
  passant capture can be made on it, as the rules of chess see it, never merely after a double
  step, as FEN records it. The board representation chapter states it as an invariant among the
  five facts, and the difference from FEN at FEN; later chapters assume it without restating it.
- **Champion and challenger** (the developer, 2026-12-17): in a trial, the champion is the engine
  to beat and always comes first; the challenger is the engine under test and always comes second.
  Every score, pair outcome, and Elo difference is the champion's, so a positive Elo means the
  champion is stronger. The Games between engines chapter introduces both terms.
- **Payoff and expected score** (the developer, 2026-12-10), each from its own literature: a
  game's payoff is +1, 0, or -1 for a side (game theory, zero-sum); the expected payoff runs from
  -1 to 1 (Lc0's Q is one); the expected score runs from 0 to 1, as Elo uses it, and equals
  (expected payoff + 1) / 2. A position's game-theoretic value is its payoff under optimal play,
  as a tablebase or a mate proves it. "Value" alone is not a term: a plain number. An evaluation
  function returns an evaluation, in centipawns, and so does an alpha-beta search; "score" alone
  is not a term.
- **Fail-low and fail-high** (the developer, 2026-12-13): the nouns are hyphenated ("a fail-high",
  "after a fail-low"), as one word the reader takes at once; the verbs are not ("the position fails
  high"). The bounds are inclusive: a result at or below alpha fails low, at or above beta fails
  high, and only a result strictly between them is exact, never "inside the window". Never
  "reaches beta" (the developer, 2026-12-14): a result is "at least beta", or the position "fails
  high". Nor "reach" for any bound (the developer, 2026-12-15): a value "is at least the raised
  beta", never "gains enough to reach" it.

## Links (the developer, 2026-12-07)

In order of preference:

1. **Wikipedia,** for general ideas (chess, minimax, alpha-beta, Elo, a neural network, SPSA),
   even when the site has a page on the same idea.
2. **Our own page, seldom** (the developer, 2026-12-07): a cross link only where the reader needs
   that page to follow this one, never merely because the site covers the term.
3. **The Chess Programming Wiki,** linked directly (chessprogramming.org, hosted by Lichess; never
   the Wayback Machine, the developer, 2026-12-08), where Wikipedia stops.
4. **Nothing else** (the developer, 2026-12-13): no research paper, no author's write-up, no code,
   no forum or blog. A term that neither Wikipedia nor the Chess Programming Wiki covers stays
   unlinked.

Only a term's first occurrence in the book is linked, in the order of the contents (the developer,
2026-12-09; it was each page's first). Links in the text stay plain: only the
homepage's own links (Download, Source, Author) carry the leaving-the-site mark.

No chapter links to another (the developer, 2026-12-09): a link within the book is lost on
paper, where the PDF's footnotes give only the addresses of links leaving it. A chapter that needs
another names it in the text, as "the chapter on the accumulator". The homepage's contents, on
the site only, are the one exception.

## No template

The pages were drafted on one skeleton: a lead, "Why it works", "The idea", "Parameters and
pitfalls". It is dropped: a template is a rigid structure and binds creativity. Each page gets the
structure its content needs, and headings that say what their sections say. Restructured page by
page as the editor reads, never in one sweep.

What the old skeleton got wrong, so as not to repeat it:

- **"Why it works" claims a verdict** the reader may dispute (PeSTO, next to any NNUE, does not
  work). A heading states what a section says, never that the technique succeeds.
- **"The idea"** headed the mechanism, while the idea was in the section before.
- **A technique's limits had no place** and fell into a list of implementation pitfalls.
- **"Limits" as a closing section** then became a template of its own (the developer,
  2026-12-13). A limit is stated, if at all, where the text it limits is, never gathered at the end.

## Scope (the developer, 2026-12-08)

The book covers slightly more than Fattorini uses: a technique earns its page for its history
(Texel tuning) or because a future version will use it. Such a page is not off-topic; one line
says where Fattorini stands, so the reader does not look for it in the code.

The Evaluation chapter opens on "Evaluation functions", introductory and historical (hand-crafted,
NNUE, networks for MCTS, no details), then "Hand-crafted evaluation", then the NNUE pages.
Networks for MCTS get no page of their own until Fattorini implements MCTS (the developer,
2026-12-09): the introduction covers them. Texel tuning opens the Tuning
chapter, before SPSA.

## Faults found

- **A page's promises about itself** ("briefly and in plain terms"): the reader decides that.
- **A reference the reader cannot resolve** ("how both are tuned", "it" after two sentences on
  something else).
- **A past participle after a comma, read as a verb** ("every piece on the board, read from
  tables"). Seen once; a pattern if met again.
- **A term the page never introduced** ("the table" on a page that never said whose table): name
  the owner instead ("the accumulator"). A pattern, met twice on piece-square-inputs.md.
- **A gerund as subject, with "it" for its object** ("Searching it is the only exact answer"): a
  vague subject, and an "it" the reader must resolve. A pattern, met twice (the developer,
  2026-12-12): make a character the subject ("Only a search of the capture answers that").
- **Fattorini's details in the explanation** (the developer, 2026-12-10): the body of a page
  explains the technique in general terms; Fattorini, its values, and the specific files or tools it
  uses (a named opening book) go to the page's own "In Fattorini" section. A pattern, met twice on
  bootstrapping-from-pesto.md. Even there, a value is given only when there is a reason behind it
  (a search depth, a margin); arbitrary sizes that change at any time (a corpus's positions, a
  named opening book) are left out (the developer, 2026-12-10).
- **"In Fattorini" for original ideas alone** (the developer, 2026-12-11): a page gets the section
  only when Fattorini does something of its own. A simple choice (a constant, a standard variant)
  is left out, not given a section.
- **"Every other"** (the developer, 2026-12-14) reads as "every second", or as "none of the
  others": name the set instead ("a node below the root").
- **Out of scope:** what a technique is to Fattorini's training belongs on the training pages, not
  on the page explaining the technique (PeSTO's role as the opponent every network must beat).
