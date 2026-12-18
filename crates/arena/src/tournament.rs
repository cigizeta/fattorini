//! `data/tournaments/<id>/config.yaml`: a tournament, played on this machine alone by `arena
//! tournament <id>`. Three formats:
//!
//! - **gauntlet:** every player against every anchor, never two players or two anchors against each
//!   other. Each anchor carries its rating, so each player gets an estimate on the anchors' list.
//! - **round-robin:** every two players. Any may carry a rating, fixing the fit to that list.
//! - **knockout:** the players in seeding order, best first; round 1 pairs seed `s` with seed
//!   `size + 1 - s`, `size` the count rounded up to a power of 2, a missing seed a bye; later rounds
//!   along the fixed bracket (`bracket.rs`). A pairing level after its games is settled by tie-break
//!   pairs at `tiebreak`.
//!
//! A player is anything `arena match` takes: an engine of `data/engines.yaml`, `stockfish-<level>`,
//! or a Fattorini player with its suffix. The clock is played as written, never scaled: a tournament
//! runs on one machine.

use serde::Deserialize;

use super::config::ControlSpec;
use super::engines::{self, EngineRegistry};
use super::match_player;

/// Where tournament `id` keeps its config, games and results.
pub fn tournament_dir(id: &str) -> String {
    format!("data/tournaments/{id}")
}

/// Tournament `id`'s config, written by hand.
pub fn config_path(id: &str) -> String {
    format!("{}/config.yaml", tournament_dir(id))
}

/// How the pairings are made.
#[derive(Debug, Clone)]
pub enum Format {
    Gauntlet,
    RoundRobin,
    /// `tiebreak`: the control of the pairs that settle a level pairing.
    Knockout { tiebreak: ControlSpec },
}

