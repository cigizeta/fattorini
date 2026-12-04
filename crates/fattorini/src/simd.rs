//! The AVX2 kernels the network's accumulator update and evaluation are built on
//! (`network::accumulator`, `network::evaluate`).
//!
//! # Safety obligation, shared by everything here
//! Requires the CPU to support AVX2 and FMA3. This project compiles for x86-64-v3 (see
//! `.cargo/config.toml`), which includes both, and `main` refuses a CPU without them before anything
//! here runs; nothing in this module checks again.

/// A quantized transform's two tables, as the update reads them: the piece and state rows in `i16`
/// (`wide`, rows `0..narrow_first`), and the typed threat rows in `i8` (`narrow`, rows from
/// `narrow_first` on), each added as `i16::from(q) << shift`. Rows are numbered as the engine numbers
/// them, both tables alike; a row's lanes are a slice of `child.len()`.
#[derive(Clone, Copy)]
pub(crate) struct Tables<'a> {
    pub wide: &'a [i16],
    pub narrow: &'a [i8],
    pub narrow_first: usize,
    pub shift: u32,
}

/// The rows an update adds and removes from one table.
#[derive(Clone, Copy)]
pub(crate) struct RowChanges<'a> {
    pub added: &'a [usize],
    pub removed: &'a [usize],
}

/// `child = parent - removed rows + added rows` on a quantized accumulator's `i16` lanes, from both
/// tables in one pass: each block of lanes is loaded from `parent` once, every changed row's
/// matching lanes applied in registers, and the result stored to `child` once. Wrapping: a lane may
/// pass `i16` on the way and come back, exact when the true sum fits.
///
/// Under the replay's sixteen threads this was about 10% of a search, nearly all of it waiting on
/// the weight rows' loads (samply, 2026-10-12): so the lanes go four chunks (64 lanes) at a time,
/// four independent loads per row in flight instead of one, and the two commonest piece changes, a
/// quiet move (one row added, one removed) and a capture (one added, two removed), get the row
/// counts as constants, so their row loops unroll. The threat rows are `i8` for the same reason:
/// half the bytes loaded (samply, 2026-12-03: the apply step a third of a halfk search).
///
/// A threat weight is shifted only when the shift is not 0, a version of the body each: a shift by
/// a register's count is two micro-operations on every threat row's dependent chain, 8.2% of a halfk
/// search's self time at shift 0, where it changes nothing (samply, 2026-12-04).
pub(crate) fn update_avx2(child: &mut [i16], parent: &[i16], tables: Tables, wide: RowChanges, narrow: RowChanges) {
    if tables.shift == 0 {
        update_cases::<false>(child, parent, tables, wide, narrow);
    } else {
        update_cases::<true>(child, parent, tables, wide, narrow);
    }
}

/// `update_avx2`'s cases of constant row counts, for one choice of `SHIFTED`.
#[inline(always)]
fn update_cases<const SHIFTED: bool>(child: &mut [i16], parent: &[i16], tables: Tables, wide: RowChanges, narrow: RowChanges) {
    match (wide.added, wide.removed) {
        (&[add], &[remove]) => update_blocks::<SHIFTED>(child, parent, tables, &[add], &[remove], narrow),
        (&[add], &[first, second]) => update_blocks::<SHIFTED>(child, parent, tables, &[add], &[first, second], narrow),
        _ => update_blocks::<SHIFTED>(child, parent, tables, wide.added, wide.removed, narrow),
    }
}

/// Sixteen threat weights at `weights`, widened to `i16`, and when `SHIFTED` shifted left by
/// `count`'s shift.
///
/// # Safety
/// `weights` must point at 16 readable `i8`s.
#[inline(always)]
unsafe fn widened_16<const SHIFTED: bool>(weights: *const i8, count: std::arch::x86_64::__m128i) -> std::arch::x86_64::__m256i {
    use std::arch::x86_64::{__m128i, _mm256_cvtepi8_epi16, _mm256_sll_epi16, _mm_loadu_si128};

    unsafe {
        let widened = _mm256_cvtepi8_epi16(_mm_loadu_si128(weights as *const __m128i));
        if SHIFTED { _mm256_sll_epi16(widened, count) } else { widened }
    }
}

