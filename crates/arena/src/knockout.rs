//! A knockout, played round by round along the fixed bracket (`bracket.rs`). Each round's pairings
//! play their games together, interleaved (`schedule.rs`), all of them: a pairing's games are its best
//! of, the higher seed the champion. A pairing level after them plays tie-break pairs, one at a time
//! and every level pairing of the round together, at the tie-break control, until one side is ahead
//! after a whole pair. The winners then meet as the bracket says.
//!
//! Everything is read back from the record, so a stopped knockout resumes where it stopped: a round
//! whose games are all recorded plays nothing again. A round's games are recorded as round `r`, its
//! `k`-th tie-break pair as round `TIEBREAK_ROUNDS * r + k`, so the two never mix.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use rusqlite::Connection;

use super::bracket;
use super::player::Control;
use super::results_db::{self, GameRow};
use super::schedule::{self, Pairing, Played, Setting};

/// Round `r`'s `k`-th tie-break pair is recorded as round `TIEBREAK_ROUNDS * r + k`: room for 999
/// tie-break pairs a round, far past any level pairing's.
const TIEBREAK_ROUNDS: u32 = 1000;

/// An entrant with its seed, 1 the best.
#[derive(Debug, Clone, PartialEq)]
struct Seeded {
    seed: usize,
    name: String,
}

/// One pairing of a knockout, decided.
#[derive(Debug, Clone, PartialEq)]
pub struct Decided {
    pub round: u32,
    /// The higher seed.
    pub champion: String,
    pub challenger: String,
    /// Each side's points, tie-break pairs included.
    pub champion_points: f64,
    pub challenger_points: f64,
    pub tiebreak_pairs: u32,
    pub winner: String,
}

/// A whole knockout: each round's pairings, its byes, and the winner.
#[derive(Debug, Clone, PartialEq)]
pub struct Knockout {
    pub rounds: Vec<Vec<Decided>>,
    /// Each round's entrants that went through without playing.
    pub byes: Vec<Vec<String>>,
    pub winner: String,
}

/// Round 1's slots: the bracket's seed order, a seed past the entrants empty.
fn first_slots(players: &[String]) -> Vec<Option<Seeded>> {
    bracket::seed_order(players.len().next_power_of_two())
        .into_iter()
        .map(|seed| players.get(seed - 1).map(|name| Seeded { seed, name: name.clone() }))
        .collect()
}

/// The challenger's and the champion's points over `rows`, the challenger read from each row's White.
fn points(rows: &[GameRow], challenger: &str) -> (f64, f64) {
    rows.iter().fold((0.0, 0.0), |(challenger_points, champion_points), row| {
        let score = if row.white == challenger { row.result } else { 1.0 - row.result };
        (challenger_points + score, champion_points + 1.0 - score)
    })
}

