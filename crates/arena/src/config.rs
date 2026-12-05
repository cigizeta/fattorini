//! The rule and control values the `match`, `sprt` and `duel` commands take from the command line.

use super::player::Control;

/// A run's sequential test: the margin it is powered to detect, the one chosen number. The error rates
/// are `sprt::ALPHA` and `sprt::BETA`, fixed for every run; everything else in the test is derived at
/// construction (`sprt.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SprtSpec {
    pub elo_d: f64,
}

impl SprtSpec {
    /// The range `Sprt::new` asserts, checked first so a caller can report it rather than panic:
    /// `net.yaml` for the gate, the command line for `sprt`.
    pub fn validate(&self) -> Result<(), String> {
        // Negated on purpose: a NaN `elo_d` fails `> 0.0` and is refused, where `<= 0.0` would pass it.
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        if !(self.elo_d > 0.0) {
            return Err(format!("elo_d = {} must be positive", self.elo_d));
        }
        Ok(())
    }
}

/// One of the three decision rules (`runner::SequentialTest`), with its one value where it has one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    /// First past n/2 wins, n/2 each is drawn. n is even: results arrive in pairs. `full` plays all
    /// n games even once the leader cannot be caught, so the score is always over n.
    BestOf { n: u32, full: bool },
    /// Whether the challenger (the second player) is at least `elo_d` stronger (`sprt.rs`).
    Sprt(SprtSpec),
    /// Which of the two is stronger (`duel.rs`).
    Duel,
}

impl Rule {
    /// A best of `n`, all of it played when `full`, or why `n` is not one.
    pub fn best_of(n: u32, full: bool) -> Result<Rule, String> {
        if n < 2 || !n.is_multiple_of(2) {
            return Err(format!("a best of n needs an even n of at least 2, since results arrive in pairs, got {n}"));
        }
        Ok(Rule::BestOf { n, full })
    }

    /// An SPRT at `elo_d`, or why `elo_d` is not a margin.
    pub fn sprt(elo_d: f64) -> Result<Rule, String> {
        let spec = SprtSpec { elo_d };
        spec.validate()?;
        Ok(Rule::Sprt(spec))
    }

    /// The rule as `spec.txt` names it, written from the parsed value, so `35` and `35.0` name the
    /// same test.
    pub fn spec_text(&self) -> String {
        match self {
            Rule::BestOf { n, full: false } => format!("best-of {n}"),
            Rule::BestOf { n, full: true } => format!("best-of {n} full"),
            Rule::Sprt(spec) => format!("sprt elo_d {}", spec.elo_d),
            Rule::Duel => "duel".to_string(),
        }
    }
}

/// The deepest fixed depth a run may play at: 12 (the developer, 2026-11-28), from self-play's 9, so
/// that a duel can tell a network's search at depth from its play on the clock (the dual networks:
/// even with their twins at depth 9, beaten at 10+0.1).
pub const MAX_DEPTH: u32 = 12;

/// How every game of a run is limited, with the text `spec.txt` names it by: `depth 9`, `3+2`.
#[derive(Debug, Clone)]
pub struct ControlSpec {
    pub control: Control,
    pub text: String,
}

impl ControlSpec {
    /// A fixed depth from 1 to `MAX_DEPTH`, given as text.
    pub fn depth(value: &str) -> Result<ControlSpec, String> {
        let depth: u32 = value
            .parse()
            .ok()
            .filter(|depth| (1..=MAX_DEPTH).contains(depth))
            .ok_or_else(|| format!("a depth is 1 to {MAX_DEPTH}, got {value:?}"))?;
        Ok(ControlSpec { control: Control::FixedDepth(depth), text: format!("depth {depth}") })
    }

    /// A clock: Fischer, `<seconds>+<seconds>`, or repeating, `<moves>/<seconds>` or
    /// `<moves>/<seconds>+<seconds>` (`TimeControl::parse_checked`), checked here so a typo is
    /// reported rather than left to a panic.
    pub fn time(value: &str) -> Result<ControlSpec, String> {
        super::clock::TimeControl::parse_checked(value)?;
        Ok(ControlSpec { control: Control::parse(value), text: value.to_string() })
    }

