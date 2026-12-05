//! V2611-4003: `verify_intervals_disjoint_and_nested` scales as O(m log m)
//! and keeps its accept/refuse semantics.

use cgap_bn3::arena::{verify_intervals_disjoint_and_nested, BN3FormulaHeader};
use cgap_bn3::sigil::BN3Error;

fn h(start: u32, end: u32) -> BN3FormulaHeader {
    BN3FormulaHeader {
        start,
        end,
        term_words: end.wrapping_sub(start),
        _pad: 0,
    }
}

#[test]
fn large_valid_image_is_accepted() {
    const N: u32 = 199_999;
    // One root spanning everything plus N unit leaves: 200_000 intervals.
    let mut headers = vec![h(0, N)];
    headers.extend((0..N).map(|i| h(i, i + 1)));
    assert_eq!(headers.len(), 200_000);
    assert_eq!(verify_intervals_disjoint_and_nested(&headers, N), Ok(()));
    // Order independence: reversed table is the same laminar family.
    headers.reverse();
    assert_eq!(verify_intervals_disjoint_and_nested(&headers, N), Ok(()));
}

#[test]
fn large_image_with_one_partial_overlap_refuses() {
    const N: u32 = 199_999;
    let mut headers: Vec<_> = (0..N).map(|i| h(i, i + 1)).collect();
    // Two interior blocks that straddle: [100,102) and [101,103).
    headers.push(h(100, 102));
    headers.push(h(101, 103));
    assert_eq!(
        verify_intervals_disjoint_and_nested(&headers, N),
        Err(BN3Error::IntervalOverlap)
    );
}

#[test]
fn small_overlap_and_nesting_cases() {
    // Partial overlap refuses, in either table order.
    assert_eq!(
        verify_intervals_disjoint_and_nested(&[h(0, 5), h(3, 8)], 10),
        Err(BN3Error::IntervalOverlap)
    );
    assert_eq!(
        verify_intervals_disjoint_and_nested(&[h(3, 8), h(0, 5)], 10),
        Err(BN3Error::IntervalOverlap)
    );
    // Overlap hidden behind a valid enclosing interval still refuses.
    assert_eq!(
        verify_intervals_disjoint_and_nested(&[h(0, 10), h(1, 5), h(3, 8)], 10),
        Err(BN3Error::IntervalOverlap)
    );
    // Nested, adjacent, equal, and empty intervals are accepted.
    assert_eq!(
        verify_intervals_disjoint_and_nested(
            &[h(0, 10), h(0, 4), h(4, 10), h(4, 4), h(4, 10), h(10, 10)],
            10
        ),
        Ok(())
    );
    // Malformed headers still refuse: end past slab, bad witness, start > end.
    assert_eq!(
        verify_intervals_disjoint_and_nested(&[h(0, 11)], 10),
        Err(BN3Error::IntervalOverlap)
    );
    let mut bad = h(0, 4);
    bad.term_words = 3;
    assert_eq!(
        verify_intervals_disjoint_and_nested(&[bad], 10),
        Err(BN3Error::IntervalOverlap)
    );
    assert_eq!(
        verify_intervals_disjoint_and_nested(&[h(5, 2)], 10),
        Err(BN3Error::IntervalOverlap)
    );
}
