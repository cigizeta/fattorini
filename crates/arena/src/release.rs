//! `arena release <player>@<suffix> [--bench-nodes <n>] [--dry-run]`: a binary release, built here
//! and uploaded to GitHub as a draft with `gh`, the developer's own login. Hidden like `snapshot`:
//! not in the usage.
//!
//! The gauntlet that measures a release plays a local build of the commit, before any tag. On a
//! final tag, `--bench-nodes` gives that build's `bench` count, and the release is refused if its own
//! `.exe` counts otherwise: the same count proves the same search. Optional on a dry run or a
//! candidate, checked when given.
//!
//! A release is a snapshot's build (`snapshot::build_embedded`, the snapshot's rule) made at a tag,
//! with three differences: the description says the tag where a snapshot says the commit; the C
//! runtime is linked statically, so no Visual C++ Redistributable is needed where it runs; and the
//! third-party notices are embedded, `fattorini licenses` printing them.
//!
//! PGO is measured at every release, and shipped only when `SHIP_PGO` says so: not yet
//! (2026-12-17: about -0.6% on 2027.1.0's engine, whose hot paths are SIMD kernels bound by memory).
//! Beside the plain build, an instrumented build's `bench` counts the hot paths, and a third build
//! is optimized from those counts. That build must count the plain one's `bench` nodes, or the
//! release is refused: PGO changes speed, never the search. Their speeds, the best of three runs
//! each on an idle machine, are printed; a slower PGO build refuses the release if it ships, and
//! warns otherwise. The profile is never stored; its
//! fingerprint, a SHA-256 of the counts as text, is printed, stable across builds of one source.
//!
//! Three files are uploaded:
//! the `.exe`, and the book's PDF and EPUB, rendered here at the tag by `bin/site --book` (never
//! picked up from an earlier render), each named by the tag as the `.exe` is. The release's text is
//! `RELEASE-NOTES.md`, committed before the tag and passed as it is. The site is not deployed here:
//! the `site` workflow deploys it when the draft is published.
//!
//! `bin/site` is Bash, run through the Git Bash that `bin/arena` names in `FATTORINI_BASH`: given a
//! bare `bash`, `Command` searches System32 before the PATH, and may start WSL's bash there instead.
//!
//! The version is CalVer, `YYYY.M.N`: the year, the month without a leading zero (Cargo refuses
//! one), and N counting that month's releases from 0. It must be the current UTC month's, so a
//! release prepared in one month and published in the next cannot carry the old one. Only the final
//! tag is refused: a candidate or a dry run warns, so the candidates can be proven in the month
//! before the release.
//!
//! Every check comes before the upload, each refusal saying why: the player; HEAD exactly at a tag,
//! the tree unmodified, the tag `v<version>` or a candidate `v<version>-rc.<n>` of the workspace's
//! version (so `id name` and the tag never disagree), the notes naming that version (so a release
//! never carries the previous one's); the version's month, on a final tag; `cargo about`, Quarto, `llvm-profdata` and `gh` there, no
//! release of the tag yet; then the builds, the `.exe` importing no `VCRUNTIME140.dll`, its `about`
//! saying the description, the PGO build's `bench` nodes equal to its own; then the book, the
//! PDF and the EPUB each there and not empty. `gh release create --verify-tag` refuses a tag not yet pushed, rather than
//! creating one from the default branch. A tag seen by anyone is never moved nor reused: a broken
//! candidate's draft is deleted and the next candidate tagged.
//!
//! `--dry-run` builds, renders and checks everything it can with no tag and no upload, as
//! `v0.0.0-dry-run`, and prints the three files' paths, to be read before any tag, and the profile's
//! fingerprint.

use std::process;

use super::match_player::{self, Engines};
use super::snapshot::{self, EmbeddedBuild, Pgo};

/// Where a release is built, apart from the snapshots' `target/snapshot`: other flags (the static
/// runtime) would otherwise rebuild everything each time one follows the other.
const RELEASE_TARGET_DIR: &str = "target/release-build";