/// Plays the knockout of `players`, in seeding order, `games` a pairing at `control`, level pairings
/// settled at `tiebreak`. `None` if stopped first, by Ctrl+C or a player's fault: resumable.
#[allow(clippy::too_many_arguments)]
pub fn play(
    players: &[String], games: u32, control: Control, tiebreak: Control, setting: &Setting, connection: &mut Connection,
    stop_requested: &Arc<AtomicBool>,
) -> Option<Knockout> {
    let main_setting = Setting { control, ..*setting };
    let tiebreak_setting = Setting { control: tiebreak, ..*setting };
    let mut slots = first_slots(players);
    let mut knockout = Knockout { rounds: Vec::new(), byes: Vec::new(), winner: String::new() };
    let mut round = 1;

    while slots.len() > 1 {
        // The round's pairings, the higher seed the champion; a lone entrant goes through.
        let mut pairings = Vec::new();
        let mut byes = Vec::new();
        for pair in slots.chunks(2) {
            match (&pair[0], &pair[1]) {
                (Some(a), Some(b)) => {
                    let (champion, challenger) = if a.seed < b.seed { (a, b) } else { (b, a) };
                    pairings.push(Pairing { round, champion: champion.name.clone(), challenger: challenger.name.clone(), pairs: games / 2 });
                }
                (Some(only), None) | (None, Some(only)) => byes.push(only.name.clone()),
                (None, None) => {}
            }
        }
        println!("{}: round {round}, {} pairing(s), {} bye(s)", setting.event_name, pairings.len(), byes.len());
        if schedule::play(&pairings, &main_setting, connection, stop_requested) == Played::Interrupted {
            return None;
        }

        // Tie-break pairs, every level pairing of the round together, until none is level.
        let mut tiebreaks = 0;
        loop {
            let level: Vec<Pairing> = pairings
                .iter()
                .filter(|pairing| {
                    let (challenger, champion) = points(&pairing_rows(connection, pairing, tiebreaks), &pairing.challenger);
                    challenger == champion
                })
                .map(|pairing| Pairing { round: TIEBREAK_ROUNDS * round + tiebreaks + 1, pairs: 1, ..pairing.clone() })
                .collect();
            if level.is_empty() {
                break;
            }
            assert!(tiebreaks + 1 < TIEBREAK_ROUNDS, "round {round}: {TIEBREAK_ROUNDS} tie-break pairs and still level");
            if schedule::play(&level, &tiebreak_setting, connection, stop_requested) == Played::Interrupted {
                return None;
            }
            tiebreaks += 1;
        }

        // The winners, in bracket order, for the next round's slots.
        let mut decided = Vec::new();
        let mut next = Vec::with_capacity(slots.len() / 2);
        for pair in slots.chunks(2) {
            let winner = match (&pair[0], &pair[1]) {
                (Some(a), Some(b)) => {
                    let (champion, challenger) = if a.seed < b.seed { (a, b) } else { (b, a) };
                    let pairing = Pairing { round, champion: champion.name.clone(), challenger: challenger.name.clone(), pairs: games / 2 };
                    let rows = pairing_rows(connection, &pairing, tiebreaks);
                    let (challenger_points, champion_points) = points(&rows, &challenger.name);
                    let pairs_played = rows.len() as u32 / 2;
                    let winner = if challenger_points > champion_points { challenger } else { champion };
                    decided.push(Decided {
                        round,
                        champion: champion.name.clone(),
                        challenger: challenger.name.clone(),
                        champion_points,
                        challenger_points,
                        tiebreak_pairs: pairs_played.saturating_sub(games / 2),
                        winner: winner.name.clone(),
                    });
                    println!(
                        "{}: round {round}, {} {champion_points} - {challenger_points} {}: {} goes through",
                        setting.event_name, champion.name, challenger.name, winner.name
                    );
                    Some(winner.clone())
                }
                (Some(only), None) | (None, Some(only)) => Some(only.clone()),
                (None, None) => None,
            };
            next.push(winner);
        }
        knockout.rounds.push(decided);
        knockout.byes.push(byes);
        slots = next;
        round += 1;
    }

    knockout.winner = slots[0].as_ref().expect("a knockout of at least two entrants has a winner").name.clone();
    println!("{}: {} wins the knockout", setting.event_name, knockout.winner);
    Some(knockout)
}

/// A pairing's rows: its round's games, then its first `tiebreaks` tie-break pairs.
fn pairing_rows(connection: &Connection, pairing: &Pairing, tiebreaks: u32) -> Vec<GameRow> {
    let mut rows = results_db::pairing_game_rows(connection, pairing.round, &pairing.challenger, &pairing.champion);
    for k in 1..=tiebreaks {
        let round = TIEBREAK_ROUNDS * pairing.round + k;
        rows.extend(results_db::pairing_game_rows(connection, round, &pairing.challenger, &pairing.champion));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(count: usize) -> Vec<String> {
        (1..=count).map(|seed| format!("s{seed}")).collect()
    }

    fn seeds(slots: &[Option<Seeded>]) -> Vec<Option<usize>> {
        slots.iter().map(|slot| slot.as_ref().map(|seeded| seeded.seed)).collect()
    }

    #[test]
    fn sixteen_entrants_play_1_16_down_to_8_9() {
        let slots = first_slots(&names(16));
        let mut pairs: Vec<(usize, usize)> = slots
            .chunks(2)
            .map(|pair| {
                let (a, b) = (pair[0].as_ref().unwrap().seed, pair[1].as_ref().unwrap().seed);
                (a.min(b), a.max(b))
            })
            .collect();
        pairs.sort_unstable();
        assert_eq!(pairs, (1..=8).map(|seed| (seed, 17 - seed)).collect::<Vec<_>>());
    }

    #[test]
    fn twelve_entrants_give_the_top_four_seeds_byes() {
        let slots = first_slots(&names(12));
        let byes: Vec<usize> = slots
            .chunks(2)
            .filter_map(|pair| match (&pair[0], &pair[1]) {
                (Some(only), None) | (None, Some(only)) => Some(only.seed),
                _ => None,
            })
            .collect();
        let mut byes = byes;
        byes.sort_unstable();
        assert_eq!(byes, vec![1, 2, 3, 4]);
    }

    #[test]
    fn three_entrants_seat_seed_1_on_a_bye() {
        assert_eq!(seeds(&first_slots(&names(3))), vec![Some(1), None, Some(2), Some(3)]);
    }

    #[test]
    fn points_read_each_side_from_white() {
        let row = |game_index, white: &str, result| GameRow { game_index, white: white.to_string(), result };
        // The challenger "c" wins with White, draws with Black.
        let rows = [row(0, "c", 1.0), row(1, "h", 0.5)];
        assert_eq!(points(&rows, "c"), (1.5, 0.5));
    }
}
