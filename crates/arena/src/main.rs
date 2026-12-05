//! `arena`: everything that plays games, and no libtorch. Its modes:
//!
//! - `arena match <champion> <challenger> [<n>]`, `sprt <champion> <challenger> <elo_d>`,
//!   `duel <champion> <challenger>`: two players named on the command line, the champion first
//!   (`match_player.rs`), under one of the three decision rules -- a best of
//!   `n` (`best_of.rs`, `MATCH_GAMES` by default, all n played with `--full`), the sequential
//!   probability ratio test (`sprt.rs`), or which of the two is stronger (`duel.rs`) -- each with
//!   exactly one of `--depth <1-9>` or `--time <clock>`.
//! - `arena tournament <id> [--report]`: a gauntlet, round robin or knockout on this machine, from
//!   `data/tournaments/<id>/config.yaml` (`tournament.rs`), its pairings interleaved
//!   (`schedule.rs`, `knockout.rs`), resumed when started again, its results as Markdown
//!   (`report.rs`).
//! - `arena start|stop|status`: an arena, playing the smithy's self-play, round-robin, gate and tune
//!   chores (`chores.rs`).
//! - `arena snapshot <player>@<suffix>`: a build of the engine with that player embedded,
//!   into Drive's `data/snapshots/` (`snapshot.rs`). Hidden: not in the usage.
//! - `arena release <player>@<suffix> [--dry-run]`: a binary release at a tag, built here and
//!   drafted on GitHub with `gh` (`release.rs`). Hidden: not in the usage.
//!
//! Every rule plays through one runner (`runner.rs`). How many pairs are in flight is not an option:
//! half the logical cores under a clock, each pair pinned to its own physical core so parallel games don't distort
//! each other's clocks (`cpu_topology.rs`), and one pair per logical core at a fixed depth, where
//! timing does not matter.
//!
//! `smithy` and this binary talk only through the files `fattorini::pipeline` defines.

mod best_of;
mod bracket;
mod chores;
mod clock;
mod config;
mod cpu_topology;
mod ctrlc_handler;
mod data_root;
mod duel;
mod engines;
mod game;
mod in_process;
mod knockout;
mod machine;
mod match_player;
mod memory;
mod pgn;
mod pgn_stats;
mod player;
mod players;
mod random_book;
mod release;
mod report;
mod results_db;
mod runner;
mod schedule;
mod score;
mod self_play;
mod snapshot;
mod sprt;
mod tablebase_label;
mod tournament;
mod uci_client;

use std::collections::HashMap;
use std::env;
use std::process;

use rusqlite::Connection;

use best_of::BestOf;
use config::{ControlSpec, Rule};
use duel::Duel;
use engines::EngineRegistry;
use runner::{Labels, Placement, Resolution, Run};
use sprt::Sprt;

// Self-play's threads all allocate at once, and Windows' system allocator does not scale with them;
// the measurement is beside `mimalloc` in Cargo.toml. The engine `fattorini` uses it too.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let mut args = env::args();
    args.next(); // skip argv[0], the binary's own path
    let Some(first) = args.next() else {
        print_usage_and_exit();
    };
    match first.as_str() {
        "start" | "stop" | "status" => chores::run(&first, &args.collect::<Vec<String>>()),
        "snapshot" => snapshot::command(&args.collect::<Vec<String>>()),
        "release" => release::command(&args.collect::<Vec<String>>()),
        "pgn-stats" => pgn_stats::command(&args.collect::<Vec<String>>()),
        "match" | "sprt" | "duel" => {
            let rest: Vec<String> = args.collect();
            let versus = parse_versus_args(&first, &rest).unwrap_or_else(|message| {
                eprintln!("{message}");
                print_usage_and_exit();
            });
            run_versus(&versus);
        }
        "tournament" => {
            let rest: Vec<String> = args.collect();
            match rest.as_slice() {
                [id] => run_tournament(id, false),
                [id, flag] if flag == "--report" => run_tournament(id, true),
                _ => print_usage_and_exit(),
            }
        }
        _ => print_usage_and_exit(),
    }
}

