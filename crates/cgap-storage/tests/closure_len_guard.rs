//! Length/pair-cap guards for closure (lane W222). Real kernel, no doubles.

use cgap_storage::closure::{
    naive_closure, semi_naive_closure, semi_naive_closure_checked, ClosureError,
};

#[test]
fn mismatched_lengths_refused_typed() {
    let r = semi_naive_closure_checked(&[1, 2, 3], &[2, 3], usize::MAX);
    assert_eq!(r, Err(ClosureError::LenMismatch));
}

#[test]
fn mismatched_lengths_total_wrapper_returns_empty() {
    let (x, z, rounds) = semi_naive_closure(&[1, 2, 3], &[2]);
    assert!(x.is_empty() && z.is_empty());
    assert_eq!(rounds, 0);
    assert!(naive_closure(&[1, 2], &[2]).is_empty());
}

#[test]
fn pair_cap_refuses_chain_expansion() {
    // chain 0->1->...->20: base 20 edges, closure 210 pairs.
    let ex: Vec<u32> = (0..20).collect();
    let ez: Vec<u32> = (1..21).collect();
    assert_eq!(
        semi_naive_closure_checked(&ex, &ez, 50),
        Err(ClosureError::PairLimit)
    );
    let (x, _, _) = semi_naive_closure_checked(&ex, &ez, 210).expect("cap == closure size");
    assert_eq!(x.len(), 210);
}

#[test]
fn well_formed_input_matches_oracle() {
    let ex = [1u32, 2, 3];
    let ez = [2u32, 3, 4];
    let (x, z, _) = semi_naive_closure(&ex, &ez);
    assert_eq!(x.len(), naive_closure(&ex, &ez).len());
    assert_eq!(x.len(), z.len());
}
