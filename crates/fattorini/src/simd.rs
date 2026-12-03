//! The AVX2 kernels the network's accumulator update and evaluation are built on
//! (`network::accumulator`, `network::evaluate`).
//!
//! # Safety obligation, shared by everything here
//! Requires the CPU to support AVX2 and FMA3. This project compiles for x86-64-v3 (see
//! `.cargo/config.toml`), which includes both, and `main` refuses a CPU without them before anything
//! here runs; nothing in this module checks again.

/// `child = parent - removed rows + added rows` on a quantized accumulator's `i16` lanes, in one
/// pass: each block of lanes is loaded from `parent` once, every changed row's matching lanes applied
/// in registers, and the result stored to `child` once. Row `r` is
/// `rows[r * child.len()..(r + 1) * child.len()]`. Wrapping: a typed threats network's lanes may
/// pass `i16` on the way and come back, exact when the true sum fits.
///
/// Under the replay's sixteen threads this was about 10% of a search, nearly all of it waiting on
/// the weight rows' loads (samply, 2026-10-12): so the lanes go four chunks (64 lanes) at a time,
/// four independent loads per row in flight instead of one, and the two commonest moves, a quiet
/// move (one row added, one removed) and a capture (one added, two removed), get the row counts as
/// constants, so their row loops unroll.
pub(crate) fn update_i16_avx2(child: &mut [i16], parent: &[i16], rows: &[i16], added: &[usize], removed: &[usize]) {
    match (added, removed) {
        (&[add], &[remove]) => update_i16_blocks(child, parent, rows, &[add], &[remove]),
        (&[add], &[first, second]) => update_i16_blocks(child, parent, rows, &[add], &[first, second]),
        _ => update_i16_blocks(child, parent, rows, added, removed),
    }
}

/// `update_i16_avx2`'s body, inlined into each of its cases so that a constant row count unrolls.
/// Its loops index the lanes by `k`, which also offsets each pointer: an iterator would hide that.
#[inline(always)]
#[allow(clippy::needless_range_loop)]
fn update_i16_blocks(child: &mut [i16], parent: &[i16], rows: &[i16], added: &[usize], removed: &[usize]) {
    use std::arch::x86_64::{__m256i, _mm256_add_epi16, _mm256_loadu_si256, _mm256_storeu_si256, _mm256_sub_epi16};

    const BLOCK: usize = 4;
    let length = child.len();
    debug_assert_eq!(length, parent.len());
    debug_assert!(added.iter().chain(removed).all(|&row| (row + 1) * length <= rows.len()));
    let blocks = length / (16 * BLOCK);
    for block in 0..blocks {
        let offset = block * 16 * BLOCK;
        unsafe {
            let mut lanes: [__m256i; BLOCK] =
                std::array::from_fn(|k| _mm256_loadu_si256(parent.as_ptr().add(offset + 16 * k) as *const __m256i));
            for &row in removed {
                let weights = rows.as_ptr().add(row * length + offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_sub_epi16(lanes[k], _mm256_loadu_si256(weights.add(16 * k) as *const __m256i));
                }
            }
            for &row in added {
                let weights = rows.as_ptr().add(row * length + offset);
                for k in 0..BLOCK {
                    lanes[k] = _mm256_add_epi16(lanes[k], _mm256_loadu_si256(weights.add(16 * k) as *const __m256i));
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
            for &row in removed {
                let weights = _mm256_loadu_si256(rows.as_ptr().add(row * length + offset) as *const __m256i);
                lanes = _mm256_sub_epi16(lanes, weights);
            }
            for &row in added {
                let weights = _mm256_loadu_si256(rows.as_ptr().add(row * length + offset) as *const __m256i);
                lanes = _mm256_add_epi16(lanes, weights);
            }
            _mm256_storeu_si256(child.as_mut_ptr().add(offset) as *mut __m256i, lanes);
        }
    }
    for i in (chunks * 16)..length {
        let mut lane = parent[i];
        for &row in removed {
            lane = lane.wrapping_sub(rows[row * length + i]);
        }
        for &row in added {
            lane = lane.wrapping_add(rows[row * length + i]);
        }
        child[i] = lane;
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
    fn i16_update_matches_scalar_sums_at_every_length() {
        // Lengths below, at and past a chunk and a block of four chunks (64 lanes), up to 256 and
        // past it, with no row, the quiet move's and the capture's special cases, and a general
        // count, so the blocks, the single chunks and the scalar tail all meet every case.
        for length in (0..80).chain([127, 128, 255, 256, 257, 300]) {
            let parent: Vec<i16> = (0..length).map(|i| (i % 300) as i16 * 7 - 1000).collect();
            let rows: Vec<i16> = (0..5 * length).map(|i| ((i * 31) % 200) as i16 - 100).collect();
            let cases: [(&[usize], &[usize]); 5] =
                [(&[], &[]), (&[1], &[0]), (&[2], &[0, 3]), (&[4, 2], &[0, 3, 1]), (&[3], &[])];
            for (added, removed) in cases {
                let mut child = vec![9i16; length];
                update_i16_avx2(&mut child, &parent, &rows, added, removed);
                for i in 0..length {
                    let mut expected = parent[i];
                    for &row in removed {
                        expected -= rows[row * length + i];
                    }
                    for &row in added {
                        expected += rows[row * length + i];
                    }
                    assert_eq!(child[i], expected, "length {length}, index {i}, added {added:?}, removed {removed:?}");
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