/// A rating on a published list, which a player's estimate is added to.
#[derive(Debug, Clone, PartialEq)]
pub struct Rating {
    pub rating: f64,
    /// Its own error, 95%, counted in every estimate made from it.
    pub error: f64,
    /// The list and its date, as the report names it: `CCRL 40/15, 2026-12-04`.
    pub list: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entrant {
    pub name: String,
    pub rating: Option<Rating>,
}

/// A tournament, checked: every value in range, every name once.
#[derive(Debug, Clone)]
pub struct Tournament {
    pub format: Format,
    /// A gauntlet's players, a round robin's, a knockout's in seeding order.
    pub players: Vec<Entrant>,
    /// A gauntlet's anchors, each rated; empty in the other formats.
    pub anchors: Vec<Entrant>,
    /// Games per pairing: all played in a gauntlet and a round robin, a knockout's best of.
    pub games: u32,
    pub control: ControlSpec,
    pub hash_mb: usize,
}

/// The file as written. A player is a bare name or, with a rating, a map.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    format: String,
    players: Vec<EntrantFile>,
    #[serde(default)]
    anchors: Vec<EntrantFile>,
    games: u32,
    time: Option<String>,
    depth: Option<u32>,
    hash: Option<usize>,
    tiebreak: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum EntrantFile {
    Name(String),
    Rated(RatedFile),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RatedFile {
    player: String,
    rating: f64,
    error: f64,
    list: String,
}

impl EntrantFile {
    fn entrant(self) -> Result<Entrant, String> {
        match self {
            EntrantFile::Name(name) => Ok(Entrant { name, rating: None }),
            EntrantFile::Rated(RatedFile { player, rating, error, list }) => {
                if !rating.is_finite() || !error.is_finite() || error < 0.0 {
                    return Err(format!("{player}: a rating and its error are numbers, the error not negative"));
                }
                if list.trim().is_empty() {
                    return Err(format!("{player}: a rating names its list, as \"CCRL 40/15, 2026-12-04\""));
                }
                Ok(Entrant { name: player, rating: Some(Rating { rating, error, list }) })
            }
        }
    }
}

impl Tournament {
    /// Tournament `id`'s config, read and checked.
    pub fn load(id: &str) -> Result<Tournament, String> {
        let path = config_path(id);
        let text = std::fs::read_to_string(&path).map_err(|error| format!("failed to read {path}: {error}"))?;
        Tournament::parse(&text).map_err(|message| format!("{path}: {message}"))
    }

    /// A config's text, checked.
    pub fn parse(text: &str) -> Result<Tournament, String> {
        let file: ConfigFile = serde_yaml::from_str(text).map_err(|error| error.to_string())?;
        let players = file.players.into_iter().map(EntrantFile::entrant).collect::<Result<Vec<_>, _>>()?;
        let anchors = file.anchors.into_iter().map(EntrantFile::entrant).collect::<Result<Vec<_>, _>>()?;

        let control = match (file.time, file.depth) {
            (Some(time), None) => ControlSpec::time(&time)?,
            (None, Some(depth)) => ControlSpec::depth(&depth.to_string())?,
            _ => return Err("exactly one of time and depth".to_string()),
        };
        let hash_mb = file.hash.unwrap_or(engines::DEFAULT_HASH_MB);
        if !(fattorini::uci::HASH_MB_MIN..=fattorini::uci::HASH_MB_MAX).contains(&hash_mb) {
            return Err(format!("hash is {} to {} MB, got {hash_mb}", fattorini::uci::HASH_MB_MIN, fattorini::uci::HASH_MB_MAX));
        }
        if file.games < 2 || !file.games.is_multiple_of(2) {
            return Err(format!("games is even and at least 2, since games come in colour-reversed pairs, got {}", file.games));
        }

        let has_tiebreak = file.tiebreak.is_some();
        let format = match file.format.as_str() {
            "gauntlet" => Format::Gauntlet,
            "round-robin" => Format::RoundRobin,
            "knockout" => {
                let Some(tiebreak) = file.tiebreak else {
                    return Err("a knockout needs a tiebreak control, to settle a level pairing".to_string());
                };
                let tiebreak = if let Some(depth) = tiebreak.strip_prefix("depth ") {
                    ControlSpec::depth(depth)?
                } else {
                    ControlSpec::time(&tiebreak)?
                };
                Format::Knockout { tiebreak }
            }
            other => return Err(format!("format is gauntlet, round-robin or knockout, got {other:?}")),
        };
        if has_tiebreak && !matches!(format, Format::Knockout { .. }) {
            return Err("tiebreak is for a knockout alone".to_string());
        }

        match format {
            Format::Gauntlet => {
                if players.is_empty() || anchors.is_empty() {
                    return Err("a gauntlet needs at least one player and one anchor".to_string());
                }
                if let Some(player) = players.iter().find(|player| player.rating.is_some()) {
                    return Err(format!("{}: in a gauntlet only the anchors carry a rating", player.name));
                }
                if let Some(anchor) = anchors.iter().find(|anchor| anchor.rating.is_none()) {
                    return Err(format!("{}: every anchor carries its rating, error and list", anchor.name));
                }
            }
            Format::RoundRobin | Format::Knockout { .. } => {
                if !anchors.is_empty() {
                    return Err("anchors are for a gauntlet alone: give a round robin's players their ratings".to_string());
                }
                if players.len() < 2 {
                    return Err("at least two players".to_string());
                }
                if matches!(format, Format::Knockout { .. })
                    && let Some(player) = players.iter().find(|player| player.rating.is_some())
                {
                    return Err(format!("{}: a knockout's players carry no rating, their order is the seeding", player.name));
                }
            }
        }

        let mut names: Vec<&str> = players.iter().chain(&anchors).map(|entrant| entrant.name.as_str()).collect();
        names.sort_unstable();
        if let Some(pair) = names.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(format!("{} appears twice", pair[0]));
        }

        Ok(Tournament { format, players, anchors, games: file.games, control, hash_mb })
    }

    /// Every entrant's name, players then anchors.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.players.iter().chain(&self.anchors).map(|entrant| entrant.name.as_str())
    }

