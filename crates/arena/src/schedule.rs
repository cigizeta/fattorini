//! A tournament's games, interleaved: every pairing of a set advances together, a pair dealt each time
//! from the pairing with the fewest dealt, so the load, heat and drift of a run lasting hours fall on
//! every pairing alike. A difference between two players against the same opponents then stays clean.
//!
//! Pairs are played as `runner.rs` plays them (`play_games`): colour-reversed on one opening drawn from
//! the book, the challenger White in the first game. Only whole pairs are recorded (`write_pair`, both
//! rows in one transaction), so a resume reads whole pairs and goes on: each pairing's pairs counted
//! from its rows, its next pair index past the highest recorded.
//!
//! A worker keeps the two players of the pairing it last played, and starts the next pairing's when it
//! is handed another: never more than two players a worker, whatever the number of entrants.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use super::cpu_topology;
use super::data_root;
use super::engines::EngineRegistry;
use super::player::{Control, Player};
use super::players;
use super::random_book::RandomBook;
use super::results_db::{self, GameRow};
use super::runner::{self, Placement, Recording, Tally};

/// How often the interrupt mirror re-checks Ctrl+C, as `runner.rs`'s.
const INTERRUPT_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Two entrants to play `pairs` colour-reversed pairs in `round`. The challenger is White in each
/// pair's first game, and every score is read from its side: a gauntlet's player against an anchor,
/// a round robin's later player against an earlier one.
#[derive(Debug, Clone, PartialEq)]
pub struct Pairing {
    pub round: u32,
    pub champion: String,
    pub challenger: String,
    pub pairs: u32,
}

/// A gauntlet's pairings: every player against every anchor, `pairs` each, the player the challenger.
/// Ordered anchor by anchor, though the play interleaves them all.
pub fn gauntlet_pairings(players: &[String], anchors: &[String], pairs: u32) -> Vec<Pairing> {
    anchors
        .iter()
        .flat_map(|anchor| {
            players.iter().map(move |player| Pairing { round: 1, champion: anchor.clone(), challenger: player.clone(), pairs })
        })
        .collect()
}

/// A round robin's pairings: every two players, `pairs` each, the later player the challenger.
pub fn round_robin_pairings(players: &[String], pairs: u32) -> Vec<Pairing> {
    let mut pairings = Vec::new();
    for (first, champion) in players.iter().enumerate() {
        for challenger in &players[first + 1..] {
            pairings.push(Pairing { round: 1, champion: champion.clone(), challenger: challenger.clone(), pairs });
        }
    }
    pairings
}

/// A pairing's state while the set is played.
struct Progress {
    /// Whole pairs recorded.
    done: u32,
    in_flight: u32,
    /// The next pair index to hand out: past the highest recorded, so a resume never reuses one.
    next_index: u32,
    /// The record from the challenger's side.
    tally: Tally,
}

/// A pairing's progress rebuilt from its recorded rows: whole pairs alone, a fragment skipped, its
/// index never reused.
fn resumed(rows: &[GameRow], challenger: &str) -> Progress {
    let mut by_pair: std::collections::BTreeMap<u32, Vec<&GameRow>> = std::collections::BTreeMap::new();
    for row in rows {
        by_pair.entry(row.game_index / 2).or_default().push(row);
    }
    let mut progress = Progress { done: 0, in_flight: 0, next_index: 0, tally: Tally::new() };
    for games in by_pair.values().filter(|games| games.len() == 2) {
        progress.done += 1;
        for row in games {
            progress.tally.add_game(if row.white == challenger { row.result } else { 1.0 - row.result });
        }
    }
    progress.next_index = by_pair.keys().next_back().map_or(0, |highest| highest + 1);
    progress
}

