//! The cost of summing `k` rows of 512 lanes from a table of `rows` rows: the threat part of an
//! accumulator recomputed from scratch, at the champion's, defence's and typed threats' sizes,
//! before typed threats exist in the engine.
//!
//! Self-contained: its own table and its own AVX2 sum, the accumulator's loop shape, no
//! `fattorini::nnue`. Each position replaces `r` of the current set's `k` rows by rows drawn
//! uniformly from the table and sums all `k`: `r = k` is cold (every row likely from DRAM once the
//! table is past the cache), a small `r` is a walk (neighbouring search nodes, most rows still
//! cached). Uniform draws over the whole table make both pessimistic: a real game reaches a small
//! part of it. The indices are drawn inside the loop by a xorshift (about a nanosecond a row, the
//! same on every line) rather than stored, since a stored list would itself evict the table.
//!
//! Usage: `cargo bench --bench threat_table_bench -- --rows 100124 --k 42 --walk 3`, with `--i8`
//! for 8-bit rows widened before the add, `--positions` (default 1,000,000), `--repeats`
//! (default 5, the median reported).

use std::arch::x86_64::{
    __m128i, __m256i, _mm_load_si128, _mm256_add_epi16, _mm256_cvtepi8_epi16, _mm256_load_si256,
    _mm256_setzero_si256, _mm256_storeu_si256,
};
use std::hint::black_box;
use std::time::Instant;

const LANES: usize = 512;
const CHUNKS: usize = LANES / 16;

#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct Chunk16([i16; 16]);

#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Chunk8([i8; 16]);

struct Options {
    rows: usize,
    k: usize,
    replaced: usize,
    i8: bool,
    positions: usize,
    repeats: usize,
}

fn parse() -> Options {
    let mut options = Options { rows: 100_124, k: 42, replaced: 0, i8: false, positions: 1_000_000, repeats: 5 };
    let mut walk = None;
    // Cargo's bench runner passes `--bench`; anything else unknown is a mistake worth stopping on.
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| -> usize {
            arguments.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{name} needs a number"))
        };
        match argument.as_str() {
            "--rows" => options.rows = value("--rows"),
            "--k" => options.k = value("--k"),
            "--walk" => walk = Some(value("--walk")),
            "--positions" => options.positions = value("--positions"),
            "--repeats" => options.repeats = value("--repeats"),
            "--i8" => options.i8 = true,
            "--bench" => {}
            other => panic!("unknown argument {other}"),
        }
    }
    assert!(options.k > 0 && options.rows >= options.k, "need 0 < k <= rows");
    options.replaced = walk.unwrap_or(options.k).min(options.k);
    options
}

struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform enough in `0..bound` for a table index: the top 32 bits scaled, no modulo bias worth
    /// measuring at these sizes.
    fn below(&mut self, bound: usize) -> usize {
        (((self.next() >> 32) * bound as u64) >> 32) as usize
    }
}

/// Small values, so 42 rows summed stay far from `i16`'s overflow, as a bounded transform does.
fn small(random: &mut XorShift) -> i8 {
    (random.next() % 15) as i8 - 7
}

fn table16(rows: usize, random: &mut XorShift) -> Vec<Chunk16> {
    let mut table = vec![Chunk16([0; 16]); rows * CHUNKS];
    for chunk in &mut table {
        for lane in &mut chunk.0 {
            *lane = i16::from(small(random));
        }
    }
    table
}

fn table8(rows: usize, random: &mut XorShift) -> Vec<Chunk8> {
    let mut table = vec![Chunk8([0; 16]); rows * CHUNKS];
    for chunk in &mut table {
        for lane in &mut chunk.0 {
            *lane = small(random);
        }
    }
    table
}

/// One position's sum folded to a number, so the compiler cannot drop the adds.
fn fold(accumulator: &[__m256i; CHUNKS]) -> i64 {
    let mut total = 0i64;
    for vector in accumulator {
        let mut lanes = [0i16; 16];
        // SAFETY: `lanes` is 32 bytes, an unaligned store's whole footprint.
        unsafe { _mm256_storeu_si256(lanes.as_mut_ptr().cast(), *vector) };
        total += lanes.iter().map(|&lane| i64::from(lane)).sum::<i64>();
    }
    total
}