fn print_usage_and_exit() -> ! {
    eprintln!("usage: arena match <champion> <challenger> [<n>]      (--depth <d> | --time <clock>) [--hash <MB>] [--full]");
    eprintln!("       arena sprt  <champion> <challenger> <elo_d>    (--depth <d> | --time <clock>) [--hash <MB>]");
    eprintln!("       arena duel  <champion> <challenger>            (--depth <d> | --time <clock>) [--hash <MB>]");
    eprintln!("       arena tournament <id> [--report]");
    eprintln!("       arena start | stop | status");
    eprintln!("       arena pgn-stats <pgn>                            (each player's time and depth a move)");
    eprintln!("  tournament plays data/tournaments/<id>/config.yaml (examples/tournament.yaml): a gauntlet, round");
    eprintln!("        robin or knockout on this machine, resumed when started again, its results as Markdown in");
    eprintln!("        report.md beside it; --report prints them without playing (not for an unfinished knockout)");
    eprintln!("  match plays a best of n games, n even, {MATCH_GAMES} by default: the first side with more than n/2 points");
    eprintln!("        wins, n/2 each after all n is drawn; with --full all n are played even once the match is decided");
    eprintln!("  sprt  plays until the SPRT decides whether the challenger is at least elo_d stronger than the");
    eprintln!("        champion, at alpha = beta = 5%");
    eprintln!("  duel  plays pairs until one player's mean pair score passes 0.5 + 3.09 * sigma / sqrt(P), sigma");
    eprintln!("        the pair scores' deviation, drawn at 400 pairs (800 games), or as soon as neither could");
    eprintln!("        pass it by then whatever the pairs to come");
    eprintln!("  start plays the smithy's chores, self-play, round robins, gates and tunes, in the foreground until");
    eprintln!("        stopped: it idles on port 47823 until a smithy claims it, then serves that smithy alone, idle");
    eprintln!("        again once released; stop and status reach it from another terminal on this machine");
    eprintln!("  --depth <d>       a fixed depth from 1 to 9, one pair per logical core in parallel");
    eprintln!("  --time <clock>    a clock in seconds: Fischer, base+increment (180+2, 10+0.1), or repeating,");
    eprintln!("                    moves/base or moves/base+increment (40/900, 40/60+0.5); half the logical cores");
    eprintln!("                    in pairs, each pinned to its own physical core");
    eprintln!("  --hash <MB>       each player's transposition table, 1 to 1024, 16 by default; all the tables");
    eprintln!("                    together must stay under half the machine's RAM");
    eprintln!("  games are played in colour-reversed pairs");
    eprintln!("  a player is stockfish-<level> (0 to 20), stockfish-elo-<rating> (1320 to 3190), an engine of");
    eprintln!("  data/engines.yaml, or a Fattorini player: pesto, <config>-g<g>-a<n>, generation g's winner in attempt n,");
    eprintln!("  or <config>-g<g>-l<lambda>-a<n>, that lambda's candidate in generation g");
    eprintln!("  a Fattorini player is always followed by what it plays with: @untuned, the defaults; @search-tuned,");
    eprintln!("  its search tune; or @search-time-tuned, its search and time tunes; against an external engine it");
    eprintln!("  plays over UCI, built first with them embedded");
    process::exit(1);
}

/// A match's games when the command line gives none: 200 pairs, half a duel's most (`duel::MAX_PAIRS`).
const MATCH_GAMES: u32 = 400;

/// What `match`, `sprt` and `duel` were asked for: two players, a rule, a control, a table size.
struct Versus {
    champion: String,
    challenger: String,
    rule: Rule,
    control: ControlSpec,
    hash_mb: usize,
}

