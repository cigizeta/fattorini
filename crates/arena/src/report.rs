//! A tournament's results as Markdown, ready for a README.
//!
//! - **Every pairing:** wins, losses and draws from the challenger's side, its score, and the Elo
//!   difference with its 95% error. The error is the pentanomial one: a pair, one opening with the
//!   colours swapped, is the unit, since its two games are not independent.
//! - **A gauntlet:** each player's estimate from each anchor (the anchor's rating plus the Elo), its
//!   error counting the anchor's own; the estimates combined by inverse variance; and the players'
//!   differences, from the matches alone, since against the same anchors the anchors' errors cancel.
//! - **A round robin:** standings by points, and ratings fitted to every game by maximum likelihood
//!   under Elo's curve, draws as half points; fixed to the rated players when some are, else centred
//!   at 0.
//! - **A knockout:** each round's pairings, its byes, and the winner.

use super::knockout::Knockout;
use super::results_db::GameRow;
use super::tournament::Rating;

/// 95%, two-sided.
const Z_95: f64 = 1.96;

/// A pairing's record, from the challenger's side.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    /// Each whole pair's points, 0 to 2.
    pub pairs: Vec<f64>,
}

impl Record {
    /// From a pairing's rows, whole pairs alone, the challenger read from each row's White.
    pub fn of(rows: &[GameRow], challenger: &str) -> Record {
        let mut by_pair: std::collections::BTreeMap<u32, Vec<f64>> = std::collections::BTreeMap::new();
        for row in rows {
            let score = if row.white == challenger { row.result } else { 1.0 - row.result };
            by_pair.entry(row.game_index / 2).or_default().push(score);
        }
        let mut record = Record { wins: 0, losses: 0, draws: 0, pairs: Vec::new() };
        for scores in by_pair.values().filter(|scores| scores.len() == 2) {
            for &score in scores {
                match score {
                    1.0 => record.wins += 1,
                    0.0 => record.losses += 1,
                    _ => record.draws += 1,
                }
            }
            record.pairs.push(scores.iter().sum());
        }
        record
    }

    pub fn games(&self) -> u32 {
        self.wins + self.losses + self.draws
    }

    pub fn points(&self) -> f64 {
        self.pairs.iter().sum()
    }

    /// The score, a fraction of the points available.
    pub fn score(&self) -> f64 {
        self.points() / self.games() as f64
    }

    /// The Elo difference and its 95% error, `None` with no pair, or at a score of 0 or 1, where Elo
    /// has no finite value.
    pub fn elo(&self) -> Option<Estimate> {
        let count = self.pairs.len();
        if count == 0 {
            return None;
        }
        let score = self.score();
        if score <= 0.0 || score >= 1.0 {
            return None;
        }
        // The standard error of the score, from the pairs' own spread, each pair's score a fraction.
        let fractions: Vec<f64> = self.pairs.iter().map(|points| points / 2.0).collect();
        // Divided by the count, not the count less one: over hundreds of pairs the two agree to every
        // digit the error reports, and the plain mean needs no explaining.
        let variance = fractions.iter().map(|fraction| (fraction - score).powi(2)).sum::<f64>() / count as f64;
        let standard_error = (variance / count as f64).sqrt();
        // Through the slope of Elo's curve at the score.
        let slope = 400.0 / (std::f64::consts::LN_10 * score * (1.0 - score));
        Some(Estimate { value: elo_of(score), error: Z_95 * standard_error * slope })
    }
}

/// A value and its 95% error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub value: f64,
    pub error: f64,
}

/// The Elo difference a score means: 400 log10(s / (1 - s)).
pub fn elo_of(score: f64) -> f64 {
    400.0 * (score / (1.0 - score)).log10()
}

/// Estimates combined by inverse variance; `None` without any with a positive error.
pub fn combined(estimates: &[Estimate]) -> Option<Estimate> {
    let weighted: Vec<(f64, f64)> =
        estimates.iter().filter(|estimate| estimate.error > 0.0).map(|estimate| (estimate.value, 1.0 / estimate.error.powi(2))).collect();
    let total: f64 = weighted.iter().map(|(_, weight)| weight).sum();
    if total == 0.0 {
        return None;
    }
    let value = weighted.iter().map(|(value, weight)| value * weight).sum::<f64>() / total;
    Some(Estimate { value, error: 1.0 / total.sqrt() })
}

/// `+12 ± 30`, signed; `-` when there is none.
fn signed(estimate: Option<Estimate>) -> String {
    estimate.map_or("-".to_string(), |estimate| format!("{:+.0} ± {:.0}", estimate.value, estimate.error))
}