/// `update_avx2`'s body, inlined into each of its cases so that a constant row count unrolls. Its
/// loops index the lanes by `k`, which also offsets each pointer: an iterator would hide that.
#[inline(always)]
#[allow(clippy::needless_range_loop)]
fn update_blocks<const SHIFTED: bool>(
    child: &mut [i16], parent: &[i16], tables: Tables, wide_added: &[usize], wide_removed: &[usize], narrow: RowChanges,
) {
    use std::arch::x86_64::{__m256i, _mm256_add_epi16, _mm256_loadu_si256, _mm256_storeu_si256, _mm256_sub_epi16, _mm_cvtsi32_si128};

    const BLOCK: usize = 4;
    let length = child.len();
    let Tables { wide, narrow: narrow_rows, narrow_first, shift } = tables;
    debug_assert_eq!(length, parent.len());
    debug_assert!(wide_added.iter().chain(wide_removed).all(|&row| (row + 1) * length <= wide.len()));
    debug_assert!(narrow
        .added
        .iter()
        .chain(narrow.removed)
        .all(|&row| row >= narrow_first && (row - narrow_first + 1) * length <= narrow_rows.len()));
    let count = unsafe { _mm_cvtsi32_si128(shift as i32) };
    let wide_at = |row: usize, offset: usize| unsafe { wide.as_ptr().add(row * length + offset) };
    let narrow_at = |row: usize, offset: usize| unsafe { narrow_rows.as_ptr().add((row - narrow_first) * length + offset) };
    let blocks = length / (16 * BLOCK);
    for block in 0..blocks {
        let offset = block * 16 * BLOCK;
        unsafe {
            let mut lanes: [__m256i; BLOCK] =
                std::array::from_fn(|k| _mm256_loadu_si256(parent.as_ptr().add(offset + 16 * k) as *const __m256i));
            for &row in wide_removed {
                let weights = wide_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_sub_epi16(lanes[k], _mm256_loadu_si256(weights.add(16 * k) as *const __m256i));
                }
            }
            for &row in wide_added {
                let weights = wide_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_add_epi16(lanes[k], _mm256_loadu_si256(weights.add(16 * k) as *const __m256i));
                }
            }
            for &row in narrow.removed {
                let weights = narrow_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_sub_epi16(lanes[k], widened_16::<SHIFTED>(weights.add(16 * k), count));
                }
            }
            for &row in narrow.added {
                let weights = narrow_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_add_epi16(lanes[k], widened_16::<SHIFTED>(weights.add(16 * k), count));
                }
            }
            for k in 0..BLOCK {
                _mm256_storeu_si256(child.as_mut_ptr().add(offset + 16 * k) as *mut __m256i, lanes[k]);
            }
        }
    }
    let chunks = length / 16;
    for chunk in (blocks * BLOCK)..chunks {
        let offset = chunk * 16;
        unsafe {
            let mut lanes = _mm256_loadu_si256(parent.as_ptr().add(offset) as *const __m256i);
            for &row in wide_removed {
                lanes = _mm256_sub_epi16(lanes, _mm256_loadu_si256(wide_at(row, offset) as *const __m256i));
            }
            for &row in wide_added {
                lanes = _mm256_add_epi16(lanes, _mm256_loadu_si256(wide_at(row, offset) as *const __m256i));
            }
            for &row in narrow.removed {
                lanes = _mm256_sub_epi16(lanes, widened_16::<SHIFTED>(narrow_at(row, offset), count));
            }
            for &row in narrow.added {
                lanes = _mm256_add_epi16(lanes, widened_16::<SHIFTED>(narrow_at(row, offset), count));
            }
            _mm256_storeu_si256(child.as_mut_ptr().add(offset) as *mut __m256i, lanes);
        }
    }
    let narrow_weight = |row: usize, i: usize| i16::from(narrow_rows[(row - narrow_first) * length + i]) << shift;
    for i in (chunks * 16)..length {
        let mut lane = parent[i];
        for &row in wide_removed {
            lane = lane.wrapping_sub(wide[row * length + i]);
        }
        for &row in wide_added {
            lane = lane.wrapping_add(wide[row * length + i]);
        }
        for &row in narrow.removed {
            lane = lane.wrapping_sub(narrow_weight(row, i));
        }
        for &row in narrow.added {
            lane = lane.wrapping_add(narrow_weight(row, i));
        }
        child[i] = lane;
    }
}

/// A refresh in one pass: `entry = entry - pieces.removed + pieces.added` (the cached entry brought
/// to the board's pieces, written back), then `sums = entry + state + threats` (the rows only the
/// board knows, never cached), each block of lanes loaded once and stored twice. It replaces two
/// `update_avx2` passes and a copy of the entry between them, three loads and three stores a lane:
/// `RefreshCache::refresh` was 7.4% of a halfk search, its threat walk only 2.0% (samply,
/// 2026-12-04). `state` rows are `wide`, `threats` `narrow`, both only added.
pub(crate) fn refresh_avx2(entry: &mut [i16], sums: &mut [i16], tables: Tables, pieces: RowChanges, state: &[usize], threats: &[usize]) {
    if tables.shift == 0 {
        refresh_blocks::<false>(entry, sums, tables, pieces, state, threats);
    } else {
        refresh_blocks::<true>(entry, sums, tables, pieces, state, threats);
    }
}