    /// Every entrant resolved before any game is played, as `arena match` resolves its two: Fattorini
    /// in-process when every entrant is Fattorini, else every entrant over UCI, a Fattorini player
    /// built first with its parameters embedded. `Hash` set alike for all.
    pub fn registry(&self, origin: &str) -> Result<EngineRegistry, String> {
        let engines = match_player::Engines::load()?;
        let in_process = self.names().all(|name| !match_player::is_external(name, &engines));
        let mut entries = std::collections::HashMap::new();
        for name in self.names() {
            let mut entry = match_player::resolve_player(name, in_process, &engines)?;
            match_player::set_hash(&mut entry, self.hash_mb);
            match_player::build_uci_player(name, &entry)?;
            entries.insert(name.to_string(), entry);
        }
        Ok(EngineRegistry::from_entries(entries, origin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAUNTLET: &str = "format: gauntlet\nplayers: [new, old]\nanchors:\n  \
        - { player: a, rating: 3229, error: 12, list: \"CCRL 40/15, 2026-12-04\" }\n  \
        - { player: b, rating: 3350, error: 19, list: \"CCRL 40/15, 2026-12-04\" }\n\
        games: 400\ntime: 60+0.5\nhash: 128\n";

    #[test]
    fn a_gauntlet_loads_with_its_rated_anchors() {
        let tournament = Tournament::parse(GAUNTLET).unwrap();
        assert!(matches!(tournament.format, Format::Gauntlet));
        assert_eq!(tournament.players.len(), 2);
        assert_eq!(tournament.anchors[1].rating.as_ref().unwrap().rating, 3350.0);
        assert_eq!((tournament.games, tournament.hash_mb, tournament.control.text.as_str()), (400, 128, "60+0.5"));
        assert_eq!(tournament.names().collect::<Vec<_>>(), ["new", "old", "a", "b"]);
    }

    #[test]
    fn a_round_robin_and_a_knockout_load() {
        let round_robin = Tournament::parse("format: round-robin\nplayers: [a, b, c]\ngames: 20\ndepth: 9\n").unwrap();
        assert!(matches!(round_robin.format, Format::RoundRobin));
        assert_eq!(round_robin.hash_mb, engines::DEFAULT_HASH_MB);
        assert_eq!(round_robin.control.text, "depth 9");
        let knockout =
            Tournament::parse("format: knockout\nplayers: [a, b, c]\ngames: 12\ntime: 60+0.5\ntiebreak: 10+0.1\n").unwrap();
        let Format::Knockout { tiebreak } = knockout.format else { panic!("a knockout") };
        assert_eq!(tiebreak.text, "10+0.1");
    }

    #[test]
    fn a_round_robin_s_players_may_carry_ratings() {
        let text = "format: round-robin\nplayers:\n  - a\n  - { player: b, rating: 3000, error: 10, list: l }\ngames: 2\ndepth: 1\n";
        assert!(Tournament::parse(text).unwrap().players[1].rating.is_some());
    }

    #[test]
    fn the_committed_example_loads() {
        fattorini::pipeline::repository_root::enter_for_tests();
        let text = std::fs::read_to_string("examples/tournament.yaml").unwrap();
        assert!(matches!(Tournament::parse(&text).unwrap().format, Format::Gauntlet));
    }

    /// Each mistake refused, and the message says which.
    #[test]
    fn every_mistake_is_refused_with_its_reason() {
        let cases = [
            ("format: swiss\nplayers: [a, b]\ngames: 2\ndepth: 1\n", "format is"),
            ("format: round-robin\nplayers: [a, b]\ngames: 3\ndepth: 1\n", "even"),
            ("format: round-robin\nplayers: [a, b]\ngames: 2\n", "exactly one of time and depth"),
            ("format: round-robin\nplayers: [a, b]\ngames: 2\ndepth: 1\ntime: 1+0\n", "exactly one of time and depth"),
            ("format: round-robin\nplayers: [a, b]\ngames: 2\ndepth: 13\n", "depth"),
            ("format: round-robin\nplayers: [a, b]\ngames: 2\ndepth: 1\nhash: 0\n", "hash"),
            ("format: round-robin\nplayers: [a]\ngames: 2\ndepth: 1\n", "at least two"),
            ("format: round-robin\nplayers: [a, a]\ngames: 2\ndepth: 1\n", "twice"),
            ("format: round-robin\nplayers: [a, b]\nanchors: [c]\ngames: 2\ndepth: 1\n", "gauntlet alone"),
            ("format: round-robin\nplayers: [a, b]\ngames: 2\ndepth: 1\ntiebreak: 1+0\n", "knockout alone"),
            ("format: knockout\nplayers: [a, b]\ngames: 2\ndepth: 1\n", "tiebreak control"),
            ("format: gauntlet\nplayers: [a]\nanchors: [b]\ngames: 2\ndepth: 1\n", "every anchor"),
            ("format: gauntlet\nplayers: [a]\ngames: 2\ndepth: 1\n", "one anchor"),
            ("format: gauntlet\nplayers: [a]\nanchors:\n  - { player: a, rating: 1, error: 1, list: l }\ngames: 2\ndepth: 1\n", "twice"),
            ("format: gauntlet\nplayers: [a]\nanchors:\n  - { player: b, rating: 1, error: -1, list: l }\ngames: 2\ndepth: 1\n", "not negative"),
            ("format: gauntlet\nplayers: [a]\nanchors:\n  - { player: b, rating: 1, error: 1, list: \" \" }\ngames: 2\ndepth: 1\n", "names its list"),
            ("format: round-robin\nplayers: [a, b]\ngames: 2\ndepth: 1\nrounds: 3\n", "unknown field"),
        ];
        for (text, expected) in cases {
            let error = Tournament::parse(text).expect_err(text);
            assert!(error.contains(expected), "{text:?}: {error:?} should say {expected:?}");
        }
    }
}
