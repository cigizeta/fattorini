//! A network's tuned search and clock, in the files beside it: one pair per directory, since each
//! network has its own (a champion's `gen-<g>/`, a candidate's `lambda-<l>/`).

use std::path::Path;

use crate::search::{SearchParameters, TimeParameters};

/// The file of the search tune's result: every search parameter it settled on.
pub const SEARCH_PARAMETERS_FILE: &str = "search-parameters.txt";

/// The file of the time tune's result: every time parameter it settled on. Beside the search's, so
/// neither tune rewrites the other's.
pub const TIME_PARAMETERS_FILE: &str = "time-parameters.txt";

/// A player's tuned search, as the files beside its network (or pesto's tuning directory) give it:
/// `search-parameters.txt`, else nothing. The time tuning is read apart (`read_time_tuning_beside`):
/// only a suffix and a build read it, never the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tuning {
    Untuned,
    /// Every parameter, from `search-parameters.txt`.
    Parameters(SearchParameters),
}

impl Tuning {
    /// The parameters this tuning searches with, for a network whose pawn is `pawn_percent` of
    /// `piece_value`'s: the tuned ones as they are, in its unit already, else the defaults translated
    /// into it (`SearchParameters::translated`).
    pub fn parameters(&self, pawn_percent: i32) -> SearchParameters {
        match *self {
            Tuning::Untuned => SearchParameters::DEFAULT.translated(pawn_percent),
            Tuning::Parameters(parameters) => parameters,
        }
    }
}

/// The `search-parameters.txt` in the directory of the file at `path`.
pub fn search_parameters_file_beside(path: &str) -> String {
    let directory = Path::new(path).parent().unwrap_or(Path::new(""));
    directory.join(SEARCH_PARAMETERS_FILE).to_string_lossy().into_owned()
}

/// The `time-parameters.txt` in the directory of the file at `path`, as the search's.
pub fn time_parameters_file_beside(path: &str) -> String {
    let directory = Path::new(path).parent().unwrap_or(Path::new(""));
    directory.join(TIME_PARAMETERS_FILE).to_string_lossy().into_owned()
}

/// The search tuning beside the file at `path`: `search-parameters.txt` if present, else
/// `Untuned`. A malformed file is an `Err`.
pub fn read_tuning_beside(path: &str) -> Result<Tuning, String> {
    Ok(match SearchParameters::read_file(&search_parameters_file_beside(path))? {
        Some(parameters) => Tuning::Parameters(parameters),
        None => Tuning::Untuned,
    })
}

/// The time tuning beside the file at `path`: `time-parameters.txt` if present. A malformed file is
/// an `Err`.
pub fn read_time_tuning_beside(path: &str) -> Result<Option<TimeParameters>, String> {
    TimeParameters::read_file(&time_parameters_file_beside(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No `search-parameters.txt` is untuned; the file round trips every field, and a malformed one
    /// is refused rather than falling back. The time file is read beside it alike.
    #[test]
    fn the_tuning_beside_a_network_is_read_or_refused() {
        let dir = std::env::temp_dir().join(format!("fattorini-tuning-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("champion.nnue").to_str().unwrap().to_string();
        let parameters_path = search_parameters_file_beside(&path);
        assert_eq!(Path::new(&parameters_path), dir.join("search-parameters.txt"));
        let time_path = time_parameters_file_beside(&path);
        assert_eq!(Path::new(&time_path), dir.join("time-parameters.txt"));
        std::fs::remove_file(&time_path).ok();
        assert_eq!(read_time_tuning_beside(&path), Ok(None));
        let time = TimeParameters { pv_b: 0.05, ..TimeParameters::DEFAULT };
        time.write_file(&time_path).unwrap();
        assert_eq!(read_time_tuning_beside(&path), Ok(Some(time)));
        std::fs::write(&time_path, format!("{}\npv_b\t0.05\n", crate::search::UNITS_LINE)).unwrap();
        assert!(read_time_tuning_beside(&path).is_err(), "22 missing");
        std::fs::write(&time_path, "pv_b\t0.05\n").unwrap();
        assert_eq!(read_time_tuning_beside(&path), Ok(None), "an old, classical time tune is no tune");
        std::fs::remove_file(&time_path).ok();
        std::fs::remove_file(&parameters_path).ok();
        assert_eq!(read_tuning_beside(&path), Ok(Tuning::Untuned));

        let tuned = SearchParameters::from_values([1, 2, 3, 4, 5, 6, 7, 8, -9, -10, 11, 12]);
        tuned.write_file(&parameters_path).unwrap();
        assert_eq!(read_tuning_beside(&path), Ok(Tuning::Parameters(tuned)));
        assert_eq!(read_tuning_beside(&path).unwrap().parameters(30), tuned, "a tune is in the network's unit already");

        let good = tuned.to_file_text();
        let malformed_files = [
            good.replacen("razoring_margin\t1\n", "", 1),
            good.replacen("razoring_margin\t1", "razoring_margin\tx", 1),
            good.replacen("razoring_margin\t1", "razoring_margn\t1", 1),
            good.replacen("razoring_margin\t1", "razoring_margin 1", 1),
            format!("{good}razoring_margin\t1\n"),
            format!("{}\n", crate::search::UNITS_LINE),
        ];
        for malformed in malformed_files {
            std::fs::write(&parameters_path, &malformed).unwrap();
            assert!(read_tuning_beside(&path).is_err(), "{malformed:?} should be refused");
        }

        // An old, classical tune, without the units line: not a tune, its network untuned.
        let old = good.lines().skip(1).map(|line| format!("{line}\n")).collect::<String>();
        std::fs::write(&parameters_path, &old).unwrap();
        assert_eq!(read_tuning_beside(&path), Ok(Tuning::Untuned));
        assert!(SearchParameters::parse_file_text("old", &old).is_err(), "as an embedded tune, refused");
        std::fs::remove_dir_all(&dir).ok();
    }
}
