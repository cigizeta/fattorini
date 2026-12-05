//! What every run needs to put two players at a board, whatever decides it (`runner.rs` for `match`,
//! `sprt` and `duel`; `chores.rs` for the smithy's chores): a player built from its registry entry,
//! the tablebases both sides share, a result as the PGN writes it, and the opening of a half-played
//! pair read back from the PGN.

use std::sync::Arc;

use fattorini::network::engine::Network;
use fattorini::search::TimeParameters;
use fattorini::tablebase::SyzygyTablebase;

use super::data_root;
use super::engines::{EngineKind, EngineRegistry};
use super::in_process::InProcessPlayer;
use super::player::{Fault, Player};
use super::uci_client::UciPlayer;

/// The starting position of the last game in `pgn_path`: its last `[FEN "..."]` tag. How a run
/// resumes a half pair.
pub fn last_starting_fen(pgn_path: &str) -> String {
    let text = std::fs::read_to_string(pgn_path)
        .unwrap_or_else(|error| panic!("failed to read {pgn_path} to resume a half-played opening pair: {error}"));
    fen_of_last_game(&text).unwrap_or_else(|| panic!("{pgn_path} has no [FEN] tag to resume a half-played opening pair"))
}

fn fen_of_last_game(pgn_text: &str) -> Option<String> {
    pgn_text
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("[FEN \"").and_then(|rest| rest.strip_suffix("\"]")))
        .map(str::to_string)
}

/// White's own result as the PGN result tag.
pub fn pgn_result(white_result: f64) -> &'static str {
    match white_result {
        1.0 => "1-0",
        0.0 => "0-1",
        _ => "1/2-1/2",
    }
}

/// One `SyzygyTablebase` for both sides, shared rather than one per player because probing is
/// stateless and the loaded tables are never mutated. Loaded even when both sides are UCI engines,
/// which read the same tables through `SyzygyPath`: an engine given a bad path plays on without them
/// and says nothing, so loading them here is the check that stops the run instead.
pub fn load_tablebase() -> Arc<SyzygyTablebase> {
    Arc::new(data_root::load_tablebase())
}

/// Builds whichever kind of player `name`'s registry entry asks for. Only the UCI kind can fail --
/// starting a subprocess involves a spawn and a handshake, while an in-process player is a struct
/// and a hash table -- but a failure to load a `.nnue` panics rather than becoming a fault: a
/// missing or corrupt network file is a config error, like an unregistered engine name, not a
/// misbehaving opponent that should lose the run.
pub fn start_player(
    name: &str,
    registry: &EngineRegistry,
    tablebase: &Arc<SyzygyTablebase>,
) -> Result<Box<dyn Player>, Fault> {
    let entry = registry.resolve(name);
    match entry.kind {
        EngineKind::Uci => Ok(Box::new(UciPlayer::start(name, entry)?)),
        EngineKind::Builtin => {
            // Pesto has no network to carry its tuning, so it is read here; a malformed file
            // is a config error, as a corrupt network is.
            let parameters = match entry.parameters {
                Some(parameters) => Some(parameters),
                None => super::engines::pesto_parameters()
                    .unwrap_or_else(|error| panic!("failed to read pesto's tuning for engine {name:?}: {error}")),
            };
            Ok(Box::new(InProcessPlayer::new(None, Arc::clone(tablebase), entry.hash_mb(), parameters, entry.time.unwrap_or(TimeParameters::DEFAULT))))
        }
        EngineKind::Network => {
            let network_path = entry.network_path();
            let network = Network::load(network_path)
                .unwrap_or_else(|error| panic!("failed to load network {network_path} for engine {name:?}: {error}"));
            let time = entry.time.unwrap_or_else(|| TimeParameters::untuned_for(Some(&network)));
            Ok(Box::new(InProcessPlayer::new(
                Some(Arc::new(network)),
                Arc::clone(tablebase),
                entry.hash_mb(),
                entry.parameters,
                time,
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fen_of_last_game_takes_the_last_fen_tag() {
        let text = "[Event \"e\"]\n[FEN \"8/8/8/8/8/8/8/K6k w - - 0 1\"]\n\n1. Kb1 *\n\n\
                    [Event \"e\"]\n[FEN \"8/8/8/8/8/8/8/K5k1 b - - 0 1\"]\n\n1... Kf1 *\n";
        assert_eq!(fen_of_last_game(text), Some("8/8/8/8/8/8/8/K5k1 b - - 0 1".to_string()));
        assert_eq!(fen_of_last_game("[Event \"e\"]\n"), None);
    }

    #[test]
    fn pgn_result_maps_white_s_score_to_the_result_tag() {
        assert_eq!(pgn_result(1.0), "1-0");
        assert_eq!(pgn_result(0.0), "0-1");
        assert_eq!(pgn_result(0.5), "1/2-1/2");
    }
}
