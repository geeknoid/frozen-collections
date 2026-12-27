//! Implements Eytzinger search over slices.
//! Refer to this research paper for more information: [Eytzinger layout](https://arxiv.org/pdf/1509.05053.pdf)
//!
//! We don't use a branchless implementation, and we don't use a prefetching
//! implementation since they actually slow things down in our benchmarks. They might
//! show value with very large lookup tables, but that's not our sweat spot.

use alloc::vec;
use core::cmp::Ordering;

/// Sorts the slice in-place using the Eytzinger layout.
pub(crate) fn eytzinger_layout<T>(sorted_entries: &mut [T]) {
    const fn get_eytzinger_index(original_index: usize, slice_len: usize) -> usize {
        let ipk = (original_index + 2).next_power_of_two().trailing_zeros() as usize;
        let li = original_index + 1 - (1 << (ipk - 1));
        let zk = li * 2 + 1;
        let last_power_of_two = (slice_len + 2).next_power_of_two() / 2;
        let y = (last_power_of_two >> (ipk - 1)) * zk;
        let kp = y >> 1;
        let x = kp + last_power_of_two; // (1+k) * last_power_of_two
        let x = x.saturating_sub(slice_len + 1);
        y - x - 1
    }

    let mut redirects = vec![usize::MAX; sorted_entries.len()];
    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "get_eytzinger_index is a bijection on 0..len, so placing indices 1..len leaves the unique remaining element at index 0")]
    let range = 0..sorted_entries.len();
    for mut i in range {
        let mut target = get_eytzinger_index(i, sorted_entries.len());
        if redirects[target] != usize::MAX {
            let t = redirects[target];
            // #[gamma::skip(stmt.delete_assign, tag = "equivalent", reason = "A displaced original index has target < i and is never returned again by bijection get_eytzinger_index, so redirects[target] is never read again")]
            redirects[target] = usize::MAX;
            target = t;
        }

        sorted_entries.swap(i, target);

        if redirects[i] != usize::MAX {
            let t = redirects[i];
            // #[gamma::skip(stmt.delete_assign, tag = "equivalent", reason = "Loop index i is not visited again and its original element was already placed at an earlier step, so redirects[i] is never read again")]
            redirects[i] = usize::MAX;
            i = t;
        }

        // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "When target == i, writing redirects[i] = i is a self-redirect no-op on an index never read again")]
        if target != i {
            redirects[target] = i;
            redirects[i] = target;
        }
    }
}

/// Searches for a given key using branching Eytzinger search.
///
/// The slice must have been previously sorted with the [`eytzinger_layout`] method.
#[inline]
pub(crate) fn eytzinger_search_by<'a, T: 'a>(data: &'a [T], f: impl Fn(&'a T) -> Ordering) -> Option<usize> {
    let mut i = 0;
    loop {
        let v = data.get(i)?;
        let order = f(v);
        if order == Ordering::Equal {
            return Some(i);
        }

        // Leverage the fact Ordering is repr(i8) with values -1/0/1.
        // For Less (-1): as usize wraps to usize::MAX, (usize::MAX >> 1) & 1 = 1, so i = 2*i+2 (right child).
        // For Greater (1): as usize is 1, (1 >> 1) & 1 = 0, so i = 2*i+1 (left child).
        let o = order as usize;
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "order is Less (-1 -> usize::MAX) or Greater (1); shifting by 1 or 2 yields the same bit (1 or 0)")]
        let shifted = o >> 1;
        let o = shifted & 1;
        // #[gamma::skip(literal.int_to_zero, tag = "timeout", reason = "Changing 2 * i to 0 * i keeps i in {1, 2}, causing an infinite loop")]
        let doubled = 2 * i;
        let left_child = doubled + 1;
        // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "Removing the index update leaves i stuck at 0, causing an infinite loop")]
        // #[gamma::skip(arith.add_to_sub, tag = "timeout", reason = "Changing + o to - o yields i = 0 when i == 0 and o == 1, causing an infinite loop")]
        i = left_child + o;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "test values are tiny")]
    fn make_eytzinger(n: usize) -> Vec<i32> {
        let mut data: Vec<i32> = (0..n as i32).collect();
        eytzinger_layout(&mut data);
        data
    }

    fn cmp_fn(key: i32) -> impl Fn(&i32) -> Ordering {
        move |entry| entry.cmp(&key)
    }

    #[test]
    #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "test values are tiny")]
    fn branching_search_hits() {
        for n in 1..=128 {
            let data = make_eytzinger(n);
            for key in 0..n as i32 {
                let branching = eytzinger_search_by(&data, cmp_fn(key));

                assert!(branching.is_some(), "branching miss for key={key}, n={n}");
                assert_eq!(data[branching.unwrap()], key);
            }
        }
    }

    #[test]
    #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "test values are tiny")]
    fn branching_search_misses() {
        for n in 0..=64 {
            let data = make_eytzinger(n);
            for &key in &[-1, n as i32, n as i32 + 100] {
                let branching = eytzinger_search_by(&data, cmp_fn(key));

                assert!(branching.is_none(), "branching false hit for key={key}, n={n}");
            }
        }
    }

    #[test]
    fn empty_slice() {
        let data: Vec<i32> = vec![];
        assert!(eytzinger_search_by(&data, cmp_fn(0)).is_none());
    }

    #[test]
    fn single_element() {
        let data = make_eytzinger(1);
        assert!(eytzinger_search_by(&data, cmp_fn(0)).is_some());
        assert!(eytzinger_search_by(&data, cmp_fn(1)).is_none());
    }

    #[test]
    #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "test values are tiny")]
    fn layout_matches_expected() {
        // For a sorted input [0,1,2,3,4,5,6], the Eytzinger layout should be [3,1,5,0,2,4,6]
        let data = make_eytzinger(7);
        assert_eq!(data, vec![3, 1, 5, 0, 2, 4, 6]);

        let data = make_eytzinger(3);
        assert_eq!(data, vec![1, 0, 2]);

        let data = make_eytzinger(5);
        assert_eq!(data, vec![3, 1, 4, 0, 2]);

        // Verify the layout is a valid Eytzinger tree for all sizes up to 128:
        // every element from the sorted input must appear exactly once
        for n in 1..=128 {
            let mut sorted = make_eytzinger(n);
            sorted.sort_unstable();
            let expected: Vec<i32> = (0..n as i32).collect();
            assert_eq!(sorted, expected, "layout is not a permutation for n={n}");
        }
    }
}