/// `refresh_avx2`'s body for one choice of `SHIFTED`, as `update_blocks`'s.
#[inline(always)]
#[allow(clippy::needless_range_loop)]
fn refresh_blocks<const SHIFTED: bool>(entry: &mut [i16], sums: &mut [i16], tables: Tables, pieces: RowChanges, state: &[usize], threats: &[usize]) {
    use std::arch::x86_64::{__m256i, _mm256_add_epi16, _mm256_loadu_si256, _mm256_storeu_si256, _mm256_sub_epi16, _mm_cvtsi32_si128};

    const BLOCK: usize = 4;
    let length = entry.len();
    let Tables { wide, narrow: narrow_rows, narrow_first, shift } = tables;
    assert_eq!(length, sums.len());
    debug_assert!(pieces.added.iter().chain(pieces.removed).chain(state).all(|&row| (row + 1) * length <= wide.len()));
    debug_assert!(threats.iter().all(|&row| row >= narrow_first && (row - narrow_first + 1) * length <= narrow_rows.len()));
    let count = unsafe { _mm_cvtsi32_si128(shift as i32) };
    let wide_at = |row: usize, offset: usize| unsafe { wide.as_ptr().add(row * length + offset) };
    let narrow_at = |row: usize, offset: usize| unsafe { narrow_rows.as_ptr().add((row - narrow_first) * length + offset) };
    let blocks = length / (16 * BLOCK);
    for block in 0..blocks {
        let offset = block * 16 * BLOCK;
        unsafe {
            let mut lanes: [__m256i; BLOCK] =
                std::array::from_fn(|k| _mm256_loadu_si256(entry.as_ptr().add(offset + 16 * k) as *const __m256i));
            for &row in pieces.removed {
                let weights = wide_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_sub_epi16(lanes[k], _mm256_loadu_si256(weights.add(16 * k) as *const __m256i));
                }
            }
            for &row in pieces.added {
                let weights = wide_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_add_epi16(lanes[k], _mm256_loadu_si256(weights.add(16 * k) as *const __m256i));
                }
            }
            for k in 0..BLOCK {
                _mm256_storeu_si256(entry.as_mut_ptr().add(offset + 16 * k) as *mut __m256i, lanes[k]);
            }
            for &row in state {
                let weights = wide_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_add_epi16(lanes[k], _mm256_loadu_si256(weights.add(16 * k) as *const __m256i));
                }
            }
            for &row in threats {
                let weights = narrow_at(row, offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_add_epi16(lanes[k], widened_16::<SHIFTED>(weights.add(16 * k), count));
                }
            }
            for k in 0..BLOCK {
                _mm256_storeu_si256(sums.as_mut_ptr().add(offset + 16 * k) as *mut __m256i, lanes[k]);
            }
        }
    }
    // The lanes past the last block of 64, one at a time: the tests' narrow networks only.
    let narrow_weight = |row: usize, i: usize| i16::from(narrow_rows[(row - narrow_first) * length + i]) << shift;
    for i in (blocks * 16 * BLOCK)..length {
        let mut lane = entry[i];
        for &row in pieces.removed {
            lane = lane.wrapping_sub(wide[row * length + i]);
        }
        for &row in pieces.added {
            lane = lane.wrapping_add(wide[row * length + i]);
        }
        entry[i] = lane;
        for &row in state {
            lane = lane.wrapping_add(wide[row * length + i]);
        }
        for &row in threats {
            lane = lane.wrapping_add(narrow_weight(row, i));
        }
        sums[i] = lane;
    }
}

/// How a quantized accumulator lane becomes an activation: clamped to `0..=one`, `rounding` added,
/// shifted right by `shift`. `one` is `255 << shift` and `rounding` half a step, so an activation
/// runs from 0 to 255 and the shift rounds to nearest.
#[derive(Clone, Copy)]
pub(crate) struct Activation {
    pub one: i16,
    pub rounding: i16,
    pub shift: u32,
}

/// Sixteen accumulator lanes at `lanes`, as activations.
///
/// # Safety
/// `lanes` must point at 16 readable `i16`s.
unsafe fn activations_16(lanes: *const i16, activation: Activation) -> std::arch::x86_64::__m256i {
    use std::arch::x86_64::{
        __m256i, _mm256_add_epi16, _mm256_loadu_si256, _mm256_max_epi16, _mm256_min_epi16, _mm256_set1_epi16,
        _mm256_setzero_si256, _mm256_sra_epi16, _mm_cvtsi32_si128,
    };

    unsafe {
        let loaded = _mm256_loadu_si256(lanes as *const __m256i);
        let clamped = _mm256_min_epi16(_mm256_max_epi16(loaded, _mm256_setzero_si256()), _mm256_set1_epi16(activation.one));
        let rounded = _mm256_add_epi16(clamped, _mm256_set1_epi16(activation.rounding));
        _mm256_sra_epi16(rounded, _mm_cvtsi32_si128(activation.shift as i32))
    }
}

/// The eight `i32` lanes of `v`, summed.
fn horizontal_sum_epi32(v: std::arch::x86_64::__m256i) -> i32 {
    let mut lanes = [0i32; 8];
    unsafe {
        std::arch::x86_64::_mm256_storeu_si256(lanes.as_mut_ptr() as *mut std::arch::x86_64::__m256i, v);
    }
    lanes.iter().sum()
}

