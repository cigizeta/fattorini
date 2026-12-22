# Tony in English

**Status:** translated (2026-12-15): `data/peers/tony/tony.en.t` (6,988 lines, line for line),
`glossary.md`, `reading-guide.md` (six sittings). The reading waits: Stockfish is studied first
(the developer, 2026-12-16), Tony then as a comparison.

## Why

The study of the four peer engines starts from Tony 2.1 (the developer, 2026-12-15): it impressed
the developer, and it is one file, `../fattorini-peers/Tony/tony.t`, 6,988 lines in Tony's own language (compiled
by `t.lua`), whose keywords and names are Turkish. Translated, it reads as English pseudo-code;
Claude then tells the developer what to read, in which order.

## Decisions (the developer, 2026-12-15)

- **Internal use only,** in `data/peers/tony/` (gitignored, never committed, never published).
  Tony is MIT: a copy would carry its notice; keeping it local raises no question. The folder keeps
  Tony's `LICENSE` beside the translation all the same.
- **Tony 2.1, at its tag,** as every peer engine; `../fattorini-peers/Tony` is never written to.

## Design

1. **The glossary first:** `data/peers/tony/glossary.md`, every keyword (`sabit` const, `yapı`
   struct, `işlev` fn, `eğer`/`yoksa` if/else, `dön` return, `genel` global, ...) and every Turkish
   word found in the names, each translated once, so 7,000 lines use one vocabulary. Ambiguous
   words (`şah`: king, or check) are settled by context and noted.
2. **The translation,** `data/peers/tony/tony.en.t`: line for line, so line N of the English file is
   line N of `tony.t` and a reference as `tony.t:5425` holds in both. Only words change: keywords,
   names, comments; never the structure, the numbers, the operators. Names joined by `_` stay
   joined (`taş_anahtarı` to `piece_key`).
3. **In chunks** of about 500 lines, each against the glossary; a word missing from it is added to
   the glossary first, never translated ad hoc.
4. **Checked:** the line count equal to `tony.t`'s; no Turkish letter left (`ç ğ ı İ ö ş ü`); a
   sample of chunks read against the original.
5. **Then the reading guide,** `data/peers/tony/reading-guide.md`: the file's map (where the board,
   move generation, evaluation, search, time, threads live), then the parts worth reading, in
   order, each with its lines and what to look for, compared with Fattorini.
