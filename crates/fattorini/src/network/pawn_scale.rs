//! A network's pawn against PeSTO's, in percent: what the search scales its evaluation margins by,
//! so that margins tuned in PeSTO's centipawn fit any network. Measured once at load.

use crate::board::Board;
use crate::labels::LOGISTIC;

/// The step a measured pawn scale is rounded to, in percent, so that networks of nearly the same
/// scale search the same trees.
const STEP_PERCENT: i32 = 5;

/// The range a measured pawn scale is clamped to, in percent, against a degenerate network.
const MIN_PERCENT: i32 = 25;
const MAX_PERCENT: i32 = 200;

/// The positions `measure_label_percent` reads, as FENs, one per line: 10,000 positions of
/// over-the-board games between players rated 2400 or more (Lumbra's Gigabase), two per game from
/// 5,000 games, the side to move not in check. Games of humans, so held out from every training
/// corpus (TCEC, CCRL and self-play); compiled in, so a release needs no data beside the binary.
///
/// They replaced Stockfish's bench positions and every position one legal move from each, a set of
/// about 1,700 that scattered the measured scale by network: one random legal move often leaves a
/// piece hanging, which a network sees and the PeSTO evaluation does not.
const POSITIONS: &str = include_str!("../pawn_scale_positions.txt");

/// The bracket `fit_label_scale` searches `c` in: a network's pawn between a tenth and four times
/// PeSTO's. Networks have measured an upper bound of 4, their pawn under a quarter of PeSTO's, so
/// the bound sits well above that.
const LABEL_SCALE_MIN: f64 = 0.25;
const LABEL_SCALE_MAX: f64 = 10.0;

/// `POSITIONS` parsed, once per process: every network load measures on them, and `threat-fit`
/// walks from them.
pub fn boards() -> &'static [Board] {
    static BOARDS: std::sync::OnceLock<Vec<Board>> = std::sync::OnceLock::new();
    BOARDS.get_or_init(|| {
        POSITIONS
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| Board::from_fen(line).unwrap_or_else(|problem| panic!("{line}: {problem:?}")).0)
            .collect()
    })
}

/// PeSTO's quiescence on each of `boards`, in order: the same for every network, so computed once
/// per process, as the boards are.
fn quiescence() -> &'static [i32] {
    static VALUES: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    VALUES.get_or_init(|| boards().iter().map(crate::search::pesto_quiescence).collect())
}

/// The label-space scale `c` that best maps PeSTO's centipawns onto a network's, in the space the
/// network is trained in: the `c` minimising `sum (score(h / 100 / c) - score(n / 100))^2` over
/// `pairs` of `(h, n)`, PeSTO's and the network's evaluations in centipawns from the side to move,
/// every pair counted. `c` sits inside the curve, so there is no closed form: a golden-section
/// search over `[LABEL_SCALE_MIN, LABEL_SCALE_MAX]`. Returns `c` and the fit's residual RMS in
/// label space.
pub fn fit_label_scale(pairs: &[(i32, i32)]) -> (f64, f64) {
    let score = |pawns: f64| LOGISTIC.score(pawns);
    let targets: Vec<(f64, f64)> = pairs.iter().map(|&(hand, net)| (hand as f64 / 100.0, score(net as f64 / 100.0))).collect();
    let loss = |c: f64| -> f64 { targets.iter().map(|&(pawns, target)| (score(pawns / c) - target).powi(2)).sum() };
    let ratio = (5f64.sqrt() - 1.0) / 2.0;
    let (mut low, mut high) = (LABEL_SCALE_MIN, LABEL_SCALE_MAX);
    let mut left = high - ratio * (high - low);
    let mut right = low + ratio * (high - low);
    let (mut left_loss, mut right_loss) = (loss(left), loss(right));
    for _ in 0..60 {
        if left_loss < right_loss {
            high = right;
            (right, right_loss) = (left, left_loss);
            left = high - ratio * (high - low);
            left_loss = loss(left);
        } else {
            low = left;
            (left, left_loss) = (right, right_loss);
            right = low + ratio * (high - low);
            right_loss = loss(right);
        }
    }
    let c = (low + high) / 2.0;
    let rms = if targets.is_empty() { 0.0 } else { (loss(c) / targets.len() as f64).sqrt() };
    (c, rms)
}

/// `fit_label_scale` over `POSITIONS`, `evaluate` the network's evaluation in centipawns, PeSTO's
/// side its quiescence, not its static evaluation: about 5% of these positions are taken
/// mid-exchange, where the static count is several pawns off and the network is right. Returns `c`,
/// the residual, the pairs, and how many positions quiescence moved off their static evaluation.
pub fn measure_label_scale(evaluate: impl Fn(&Board) -> i32) -> (f64, f64, Vec<(i32, i32)>, usize) {
    let boards = boards();
    let resolved = quiescence();
    let moved = boards.iter().zip(resolved).filter(|&(board, &value)| value != crate::eval::evaluate(board)).count();
    let pairs: Vec<(i32, i32)> = boards.iter().zip(resolved).map(|(board, &value)| (value, evaluate(board))).collect();
    let (c, rms) = fit_label_scale(&pairs);
    (c, rms, pairs, moved)
}

/// An evaluator's pawn against `piece_value`'s, in percent: `100 / c` of `measure_label_scale`,
/// rounded to `STEP_PERCENT` and clamped. Near 0 the label curve is linear, so one linear factor is
/// `c`'s fit where the margins act.
pub fn measure_label_percent(evaluate: impl Fn(&Board) -> i32) -> i32 {
    let (c, _, _, _) = measure_label_scale(evaluate);
    let rounded = (100.0 / c / STEP_PERCENT as f64).round() as i32 * STEP_PERCENT;
    rounded.clamp(MIN_PERCENT, MAX_PERCENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_label_scale_recovers_the_scale_a_network_s_pawns_were_made_with() {
        // A network whose pawn is exactly PeSTO's divided by 1.8, lopsided positions included: the
        // fit must find 1.8, to within the centipawn rounding, with almost no residual.
        let pairs: Vec<(i32, i32)> = (-2000..=2000).step_by(7).map(|hand| (hand, (hand as f64 / 1.8).round() as i32)).collect();
        let (c, rms) = fit_label_scale(&pairs);
        assert!((c - 1.8).abs() < 0.01, "c {c}");
        assert!(rms < 1e-3, "rms {rms}");
        let (c, _) = fit_label_scale(&pairs.iter().map(|&(hand, _)| (hand, hand)).collect::<Vec<_>>());
        assert!((c - 1.0).abs() < 0.01, "the same pawn gives 1: {c}");
    }
}