/// The release's text, at the repository's root (`bin/arena` runs from there).
const NOTES: &str = "RELEASE-NOTES.md";

/// What a dry run calls itself, in place of a tag.
const DRY_RUN_TAG: &str = "v0.0.0-dry-run";

/// Where `bin/site --book` writes the book, its stem `output-file` in `docs/_quarto-book.yml`.
const BOOK_PDF: &str = "docs/_book/fattorini.pdf";
const BOOK_EPUB: &str = "docs/_book/fattorini.epub";

/// The Git Bash that `bin/arena` exports, as a Windows path.
const BASH_VARIABLE: &str = "FATTORINI_BASH";

/// The version every crate of the workspace shares (`[workspace.package]`), the engine's `id name`.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The plain build, uploaded unless `SHIP_PGO`. Each build has its own directory, their flags differing, so
/// none makes another rebuild everything on the next run.
const PLAIN_TARGET_DIR: &str = "target/release-plain";

/// The instrumented build, and where its `bench` writes its counts.
const PGO_GENERATE_TARGET_DIR: &str = "target/release-pgo-generate";
const PROFRAW_DIR: &str = "target/release-pgo-generate/profraw";

/// The build optimized from the counts, measured against the plain one, uploaded if `SHIP_PGO`.
const PGO_TARGET_DIR: &str = "target/release-pgo";

/// Whether the PGO build ships, the developer's decision for a release (2026-12-17): false while
/// PGO gains nothing (about -0.6% on 2027.1.0's engine). False: the plain build ships, a slower PGO
/// build warns. True: the PGO build ships, and a slower one refuses the release.
const SHIP_PGO: bool = false;

/// How many times each `.exe` benches for the speed check, alternating, the best of each compared.
const SPEED_RUNS: usize = 3;

/// `arena release <player>@<suffix> [--bench-nodes <n>] [--dry-run]`: makes the draft, or says why
/// not and exits.
pub(crate) fn command(rest: &[String]) {
    let usage = || -> ! {
        eprintln!(
            "usage: arena release <player>@<untuned|search-tuned|search-time-tuned> [--bench-nodes <n>] [--dry-run], the player pesto or a generation's winner; --bench-nodes the gauntlet binary's bench count, required on a final tag"
        );
        process::exit(2);
    };
    let [name, flags @ ..] = rest else { usage() };
    let mut dry_run = false;
    let mut bench_nodes = None;
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        match flag.as_str() {
            "--dry-run" => dry_run = true,
            "--bench-nodes" => match flags.next().map(|n| n.parse::<u64>()) {
                Some(Ok(n)) => bench_nodes = Some(n),
                _ => usage(),
            },
            _ => usage(),
        }
    }
    if let Err(message) = release(name, dry_run, bench_nodes) {
        eprintln!("{message}");
        process::exit(1);
    }
}