/// The arguments after `match`, `sprt` or `duel`: two players, champion then challenger, the rule's own value (`n` for `match`,
/// optional, `elo_d` for `sprt`, nothing for `duel`), exactly one of `--depth <d>` or `--time <clock>`, and
/// optionally `--hash <MB>` and, for `match` alone, `--full`, in any order after the positional arguments.
fn parse_versus_args(command: &str, args: &[String]) -> Result<Versus, String> {
    let usage = match command {
        "match" => {
            "match takes a champion and a challenger, optionally an even n, one of --depth <d> or --time <clock>, and \
             optionally --hash <MB> and --full"
        }
        "sprt" => {
            "sprt takes a champion and a challenger, elo_d, one of --depth <d> or --time <clock>, and optionally --hash \
             <MB>"
        }
        _ => "duel takes a champion and a challenger, one of --depth <d> or --time <clock>, and optionally --hash <MB>",
    };
    // The positional arguments are those before the first flag: a player's name never starts with `--`.
    let first_flag = args.iter().position(|arg| arg.starts_with("--")).unwrap_or(args.len());
    let (positional_args, flag_args) = args.split_at(first_flag);
    let (champion, challenger, value) = match (command, positional_args) {
        ("match" | "duel", [champion, challenger]) => (champion, challenger, None),
        ("match" | "sprt", [champion, challenger, value]) => (champion, challenger, Some(value)),
        _ => return Err(usage.to_string()),
    };
    // `--full` takes no value, so it leaves the flags before they are read in pairs.
    let fulls = flag_args.iter().filter(|arg| *arg == "--full").count();
    if fulls > 0 && command != "match" {
        return Err(format!("--full is for match alone: {usage}"));
    }
    if fulls > 1 {
        return Err(format!("--full at most once: {usage}"));
    }
    let flag_args: Vec<String> = flag_args.iter().filter(|arg| *arg != "--full").cloned().collect();
    let (control, hash_mb) = parse_flags(&flag_args).map_err(|message| format!("{message}: {usage}"))?;
    let rule = match (command, value) {
        ("match", value) => {
            let n: u32 = match value {
                None => MATCH_GAMES,
                Some(value) => value.parse().map_err(|_| format!("match: n must be a positive integer, got {value:?}"))?,
            };
            Rule::best_of(n, fulls == 1).map_err(|message| format!("match: {message}"))?
        }
        ("sprt", Some(value)) => {
            let elo_d: f64 = value.parse().map_err(|_| format!("sprt: elo_d must be a number of Elo, got {value:?}"))?;
            Rule::sprt(elo_d).map_err(|message| format!("sprt: {message}"))?
        }
        _ => Rule::Duel,
    };
    Ok(Versus { champion: champion.clone(), challenger: challenger.clone(), rule, control, hash_mb })
}

/// The flags after the positional arguments, as flag-value pairs: exactly one control, and `--hash`
/// at most once, from `HASH_MB_MIN` to `HASH_MB_MAX`, `DEFAULT_HASH_MB` when absent.
fn parse_flags(flags: &[String]) -> Result<(ControlSpec, usize), String> {
    let mut control = None;
    let mut hash_mb = None;
    for pair in flags.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("{} takes a value", pair[0]));
        };
        let repeated = match flag.as_str() {
            "--depth" | "--time" => {
                let parsed = if flag == "--depth" { ControlSpec::depth(value)? } else { ControlSpec::time(value)? };
                control.replace(parsed).is_some()
            }
            "--hash" => {
                let mb: usize = value
                    .parse()
                    .ok()
                    .filter(|mb| (fattorini::uci::HASH_MB_MIN..=fattorini::uci::HASH_MB_MAX).contains(mb))
                    .ok_or_else(|| {
                        format!("--hash is {} to {} MB, got {value:?}", fattorini::uci::HASH_MB_MIN, fattorini::uci::HASH_MB_MAX)
                    })?;
                hash_mb.replace(mb).is_some()
            }
            other => return Err(format!("unknown flag {other:?}")),
        };
        if repeated {
            return Err("exactly one of --depth and --time, and --hash at most once".to_string());
        }
    }
    let Some(control) = control else {
        return Err("one of --depth or --time is required".to_string());
    };
    Ok((control, hash_mb.unwrap_or(engines::DEFAULT_HASH_MB)))
}

/// Stops the run before anything starts unless every table of it fits (`memory.rs`).
fn check_memory(hash_mb: usize, threads: usize) {
    if let Err(message) = memory::check(hash_mb, 2 * threads) {
        eprintln!("{message}");
        process::exit(1);
    }
}

/// The line a folder's `spec.txt` holds: the rule by its value and the control, `duel at depth 9`. The
/// number of pairs in flight is not part of it: it changes how fast the games are played, not which
/// run they belong to, so a run can resume on another machine.
fn spec_line(rule: Rule, control: &ControlSpec) -> String {
    format!("{} at {}", rule.spec_text(), control.text)
}