/// The pairing to deal a pair from: among those not yet full, the one with the fewest dealt (recorded
/// and in flight), `current` on a tie so a worker keeps its players, else the first. `None` once every
/// pairing has all its pairs dealt.
fn next_pairing(pairings: &[Pairing], progress: &[Progress], current: Option<usize>) -> Option<usize> {
    let dealt = |index: usize| progress[index].done + progress[index].in_flight;
    let open: Vec<usize> = (0..pairings.len()).filter(|&index| dealt(index) < pairings[index].pairs).collect();
    let fewest = open.iter().map(|&index| dealt(index)).min()?;
    if let Some(current) = current
        && open.contains(&current)
        && dealt(current) == fewest
    {
        return Some(current);
    }
    open.into_iter().find(|&index| dealt(index) == fewest)
}

/// What the workers share, behind one lock: a pair's rows and the progress they move are one event.
struct Shared<'a> {
    progress: Vec<Progress>,
    connection: &'a mut Connection,
    started: Instant,
    /// Whole pairs recorded when this run started, so the time left counts this run's pace alone.
    done_at_start: u32,
}

/// How a set ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Played {
    /// Every pairing has all its pairs recorded.
    Complete,
    /// Stopped first, by Ctrl+C or a player's fault: resumable.
    Interrupted,
}

/// Where and how a set is played.
pub struct Setting<'a> {
    pub event_name: &'a str,
    pub control: Control,
    pub placement: &'a Placement,
    pub pgn_path: &'a str,
    pub registry: &'a EngineRegistry,
}

/// Plays `pairings` to their pairs, interleaved, recording into `connection` and the PGN, resuming
/// from what they already hold. Prints a line after every pair.
pub fn play(
    pairings: &[Pairing], setting: &Setting, connection: &mut Connection, stop_requested: &Arc<AtomicBool>,
) -> Played {
    let progress: Vec<Progress> = pairings
        .iter()
        .map(|pairing| {
            resumed(&results_db::pairing_game_rows(connection, pairing.round, &pairing.challenger, &pairing.champion), &pairing.challenger)
        })
        .collect();
    let done_at_start: u32 = progress.iter().map(|progress| progress.done).sum();
    let total: u32 = pairings.iter().map(|pairing| pairing.pairs).sum();
    if done_at_start >= total {
        return Played::Complete;
    }
    // Stopped before it starts (a report, which plays nothing): no worker may deal a pair.
    if stop_requested.load(Ordering::SeqCst) {
        return Played::Interrupted;
    }
    if done_at_start > 0 {
        println!("{}: resuming from {done_at_start} of {total} pairs", setting.event_name);
    }
    let pinning = if setting.placement.pin_to.is_some() { ", pinned to physical cores" } else { "" };
    println!("{}: {} pair(s) in flight{pinning}, {:?}", setting.event_name, setting.placement.threads, setting.control);

    let shared = Mutex::new(Shared { progress, connection, started: Instant::now(), done_at_start });
    let tablebase = players::load_tablebase();
    let book = RandomBook::open(&data_root::book_path());
    let finish = Arc::new(AtomicBool::new(false));

    std::thread::scope(|scope| {
        let interrupt_mirror = {
            let finish = Arc::clone(&finish);
            scope.spawn(move || {
                while !finish.load(Ordering::SeqCst) {
                    if stop_requested.load(Ordering::SeqCst) {
                        finish.store(true, Ordering::SeqCst);
                        return;
                    }
                    std::thread::sleep(INTERRUPT_POLL_INTERVAL);
                }
            })
        };
        let workers: Vec<_> = (0..setting.placement.threads)
            .map(|worker| {
                let (shared, tablebase, book, finish) = (&shared, &tablebase, &book, &finish);
                scope.spawn(move || run_worker(worker, pairings, setting, tablebase, book, shared, finish))
            })
            .collect();
        for worker in workers {
            worker.join().expect("a worker panicked");
        }
        finish.store(true, Ordering::SeqCst);
        interrupt_mirror.join().expect("the interrupt mirror panicked");
    });

    let shared = shared.into_inner().expect("no worker should have poisoned the lock");
    let done: u32 = shared.progress.iter().map(|progress| progress.done).sum();
    if done >= total { Played::Complete } else { Played::Interrupted }
}

/// The pairing a worker's players are running for, its index, then its challenger and champion.
type Held = (usize, Box<dyn Player>, Box<dyn Player>);

