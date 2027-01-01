# CLAUDE.md -- Fattorini

**Fattorini** is a UCI chess engine, written in Rust, whose neural network evaluation functions
are trained on a limited compute budget.

## Never leak secrets or sensitive information

Assume everything committed may become public, forever, history included. **Never write**, to any
file, commit message, issue, pull request, published page or external service:

- **Secrets:** passwords, tokens, API keys, Lichess or other credentials of any kind, even expired
  or fake-looking ones.
- **Identifying details beyond what the project already names:** IP addresses, MAC addresses,
  e-mail addresses, share names, serial numbers, paths that reveal more than the data root, and
  **machine names** and anything describing the developer's machines, how many there are, their
  hardware or age (the developer, 2026-10-24): a machine is named by its role alone, never by its
  hostname, in files and in conversation alike. Write as generally as the point allows.
- **Personal or household information:** schedules, habits, travel, when the home is empty or a
  machine is off, where the developer works or lives.

Real values live only in gitignored local files (as `data/engines.yaml`), with committed examples
holding placeholders. Before writing a file the developer may commit, check it for any of the above;
when in doubt, leave it out and ask. A leak already committed cannot be fixed by a later commit:
say so at once, so the developer can rewrite history and rotate the secret.

**The same holds in conversation (the developer, 2026-10-24):** neither Claude nor the developer
mentions any of the above in a chat. Claude never brings it up, not even to quote what it found;
it names the file and line instead. When the developer's message or pasted output carries some (a
prompt with the user name, a path, a schedule), Claude says so in one line, without repeating it,
so the developer can be more careful next time.

## Network notation (the developer, 2026-12-01)

Every NNUE architecture is written, in files and in conversation alike, as:

```
(N +> 512) * 2 -> 16 -> 32 -> 1
```

- `+>` is the sparse first layer: a table of `N` rows, the rows of the active features **summed**
  into the accumulator (and updated incrementally, move by move). It is not a matrix
  multiplication, and `N` sets no cost of an evaluation: only the table's memory and training's
  time a step.
- `* 2`, outside the parentheses: the same table for each perspective, the two accumulators joined
  before the head.
- `->` is a dense layer, a true matrix multiplication.
- No notation for the active count (the developer, 2026-12-09): it is an estimate, easy to get
  wrong, while `N` is exact. Say it in words where it matters, as what an evaluation pays for.

Never write `N -> 512` for the first layer: it reads as a matrix multiplication, which it is not.

## No autonomous writes allowed

The development of this project assumes that access to NotebookEdit, Bash,
and Monitor is fully denied to Claude. As a consequence, Git is also
fully denied.

## claude/ organization

Each repository has its own `claude/` directory (prose, distinct from the
`.claude/` harness config), holding `TODO.md` plus `active/`, `done/`, and
`archived/`.

- `active/`: work in progress.
- `done/`: completed, verified work, moved from `active/` as-is, no rename.
- `archived/`: superseded/abandoned/stale docs, moved here as-is with
  a "superseded, see X" note if applicable.

Source code must never reference a `claude/` document (bare filename or
path) -- inline the "why" directly in the code instead. Fix existing
violations opportunistically, not as a sweep.

Within `claude/`, docs may reference each other, but only by bare filename,
because filenames survive moves between the three subdirectories; paths do not.

## Design first, implement later

Do not rush off implementing. First discuss the design thoroughly, then write
the implementation plan as a document in `claude/active/`, and only then apply
it.

## Fenced blocks

When you want the developer to run something themselves, such as shell
commands or a commit, put it inside a fenced block so that they can copy it.
Put each command in its own fenced block: three consecutive commands are
three fenced blocks, never one block holding all three. Commit messages
must be one line only.

## Development platform: Windows only

Fattorini is developed, tested, measured and distributed on native Windows only,
not WSL (decided 2026-10-05: CCRL testers run a Windows binary). **Linux is
no longer a target platform (decided 2026-10-08):** new code is written for
Windows alone, with no `#[cfg(not(windows))]` twin, no `$OSTYPE` branch and no
Linux path, and nothing is built or tested on Linux. The shell is **Git
Bash**, never PowerShell or cmd: every command in a fenced block uses Bash
syntax.

- Machines are named by role only, never by hostname or description: training needs a machine with
  a GPU, and Lichess plays on a machine of its own. Which machines exist lives only in gitignored
  local files. Speed and A/B measurements may run on any machine (decided 2026-10-18), as long as
  it is idle (no build, training, self-play or replay beside them), plugged in, and every
  side of one comparison runs on the same machine. Idle is hard to see (the developer,
  2027-01-01: the same program measured 3.4% slower, probably while Google Drive was uploading), so
  whenever Claude gives a speed measurement to run, it first reminds the developer to quit what is
  not needed in the tray and to wait until Google Drive has finished syncing, above all after an
  attempt. Both sides are measured minutes apart, never against a figure from another day; a
  difference under about 2% is measured again before it is believed.
- Rust uses the default `x86_64-pc-windows-msvc` toolchain on Windows.
- The scripts in `bin/` stay Bash, one copy only, run from Git Bash on
  Windows: no PowerShell or batch twins. Windows paths are converted with
  `cygpath -u`.
- Line endings are governed by `.gitattributes` (`bin/**`, `*.sh`, `*.awk`
  always LF; `*.bat`, `*.cmd`, `*.ps1` always CRLF). Every other text file
  is stored LF and checked out with the OS's native endings, CRLF on Windows.