/// A pairwise network's perspective, sixteen at a time: for each `i` below `half`, the activations
/// of `lanes[i]` and `lanes[i + half]`, each in `0..=255`, multiplied and brought back to `0..=127`
/// by `(a * b + 256) >> 9`, rounding to nearest. The product is at most `255 * 255 + 256 = 65281`,
/// under `u16::MAX`, so `mullo`'s low 16 bits hold it whole and the logical shift reads them
/// unsigned. `destination` is `half` long, `lanes` twice that, and `half` a multiple of 16.
pub(crate) fn pairwise_activations_i16_avx2(destination: &mut [i16], lanes: &[i16], activation: Activation) {
    use std::arch::x86_64::{__m256i, _mm256_add_epi16, _mm256_mullo_epi16, _mm256_set1_epi16, _mm256_srli_epi16, _mm256_storeu_si256};

    let half = destination.len();
    debug_assert_eq!(lanes.len(), 2 * half);
    debug_assert_eq!(half % 16, 0);
    for chunk in 0..half / 16 {
        let offset = chunk * 16;
        unsafe {
            let a = activations_16(lanes.as_ptr().add(offset), activation);
            let b = activations_16(lanes.as_ptr().add(half + offset), activation);
            let products = _mm256_srli_epi16(_mm256_add_epi16(_mm256_mullo_epi16(a, b), _mm256_set1_epi16(256)), 9);
            _mm256_storeu_si256(destination.as_mut_ptr().add(offset) as *mut __m256i, products);
        }
    }
}

/// A screlu network's perspective, sixteen at a time: each lane's activation, in `0..=255`, squared
/// and brought back to `0..=127` by `(a * a + 256) >> 9`, into `destination`. A multiple of 16 long.
pub(crate) fn screlu_activations_i16_avx2(destination: &mut [i16], lanes: &[i16], activation: Activation) {
    use std::arch::x86_64::{__m256i, _mm256_add_epi16, _mm256_mullo_epi16, _mm256_set1_epi16, _mm256_srli_epi16, _mm256_storeu_si256};

    debug_assert_eq!(destination.len(), lanes.len());
    debug_assert_eq!(lanes.len() % 16, 0);
    for chunk in 0..lanes.len() / 16 {
        let offset = chunk * 16;
        unsafe {
            let a = activations_16(lanes.as_ptr().add(offset), activation);
            let squares = _mm256_srli_epi16(_mm256_add_epi16(_mm256_mullo_epi16(a, a), _mm256_set1_epi16(256)), 9);
            _mm256_storeu_si256(destination.as_mut_ptr().add(offset) as *mut __m256i, squares);
        }
    }
}

/// `sum(a[i] * b[i])` of two `i16` vectors by `madd`, a multiple of 16 long: an output read straight
/// from the products. Integer arithmetic, so exact whatever the order.
pub(crate) fn dot_i16_avx2(a: &[i16], b: &[i16]) -> i32 {
    use std::arch::x86_64::{__m256i, _mm256_add_epi32, _mm256_loadu_si256, _mm256_madd_epi16, _mm256_setzero_si256};

    debug_assert_eq!(a.len(), b.len());
    debug_assert_eq!(a.len() % 16, 0);
    let mut sum = unsafe { _mm256_setzero_si256() };
    for chunk in 0..a.len() / 16 {
        let offset = chunk * 16;
        unsafe {
            let left = _mm256_loadu_si256(a.as_ptr().add(offset) as *const __m256i);
            let right = _mm256_loadu_si256(b.as_ptr().add(offset) as *const __m256i);
            sum = _mm256_add_epi32(sum, _mm256_madd_epi16(left, right));
        }
    }
    horizontal_sum_epi32(sum)
}

/// `inputs`, each in `0..=127` (a first layer's squares or products), packed to u8 into `packed`, in
/// order. A multiple of 32 long.
pub(crate) fn pack_u8_avx2(inputs: &[i16], packed: &mut [u8]) {
    use std::arch::x86_64::{__m256i, _mm256_loadu_si256, _mm256_packus_epi16, _mm256_permute4x64_epi64, _mm256_storeu_si256};

    debug_assert_eq!(inputs.len() % 32, 0);
    assert!(packed.len() >= inputs.len(), "room for every input");
    for chunk in 0..inputs.len() / 32 {
        let offset = chunk * 32;
        unsafe {
            let low = _mm256_loadu_si256(inputs.as_ptr().add(offset) as *const __m256i);
            let high = _mm256_loadu_si256(inputs.as_ptr().add(offset + 16) as *const __m256i);
            // `packus` interleaves the two inputs by 128-bit lane; the permute puts them back in order.
            let bytes = _mm256_permute4x64_epi64(_mm256_packus_epi16(low, high), 0b11_01_10_00);
            _mm256_storeu_si256(packed.as_mut_ptr().add(offset) as *mut __m256i, bytes);
        }
    }
}

/// `sum(packed[i] * row[i])` for eight consecutive rows of a layer's row-major i8 weights at once,
/// u8 inputs (`pack_u8_avx2`), by `dpbusd` where the CPU has AVX-VNNI and by `maddubs` then `madd`
/// with ones otherwise. Inputs stop at 127 and weights at +/-127, so a `maddubs` pair reaches at
/// most `2 * 127 * 127 = 32,258` and never saturates: both give the same integers, exact, so the
/// choice never changes a value. `is_x86_feature_detected!` caches its answer: a load per call.
pub(crate) fn dots_i8_8(rows: &[i8], packed: &[u8]) -> [i32; 8] {
    debug_assert_eq!(packed.len() % 32, 0);
    debug_assert_eq!(rows.len(), 8 * packed.len());
    if std::arch::is_x86_feature_detected!("avxvnni") {
        // Safety: the CPU has just reported AVX-VNNI.
        unsafe { dots_i8_8_vnni(rows, packed) }
    } else {
        dots_i8_8_avx2(rows, packed)
    }
}