/// One worker: take pairs until none is left to deal or the run stops, keeping the players of its
/// current pairing between pairs.
fn run_worker(
    worker: usize,
    pairings: &[Pairing],
    setting: &Setting,
    tablebase: &Arc<fattorini::tablebase::SyzygyTablebase>,
    book: &RandomBook,
    shared: &Mutex<Shared>,
    finish: &Arc<AtomicBool>,
) {
    let prefix = setting.event_name;
    // Before any player starts, so every engine process this worker starts inherits the pin.
    if let Some(cpu) = setting.placement.pin_to.as_ref().and_then(|cpus| cpus.get(worker))
        && let Err(message) = cpu_topology::pin_current_thread(*cpu)
    {
        eprintln!("{prefix}: worker {worker} plays unpinned: {message}");
    }
    let mut book_reader = book.reader();
    let mut rng = rand::rng();
    let mut current: Option<Held> = None;

    loop {
        if finish.load(Ordering::SeqCst) {
            break;
        }
        let (index, pair_index) = {
            let mut state = shared.lock().expect("the lock should not be poisoned");
            let Some(index) = next_pairing(pairings, &state.progress, current.as_ref().map(|(index, _, _)| *index)) else {
                break;
            };
            let progress = &mut state.progress[index];
            progress.in_flight += 1;
            let pair_index = progress.next_index;
            progress.next_index += 1;
            (index, pair_index)
        };
        let pairing = &pairings[index];

        if current.as_ref().is_none_or(|(held, _, _)| *held != index) {
            if let Some((_, mut challenger, mut champion)) = current.take() {
                challenger.shutdown();
                champion.shutdown();
            }
            let started = players::start_player(&pairing.challenger, setting.registry, tablebase).and_then(|challenger| {
                match players::start_player(&pairing.champion, setting.registry, tablebase) {
                    Ok(champion) => Ok((challenger, champion)),
                    Err(fault) => {
                        let mut challenger = challenger;
                        challenger.shutdown();
                        Err(fault)
                    }
                }
            });
            let Ok((challenger, champion)) = started else {
                eprintln!("{prefix}: worker {worker} could not start {} or {}, stopping the run", pairing.challenger, pairing.champion);
                shared.lock().expect("the lock should not be poisoned").progress[index].in_flight -= 1;
                finish.store(true, Ordering::SeqCst);
                break;
            };
            current = Some((index, challenger, champion));
        }
        let (_, challenger, champion) = current.as_mut().expect("the pairing's players were just started");

        let recording = Recording {
            event_name: setting.event_name,
            round: pairing.round,
            champion_name: &pairing.champion,
            challenger_name: &pairing.challenger,
            pgn_path: setting.pgn_path,
        };
        let starting_fen = book.random_fen(&mut book_reader, &mut rng);
        let finished = runner::play_games(
            prefix, worker, &recording, setting.control, pair_index, &[0, 1], &starting_fen, &mut **challenger,
            &mut **champion, None, finish, &mut |_| {},
        );

        let mut state = shared.lock().expect("the lock should not be poisoned");
        state.progress[index].in_flight -= 1;
        // A pair cut short, by Ctrl+C or a fault, is not recorded: only whole pairs are.
        let [first, second] = finished.as_slice() else {
            break;
        };
        runner::write_pair(state.connection, &recording, first, second);
        let progress = &mut state.progress[index];
        progress.done += 1;
        progress.tally.add_game(first.challenger_score());
        progress.tally.add_game(second.challenger_score());
        println!("{}", status_line(pairing, &state.progress[index], &state, pairings));
    }

    if let Some((_, mut challenger, mut champion)) = current {
        challenger.shutdown();
        champion.shutdown();
    }
}