- Windows-specific Rust code needs no `#[cfg]` pair any more, and no new
  dependency when a few lines suffice. The data root is the repository's gitignored `data/`. The arena's
  snapshots of the engine go straight to Drive's `data/snapshots/`, never locally; lichess-bot
  runs one of them.
  **Nothing in this repository reads or writes `%LOCALAPPDATA%`** (the developer, 2026-11-06), nor
  anywhere outside the repository and Drive; a release is a plain `.exe` that writes nothing.
  Google Drive is `G:` (`/g` in Git Bash), and Fattorini's store on it is `G:/My Drive/fattorini`,
  the same tree as `data/`. Folders there under the project's older names (as `temper-chess`) hold
  stale attempts: never look there.
- Git Bash rewrites arguments that look like Unix paths when calling native
  Windows programs; prefix the command with `MSYS_NO_PATHCONV=1` when that
  bites. It did not help with `winget` (2026-10-07, an `--override "/features ..."`
  still arrived as `C:/Program Files/Git/features`); a leading space inside
  the quoted argument (`" /features ..."`) does, since only an argument
  starting with `/` is rewritten.
- Code that launches processes cannot rely on Bash: Rust's `Command` needs
  the real executable name, including `.exe` or `.cmd`.

## Run the binaries through bin/

When giving the developer a command that runs a Fattorini binary, always use its wrapper in `bin/`
(`bin/fattorini`, `bin/smithy`, `bin/arena`), never `cargo run`, `cargo build` followed by
`target/release/...`, or a bare `target/...` path. Each wrapper builds
the release binary if needed, `cd`s to the repository root, and sets what the binary needs:
`bin/smithy` also requires libtorch in `data/libtorch/` (`bin/libtorch.sh` installs it) and puts its
DLLs on `PATH`. Only tests (`cargo test ...`) are given as cargo commands.

## docs/ is a collaborative book (the developer, 2026-12-08)

`docs/` is written together: the developer sets the content, as notes or rough prose; Claude puts
it into a first form, fixes the English, drafts on request, and reviews against the code and the
repository's rules; the developer decides what stays. Who typed a line does not matter. **Claude
edits `docs/` only when asked:** a page that a source change makes wrong is named to the developer,
never fixed in passing. The rules of the writing are in `docs-editing.md`, under `claude/`.

## Style: Williams's lessons (the developer, 2026-12-11)

All prose, in files and in conversation alike, follows the principles of Joseph M. Williams, *Style:
Lessons in Clarity and Grace*, here in our own words:

- **Characters as subjects, actions as verbs:** "the engine decides", never "the decision of the
  engine is". Avoid nominalizations.
- **Short subjects:** the subject comes first and stays short, with the verb soon after; a long
  clause goes after the verb, never before it.
- **Old before new (cohesion):** begin a sentence with what the reader already knows, end it with
  what is new, so each sentence picks up where the last one left off.
- **Consistent topics (coherence):** the subjects of a paragraph's sentences name the same few
  characters, so the reader sees what the paragraph is about.
- **Stress at the end (emphasis):** put the word that matters most last in its sentence.
- **The point first (motivation):** a paragraph, a section or a chapter states its problem and its
  point early, then develops them.
- **Concision:** cut what repeats, what the reader can infer, and words that say little (hedges,
  intensifiers, "in order to").
- **Shape long sentences:** when a sentence must be long, keep its core short and add to it at the
  end, rather than packing clauses before the verb.
- **Clarity before elegance:** a sentence is first clear; grace comes from balance and rhythm, never
  at clarity's cost.

## Peer engines (the developer, 2026-12-14)

Claude can read five peer engines, which `bin/peers.sh` clones into `../fattorini-peers`, beside
this repository, each a shallow clone of the tag below (granted, read-only, in
`.claude/settings.json`). A tag changes only when the developer says so, and then in
`bin/peers.sh` (rerun it), here, in the matching `peers/*-module-map.md` header, and in its line
numbers:

| Engine    | Folder                         | Tag      | Source                                     |
|-----------|--------------------------------|----------|--------------------------------------------|
| Tony      | `../fattorini-peers/Tony`      | `2.1`    | `github.com/cturan/Tony`                   |
| Stockfish | `../fattorini-peers/Stockfish` | `sf_19`  | `github.com/official-stockfish/Stockfish`  |
| Gaia      | `../fattorini-peers/gaiachess` | `v4.5.1` | `github.com/jromang/gaiachess`             |
| Reckless  | `../fattorini-peers/Reckless`  | `v0.9.0` | `github.com/codedeliveryservice/Reckless`  |
| Ethereal  | `../fattorini-peers/Ethereal`  | `v14.00` | `github.com/AndyGrant/Ethereal`            |

Claude reads them to compare ideas and never writes to them. Their licenses differ from Fattorini's:
check one before borrowing code, and cite the engine and tag when an idea comes from it.

## Licensing

Fattorini is AGPLv3 only (`LICENSE`, `AGPL-3.0-only`): the developer's goal
is that nobody makes money by forking or using the code, and AGPLv3 also
obliges anyone running a modified Fattorini engine as a network service to share its
source. GPLv3 code may be combined with it (AGPLv3 section 13).

## No em dashes

Never write em dashes (—) or en dashes (–) to any file in this
repository, Markdown or otherwise. Write a double hyphen (--) instead.
Ordinary hyphens (-) are fine.