    /// This control on a machine `factor` times slower than the reference: a clock's base and
    /// increment both times `factor`, to the millisecond, a repeating control's move count kept, its
    /// text one `time` parses back (`10+0.1` at 1.12 is `11.2+0.112`, `40/900` is `40/1008`); a
    /// fixed depth unchanged, being the same on every machine. A tune's clients play at it (`client`).
    pub fn scaled(&self, factor: f64) -> ControlSpec {
        let Control::Clock(time_control) = self.control else {
            return self.clone();
        };
        let milliseconds = |duration: std::time::Duration| -> f64 {
            (duration.as_secs_f64() * factor * 1000.0).round() / 1000.0
        };
        let (base, increment) = (milliseconds(time_control.base), milliseconds(time_control.increment));
        let text = match time_control.moves {
            None => format!("{base}+{increment}"),
            Some(moves) if time_control.increment.is_zero() => format!("{moves}/{base}"),
            Some(moves) => format!("{moves}/{base}+{increment}"),
        };
        ControlSpec::time(&text).expect("a scaled control is a control")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scaled_clock_scales_base_and_increment_and_a_depth_stays() {
        let scaled = ControlSpec::time("10+0.1").unwrap().scaled(1.12);
        assert_eq!(scaled.text, "11.2+0.112");
        let Control::Clock(time_control) = scaled.control else { panic!("a clock stays a clock") };
        assert_eq!((time_control.base.as_secs_f64() * 1000.0).round(), 11_200.0);
        assert_eq!((time_control.increment.as_secs_f64() * 1000.0).round(), 112.0);
        assert_eq!(ControlSpec::time("10+0.1").unwrap().scaled(1.0).text, "10+0.1");
        assert_eq!(ControlSpec::depth("2").unwrap().scaled(1.5).text, "depth 2");
    }

    #[test]
    fn a_scaled_repeating_clock_keeps_its_move_count() {
        assert_eq!(ControlSpec::time("40/900").unwrap().scaled(1.12).text, "40/1008");
        assert_eq!(ControlSpec::time("40/60+0.5").unwrap().scaled(1.12).text, "40/67.2+0.56");
        assert_eq!(ControlSpec::time("40/900").unwrap().scaled(1.0).text, "40/900");
    }

    #[test]
    fn a_control_is_a_depth_from_1_to_12_or_a_fischer_clock() {
        assert_eq!(ControlSpec::depth("1").unwrap().text, "depth 1");
        assert_eq!(ControlSpec::depth("12").unwrap().text, "depth 12");
        assert!(ControlSpec::depth("0").is_err());
        assert!(ControlSpec::depth("13").is_err());
        assert!(ControlSpec::depth("x").is_err());
        assert_eq!(ControlSpec::time("180+2").unwrap().text, "180+2");
        assert_eq!(ControlSpec::time("10+0.1").unwrap().text, "10+0.1");
        assert_eq!(ControlSpec::time("180+2.5").unwrap().text, "180+2.5", "a decimal increment");
        assert_eq!(ControlSpec::time("40/900").unwrap().text, "40/900", "a repeating clock");
        assert_eq!(ControlSpec::time("40/900+1").unwrap().text, "40/900+1");
        for text in ["3", "3+", "+2", "10s+0.1", "x+2"] {
            assert!(ControlSpec::time(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn a_rule_names_itself_by_its_value() {
        assert_eq!(Rule::best_of(12, false).unwrap().spec_text(), "best-of 12");
        assert_eq!(Rule::best_of(400, true).unwrap().spec_text(), "best-of 400 full");
        assert_eq!(Rule::sprt(35.0).unwrap().spec_text(), "sprt elo_d 35");
        assert_eq!(Rule::Duel.spec_text(), "duel");
        assert!(Rule::best_of(7, false).is_err() && Rule::best_of(0, true).is_err());
    }

    #[test]
    fn validate_accepts_a_positive_margin_only() {
        assert!(SprtSpec { elo_d: 35.0 }.validate().is_ok());
        assert!(SprtSpec { elo_d: 0.0 }.validate().is_err());
        assert!(SprtSpec { elo_d: -5.0 }.validate().is_err());
        assert!(SprtSpec { elo_d: f64::NAN }.validate().is_err(), "NaN is not positive");
    }
}
