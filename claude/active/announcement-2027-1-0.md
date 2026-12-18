# Announcing 2027.1.0

**Status:** planned 2026-12-18 with the developer, while the release's gauntlet played. Step 17 of
release-2027-1-0.md. Its rules follow ccrl-announcement.md, which holds 2026.11.0's posts.

## Decided (the developer, 2026-12-18)

- **Two posts, the same day:** on the CCRL forum (Fattorini's first post there, the account now
  active; a new account's first two posts wait for approval), a new topic in CCRL Public named
  "Fattorini", where every later release replies (the developer, 2026-12-18; the forum has no
  shared topic of releases, as TalkChess does); and a reply in
  TalkChess's shared topic of new engine releases, as 2026.11.0's
  (https://talkchess.com/viewtopic.php?t=86481&start=120). In January that topic is likely a new
  one for 2027's first half: check which before posting.
- **Strength: the figures and a link.** The estimate, the gain over 2026.11.0, the six anchors
  named in one line, and a link to the README's Strength section for the table and the method.
- **One text for both posts,** only the subject differing; the book in it, one line.
- **Kept from ccrl-announcement.md:** BBCode, each paragraph one line (phpBB keeps every line
  break and reads no Markdown); credits name only code or data used
  (Lc0's data), never ideas; the author's name and country; the code declared AI assisted; the
  default hash 16 MB; no Lichess rating (fattorini-bot mostly plays development versions).

## Blanks

Filled from Ordo's fit on the gauntlet, as the README's: `<ESTIMATE ± ERROR>` and
`<GAIN ± ERROR>`. The anchors' list is CCRL 40/15 of 2026-12-14, frozen (release-2027-1-0.md).
Below, the draft is wrapped for reading; before posting, join each paragraph into one line.

## The post, one text for both forums (the developer, 2026-12-18)

**Subject:** on the CCRL forum, the new topic's, `Fattorini`; on TalkChess, the reply's,
`Fattorini 2027.1.0`. The body is the same.

    Hello everyone,

    Fattorini 2027.1.0, a UCI engine written in Rust, is out, and I'd like to submit it to the
    rating lists. Thank you to the CCRL testers for testing 2026.11.0.

    [list]
    [*]Download: [url=https://github.com/cigizeta/fattorini/releases/tag/v2027.1.0]GitHub
    release v2027.1.0[/url], one Windows x64 .exe with the network embedded and no other files.
    It needs AVX2 (x86-64-v3). The version is in both the file name and the UCI id name.
    [*]Estimated strength: <ESTIMATE ± ERROR> on CCRL 40/15, one CPU, <GAIN ± ERROR> Elo above
    2026.11.0. Both versions played 400 games at 10"+0.1" against each of Simbelmyne 1.10.0,
    Princhess 0.22.0, RubiChess 1.9, Ethereal 12.75, Tucano 12.00 and Seer 2.6.0, rated together
    by Ordo with the six held near their ratings on the 40/15 list of 2026-12-14. The table and
    the method are in the [url=https://github.com/cigizeta/fattorini#strength]README[/url].
    [*]Evaluation: a new network, (65,452 +> 512) * 2 -> 16 -> 32 -> 1: 8 king buckets of
    piece-square inputs, castling rights and the en passant file, typed threat inputs, and two
    hidden layers.
    [*]Search: its margins and the time management tuned again by SPSA with the new network;
    Move Overhead now 100 ms by default.
    [*]Book: [url=https://cigizeta.github.io/fattorini/]Behind Fattorini: Techniques of modern
    chess programming[/url], written alongside the engine, on its site and attached to the release
    as PDF and EPUB.
    [*]Homepage: [url=https://cigizeta.github.io/fattorini/]cigizeta.github.io/fattorini[/url].
    CCRL testers: please link Fattorini's entry on the lists to this page rather than to the
    GitHub repository.
    [*]Open source: yes, AGPLv3. Source:
    [url=https://github.com/cigizeta/fattorini]github.com/cigizeta/fattorini[/url].
    [*]Credits: the network was trained on positions from Leela Chess Zero's test91 training data
    (ODbL), converted by Fattorini's own code.
    [*]Author: Calogero Zarba, Italy. The code is AI assisted.
    [/list]

    The default hash is 16 MB and the default is 1 thread, set through the usual Hash and Threads
    options. It has no own book, and pondering is off by default.

    Feedback and test results are very welcome.

    Calogero Zarba

## Steps

1. The blanks filled from the fit, once the README's are.
2. On the release's day, after it is published (release-2027-1-0.md, step 14): the links checked
   (the tag's page, the README's `#strength`, the site); TalkChess's current topic found.
3. The post previewed in each forum's editor, then posted; the CCRL post's approval waited for.
4. This document to `done/`.
