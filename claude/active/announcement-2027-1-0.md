# Announcing 2027.1.0

**Status:** planned 2026-12-18 with the developer, while the release's gauntlet played. Step 17 of
release-2027-1-0.md. Its rules follow ccrl-announcement.md, which holds 2026.11.0's posts.

## Decided (the developer, 2026-12-18)

- **Two posts, the same day:** on the CCRL forum (Fattorini's first post there, the account now
  active; a new account's first two posts wait for approval), a reply in its topic of new engines
  or submissions if it has one, as TalkChess does, else a new topic as the pinned guide asks of new
  engines; and a reply in
  TalkChess's shared topic of new engine releases, as 2026.11.0's
  (https://talkchess.com/viewtopic.php?t=86481&start=120). In January that topic is likely a new
  one for 2027's first half: check which before posting.
- **Strength: the figures and a link.** The estimate, the gain over 2026.11.0, the six anchors
  named in one line, and a link to the README's Strength section for the table and the method.
- **The book in both posts,** one line each.
- **Kept from ccrl-announcement.md:** BBCode, each paragraph one line (phpBB keeps every line
  break and reads no Markdown); the same facts in both posts; credits name only code or data used
  (Lc0's data), never ideas; the author's name and country; the code declared AI assisted; the
  default hash 16 MB; no Lichess rating (fattorini-bot mostly plays development versions).

## Blanks

Filled from Ordo's fit on the gauntlet, as the README's: `<ESTIMATE ± ERROR>` and
`<GAIN ± ERROR>`. The anchors' list is CCRL 40/15 of 2026-12-14, frozen (release-2027-1-0.md).
Below, the drafts are wrapped for reading; before posting, join each paragraph into one line.

## CCRL forum: a reply in its dedicated topic, or a new topic

**Subject:** Fattorini 2027.1.0, a UCI engine in Rust

    Hello,

    I'd like to submit Fattorini 2027.1.0 for testing. Thank you for testing 2026.11.0.

    [list]
    [*]Engine: Fattorini 2027.1.0, a UCI engine written in Rust.
    [*]Download: [url=https://github.com/cigizeta/fattorini/releases/tag/v2027.1.0]GitHub
    release v2027.1.0[/url], one Windows x64 .exe with the network embedded and no other files.
    It needs AVX2 (x86-64-v3). The version is in both the file name and the UCI id name.
    [*]Estimated strength: <ESTIMATE ± ERROR> on CCRL 40/15, one CPU, <GAIN ± ERROR> Elo above
    2026.11.0. Both versions played 400 games at 10"+0.1" against each of Simbelmyne 1.10.0,
    Princhess 0.22.0, RubiChess 1.9, Ethereal 12.75, Tucano 12.00 and Seer 2.6.0, rated together
    by Ordo with the six held near their ratings on the 40/15 list of 2026-12-14. The table and the method are in the
    [url=https://github.com/cigizeta/fattorini#strength]README[/url].
    [*]Author: Calogero Zarba, Italy.
    [*]Open source: yes, AGPLv3. Source:
    [url=https://github.com/cigizeta/fattorini]github.com/cigizeta/fattorini[/url].
    [*]Homepage: [url=https://cigizeta.github.io/fattorini/]cigizeta.github.io/fattorini[/url].
    Please link Fattorini's entry on the CCRL lists to this page rather than to the GitHub
    repository.
    [*]Credits: the network was trained on positions from Leela Chess Zero's test91 training data
    (ODbL), converted by Fattorini's own code.
    [*]Coding: AI assisted.
    [/list]

    What changed: a new network, (65,452 +> 512) * 2 -> 16 -> 32 -> 1, with king buckets and
    threat inputs; the search and time parameters tuned again with it; Move Overhead now 100 ms by
    default. A book explaining the engine's techniques,
    [url=https://cigizeta.github.io/fattorini/]Behind Fattorini[/url], is on its site and attached
    to the release as PDF and EPUB.

    The default hash is 16 MB and the default is 1 thread, set through the usual Hash and Threads
    options. It has no own book, and pondering is off by default.

    Thank you for your time and your testing.

    Calogero Zarba

## TalkChess: a reply in the topic of new engine releases

**Subject:** Fattorini 2027.1.0

    Hello everyone,

    Fattorini 2027.1.0 is out: [url=https://github.com/cigizeta/fattorini/releases/tag/v2027.1.0]
    GitHub release v2027.1.0[/url], one Windows x64 .exe with the network embedded. It needs AVX2
    (x86-64-v3). Source: [url=https://github.com/cigizeta/fattorini]github.com/cigizeta/fattorini
    [/url], AGPLv3.

    [list]
    [*]Strength: estimated at <ESTIMATE ± ERROR> on CCRL 40/15, one CPU, <GAIN ± ERROR> Elo above
    2026.11.0, from a double gauntlet at 10"+0.1" against Simbelmyne, Princhess, RubiChess,
    Ethereal, Tucano and Seer, every game rated in one Ordo fit, the six held near their ratings on the 40/15 list of
    2026-12-14. Details in the
    [url=https://github.com/cigizeta/fattorini#strength]README[/url].
    [*]Evaluation: a new network, (65,452 +> 512) * 2 -> 16 -> 32 -> 1: 8 king buckets of
    piece-square inputs, castling rights and the en passant file, typed threat inputs, and two
    hidden layers. Trained on positions from Leela Chess Zero's test91 training data (ODbL),
    converted by Fattorini's own code.
    [*]Search: its margins and the time management tuned again by SPSA with the new network.
    [*]Book: [url=https://cigizeta.github.io/fattorini/]Behind Fattorini: Techniques of modern
    chess programming[/url], written alongside the engine, on its site and attached to the release
    as PDF and EPUB.
    [*]Author: Calogero Zarba, Italy. The code is AI assisted.
    [/list]

    Feedback and test results are very welcome.

    Calogero Zarba

## Steps

1. The blanks filled from the fit, once the README's are.
2. On the release's day, after it is published (release-2027-1-0.md, step 14): the links checked
   (the tag's page, the README's `#strength`, the site); TalkChess's current topic found; on the CCRL forum, a dedicated topic of new engines or
   submissions looked for (the developer, 2026-12-18), the post replying there if one exists.
3. Each draft previewed in its forum's editor, then posted; the CCRL post's approval waited for.
4. This document to `done/`.