/// `3412 ± 25`; `-` when there is none.
fn plain(estimate: Option<Estimate>) -> String {
    estimate.map_or("-".to_string(), |estimate| format!("{:.0} ± {:.0}", estimate.value, estimate.error))
}

/// One gauntlet pairing as the report reads it.
pub struct GauntletRow<'a> {
    pub anchor: &'a str,
    pub rating: &'a Rating,
    pub player: &'a str,
    pub record: Record,
}

/// A gauntlet's report: the table by anchor and player, each player's combined estimate, and every two
/// players' difference.
pub fn gauntlet(rows: &[GauntletRow], players: &[String]) -> String {
    let mut text = String::from(
        "| Anchor | Rating | Player | Games | Wins - Losses - Draws | Score | Elo vs anchor | Estimate |\n\
         |---|---|---|---|---|---|---|---|\n",
    );
    for row in rows {
        let elo = row.record.elo();
        let estimate = elo.map(|elo| Estimate {
            value: row.rating.rating + elo.value,
            error: (elo.error.powi(2) + row.rating.error.powi(2)).sqrt(),
        });
        let score = if row.record.games() == 0 { "-".to_string() } else { format!("{:.1}%", 100.0 * row.record.score()) };
        text.push_str(&format!(
            "| {} | {:.0} ± {:.0} | {} | {} | {} - {} - {} | {score} | {} | {} |\n",
            row.anchor,
            row.rating.rating,
            row.rating.error,
            row.player,
            row.record.games(),
            row.record.wins,
            row.record.losses,
            row.record.draws,
            signed(elo),
            plain(estimate),
        ));
    }

    let lists: std::collections::BTreeSet<&str> = rows.iter().map(|row| row.rating.list.as_str()).collect();
    text.push_str(&format!("\nRatings from {}.\n\n", lists.into_iter().collect::<Vec<_>>().join("; ")));
    for player in players {
        let estimates: Vec<Estimate> = rows
            .iter()
            .filter(|row| row.player == player)
            .filter_map(|row| {
                let elo = row.record.elo()?;
                Some(Estimate { value: row.rating.rating + elo.value, error: (elo.error.powi(2) + row.rating.error.powi(2)).sqrt() })
            })
            .collect();
        text.push_str(&format!("- **{player}:** {}\n", plain(combined(&estimates))));
    }
    for (index, first) in players.iter().enumerate() {
        for second in &players[index + 1..] {
            // Anchor by anchor, the matches' errors alone: the anchor's own rating cancels.
            let differences: Vec<Estimate> = rows
                .iter()
                .filter(|row| row.player == first)
                .filter_map(|row| {
                    let other = rows.iter().find(|other| other.player == second && other.anchor == row.anchor)?;
                    let (a, b) = (row.record.elo()?, other.record.elo()?);
                    Some(Estimate { value: a.value - b.value, error: (a.error.powi(2) + b.error.powi(2)).sqrt() })
                })
                .collect();
            text.push_str(&format!("- **{first} - {second}:** {} Elo\n", signed(combined(&differences))));
        }
    }
    text
}

/// One round-robin pairing: its two players and its record from the challenger's side.
pub struct RoundRobinRow<'a> {
    pub champion: &'a str,
    pub challenger: &'a str,
    pub record: Record,
}

