//! `smithy batch-rows <config> [--batches N] [--buckets DIR]`: how many of the transform's rows a
//! training batch touches. A one-off check, run by hand, read-only, on the CPU.
//!
//! A sparse or lazy Adam updates only the rows a batch touches, so it pays only if a batch touches
//! a small share of them; when nearly every row is touched every step, the dense update costs the
//! same and the idea is dropped. The batches are the config's as training makes them: its batch
//! size and feature set, read from the start of the shuffled buckets. No label is read for anything:
//! the stream is opened with a constant label set, which needs no polyline.

use super::buckets::{BucketStream, LabelSet, Labelling};
use super::candidates::feature_set_for;
use super::train_stream::TrainStream;
use super::{batch, net_config};

/// The command, in no usage line: a check run by hand, as `king-buckets` is.
pub(crate) const COMMAND: &str = "batch-rows";

/// Batches read when `--batches` is not given: enough for a stable share, few enough for minutes.
const DEFAULT_BATCHES: usize = 64;

/// Lc0's corpus's buckets, where every Lc0 config trains (smithy.rs, `BUCKETS_ROOT` and the source's
/// name).
const DEFAULT_BUCKETS: &str = "data/buckets/lc0";

pub(crate) fn run(args: &[String]) {
    const USAGE: &str = "usage: smithy batch-rows <config> [--batches N] [--buckets DIR], the config a name in configs/, \
                         64 batches and data/buckets/lc0 by default";
    let Some((config, flags)) = args.split_first() else { fail(USAGE) };
    let (mut batches, mut buckets) = (DEFAULT_BATCHES, DEFAULT_BUCKETS.to_string());
    let mut rest = flags.iter();
    while let Some(flag) = rest.next() {
        let Some(value) = rest.next() else { fail(USAGE) };
        match flag.as_str() {
            "--batches" => match value.parse::<usize>() {
                Ok(count) if count > 0 => batches = count,
                _ => fail(&format!("--batches takes a positive count, not {value}")),
            },
            "--buckets" => buckets = value.clone(),
            _ => fail(USAGE),
        }
    }
    match measure(config, batches, &buckets) {
        Ok(report) => println!("{report}"),
        Err(message) => fail(&message),
    }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

fn measure(config: &str, batches: usize, buckets: &str) -> Result<String, String> {
    let path = format!("configs/{}.yaml", config.trim_end_matches(".yaml"));
    let config = net_config::read(&path)?;
    let feature_set = feature_set_for(&config.architecture);
    let batch_size = config.training.training_batch_size as usize;
    let labelling = Labelling::new(&[LabelSet::Constant(0.0)], None)?;
    let mut stream = BucketStream::open(buckets, labelling, 0)?;
    let mut tally = Tally::new(feature_set.training_rows());
    for _ in 0..batches {
        let records = stream.next_batch(batch_size);
        let host = batch::host_batch(&records, feature_set);
        let (own, opponent) = active(&host);
        tally.add(own, opponent);
    }
    Ok(format!("{path}, {feature_set:?}, batches of {batch_size}, from {buckets}\n{}", tally.report()))
}

/// A host batch's flat active indices, own then opponent, whichever kind.
fn active(host: &batch::HostBatch) -> (&[i32], &[i32]) {
    match host {
        batch::HostBatch::Psq { own, opponent, .. }
        | batch::HostBatch::PsqThreats { own, opponent, .. }
        | batch::HostBatch::HalfKav2Hm { own, opponent, .. }
        | batch::HostBatch::HalfKav2HmState { own, opponent, .. }
        | batch::HostBatch::HalfKav2HmDefence { own, opponent, .. }
        | batch::HostBatch::HalfKav2HmFull { own, opponent, .. } => (own, opponent),
    }
}

/// Distinct rows touched, batch by batch and over all of them, from flat indices
/// (`position * rows + row`, as `batch::active_indices` writes them).
struct Tally {
    rows: usize,
    /// Each row's last batch, as its number plus one (0: none yet), so no clearing between batches.
    last_batch: Vec<u32>,
    /// Distinct rows of each batch so far.
    per_batch: Vec<usize>,
    /// Lookups (active inputs, both perspectives) of each batch so far.
    lookups: Vec<usize>,
    /// Rows touched by any batch so far.
    ever: usize,
}

impl Tally {
    fn new(rows: usize) -> Tally {
        assert!(rows > 0, "a transform of no rows");
        Tally { rows, last_batch: vec![0; rows], per_batch: Vec::new(), lookups: Vec::new(), ever: 0 }
    }

    fn add(&mut self, own: &[i32], opponent: &[i32]) {
        let stamp = self.per_batch.len() as u32 + 1;
        let mut distinct = 0;
        for &flat in own.iter().chain(opponent) {
            let row = flat as usize % self.rows;
            let last = &mut self.last_batch[row];
            if *last != stamp {
                if *last == 0 {
                    self.ever += 1;
                }
                *last = stamp;
                distinct += 1;
            }
        }
        self.per_batch.push(distinct);
        self.lookups.push(own.len() + opponent.len());
    }

    /// The per-batch shares, sorted, as fractions of the transform's rows.
    fn shares(&self) -> Vec<f64> {
        let mut shares: Vec<f64> = self.per_batch.iter().map(|&distinct| distinct as f64 / self.rows as f64).collect();
        shares.sort_by(f64::total_cmp);
        shares
    }

    fn report(&self) -> String {
        let shares = self.shares();
        let batches = shares.len();
        if batches == 0 {
            return "no batch read".to_string();
        }
        let mean = shares.iter().sum::<f64>() / batches as f64;
        let lookups = self.lookups.iter().sum::<usize>() as f64 / batches as f64;
        let percent = |share: f64| format!("{:.1}%", share * 100.0);
        format!(
            "transform rows {}; {batches} batches, {lookups:.0} lookups a batch\n\
             rows touched a batch: mean {}, min {}, median {}, max {}\n\
             rows touched by any of the {batches} batches: {} ({})",
            self.rows,
            percent(mean),
            percent(shares[0]),
            percent(shares[batches / 2]),
            percent(shares[batches - 1]),
            self.ever,
            percent(self.ever as f64 / self.rows as f64),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_distinct_rows_a_batch_across_positions_and_perspectives() {
        // 10 rows. Batch 1: positions 0 and 1 (flat offsets 0 and 10), rows 1, 2 and 3, row 2
        // repeated across positions and perspectives. Batch 2: rows 3 and 9.
        let mut tally = Tally::new(10);
        tally.add(&[1, 2, 12], &[3, 12]);
        tally.add(&[3], &[19]);
        assert_eq!(tally.per_batch, vec![3, 2]);
        assert_eq!(tally.lookups, vec![5, 2]);
        assert_eq!(tally.ever, 4, "rows 1, 2, 3 and 9");
        assert_eq!(tally.shares(), vec![0.2, 0.3]);
    }

    #[test]
    fn a_report_gives_the_shares() {
        let mut tally = Tally::new(4);
        tally.add(&[0, 1], &[]);
        tally.add(&[0, 1, 2, 3], &[]);
        let report = tally.report();
        assert!(report.contains("transform rows 4; 2 batches, 3 lookups a batch"), "{report}");
        assert!(report.contains("mean 75.0%, min 50.0%, median 100.0%, max 100.0%"), "{report}");
        assert!(report.contains("rows touched by any of the 2 batches: 4 (100.0%)"), "{report}");
    }
}