/// `dots_i8_8` by `maddubs` then `madd` with ones.
fn dots_i8_8_avx2(rows: &[i8], packed: &[u8]) -> [i32; 8] {
    use std::arch::x86_64::{
        __m256i, _mm256_add_epi32, _mm256_loadu_si256, _mm256_madd_epi16, _mm256_maddubs_epi16, _mm256_set1_epi16,
        _mm256_setzero_si256,
    };

    let in_dim = packed.len();
    let mut sums = [unsafe { _mm256_setzero_si256() }; 8];
    for chunk in 0..in_dim / 32 {
        let offset = chunk * 32;
        unsafe {
            let input = _mm256_loadu_si256(packed.as_ptr().add(offset) as *const __m256i);
            for (row, sum) in sums.iter_mut().enumerate() {
                let weight = _mm256_loadu_si256(rows.as_ptr().add(row * in_dim + offset) as *const __m256i);
                let pairs = _mm256_maddubs_epi16(input, weight);
                *sum = _mm256_add_epi32(*sum, _mm256_madd_epi16(pairs, _mm256_set1_epi16(1)));
            }
        }
    }
    reduce_8_epi32(sums)
}

/// `dots_i8_8` by `dpbusd`: the multiply, the pairing and the accumulation in one instruction.
///
/// # Safety
/// The CPU must have AVX-VNNI.
#[target_feature(enable = "avxvnni")]
unsafe fn dots_i8_8_vnni(rows: &[i8], packed: &[u8]) -> [i32; 8] {
    use std::arch::x86_64::{__m256i, _mm256_dpbusd_avx_epi32, _mm256_loadu_si256, _mm256_setzero_si256};

    let in_dim = packed.len();
    let mut sums = [_mm256_setzero_si256(); 8];
    for chunk in 0..in_dim / 32 {
        let offset = chunk * 32;
        unsafe {
            let input = _mm256_loadu_si256(packed.as_ptr().add(offset) as *const __m256i);
            for (row, sum) in sums.iter_mut().enumerate() {
                let weight = _mm256_loadu_si256(rows.as_ptr().add(row * in_dim + offset) as *const __m256i);
                *sum = _mm256_dpbusd_avx_epi32(*sum, input, weight);
            }
        }
    }
    reduce_8_epi32(sums)
}

/// Eight registers of `i32` lanes reduced to their eight sums, in order: `hadd` sums adjacent pairs
/// within each 128-bit half; twice over, each half of `low4`/`high4` holds one partial sum per
/// register; pairing the lower halves of both and the upper halves of both, then adding, leaves
/// register `i`'s whole sum in lane `i`.
fn reduce_8_epi32(sums: [std::arch::x86_64::__m256i; 8]) -> [i32; 8] {
    use std::arch::x86_64::{__m256i, _mm256_add_epi32, _mm256_hadd_epi32, _mm256_permute2x128_si256, _mm256_storeu_si256};

    let mut result = [0i32; 8];
    unsafe {
        let pair01 = _mm256_hadd_epi32(sums[0], sums[1]);
        let pair23 = _mm256_hadd_epi32(sums[2], sums[3]);
        let pair45 = _mm256_hadd_epi32(sums[4], sums[5]);
        let pair67 = _mm256_hadd_epi32(sums[6], sums[7]);
        let low4 = _mm256_hadd_epi32(pair01, pair23);
        let high4 = _mm256_hadd_epi32(pair45, pair67);
        let lanes_0_to_3 = _mm256_permute2x128_si256(low4, high4, 0x20);
        let lanes_4_to_7 = _mm256_permute2x128_si256(low4, high4, 0x31);
        _mm256_storeu_si256(result.as_mut_ptr() as *mut __m256i, _mm256_add_epi32(lanes_0_to_3, lanes_4_to_7));
    }
    result
}