fn release(name: &str, dry_run: bool, bench_nodes: Option<u64>) -> Result<(), String> {
    // 1. The player, as a snapshot's.
    let Some((player, _)) = name.split_once('@') else {
        return Err(format!("{name:?}: say what it plays with, as {name}@search-tuned"));
    };
    snapshot::may_snapshot(player)?;
    let entry = match_player::resolve_player(name, false, &Engines::load()?)?;

    // 2. The tag and the notes, then the version's month.
    let notes = std::fs::read_to_string(NOTES).map_err(|error| format!("{NOTES}: {error}"))?;
    let tag = if dry_run {
        DRY_RUN_TAG.to_string()
    } else {
        let tag = output("git", &["describe", "--exact-match", "--tags", "HEAD"])
            .map_err(|error| format!("HEAD is at no tag, and a release is made only at one: {error}"))?;
        if fattorini::pipeline::protocol::current_commit().contains("modified") {
            return Err("the working tree is modified: a release is built from its tag alone".to_string());
        }
        check_tag(&tag, VERSION)?;
        if !names_version(&notes, VERSION) {
            return Err(format!("{NOTES} does not name {VERSION}: still the previous release's?"));
        }
        if !is_candidate(&tag) && bench_nodes.is_none() {
            return Err(format!(
                "{tag} is a final tag: give --bench-nodes <n>, the bench count of the binary the gauntlet played, so the release is proven to search as it did"
            ));
        }
        tag
    };
    // Only the final tag must be of its month: a candidate may come the month before (the developer,
    // 2026-12-17), as a dry run may.
    let now = time::OffsetDateTime::now_utc();
    if let Err(message) = check_month(VERSION, now.year(), u8::from(now.month())) {
        if !dry_run && !is_candidate(&tag) {
            return Err(message);
        }
        eprintln!("warning, the final tag would stop here: {message}");
    }

    // 3. The tools, and no release of the tag yet.
    output("cargo", &["about", "--version"]).map_err(|error| format!("cargo-about is needed for the notices: {error}"))?;
    output("quarto", &["--version"]).map_err(|error| format!("Quarto is needed for the book (winget install Posit.Quarto): {error}"))?;
    let llvm_profdata = llvm_profdata()?;
    let bash = std::env::var(BASH_VARIABLE)
        .map_err(|_| format!("{BASH_VARIABLE} is unset: run the arena through bin/arena, which names its Git Bash there"))?;
    if !dry_run {
        output("gh", &["--version"]).map_err(|error| format!("gh is needed for the upload: {error}"))?;
        if output("gh", &["release", "view", &tag]).is_ok() {
            return Err(format!("{tag} already has a release on GitHub: a tag is never reused"));
        }
    }

    // 4. The notices, `about.toml` saying which licenses are accepted, for the engine's crate alone.
    std::fs::create_dir_all(RELEASE_TARGET_DIR).map_err(|error| format!("failed to create {RELEASE_TARGET_DIR}: {error}"))?;
    let notices = format!("{RELEASE_TARGET_DIR}/notices.txt");
    output(
        "cargo",
        &["about", "generate", "--manifest-path", "crates/fattorini/Cargo.toml", "--config", "about.toml", "--output-file", &notices, "about.hbs"],
    )
    .map_err(|error| format!("cargo about failed to write the notices: {error}"))?;

    // 5. The builds: plain, the one uploaded; instrumented; then optimized from the instrumented
    // one's counts, measured and never uploaded. All embed the same files and description; the
    // parameter files are removed after the last.
    let stem = format!("fattorini-{tag}");
    let exe = format!("{RELEASE_TARGET_DIR}/{stem}.exe");
    // The one shipped is `exe`; the other keeps a suffix, measured only.
    let (plain_exe, pgo_exe) = if SHIP_PGO {
        (format!("{RELEASE_TARGET_DIR}/{stem}-plain.exe"), exe.clone())
    } else {
        (exe.clone(), format!("{RELEASE_TARGET_DIR}/{stem}-pgo.exe"))
    };
    let measured_only = if SHIP_PGO { &plain_exe } else { &pgo_exe };
    let generate_exe = format!("{PGO_GENERATE_TARGET_DIR}/fattorini-pgo-generate.exe");
    let profdata = format!("{RELEASE_TARGET_DIR}/{stem}.profdata");
    let files = snapshot::parameter_files(entry.parameters, entry.time, RELEASE_TARGET_DIR, &stem)?;
    let description = snapshot::describe_release(name, &tag, &snapshot::now_text());
    let build = |target_dir, pgo, out: &str| {
        let build = EmbeddedBuild {
            network: entry.net.as_deref(),
            parameters: &files,
            description: &description,
            notices: Some(&notices),
            target_dir,
            static_runtime: true,
            release: true,
            pgo,
        };
        snapshot::build_embedded(&build, out)
    };
    let built = build(PLAIN_TARGET_DIR, Pgo::None, &plain_exe)
        .and_then(|()| build(PGO_GENERATE_TARGET_DIR, Pgo::Generate(PROFRAW_DIR), &generate_exe))
        .and_then(|()| take_profile(&generate_exe, &llvm_profdata, &profdata))
        .and_then(|()| build(PGO_TARGET_DIR, Pgo::Use(&profdata), &pgo_exe));
    files.remove();
    built?;

    // 6. The profile's fingerprint, the counts as text hashed. `bench` is deterministic, so the same
    // source gives the same counts: with PGO shipped, the release on main must print the passing
    // candidate's fingerprint, proving the same engine.
    let fingerprint = fingerprint(&llvm_profdata, &profdata, &format!("{RELEASE_TARGET_DIR}/{stem}.counts.txt"))?;
    println!("profile {fingerprint}");

    // 7. The checks on the `.exe` shipped, then the two builds' nodes and speeds.
    let bytes = std::fs::read(&exe).map_err(|error| format!("{exe}: {error}"))?;
    if imports_dynamic_runtime(&bytes) {
        return Err(format!("{exe} imports VCRUNTIME140.dll: the C runtime is not static"));
    }
    let about = output(&exe, &["about"])?;
    if !about.contains(&description) {
        return Err(format!("{exe} about says {about:?}, not the description {description:?}"));
    }
    println!("{about}");
    let nodes = compare_speed(&plain_exe, &pgo_exe)?;
    // The gauntlet played a local build of the same commit, not this `.exe`: equal `bench` nodes
    // prove this one searches as that one did (the developer, 2026-12-17).
    if let Some(expected) = bench_nodes {
        if nodes != expected {
            return Err(format!("{exe} bench counts {nodes} nodes, not the gauntlet binary's {expected}: not the engine the gauntlet measured"));
        }
        println!("bench counts {nodes} nodes, as the gauntlet binary did");
    }

    // 8. The book, rendered here at the tag. The previous render's files go first, so a render that
    // fails to write them can never leave older ones to be copied.
    for book in [BOOK_PDF, BOOK_EPUB] {
        match std::fs::remove_file(book) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("failed to remove the previous {book}: {error}")),
        }
    }
    println!("rendering the book: bin/site --book");
    let status = process::Command::new(&bash)
        .args(["bin/site", "--book"])
        .status()
        .map_err(|error| format!("failed to run {bash}: {error}"))?;
    if !status.success() {
        return Err(format!("bin/site --book failed ({status}): no draft made"));
    }
    let pdf = format!("{RELEASE_TARGET_DIR}/{stem}.pdf");
    let epub = format!("{RELEASE_TARGET_DIR}/{stem}.epub");
    for (from, to) in [(BOOK_PDF, &pdf), (BOOK_EPUB, &epub)] {
        let size = std::fs::metadata(from).map_err(|error| format!("{from}, not rendered: {error}"))?.len();
        if size == 0 {
            return Err(format!("{from} is empty: no draft made"));
        }
        std::fs::copy(from, to).map_err(|error| format!("failed to copy {from} to {to}: {error}"))?;
    }

    // 9. The draft.
    if dry_run {
        println!(
            "dry run passed, nothing uploaded; read them before any tag:\n  {exe}\n  {pdf}\n  {epub}\nnever uploaded: {measured_only}, measured only\nprofile {fingerprint}"
        );
        return Ok(());
    }
    let title = format!("Fattorini {tag}");
    let status = process::Command::new("gh")
        .args(["release", "create", &tag, &exe, &pdf, &epub, "--draft", "--verify-tag", "--title", &title, "--notes-file", NOTES])
        .status()
        .map_err(|error| format!("failed to run gh: {error}"))?;
    if !status.success() {
        return Err(format!("gh release create failed ({status}): no draft made"));
    }
    println!("drafted {tag}: read it on GitHub, then publish it there");
    Ok(())
}