/// After a pair: the pairing's record from the challenger's side, then the whole set's pairs and the
/// time left at this run's pace.
fn status_line(pairing: &Pairing, own: &Progress, state: &Shared, pairings: &[Pairing]) -> String {
    let (wins, losses, draws) = own.tally.record();
    let done: u32 = state.progress.iter().map(|progress| progress.done).sum();
    let total: u32 = pairings.iter().map(|pairing| pairing.pairs).sum();
    let this_run = done - state.done_at_start;
    let eta = if this_run > 0 {
        let left = state.started.elapsed().as_secs_f64() / this_run as f64 * (total - done) as f64;
        format!(", ETA {}", runner::minutes_or_seconds(left))
    } else {
        String::new()
    };
    format!(
        "{} vs {}: pair {}/{}  +{wins} -{losses} ={draws}  |  {done}/{total} pairs{eta}",
        pairing.challenger, pairing.champion, own.done, pairing.pairs
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_gauntlet_pairs_every_player_with_every_anchor_and_nothing_else() {
        let pairings = gauntlet_pairings(&names(&["new", "old"]), &names(&["a", "b", "c"]), 200);
        assert_eq!(pairings.len(), 6);
        assert!(pairings.iter().all(|pairing| pairing.pairs == 200 && pairing.round == 1));
        assert!(pairings.iter().all(|pairing| ["new", "old"].contains(&pairing.challenger.as_str())));
        assert!(pairings.iter().all(|pairing| ["a", "b", "c"].contains(&pairing.champion.as_str())));
    }

    #[test]
    fn a_round_robin_pairs_every_two_players_once() {
        let pairings = round_robin_pairings(&names(&["a", "b", "c", "d"]), 10);
        assert_eq!(pairings.len(), 6);
        assert_eq!((pairings[0].champion.as_str(), pairings[0].challenger.as_str()), ("a", "b"));
        assert_eq!((pairings[5].champion.as_str(), pairings[5].challenger.as_str()), ("c", "d"));
    }

    fn progress(done: u32, in_flight: u32) -> Progress {
        Progress { done, in_flight, next_index: done + in_flight, tally: Tally::new() }
    }

    #[test]
    fn the_dealer_feeds_the_pairing_with_the_fewest_dealt() {
        let pairings = round_robin_pairings(&names(&["a", "b", "c"]), 4);
        assert_eq!(next_pairing(&pairings, &[progress(2, 0), progress(1, 0), progress(1, 1)], None), Some(1));
        // A tie keeps a worker on its own pairing, else the first.
        assert_eq!(next_pairing(&pairings, &[progress(1, 0), progress(1, 0), progress(1, 0)], Some(2)), Some(2));
        assert_eq!(next_pairing(&pairings, &[progress(1, 0), progress(1, 0), progress(1, 0)], None), Some(0));
        // Not the current one when another has fewer.
        assert_eq!(next_pairing(&pairings, &[progress(0, 0), progress(1, 0), progress(1, 0)], Some(2)), Some(0));
    }

    #[test]
    fn the_dealer_stops_once_every_pairing_is_fully_dealt() {
        let pairings = round_robin_pairings(&names(&["a", "b"]), 2);
        assert_eq!(next_pairing(&pairings, &[progress(1, 1)], None), None);
        assert_eq!(next_pairing(&pairings, &[progress(1, 0)], Some(0)), Some(0));
    }

    fn row(game_index: u32, white: &str, result: f64) -> GameRow {
        GameRow { game_index, white: white.to_string(), result }
    }

    #[test]
    fn a_resume_counts_whole_pairs_and_deals_past_the_highest_index() {
        // Pairs 0 and 3 whole; pair 1 a fragment, skipped; the challenger "new" White in even games.
        let rows = [row(0, "new", 1.0), row(1, "old", 0.5), row(2, "new", 0.0), row(6, "new", 0.5), row(7, "old", 1.0)];
        let progress = resumed(&rows, "new");
        assert_eq!((progress.done, progress.next_index), (2, 4));
        // From the challenger's side: a win, a draw, a draw, a loss.
        assert_eq!(progress.tally.record(), (1, 1, 2));
    }

    #[test]
    fn a_resume_of_nothing_starts_at_pair_0() {
        let progress = resumed(&[], "new");
        assert_eq!((progress.done, progress.next_index, progress.tally.games()), (0, 0, 0));
    }
}