/// Ratings fitted to every game by maximum likelihood under Elo's curve, draws as half points (the
/// Bradley-Terry model, by its minorization-maximization iteration). Fixed so the rated players'
/// fitted mean equals their ratings' mean, else centred at 0. A player with every point or none has
/// no finite rating: the iteration is capped, and its rating is then only a bound.
pub fn fit(players: &[String], rows: &[RoundRobinRow], ratings: &[Option<Rating>]) -> Vec<f64> {
    let count = players.len();
    let index = |name: &str| players.iter().position(|player| player == name).expect("a pairing's player is a player");
    let mut games = vec![vec![0.0; count]; count];
    let mut points = vec![0.0; count];
    for row in rows {
        let (challenger, champion) = (index(row.challenger), index(row.champion));
        let n = row.record.games() as f64;
        games[challenger][champion] += n;
        games[champion][challenger] += n;
        points[challenger] += row.record.points();
        points[champion] += n - row.record.points();
    }
    // Strengths, 10^(rating / 400).
    let mut strength = vec![1.0; count];
    for _ in 0..10_000 {
        let mut next = strength.clone();
        for i in 0..count {
            let denominator: f64 = (0..count).filter(|&j| j != i).map(|j| games[i][j] / (strength[i] + strength[j])).sum();
            if denominator > 0.0 {
                next[i] = (points[i] / denominator).max(1e-12);
            }
        }
        // Normalized each step, so the iteration cannot drift.
        let mean_log = next.iter().map(|s: &f64| s.ln()).sum::<f64>() / count as f64;
        next.iter_mut().for_each(|s| *s = (s.ln() - mean_log).exp());
        let change = next.iter().zip(&strength).map(|(a, b)| (a.ln() - b.ln()).abs()).fold(0.0, f64::max);
        strength = next;
        if change < 1e-10 {
            break;
        }
    }
    let mut fitted: Vec<f64> = strength.iter().map(|s| 400.0 * s.log10()).collect();
    let rated: Vec<(f64, f64)> =
        fitted.iter().zip(ratings).filter_map(|(fit, rating)| rating.as_ref().map(|rating| (*fit, rating.rating))).collect();
    let shift = if rated.is_empty() {
        -fitted.iter().sum::<f64>() / count as f64
    } else {
        rated.iter().map(|(fit, rating)| rating - fit).sum::<f64>() / rated.len() as f64
    };
    fitted.iter_mut().for_each(|rating| *rating += shift);
    fitted
}

/// A round robin's report: every pairing, then the standings by points with the fitted ratings.
pub fn round_robin(players: &[String], rows: &[RoundRobinRow], ratings: &[Option<Rating>]) -> String {
    let mut text = String::from("| Pairing | Games | Wins - Losses - Draws | Score | Elo |\n|---|---|---|---|---|\n");
    for row in rows {
        let score = if row.record.games() == 0 { "-".to_string() } else { format!("{:.1}%", 100.0 * row.record.score()) };
        text.push_str(&format!(
            "| {} - {} | {} | {} - {} - {} | {score} | {} |\n",
            row.challenger,
            row.champion,
            row.record.games(),
            row.record.wins,
            row.record.losses,
            row.record.draws,
            signed(row.record.elo()),
        ));
    }
    let fitted = fit(players, rows, ratings);
    let mut standings: Vec<(usize, f64, u32)> = (0..players.len())
        .map(|i| {
            let (mut points, mut games) = (0.0, 0);
            for row in rows {
                if row.challenger == players[i] {
                    points += row.record.points();
                    games += row.record.games();
                } else if row.champion == players[i] {
                    points += row.record.games() as f64 - row.record.points();
                    games += row.record.games();
                }
            }
            (i, points, games)
        })
        .collect();
    standings.sort_by(|a, b| b.1.total_cmp(&a.1));
    let anchored = if ratings.iter().any(Option::is_some) { "fixed to the rated players" } else { "centred at 0" };
    text.push_str(&format!("\n| Rank | Player | Points | Games | Rating ({anchored}) |\n|---|---|---|---|---|\n"));
    for (rank, (i, points, games)) in standings.into_iter().enumerate() {
        text.push_str(&format!("| {} | {} | {points:.1} | {games} | {:.0} |\n", rank + 1, players[i], fitted[i]));
    }
    text
}

