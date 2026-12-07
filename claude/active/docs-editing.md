# Editing docs/ (the developer, 2026-12-06)

Every page of `docs/` is checked against the code before 2026.12.0 (TODO.md).

**The developer is the writer (2026-12-07):** prose is not source code. Every page's body was
emptied to its title and a TO BE FILLED mark, Claude's drafts left only in git's history. Claude
reviews what the developer writes (accuracy against the code, the repository's rules) and does not
write the pages' prose. The sections below date from when Claude wrote and the developer edited.

## How we work

- **The editor reads as the reader** and stops only where something feels wrong. A line that reads
  clearly and says something true stays, whoever wrote it: the editor's duty is that every line
  works, not that every line is theirs.
- **The writer reviews each of the editor's edits** (pasted as `git diff docs/`): accurate against
  the code, clear, within the repository's rules.
- **A fault met twice is a pattern:** the writer then looks for it on every page, not only the one
  being read.
- **One commit at the end of a session,** not one per edit.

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

## Faults found

- **A page's promises about itself** ("briefly and in plain terms"): the reader decides that.
- **A reference the reader cannot resolve** ("how both are tuned", "it" after two sentences on
  something else).
- **A past participle after a comma, read as a verb** ("every piece on the board, read from
  tables"). Seen once; a pattern if met again.
- **Out of scope:** what a technique is to Fattorini's training belongs on the training pages, not
  on the page explaining the technique (PeSTO's role as the opponent every network must beat).
