//! The progress of `arena` and `smithy`, as their page shows it: every bar made here is registered,
//! and `live` lists the bars under way as numbers, which the page writes as its one progress line,
//! the same as every other bar's (`progressLine` in smithy's `page.html`).
//!
//! No bar is drawn on a terminal: `smithy start` and `arena start`'s terminal is a log of events
//! (`log_events`), and their bars are the page's alone.
//!
//! The pace and ETA the page derives are unsmoothed: the plain average since the bar was made,
//! measured from its start position. The start position matters after a resume: work already done
//! before this process started took no time this run, so counting it would make the pace look
//! artificially fast right after resuming.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use serde::{Deserialize, Serialize};

/// What a bar counts: a plural noun (`positions`, `games`, `steps`), or bytes, printed
/// human-readable in the counts and the rate. The noun is a key of the page's `UNITS`, which holds
/// its singular too: a new one is added there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Count(&'static str),
    Bytes,
}

/// Makes this process's terminal a log of events: the `log` macros print one line each to stdout,
/// `[<UTC time> <level>] <message>`, at `info` and above unless `RUST_LOG` says otherwise. For a
/// server, `smithy start` or `arena start`, called once at its start.
pub fn log_events() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .target(env_logger::Target::Stdout)
        // Its own line rather than env_logger's, which pads the level to `ERROR`'s width (`INFO `); the
        // level in env_logger's colour all the same, dropped where the output is no terminal.
        .format(|buf, record| {
            let style = buf.default_level_style(record.level());
            std::io::Write::write_fmt(
                buf,
                format_args!("[{} {style}{}{style:#}] {}\n", buf.timestamp_seconds(), record.level(), record.args()),
            )
        })
        .init();
}

/// What a bar holds, shared between its owner and the registry.
struct Shared {
    label: String,
    unit: Unit,
    length: u64,
    /// Where this run's rate and ETA are measured from.
    start: u64,
    made: Instant,
    position: AtomicU64,
    finished: AtomicBool,
}

/// A bar under way, listed by `live` until finished or dropped.
pub struct Bar(Arc<Shared>);

impl Bar {
    pub fn inc(&self, delta: u64) {
        self.0.position.fetch_add(delta, Ordering::Relaxed);
    }

    pub fn set_position(&self, position: u64) {
        self.0.position.store(position, Ordering::Relaxed);
    }

    pub fn position(&self) -> u64 {
        self.0.position.load(Ordering::Relaxed)
    }

    /// Leaves `live`'s list: the work is done.
    pub fn finish(&self) {
        self.0.finished.store(true, Ordering::Relaxed);
    }
}

/// Every bar made in this process, held weakly, in the order made.
static REGISTRY: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

fn registry() -> std::sync::MutexGuard<'static, Vec<Weak<Shared>>> {
    REGISTRY.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A line the page shows among its live bars: a bar under way, as numbers the page writes as its one
/// progress line, or a notice's text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LiveBar {
    Bar {
        label: String,
        /// The plural noun counted, or `bytes`.
        unit: String,
        position: u64,
        length: u64,
        /// Where this run's pace is measured from.
        start: u64,
        /// Since the bar was made.
        elapsed_seconds: f64,
    },
    Notice { text: String },
}

/// The bars under way in this process, in the order made: a finished one left out, a dropped one
/// forgotten. Then the notices (`notice`).
pub fn live() -> Vec<LiveBar> {
    let mut registry = registry();
    registry.retain(|shared| shared.strong_count() > 0);
    let mut live: Vec<LiveBar> = registry
        .iter()
        .filter_map(|shared| {
            let shared = shared.upgrade()?;
            if shared.finished.load(Ordering::Relaxed) {
                return None;
            }
            Some(snapshot(&shared))
        })
        .collect();
    drop(registry);
    let mut notices = notices();
    notices.retain(|text| text.strong_count() > 0);
    live.extend(notices.iter().filter_map(Weak::upgrade).map(|text| LiveBar::Notice {
        text: text.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone(),
    }));
    live
}

/// A line of text shown among the live bars while held, its text replaced at will: a state with no
/// count to draw, such as a read waiting for Google Drive.
pub struct Notice(Arc<Mutex<String>>);

impl Notice {
    pub fn set(&self, text: String) {
        *self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = text;
    }
}

/// Every notice made in this process, held weakly: a dropped one forgotten.
static NOTICES: Mutex<Vec<Weak<Mutex<String>>>> = Mutex::new(Vec::new());

fn notices() -> std::sync::MutexGuard<'static, Vec<Weak<Mutex<String>>>> {
    NOTICES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A new notice reading `text`, listed by `live` until dropped.