fn sum16(table: &[Chunk16], set: &[usize]) -> i64 {
    // SAFETY: AVX2 is the crate's required level (`target-cpu=x86-64-v3`); every row index is below
    // `rows`, so each `row * CHUNKS + c` is inside `table`, whose chunks are 32-byte aligned.
    unsafe {
        let mut accumulator = [_mm256_setzero_si256(); CHUNKS];
        for &row in set {
            let base = table.as_ptr().add(row * CHUNKS);
            for (c, lanes) in accumulator.iter_mut().enumerate() {
                *lanes = _mm256_add_epi16(*lanes, _mm256_load_si256(base.add(c).cast()));
            }
        }
        fold(&accumulator)
    }
}

fn sum8(table: &[Chunk8], set: &[usize]) -> i64 {
    // SAFETY: as `sum16`, the chunks 16-byte aligned for the 128-bit load.
    unsafe {
        let mut accumulator = [_mm256_setzero_si256(); CHUNKS];
        for &row in set {
            let base = table.as_ptr().add(row * CHUNKS);
            for (c, lanes) in accumulator.iter_mut().enumerate() {
                let narrow: __m128i = _mm_load_si128(base.add(c).cast());
                *lanes = _mm256_add_epi16(*lanes, _mm256_cvtepi8_epi16(narrow));
            }
        }
        fold(&accumulator)
    }
}

/// One position's set of rows summed and folded, over whichever table the run built.
type Summer = dyn Fn(&[usize]) -> i64;

/// One timed pass over `positions` sets; the seed is fixed so every line and repeat draws alike.
fn pass(options: &Options, sum: &Summer) -> f64 {
    let mut random = XorShift(0x9E37_79B9_7F4A_7C15);
    let mut set: Vec<usize> = (0..options.k).map(|_| random.below(options.rows)).collect();
    let mut checksum = 0i64;
    let start = Instant::now();
    for _ in 0..options.positions {
        for _ in 0..options.replaced {
            let slot = random.below(options.k);
            set[slot] = random.below(options.rows);
        }
        checksum = checksum.wrapping_add(sum(black_box(&set)));
    }
    let elapsed = start.elapsed();
    black_box(checksum);
    elapsed.as_secs_f64() * 1e9 / options.positions as f64
}

fn main() {
    let options = parse();
    let mut random = XorShift(0x2545_F491_4F6C_DD1D);
    let (sum, bytes): (Box<Summer>, usize) = if options.i8 {
        let table = table8(options.rows, &mut random);
        let bytes = std::mem::size_of_val(table.as_slice());
        (Box::new(move |set| sum8(&table, set)), bytes)
    } else {
        let table = table16(options.rows, &mut random);
        let bytes = std::mem::size_of_val(table.as_slice());
        (Box::new(move |set| sum16(&table, set)), bytes)
    };

    // One untimed pass warms the caches and the branch predictors as a search's first nodes would.
    pass(&Options { positions: options.positions.min(100_000), ..options }, &*sum);
    let mut times: Vec<f64> = (0..options.repeats).map(|_| pass(&options, &*sum)).collect();
    times.sort_by(f64::total_cmp);
    let median = times[times.len() / 2];

    let pattern = if options.replaced == options.k { "cold".to_string() } else { format!("walk {}", options.replaced) };
    println!(
        "rows {} ({:.1} MB, {}), k {}, {}: {:.1} ns a set, {:.2} ns a row (median of {}, min {:.1}, max {:.1})",
        options.rows,
        bytes as f64 / 1e6,
        if options.i8 { "i8" } else { "i16" },
        options.k,
        pattern,
        median,
        median / options.k as f64,
        options.repeats,
        times[0],
        times[times.len() - 1],
    );
}