/// `values[i] = (biases[i] + sums[i] as f32 / denominators[i]).clamp(0.0, 1.0)`, eight lanes at a
/// time, bit for bit what the scalar expression gives: the conversion, division and addition are
/// each correctly rounded per lane, as the scalar ones are, and the clamp is `max(0, x)` then
/// `min(1, x)` with the constant first, so that a `-0.0` or a NaN passes through as it does in
/// `f32::clamp`. A multiple of 8 long.
pub(crate) fn hidden_values_avx2(sums: &[i32], denominators: &[f32], biases: &[f32], values: &mut [f32]) {
    use std::arch::x86_64::{
        __m256i, _mm256_add_ps, _mm256_cvtepi32_ps, _mm256_div_ps, _mm256_loadu_ps, _mm256_loadu_si256, _mm256_max_ps,
        _mm256_min_ps, _mm256_set1_ps, _mm256_setzero_ps, _mm256_storeu_ps,
    };

    debug_assert_eq!(sums.len() % 8, 0);
    debug_assert!(denominators.len() == sums.len() && biases.len() == sums.len() && values.len() == sums.len());
    for chunk in 0..sums.len() / 8 {
        let offset = chunk * 8;
        unsafe {
            let sum = _mm256_cvtepi32_ps(_mm256_loadu_si256(sums.as_ptr().add(offset) as *const __m256i));
            let quotient = _mm256_div_ps(sum, _mm256_loadu_ps(denominators.as_ptr().add(offset)));
            let value = _mm256_add_ps(_mm256_loadu_ps(biases.as_ptr().add(offset)), quotient);
            let clamped = _mm256_min_ps(_mm256_set1_ps(1.0), _mm256_max_ps(_mm256_setzero_ps(), value));
            _mm256_storeu_ps(values.as_mut_ptr().add(offset), clamped);
        }
    }
}

