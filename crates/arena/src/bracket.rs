//! A knockout's fixed bracket. Seed `s` meets seed `size + 1 - s` in round 1, `size` the entrant
//! count rounded up to a power of 2 (16: 1-16, 2-15, ..., 8-9); a seed past the entrants is a bye, so
//! the top seeds go through when the count is not a power of 2. The slots are laid out so that the
//! strongest seeds stay apart for as long as possible: seeds 1 and 2 meet only in the final, seeds 1
//! to 4 only in the semifinals or later. Winners move along the bracket, never re-paired by seed.

/// The seeds, 1 to `size` (a power of 2), in the order they occupy the bracket's slots: slots `2i` and
/// `2i + 1` meet in round 1, the winners of slots 0-3 in round 2, and so on. `order(1) = [1]`;
/// `order(2k)` follows each seed `s` of `order(k)` with its complement `2k + 1 - s`.
pub fn seed_order(size: usize) -> Vec<usize> {
    assert!(size.is_power_of_two(), "a bracket's size is a power of 2, got {size}");
    if size == 1 {
        return vec![1];
    }
    let mut order = Vec::with_capacity(size);
    for seed in seed_order(size / 2) {
        order.push(seed);
        order.push(size + 1 - seed);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_eight_seed_bracket() {
        assert_eq!(seed_order(8), vec![1, 8, 4, 5, 2, 7, 3, 6]);
    }

    #[test]
    fn round_one_pairs_each_seed_with_its_complement() {
        let order = seed_order(16);
        for pair in order.chunks(2) {
            assert_eq!(pair[0] + pair[1], 17, "{pair:?}");
        }
    }

    #[test]
    fn seeds_1_and_2_are_in_opposite_halves() {
        let order = seed_order(32);
        let half = |seed: usize| order.iter().position(|&s| s == seed).unwrap() / 16;
        assert_ne!(half(1), half(2));
    }
}