/// A knockout's report: each round's pairings with their points, its byes, and the winner.
pub fn knockout(knockout: &Knockout) -> String {
    let mut text = String::new();
    for (index, (decided, byes)) in knockout.rounds.iter().zip(&knockout.byes).enumerate() {
        text.push_str(&format!("**Round {}**\n\n", index + 1));
        for pairing in decided {
            let tiebreak = match pairing.tiebreak_pairs {
                0 => String::new(),
                1 => ", after 1 tie-break pair".to_string(),
                n => format!(", after {n} tie-break pairs"),
            };
            text.push_str(&format!(
                "- {} {} - {} {}: **{}**{tiebreak}\n",
                pairing.champion, pairing.champion_points, pairing.challenger_points, pairing.challenger, pairing.winner
            ));
        }
        for bye in byes {
            text.push_str(&format!("- {bye}: a bye\n"));
        }
        text.push('\n');
    }
    text.push_str(&format!("**Winner:** {}\n", knockout.winner));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(pairs: &[f64]) -> Record {
        let mut record = Record { wins: 0, losses: 0, draws: 0, pairs: pairs.to_vec() };
        // Games consistent with each pair's points.
        for &points in pairs {
            match points {
                2.0 => record.wins += 2,
                1.5 => {
                    record.wins += 1;
                    record.draws += 1
                }
                1.0 => record.draws += 2,
                0.5 => {
                    record.losses += 1;
                    record.draws += 1
                }
                _ => record.losses += 2,
            }
        }
        record
    }

    #[test]
    fn a_score_of_64_percent_is_about_100_elo() {
        assert!((elo_of(0.64) - 100.0).abs() < 1.0, "{}", elo_of(0.64));
        assert_eq!(elo_of(0.5), 0.0);
        assert!((elo_of(0.36) + elo_of(0.64)).abs() < 1e-9);
    }

    #[test]
    fn a_record_reads_whole_pairs_from_the_challenger_s_side() {
        let row = |game_index, white: &str, result| GameRow { game_index, white: white.to_string(), result };
        // Pair 0: "c" wins White, draws Black; pair 1, a fragment, skipped.
        let rows = [row(0, "c", 1.0), row(1, "h", 0.5), row(2, "c", 0.0)];
        let record = Record::of(&rows, "c");
        assert_eq!((record.wins, record.losses, record.draws, record.pairs.clone()), (1, 0, 1, vec![1.5]));
        assert_eq!(record.score(), 0.75);
    }

    #[test]
    fn an_even_record_is_0_elo_with_an_error_and_a_clean_sweep_has_none() {
        let even = record(&[2.0, 0.0, 1.0, 1.0, 1.5, 0.5]).elo().unwrap();
        assert!(even.value.abs() < 1e-9 && even.error > 0.0);
        assert!(record(&[2.0, 2.0]).elo().is_none());
        assert!(record(&[]).elo().is_none());
    }

    #[test]
    fn more_pairs_of_the_same_spread_shrink_the_error() {
        let few = record(&[2.0, 0.0, 1.0, 1.5]).elo().unwrap();
        let many = record(&[2.0, 0.0, 1.0, 1.5].repeat(16)).elo().unwrap();
        assert!((few.value - many.value).abs() < 1e-9);
        // Sixteen times the pairs of the same spread: exactly four times smaller.
        let ratio = few.error / many.error;
        assert!((ratio - 4.0).abs() < 1e-9, "{ratio}");
    }

    #[test]
    fn inverse_variance_weighs_the_precise_estimate_more() {
        let both = combined(&[Estimate { value: 3400.0, error: 10.0 }, Estimate { value: 3300.0, error: 30.0 }]).unwrap();
        assert!((both.value - 3390.0).abs() < 1e-9, "{}", both.value);
        assert!(both.error < 10.0);
        assert!(combined(&[]).is_none());
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_two_player_fit_is_their_match_s_elo() {
        let players = names(&["a", "b"]);
        let rows = [RoundRobinRow { champion: "a", challenger: "b", record: record(&[1.5, 1.5, 1.0, 1.5]) }];
        let fitted = fit(&players, &rows, &[None, None]);
        let elo = elo_of(rows[0].record.score());
        assert!((fitted[1] - fitted[0] - elo).abs() < 0.01, "{fitted:?} vs {elo}");
        assert!((fitted[0] + fitted[1]).abs() < 1e-6, "centred at 0");
    }

    #[test]
    fn a_rated_player_fixes_the_fit() {
        let players = names(&["a", "b"]);
        let rows = [RoundRobinRow { champion: "a", challenger: "b", record: record(&[1.5, 1.0]) }];
        let rating = Rating { rating: 3000.0, error: 10.0, list: "l".to_string() };
        let fitted = fit(&players, &rows, &[Some(rating), None]);
        assert!((fitted[0] - 3000.0).abs() < 1e-6);
        assert!(fitted[1] > 3000.0);
    }

    #[test]
    fn a_gauntlet_s_difference_cancels_the_anchor() {
        let rating = Rating { rating: 3300.0, error: 20.0, list: "CCRL 40/15, 2026-12-04".to_string() };
        let rows = [
            GauntletRow { anchor: "x", rating: &rating, player: "new", record: record(&[1.5, 1.0, 1.5, 2.0, 1.0, 0.5]) },
            GauntletRow { anchor: "x", rating: &rating, player: "old", record: record(&[1.0, 0.5, 1.0, 1.0, 0.5, 1.5]) },
        ];
        let text = gauntlet(&rows, &names(&["new", "old"]));
        assert!(text.contains("| x | 3300 ± 20 | new |"), "{text}");
        assert!(text.contains("Ratings from CCRL 40/15, 2026-12-04."), "{text}");
        assert!(text.contains("- **new - old:** +"), "{text}");
    }
}