/// A dense `f32` layer, `outputs[o] = biases[o] + sum over i of weights[i][o] * x[i]`, from
/// `transposed`, `[x.len()][outputs.len()]`: eight outputs at a time, bit for bit what the scalar
/// `bias + row.iter().zip(x).map(|(w, v)| w * v).sum::<f32>()` gives. Each lane keeps one
/// output's sum in the scalar order: it starts where `Iterator::sum` starts (its empty sum,
/// `-0.0` in today's std), then for each input in turn a multiply and a separate add, each
/// correctly rounded (never a fused multiply-add, which rounds once); the bias added last. The
/// outputs past the last multiple of eight take the scalar expression itself.
pub(crate) fn dense_f32_avx2(transposed: &[f32], biases: &[f32], x: &[f32], outputs: &mut [f32]) {
    use std::arch::x86_64::{_mm256_add_ps, _mm256_loadu_ps, _mm256_mul_ps, _mm256_set1_ps, _mm256_storeu_ps};

    let width = outputs.len();
    debug_assert_eq!(transposed.len(), x.len() * width);
    debug_assert_eq!(biases.len(), width);
    let start = std::iter::empty::<f32>().sum::<f32>();
    let blocks = width / 8;
    for block in 0..blocks {
        let offset = block * 8;
        unsafe {
            let mut sum = _mm256_set1_ps(start);
            for (input, &value) in x.iter().enumerate() {
                let weights = _mm256_loadu_ps(transposed.as_ptr().add(input * width + offset));
                sum = _mm256_add_ps(sum, _mm256_mul_ps(weights, _mm256_set1_ps(value)));
            }
            _mm256_storeu_ps(outputs.as_mut_ptr().add(offset), _mm256_add_ps(_mm256_loadu_ps(biases.as_ptr().add(offset)), sum));
        }
    }
    for output in blocks * 8..width {
        outputs[output] = biases[output] + x.iter().enumerate().map(|(input, v)| transposed[input * width + output] * v).sum::<f32>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_f32_matches_the_scalar_expression_bit_for_bit() {
        // Widths below, at and past a block of eight, the head's 16 -> 32 and 32 -> 1, with values
        // of mixed signs and magnitudes, and zeros, so that rounding and signed zeros both show.
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut draw = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let value = ((state >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 3.0;
            if state >> 60 == 0 { 0.0 } else { value }
        };
        for (inputs, width) in [(16, 32), (32, 1), (1, 8), (7, 13), (32, 16)] {
            let weight: Vec<f32> = (0..inputs * width).map(|_| draw()).collect();
            let biases: Vec<f32> = (0..width).map(|_| draw()).collect();
            let x: Vec<f32> = (0..inputs).map(|_| draw()).collect();
            let transposed: Vec<f32> = (0..inputs * width).map(|index| weight[(index % width) * inputs + index / width]).collect();
            let mut outputs = vec![f32::NAN; width];
            dense_f32_avx2(&transposed, &biases, &x, &mut outputs);
            for (output, row) in weight.chunks_exact(inputs).enumerate() {
                let expected = biases[output] + row.iter().zip(&x).map(|(w, v)| w * v).sum::<f32>();
                assert_eq!(outputs[output].to_bits(), expected.to_bits(), "{inputs} -> {width}, output {output}");
            }
        }
    }

    #[test]
    fn the_update_matches_scalar_sums_at_every_length_and_shift() {
        // Lengths below, at and past a chunk and a block of four chunks (64 lanes), up to 256 and
        // past it, with no row, the quiet move's and the capture's special cases, and a general
        // count, each with and without threat rows, so the blocks, the single chunks and the scalar
        // tail all meet every case. Threat weights over the whole i8 range, at every shift.
        const NARROW_FIRST: usize = 5;
        for length in (0..80).chain([127, 128, 255, 256, 257, 300]) {
            let parent: Vec<i16> = (0..length).map(|i| (i % 300) as i16 * 7 - 1000).collect();
            let wide: Vec<i16> = (0..NARROW_FIRST * length).map(|i| ((i * 31) % 200) as i16 - 100).collect();
            let narrow: Vec<i8> = (0..4 * length).map(|i| (((i * 37) % 255) as i32 - 127) as i8).collect();
            let wide_cases: [(&[usize], &[usize]); 5] =
                [(&[], &[]), (&[1], &[0]), (&[2], &[0, 3]), (&[4, 2], &[0, 3, 1]), (&[3], &[])];
            let narrow_cases: [(&[usize], &[usize]); 3] = [(&[], &[]), (&[5], &[8]), (&[6, 8, 7], &[5, 6])];
            for shift in [0, 1, 7] {
                let tables = Tables { wide: &wide, narrow: &narrow, narrow_first: NARROW_FIRST, shift };
                for (wide_added, wide_removed) in wide_cases {
                    for (narrow_added, narrow_removed) in narrow_cases {
                        let mut child = vec![9i16; length];
                        let wide_changes = RowChanges { added: wide_added, removed: wide_removed };
                        let narrow_changes = RowChanges { added: narrow_added, removed: narrow_removed };
                        update_avx2(&mut child, &parent, tables, wide_changes, narrow_changes);
                        let narrow_weight = |row: usize, i: usize| (narrow[(row - NARROW_FIRST) * length + i] as i32) << shift;
                        for i in 0..length {
                            let mut expected = parent[i] as i32;
                            expected -= wide_removed.iter().map(|&row| wide[row * length + i] as i32).sum::<i32>();
                            expected += wide_added.iter().map(|&row| wide[row * length + i] as i32).sum::<i32>();
                            expected -= narrow_removed.iter().map(|&row| narrow_weight(row, i)).sum::<i32>();
                            expected += narrow_added.iter().map(|&row| narrow_weight(row, i)).sum::<i32>();
                            assert_eq!(
                                child[i], expected as i16,
                                "length {length}, shift {shift}, index {i}, wide {wide_added:?} {wide_removed:?}, narrow {narrow_added:?} {narrow_removed:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_refresh_matches_scalar_sums_at_every_length_and_shift() {
        // The entry brought to its pieces and written back, the sums the entry plus the state and
        // threat rows: at every length (blocks of 64 and the scalar tail) and shift, with and
        // without each kind of row.
        const NARROW_FIRST: usize = 5;
        for length in (0..80).chain([127, 128, 255, 256, 257, 300]) {
            let start: Vec<i16> = (0..length).map(|i| (i % 300) as i16 * 7 - 1000).collect();
            let wide: Vec<i16> = (0..NARROW_FIRST * length).map(|i| ((i * 31) % 200) as i16 - 100).collect();
            let narrow: Vec<i8> = (0..4 * length).map(|i| (((i * 37) % 255) as i32 - 127) as i8).collect();
            let piece_cases: [(&[usize], &[usize]); 3] = [(&[], &[]), (&[1], &[0]), (&[4, 2], &[0, 3, 1])];
            let state_cases: [&[usize]; 2] = [&[], &[3, 4]];
            let threat_cases: [&[usize]; 2] = [&[], &[6, 8, 5]];
            for shift in [0, 1, 7] {
                let tables = Tables { wide: &wide, narrow: &narrow, narrow_first: NARROW_FIRST, shift };
                for (added, removed) in piece_cases {
                    for state in state_cases {
                        for threats in threat_cases {
                            let (mut entry, mut sums) = (start.clone(), vec![9i16; length]);
                            refresh_avx2(&mut entry, &mut sums, tables, RowChanges { added, removed }, state, threats);
                            for i in 0..length {
                                let mut expected = start[i] as i32;
                                expected -= removed.iter().map(|&row| wide[row * length + i] as i32).sum::<i32>();
                                expected += added.iter().map(|&row| wide[row * length + i] as i32).sum::<i32>();
                                let context = format!("length {length}, shift {shift}, index {i}, pieces {added:?} {removed:?}, state {state:?}, threats {threats:?}");
                                assert_eq!(entry[i], expected as i16, "entry: {context}");
                                expected += state.iter().map(|&row| wide[row * length + i] as i32).sum::<i32>();
                                expected += threats.iter().map(|&row| (narrow[(row - NARROW_FIRST) * length + i] as i32) << shift).sum::<i32>();
                                assert_eq!(sums[i], expected as i16, "sums: {context}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_activation_kernels_match_scalar_arithmetic_exactly() {
        // Lanes at 255 << 7, the widest shift: below 0, at the edges (0, one step, 254, 255 steps),
        // above the clamp, and in between, paired every way.
        let activation = Activation { one: 255 << 7, rounding: 64, shift: 7 };
        let scalar_activation = |lane: i16| -> i32 { ((lane as i32).clamp(0, 255 << 7) + 64) >> 7 };
        let edges: [i16; 8] = [-32768, -1, 0, 128, 254 << 7, 255 << 7, 32767, 12_345];
        for half in [16, 32, 128] {
            let lanes: Vec<i16> = (0..2 * half).map(|i| edges[(i * 3 + i / 8) % 8]).collect();
            let mut products = vec![-1i16; half];
            pairwise_activations_i16_avx2(&mut products, &lanes, activation);
            for i in 0..half {
                let expected = (scalar_activation(lanes[i]) * scalar_activation(lanes[i + half]) + 256) >> 9;
                assert!((0..=127).contains(&expected), "a product beyond the head's range: {expected}");
                assert_eq!(products[i] as i32, expected, "pairwise, half {half}, lane {i}");
            }
            let mut squares = vec![-1i16; 2 * half];
            screlu_activations_i16_avx2(&mut squares, &lanes, activation);
            for (i, &lane) in lanes.iter().enumerate() {
                let a = scalar_activation(lane);
                assert_eq!(squares[i] as i32, (a * a + 256) >> 9, "screlu, half {half}, lane {i}");
            }
            let weights: Vec<i16> = (0..2 * half).map(|i| ((i * 7919) % 65000) as i16).collect();
            let expected: i32 = squares.iter().zip(&weights).map(|(&s, &w)| s as i32 * w as i32).sum();
            assert_eq!(dot_i16_avx2(&squares, &weights), expected, "dot, half {half}");
        }
        // Both halves at 1.0: the largest product, 127.
        let full = vec![255i16 << 7; 32];
        let mut products = vec![0i16; 16];
        pairwise_activations_i16_avx2(&mut products, &full, activation);
        assert!(products.iter().all(|&p| p == 127), "{products:?}");
    }

    #[test]
    fn hidden_values_avx2_equal_the_scalar_arithmetic_bit_for_bit() {
        // Sums and biases that land below 0, inside, exactly on both ends and above 1, and a -0.0,
        // which a clamp written the other way round would turn into +0.0.
        let scalar = |bias: f32, sum: i32, denominator: f32| -> f32 { (bias + sum as f32 / denominator).clamp(0.0, 1.0) };
        let sums: Vec<i32> = vec![-5000, -1, 0, 0, 1, 127, 4064, 300_000, 12_345, -127, 254, 1_000_000, 77, 3, -2, 508];
        let biases: Vec<f32> = vec![0.1, -0.0, -0.0, 0.0, -0.5, 0.25, 0.0, 0.9, -0.3, 1.0, 0.5, -2.0, 0.01, 0.0, 0.0, -1.0];
        let denominators: Vec<f32> = (0..16).map(|i| 127.0 * (1.5 + i as f32 * 3.7)).collect();
        let mut values = vec![9.0f32; 16];
        hidden_values_avx2(&sums, &denominators, &biases, &mut values);
        for i in 0..16 {
            assert_eq!(values[i].to_bits(), scalar(biases[i], sums[i], denominators[i]).to_bits(), "lane {i}");
        }
    }

    /// Inputs in `0..=127`, as the first layer's squares and products, zero with probability about
    /// `zero_percent` each, from a fixed sequence.
    fn sparse_inputs(length: usize, zero_percent: u64, seed: u64) -> Vec<i16> {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        (0..length)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                if state % 100 < zero_percent { 0 } else { (1 + (state >> 8) % 127) as i16 }
            })
            .collect()
    }

    #[test]
    fn the_i8_kernels_equal_the_scalar_sums_exactly() {
        // Weights over the whole i8 range the engine uses, +/-127; inputs up to 127, with whole rows
        // and inputs at both extremes, where a `maddubs` pair is largest.
        let weights = |count: usize, seed: usize| -> Vec<i8> { (0..count).map(|i| ((((i + seed) * 7919) % 255) as i32 - 127) as i8).collect() };
        let mut cases: Vec<Vec<i16>> = [(0, 1), (30, 2), (60, 3), (100, 4)]
            .iter()
            .flat_map(|&(zero_percent, seed)| [32, 512, 1024].map(|length| sparse_inputs(length, zero_percent, seed)))
            .collect();
        cases.push(vec![127; 1024]);
        for inputs in &cases {
            let in_dim = inputs.len();
            let mut packed = vec![0u8; in_dim];
            pack_u8_avx2(inputs, &mut packed);
            assert!(packed.iter().zip(inputs).all(|(&byte, &input)| byte as i16 == input), "packing, {in_dim} inputs");
            let mut row_sets = vec![weights(8 * in_dim, in_dim)];
            row_sets.push(vec![127; 8 * in_dim]);
            row_sets.push(vec![-127; 8 * in_dim]);
            for rows in &row_sets {
                let expected: Vec<i32> = (0..8)
                    .map(|row| inputs.iter().zip(&rows[row * in_dim..(row + 1) * in_dim]).map(|(&x, &w)| x as i32 * w as i32).sum())
                    .collect();
                assert_eq!(dots_i8_8_avx2(rows, &packed)[..], expected[..], "AVX2, {in_dim} inputs");
                assert_eq!(dots_i8_8(rows, &packed)[..], expected[..], "the dispatched kernel, {in_dim} inputs");
                if std::arch::is_x86_feature_detected!("avxvnni") {
                    // Safety: checked just above.
                    assert_eq!(unsafe { dots_i8_8_vnni(rows, &packed) }[..], expected[..], "VNNI, {in_dim} inputs");
                }
            }
        }
    }
}