/// The console prefix and outcome lines of a run under `rule`, `challenger` against `champion`.
fn versus_labels(rule: Rule, champion: &str, challenger: &str) -> Labels {
    match rule {
        Rule::BestOf { .. } => Labels {
            prefix: "match",
            challenger_wins: format!("{challenger} wins the match"),
            champion_wins: format!("{champion} wins the match"),
            drawn: "the match is drawn".to_string(),
        },
        Rule::Sprt(spec) => Labels {
            prefix: "sprt",
            challenger_wins: format!("H1: {challenger} is at least {} Elo stronger than {champion}", spec.elo_d),
            champion_wins: format!("H0: {challenger} is not {} Elo stronger than {champion}", spec.elo_d),
            drawn: "the SPRT never draws".to_string(),
        },
        Rule::Duel => Labels {
            prefix: "duel",
            challenger_wins: format!("{challenger} is stronger than {champion}"),
            champion_wins: format!("{champion} is stronger than {challenger}"),
            // Not "in 1000 games": a curtailed duel draws earlier, and its status says so.
            drawn: "the duel is drawn: neither is shown stronger".to_string(),
        },
    }
}

/// Plays `run` under a fresh `rule`. The one place a rule becomes a concrete `SequentialTest`.
fn play_rule(
    rule: Rule,
    run: &Run,
    registry: &EngineRegistry,
    db_connection: &mut Connection,
    stop_requested: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Option<Resolution> {
    match rule {
        Rule::BestOf { n, full } => runner::play(run, BestOf::new(n, full), registry, db_connection, stop_requested),
        Rule::Sprt(spec) => {
            runner::play(run, Sprt::new(spec.elo_d, sprt::ALPHA, sprt::BETA), registry, db_connection, stop_requested)
        }
        Rule::Duel => runner::play(run, Duel::new(), registry, db_connection, stop_requested),
    }
}

/// `arena match | sprt | duel`: one run between two players named on the command line
/// (`match_player::resolve_player`), with no tournament config; an external engine comes from
/// `data/engines.yaml` (`match_player::Engines`), read once for the run. Recorded in
/// a dated folder, `data/matches/<champion>-vs-<challenger>/<YYYYMMDD-HHMM>/`, whose `spec.txt` names its rule and
/// control and which gets a `result.txt` when the run ends. Rerunning the same command resumes the
/// latest run if it has none, and otherwise starts a new one (`match_player::choose_match_dir`); a
/// rerun with another rule, value or control is refused rather than resuming it.
///
/// The three rules share everything but the rule itself. The SPRT is one-sided: it asks whether the
/// challenger is at least `elo_d` stronger than the champion, so the order matters. With pairs in parallel, under either
/// control, only whole pairs are recorded, so a Ctrl+C loses the pairs in flight; with one pair in
/// flight each game is recorded as it ends (`Run::record_half_pairs`), so it loses only the game.
fn run_versus(versus: &Versus) {
    let (champion, challenger) = (versus.champion.as_str(), versus.challenger.as_str());
    if champion == challenger {
        eprintln!("a run needs two different players, got {champion:?} twice");
        process::exit(1);
    }
    let placement = Run::placement(versus.control.control);
    check_memory(versus.hash_mb, placement.threads);
    let dir =
        match_player::choose_match_dir(&match_player::pairing_dir(champion, challenger), &match_player::current_timestamp());
    let stop_requested = ctrlc_handler::install_ctrlc_handler();
    if play_versus_in(versus, &dir, &placement, &stop_requested).is_none() {
        println!("interrupted -- re-run the same command to resume");
    }
}

/// Plays `versus` in the folder `dir`, created if new and resumed otherwise, and writes its
/// `result.txt` once the rule resolves. A folder whose games already resolve the rule plays nothing:
/// the runner replays them to the same verdict. `None` if interrupted first.
fn play_versus_in(
    versus: &Versus, dir: &str, placement: &Placement, stop_requested: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Option<Resolution> {
    let (champion, challenger, rule, control) =
        (versus.champion.as_str(), versus.challenger.as_str(), versus.rule, &versus.control);
    let engines = match_player::Engines::load().unwrap_or_else(|message| {
        eprintln!("{message}");
        process::exit(1);
    });
    let in_process = match_player::plays_in_process(champion, challenger, &engines);
    let mut entries = HashMap::new();
    for name in [champion, challenger] {
        let mut entry = match_player::resolve_player(name, in_process, &engines).unwrap_or_else(|message| {
            eprintln!("{message}");
            process::exit(1);
        });
        match_player::set_hash(&mut entry, versus.hash_mb);
        if let Err(message) = match_player::build_uci_player(name, &entry) {
            eprintln!("{message}");
            process::exit(1);
        }
        entries.insert(name.to_string(), entry);
    }
    std::fs::create_dir_all(dir).unwrap_or_else(|error| panic!("failed to create {dir}: {error}"));
    let spec = spec_line(rule, control);
    if let Err(message) = match_player::claim_spec(dir, &spec) {
        eprintln!("{message}");
        process::exit(1);
    }
    let registry = EngineRegistry::from_entries(entries, dir);
    let mut db_connection = results_db::open(&format!("{dir}/results.db"));
    let event_name = format!("{champion} vs {challenger}");
    let pgn_path = format!("{dir}/games.pgn");
    println!("{event_name}: {spec}, {} MB of hash per player, recorded in {dir}", versus.hash_mb);

    let run = Run {
        event_name: &event_name,
        round: 1,
        champion_name: champion,
        challenger_name: challenger,
        control: control.control,
        threads: placement.threads,
        pin_to: placement.pin_to.clone(),
        // Half pairs need one pair in flight; with several, whole pairs only.
        record_half_pairs: placement.threads == 1,
        labels: versus_labels(rule, champion, challenger),
        pgn_path: &pgn_path,
    };
    let resolution = play_rule(rule, &run, &registry, &mut db_connection, stop_requested)?;
    let verdict = run.labels.line(resolution.outcome);
    match_player::write_result(dir, &format!("{}\n{verdict}\n", resolution.summary));
    println!("{verdict}, recorded in {}", match_player::result_path(dir));
    Some(resolution)
}

/// `arena tournament <id>`: plays tournament `id` on this machine to its end, or as far as a Ctrl+C
/// lets it, resuming what its folder already holds; then its report, printed and written to
/// `report.md` beside the config. With `report_only`, nothing is played or built: the report of what
/// is recorded, a knockout's only once it has ended.
///
/// The config is copied to `started.yaml` at the first start; a later start with another config is
/// refused, since its games would not be the ones recorded.
fn run_tournament(id: &str, report_only: bool) {
    fn fail(message: String) -> ! {
        eprintln!("{message}");
        process::exit(1);
    }
    let tournament = tournament::Tournament::load(id).unwrap_or_else(|message| fail(message));
    let dir = tournament::tournament_dir(id);
    let config_text = std::fs::read_to_string(tournament::config_path(id)).unwrap_or_else(|error| fail(error.to_string()));
    let started_path = format!("{dir}/started.yaml");
    match std::fs::read_to_string(&started_path) {
        Ok(started) if started != config_text => fail(format!(
            "{dir}/config.yaml changed since the tournament started ({started_path}): its games would not be the ones \
             recorded. Restore it, or start a new tournament under another id"
        )),
        Ok(_) => {}
        Err(_) if !report_only => {
            std::fs::write(&started_path, &config_text).unwrap_or_else(|error| fail(format!("failed to write {started_path}: {error}")))
        }
        Err(_) => {}
    }

    let placement = Run::placement(tournament.control.control);
    let registry = if report_only {
        EngineRegistry::from_entries(HashMap::new(), &dir)
    } else {
        check_memory(tournament.hash_mb, placement.threads);
        tournament.registry(&dir).unwrap_or_else(|message| fail(message))
    };
    let mut connection = results_db::open(&format!("{dir}/results.db"));
    let pgn_path = format!("{dir}/games.pgn");
    let stop_requested = ctrlc_handler::install_ctrlc_handler();
    // A report plays nothing: every worker sees the stop at once, and a set already complete plays
    // nothing anyway.
    if report_only {
        stop_requested.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    let setting = schedule::Setting {
        event_name: id,
        control: tournament.control.control,
        placement: &placement,
        pgn_path: &pgn_path,
        registry: &registry,
    };
    if !report_only {
        println!(
            "{id}: {} at {}, {} MB of hash per player, recorded in {dir}",
            match tournament.format {
                tournament::Format::Gauntlet => "a gauntlet",
                tournament::Format::RoundRobin => "a round robin",
                tournament::Format::Knockout { .. } => "a knockout",
            },
            tournament.control.text,
            tournament.hash_mb
        );
    }

    let names = |entrants: &[tournament::Entrant]| -> Vec<String> { entrants.iter().map(|entrant| entrant.name.clone()).collect() };
    let players = names(&tournament.players);
    let pairs = tournament.games / 2;
    let (played, text) = match &tournament.format {
        tournament::Format::Gauntlet => {
            let pairings = schedule::gauntlet_pairings(&players, &names(&tournament.anchors), pairs);
            let played = if report_only {
                schedule::Played::Interrupted
            } else {
                schedule::play(&pairings, &setting, &mut connection, &stop_requested)
            };
            let rows: Vec<report::GauntletRow> = pairings
                .iter()
                .map(|pairing| {
                    let anchor = tournament.anchors.iter().find(|anchor| anchor.name == pairing.champion).expect("an anchor");
                    report::GauntletRow {
                        anchor: &anchor.name,
                        rating: anchor.rating.as_ref().expect("every anchor is rated"),
                        player: &pairing.challenger,
                        record: report::Record::of(
                            &results_db::pairing_game_rows(&connection, pairing.round, &pairing.challenger, &pairing.champion),
                            &pairing.challenger,
                        ),
                    }
                })
                .collect();
            (played, report::gauntlet(&rows, &players))
        }
        tournament::Format::RoundRobin => {
            let pairings = schedule::round_robin_pairings(&players, pairs);
            let played = if report_only {
                schedule::Played::Interrupted
            } else {
                schedule::play(&pairings, &setting, &mut connection, &stop_requested)
            };
            let rows: Vec<report::RoundRobinRow> = pairings
                .iter()
                .map(|pairing| report::RoundRobinRow {
                    champion: &pairing.champion,
                    challenger: &pairing.challenger,
                    record: report::Record::of(
                        &results_db::pairing_game_rows(&connection, pairing.round, &pairing.challenger, &pairing.champion),
                        &pairing.challenger,
                    ),
                })
                .collect();
            let ratings: Vec<Option<tournament::Rating>> = tournament.players.iter().map(|player| player.rating.clone()).collect();
            (played, report::round_robin(&players, &rows, &ratings))
        }
        tournament::Format::Knockout { tiebreak } => {
            match knockout::play(&players, tournament.games, tournament.control.control, tiebreak.control, &setting, &mut connection, &stop_requested) {
                Some(knockout) => (schedule::Played::Complete, report::knockout(&knockout)),
                None if report_only => fail(format!("{id}: the knockout has not ended, so it has no report yet")),
                None => {
                    println!("interrupted -- re-run the same command to resume");
                    return;
                }
            }
        }
    };

    println!("\n{text}");
    let report_path = format!("{dir}/report.md");
    std::fs::write(&report_path, &text).unwrap_or_else(|error| fail(format!("failed to write {report_path}: {error}")));
    match played {
        schedule::Played::Complete => println!("{id}: complete, the report in {report_path}"),
        schedule::Played::Interrupted if report_only => println!("{id}: the report of what is recorded, in {report_path}"),
        schedule::Played::Interrupted => println!("{id}: interrupted -- re-run the same command to resume; the report so far in {report_path}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    fn parsed(command: &str, list: &[&str]) -> Versus {
        parse_versus_args(command, &args(list)).unwrap_or_else(|message| panic!("{command} {list:?}: {message}"))
    }

    fn line_of(command: &str, list: &[&str]) -> String {
        let versus = parsed(command, list);
        spec_line(versus.rule, &versus.control)
    }

    #[test]
    fn each_command_takes_the_champion_then_the_challenger_its_value_and_one_control() {
        let versus = parsed("sprt", &["stockfish-elo-1500", "amanda-g1-a1@search-tuned", "35", "--time", "3+2"]);
        assert_eq!((versus.champion.as_str(), versus.challenger.as_str()), ("stockfish-elo-1500", "amanda-g1-a1@search-tuned"));
        assert_eq!(versus.rule, Rule::Sprt(config::SprtSpec { elo_d: 35.0 }));
        assert_eq!(versus.control.text, "3+2");
        assert_eq!(versus.hash_mb, 16, "the default");
        assert_eq!(parsed("match", &["a", "b", "12", "--depth", "9"]).rule, Rule::BestOf { n: 12, full: false });
        assert_eq!(parsed("duel", &["a", "b", "--depth", "1"]).rule, Rule::Duel);
    }

    /// n defaults to `MATCH_GAMES`; `--full` anywhere among the flags plays all of them.
    #[test]
    fn a_match_takes_400_games_by_default_and_full_anywhere_among_the_flags() {
        assert_eq!(parsed("match", &["a", "b", "--depth", "9"]).rule, Rule::BestOf { n: 400, full: false });
        assert_eq!(parsed("match", &["a", "b", "12", "--depth", "9", "--full"]).rule, Rule::BestOf { n: 12, full: true });
        assert_eq!(parsed("match", &["a", "b", "--full", "--time", "10+0.1", "--hash", "64"]).rule, Rule::BestOf { n: 400, full: true });
        for (command, list) in [
            ("match", &["a", "b", "--depth", "9", "--full", "--full"][..]),
            ("match", &["a", "b", "--depth", "9", "--full", "yes"][..]),
            ("sprt", &["a", "b", "35", "--depth", "9", "--full"][..]),
            ("duel", &["a", "b", "--depth", "9", "--full"][..]),
        ] {
            assert!(parse_versus_args(command, &args(list)).is_err(), "{command} {list:?}");
        }
    }

    #[test]
    fn hash_is_optional_and_may_come_before_or_after_the_control() {
        assert_eq!(parsed("duel", &["a", "b", "--depth", "9", "--hash", "64"]).hash_mb, 64);
        assert_eq!(parsed("duel", &["a", "b", "--hash", "1024", "--time", "3+2"]).hash_mb, 1024);
        for list in [
            &["a", "b", "--depth", "9", "--hash", "0"][..],
            &["a", "b", "--depth", "9", "--hash", "1025"][..],
            &["a", "b", "--depth", "9", "--hash", "x"][..],
            &["a", "b", "--depth", "9", "--hash", "16", "--hash", "32"][..],
            &["a", "b", "--depth", "9", "--hash"][..],
            &["a", "b", "--hash", "16"][..],
        ] {
            assert!(parse_versus_args("duel", &args(list)).is_err(), "{list:?}");
        }
    }

    /// No default control, exactly one, with its value; no `--threads`; an even n when given; a positive elo_d;
    /// `duel` takes no value.
    #[test]
    fn each_command_refuses_anything_else() {
        for (command, list) in [
            ("match", &["a", "b", "12"][..]),
            ("match", &["a", "b", "7", "--depth", "9"][..]),
            ("match", &["a", "b", "0", "--depth", "9"][..]),
            ("match", &["a", "b", "x", "--depth", "9"][..]),
            ("match", &["a", "b", "12", "--depth", "9", "--time", "3+2"][..]),
            ("match", &["a", "b", "12", "--threads", "4"][..]),
            ("sprt", &["a", "b", "0", "--depth", "9"][..]),
            ("sprt", &["a", "b", "x", "--time", "3+2"][..]),
            ("sprt", &["a", "b", "35", "--depth", "13"][..]),
            ("sprt", &["a", "b", "35", "--depth", "9", "--threads", "4"][..]),
            ("duel", &["a", "b"][..]),
            ("duel", &["a", "b", "35", "--depth", "9"][..]),
            ("duel", &["a", "b", "--depth", "0"][..]),
            ("duel", &["a", "b", "--time", "3"][..]),
        ] {
            assert!(parse_versus_args(command, &args(list)).is_err(), "{command} {list:?}");
        }
    }

    #[test]
    fn the_spec_line_names_the_rule_by_its_value_and_the_control() {
        assert_eq!(line_of("match", &["a", "b", "12", "--time", "3+2"]), "best-of 12 at 3+2");
        assert_eq!(line_of("match", &["a", "b", "--time", "10+0.1", "--full"]), "best-of 400 full at 10+0.1");
        assert_eq!(line_of("sprt", &["a", "b", "35", "--time", "3+2"]), "sprt elo_d 35 at 3+2");
        assert_eq!(line_of("sprt", &["a", "b", "10", "--depth", "9"]), "sprt elo_d 10 at depth 9");
        assert_eq!(line_of("duel", &["a", "b", "--depth", "9"]), "duel at depth 9");
        assert_eq!(
            line_of("sprt", &["a", "b", "35", "--time", "3+2"]),
            line_of("sprt", &["a", "b", "35.0", "--time", "3+2"]),
            "the value, not its spelling"
        );
    }
}