/// The stdout of `program` with `args`, trimmed, or why it failed, with its stderr.
fn output(program: &str, args: &[&str]) -> Result<String, String> {
    let output = process::Command::new(program).args(args).output().map_err(|error| format!("failed to run {program}: {error}"))?;
    if !output.status.success() {
        return Err(format!("{program} {} failed ({}): {}", args.join(" "), output.status, String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// `llvm-profdata.exe`, from `rustup component add llvm-tools`, in the toolchain's own sysroot.
fn llvm_profdata() -> Result<String, String> {
    let sysroot = output("rustc", &["--print", "sysroot"])?;
    let path = format!("{sysroot}/lib/rustlib/x86_64-pc-windows-msvc/bin/llvm-profdata.exe");
    if !std::path::Path::new(&path).is_file() {
        return Err(format!("llvm-profdata is needed for PGO, not found at {path}: rustup component add llvm-tools"));
    }
    Ok(path)
}

/// Runs the instrumented `.exe`'s `bench`, its counts written into `PROFRAW_DIR`, emptied first so
/// no earlier run's counts mix in; then merges them into `profdata`.
fn take_profile(generate_exe: &str, llvm_profdata: &str, profdata: &str) -> Result<(), String> {
    match std::fs::remove_dir_all(PROFRAW_DIR) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("failed to empty {PROFRAW_DIR}: {error}")),
    }
    std::fs::create_dir_all(PROFRAW_DIR).map_err(|error| format!("failed to create {PROFRAW_DIR}: {error}"))?;
    let pattern = std::path::absolute(format!("{PROFRAW_DIR}/fattorini-%p.profraw")).map_err(|error| error.to_string())?;
    println!("taking the profile: {generate_exe} bench");
    let run = process::Command::new(generate_exe)
        .arg("bench")
        .env("LLVM_PROFILE_FILE", pattern)
        .output()
        .map_err(|error| format!("failed to run {generate_exe}: {error}"))?;
    if !run.status.success() {
        return Err(format!("{generate_exe} bench failed ({}): {}", run.status, String::from_utf8_lossy(&run.stderr).trim()));
    }
    let written = std::fs::read_dir(PROFRAW_DIR).map_err(|error| format!("{PROFRAW_DIR}: {error}"))?.count();
    if written == 0 {
        return Err(format!("{generate_exe} bench wrote no counts into {PROFRAW_DIR}"));
    }
    output(llvm_profdata, &["merge", "-o", profdata, PROFRAW_DIR]).map_err(|error| format!("llvm-profdata merge failed: {error}"))?;
    Ok(())
}

/// The SHA-256 of the profile's counts as text, written to `counts` and hashed by Windows' own
/// `certutil` (no dependency for it). The text, not the `.profdata`: the file's bytes may carry
/// what differs between two builds of the same source.
fn fingerprint(llvm_profdata: &str, profdata: &str, counts: &str) -> Result<String, String> {
    let text = output(llvm_profdata, &["show", "--all-functions", "--counts", profdata]).map_err(|error| format!("llvm-profdata show failed: {error}"))?;
    std::fs::write(counts, text).map_err(|error| format!("{counts}: {error}"))?;
    let hashed = output("certutil", &["-hashfile", counts, "SHA256"])?;
    certutil_hash(&hashed).ok_or_else(|| format!("certutil gave no SHA-256 for {counts}: {hashed:?}"))
}

/// The hash in `certutil -hashfile`'s output: the line after the first, 64 hex digits once its
/// spaces are gone (older Windows separate the bytes), in lower case.
fn certutil_hash(output: &str) -> Option<String> {
    let line = output.lines().nth(1)?;
    let hex: String = line.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    (hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(hex)
}

/// Benches the plain and the PGO `.exe`, alternating, `SPEED_RUNS` times each. Every run must count
/// the same nodes: PGO changes speed, never the search, so a difference is a fault of the compiler
/// and refuses the release. A PGO build slower than the plain one refuses the release if it ships
/// (`SHIP_PGO`), and is reported loudly otherwise. Returns the nodes every run counted.
fn compare_speed(plain_exe: &str, pgo_exe: &str) -> Result<u64, String> {
    let mut nodes = None;
    let (mut plain_best, mut pgo_best) = (0, 0);
    for run in 1..=SPEED_RUNS {
        for (which, path) in [("plain", plain_exe), ("PGO", pgo_exe)] {
            let bench = output(path, &["bench"])?;
            let line = bench.lines().last().unwrap_or("");
            let (counted, nps) = parse_bench_line(line).ok_or_else(|| format!("{path} bench ended with {line:?}, not <n> nodes <n> nps"))?;
            println!("bench {run}/{SPEED_RUNS}, {which}: {counted} nodes {nps} nps");
            if *nodes.get_or_insert(counted) != counted {
                return Err(format!("{path} counted {counted} nodes, not {}: PGO changed the search", nodes.unwrap_or(0)));
            }
            let best = if which == "plain" { &mut plain_best } else { &mut pgo_best };
            *best = (*best).max(nps);
        }
    }
    let gain = (pgo_best as f64 / plain_best.max(1) as f64 - 1.0) * 100.0;
    println!("best of {SPEED_RUNS}: plain {plain_best} nps, PGO {pgo_best} nps, {gain:+.1}%");
    match (SHIP_PGO, pgo_best < plain_best) {
        (true, true) => {
            return Err(format!(
                "the PGO build, the one shipped, is slower than the plain one ({gain:+.1}%): check the machine is idle (no build, training, self-play or replay), then look at the profile"
            ));
        }
        (true, false) => println!("PGO gains {gain:+.1}%: the PGO build ships"),
        (false, true) => eprintln!("WARNING: the PGO build is slower than the plain one ({gain:+.1}%); the plain build ships"),
        (false, false) => println!("PGO gains {gain:+.1}%: the plain build ships all the same (SHIP_PGO is false)"),
    }
    Ok(nodes.unwrap_or(0))
}

/// The nodes and the nps of `bench`'s last line, `<n> nodes <n> nps`.
fn parse_bench_line(line: &str) -> Option<(u64, u64)> {
    match line.split_whitespace().collect::<Vec<_>>()[..] {
        [nodes, "nodes", nps, "nps"] => Some((nodes.parse().ok()?, nps.parse().ok()?)),
        _ => None,
    }
}

/// Whether `tag` is a release candidate, `v<version>-rc.<n>` (`check_tag` has checked its form).
fn is_candidate(tag: &str) -> bool {
    tag.contains("-rc.")
}

/// Whether `version` is CalVer `YYYY.M.N` of the given year and month: `2026.11.0` in November 2026,
/// never `2026.10.3` nor `2026.011.0`.
fn check_month(version: &str, year: i32, month: u8) -> Result<(), String> {
    let prefix = format!("{year}.{month}.");
    let release = version.strip_prefix(&prefix);
    if release.is_some_and(|n| !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit())) {
        return Ok(());
    }
    Err(format!(
        "the workspace's version is {version}, not this month's {prefix}<n>: set Cargo.toml's [workspace.package] version, N counting this month's releases from 0"
    ))
}

/// Whether `tag` is `v<version>` or a release candidate `v<version>-rc.<n>`: candidates share the
/// version they lead to, so they need no version change of their own.
fn check_tag(tag: &str, version: &str) -> Result<(), String> {
    let release = format!("v{version}");
    let candidate = tag.strip_prefix(&format!("{release}-rc.")).is_some_and(|n| !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit()));
    if tag == release || candidate {
        return Ok(());
    }
    Err(format!("the tag {tag} is neither {release} nor {release}-rc.<n>: the workspace's version is {version}"))
}

/// Whether `text` names `version` as a whole: `2026.11.0` in `v2026.11.0` or `2026.11.0.` at a
/// sentence's end, never inside `12026.11.0` or `2026.11.01`.
fn names_version(text: &str, version: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices(version).any(|(at, _)| {
        let before = at.checked_sub(1).map(|i| bytes[i]);
        let after = bytes.get(at + version.len()).copied();
        let after_next = bytes.get(at + version.len() + 1).copied();
        let joined_before = before.is_some_and(|byte| byte.is_ascii_digit() || byte == b'.');
        let joined_after = after.is_some_and(|byte| byte.is_ascii_digit())
            || (after == Some(b'.') && after_next.is_some_and(|byte| byte.is_ascii_digit()));
        !joined_before && !joined_after
    })
}

/// Whether an `.exe`'s bytes name the dynamic C runtime among its imports. Import names are ASCII
/// in the file, so a search does what `dumpbin /imports` would, with no Visual Studio shell.
fn imports_dynamic_runtime(bytes: &[u8]) -> bool {
    const NAME: &[u8] = b"vcruntime140";
    bytes.windows(NAME.len()).any(|window| window.eq_ignore_ascii_case(NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_the_current_months() {
        for version in ["2026.11.0", "2026.11.1", "2026.11.12"] {
            assert!(check_month(version, 2026, 11).is_ok(), "{version}");
        }
        assert!(check_month("2026.1.0", 2026, 1).is_ok());
        for version in ["2026.10.3", "2025.11.0", "2026.12.0", "2026.011.0", "2026.11", "2026.11.", "2026.11.x", "2026.110.0", "0.1.0"] {
            assert!(check_month(version, 2026, 11).is_err(), "{version}");
        }
    }

    #[test]
    fn a_tag_is_the_version_or_one_of_its_candidates() {
        for tag in ["v2026.11.0", "v2026.11.0-rc.1", "v2026.11.0-rc.12"] {
            assert!(check_tag(tag, "2026.11.0").is_ok(), "{tag}");
        }
        for tag in ["2026.11.0", "v2026.11.1", "v2026.11.0-rc", "v2026.11.0-rc.", "v2026.11.0-rc.x", "v2026.11.0-beta.1", "v2026.11.00"] {
            assert!(check_tag(tag, "2026.11.0").is_err(), "{tag}");
        }
    }

    #[test]
    fn the_notes_must_name_the_version_whole() {
        assert!(names_version("# Fattorini 2026.11.0\n", "2026.11.0"));
        assert!(names_version("its tag, `v2026.11.0`.", "2026.11.0"));
        assert!(names_version("released as 2026.11.0.", "2026.11.0"));
        assert!(!names_version("# Fattorini 2026.10.0\n", "2026.11.0"));
        assert!(!names_version("version 2026.11.01", "2026.11.0"));
        assert!(!names_version("version 12026.11.0", "2026.11.0"));
        assert!(!names_version("version 2026.11.0.1", "2026.11.0"));
    }

    #[test]
    fn only_rc_tags_are_candidates() {
        assert!(is_candidate("v2027.1.0-rc.1"));
        assert!(!is_candidate("v2027.1.0"));
        assert!(!is_candidate(DRY_RUN_TAG));
    }

    #[test]
    fn the_bench_line_gives_nodes_then_nps() {
        assert_eq!(parse_bench_line("63283116 nodes 1410000 nps"), Some((63_283_116, 1_410_000)));
        assert_eq!(parse_bench_line("63283116 nodes"), None);
        assert_eq!(parse_bench_line("x nodes 1 nps"), None);
        assert_eq!(parse_bench_line(""), None);
    }

    #[test]
    fn certutil_gives_its_hash_on_the_second_line() {
        let hex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let today = format!("SHA256 hash of counts.txt:\n{hex}\nCertUtil: -hashfile command completed successfully.");
        assert_eq!(certutil_hash(&today).as_deref(), Some(hex));
        let spaced = hex.as_bytes().chunks(2).map(|pair| std::str::from_utf8(pair).unwrap().to_ascii_uppercase()).collect::<Vec<_>>().join(" ");
        let older = format!("SHA256 hash of file counts.txt:\n{spaced}\nCertUtil: -hashfile command completed successfully.");
        assert_eq!(certutil_hash(&older).as_deref(), Some(hex));
        assert_eq!(certutil_hash("CertUtil: error"), None);
    }

    #[test]
    fn the_dynamic_runtime_is_found_in_any_case() {
        assert!(imports_dynamic_runtime(b"\0KERNEL32.dll\0VCRUNTIME140.dll\0"));
        assert!(imports_dynamic_runtime(b"\0vcruntime140_1.dll\0"));
        assert!(!imports_dynamic_runtime(b"\0KERNEL32.dll\0ntdll.dll\0"));
    }
}