pub fn notice(text: String) -> Notice {
    let shared = Arc::new(Mutex::new(text));
    let mut notices = notices();
    notices.retain(|text| text.strong_count() > 0);
    notices.push(Arc::downgrade(&shared));
    Notice(shared)
}

/// `n`, any whole number, with its thousands grouped by commas, `1,199,290,155`, as the page shows
/// every other count. For what people read: never for a file, UCI, or anything else parsed.
pub fn grouped(n: impl std::fmt::Display) -> String {
    let digits = n.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// A bar as `live` lists it.
fn snapshot(bar: &Shared) -> LiveBar {
    LiveBar::Bar {
        label: bar.label.clone(),
        unit: match bar.unit {
            Unit::Count(noun) => noun.to_string(),
            Unit::Bytes => "bytes".to_string(),
        },
        position: bar.position.load(Ordering::Relaxed),
        length: bar.length,
        start: bar.start,
        elapsed_seconds: bar.made.elapsed().as_secs_f64(),
    }
}

/// A new bar of `len` units at 0, labelled `label` (empty for none).
pub fn bar(len: u64, unit: Unit, label: &str) -> Bar {
    resumed(0, len, unit, label)
}

/// A bar of `len` units already at `start`, its ETA and rate counting only what this run does.
pub fn resumed(start: u64, len: u64, unit: Unit, label: &str) -> Bar {
    let start = start.min(len);
    let shared = Arc::new(Shared {
        label: label.to_string(),
        unit,
        length: len,
        start,
        made: Instant::now(),
        position: AtomicU64::new(start),
        finished: AtomicBool::new(false),
    });
    let mut registry = registry();
    registry.retain(|shared| shared.strong_count() > 0);
    registry.push(Arc::downgrade(&shared));
    Bar(shared)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The live bar labelled `label`, as `(unit, position, length, start)`, if listed. Tests run in
    /// parallel, sharing the registry, so each looks for its own bars by a label of its own.
    fn listed(label: &str) -> Option<(String, u64, u64, u64)> {
        live().into_iter().find_map(|bar| match bar {
            LiveBar::Bar { label: shown, unit, position, length, start, .. } if shown == label => Some((unit, position, length, start)),
            _ => None,
        })
    }

    #[test]
    fn a_resumed_bar_starts_at_its_position_capped_at_its_length() {
        assert_eq!(resumed(30, 100, Unit::Count("steps"), "capped train").position(), 30);
        assert_eq!(resumed(130, 100, Unit::Count("steps"), "").position(), 100);
        assert_eq!(bar(7, Unit::Bytes, "").position(), 0);
    }

    #[test]
    fn a_count_groups_its_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(1_199_290_155), "1,199,290,155");
        assert_eq!(grouped(1_024_usize), "1,024");
    }

    #[test]
    fn a_bar_made_is_live_until_finished_or_dropped() {
        let train = resumed(30, 100, Unit::Count("steps"), "live train");
        train.set_position(80);
        assert_eq!(listed("live train"), Some(("steps".to_string(), 80, 100, 30)), "its numbers, its start for this run's pace");
        train.finish();
        assert_eq!(listed("live train"), None, "finished, left out");

        let read = bar(10, Unit::Bytes, "live read");
        read.inc(3);
        assert_eq!(listed("live read"), Some(("bytes".to_string(), 3, 10, 0)));
        drop(read);
        assert_eq!(listed("live read"), None, "dropped, forgotten");
    }

    fn noticed(text: &str) -> bool {
        live().into_iter().any(|bar| bar == LiveBar::Notice { text: text.to_string() })
    }

    #[test]
    fn a_bar_serializes_as_the_page_reads_it() {
        let shown = LiveBar::Bar { label: "l".into(), unit: "games".into(), position: 2, length: 4, start: 1, elapsed_seconds: 0.5 };
        assert_eq!(
            serde_json::to_string(&shown).unwrap(),
            r#"{"kind":"bar","label":"l","unit":"games","position":2,"length":4,"start":1,"elapsed_seconds":0.5}"#
        );
        assert_eq!(serde_json::to_string(&LiveBar::Notice { text: "t".into() }).unwrap(), r#"{"kind":"notice","text":"t"}"#);
    }

    #[test]
    fn a_notice_is_a_line_alone_while_held() {
        let waiting = notice("notice test: first".to_string());
        assert!(noticed("notice test: first"));
        waiting.set("notice test: second".to_string());
        assert!(!noticed("notice test: first"));
        assert!(noticed("notice test: second"));
        drop(waiting);
        assert!(!noticed("notice test: second"), "dropped, forgotten");
    }
}
