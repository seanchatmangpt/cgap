//! W181 court: `count_orphans` hostile-input validation and `Journal::write`
//! directory/file conflict refusal. Real collaborators, final-state asserts.

use cgap_git::ref_store::{Journal, RefusalKind};
use cgap_git::retract::{count_orphans, try_count_orphans, RetractError};

// Fact 0 root (alive), fact 1 derived from 0 (alive), fact 2 derived with
// no parent edge (orphan).
type OrphanCorpus = ([u64; 1], [u64; 1], [u32; 3], Vec<(u32, u32)>);

fn corpus() -> OrphanCorpus {
    ([0b111], [0b110], [0, 0, 0], vec![(0, 1)])
}

#[test]
fn control_valid_inputs_count_orphans() {
    let (keep, deps, alt, edges) = corpus();
    assert_eq!(try_count_orphans(&keep, &deps, &alt, &edges, 3), Ok((1, 2)));
    assert_eq!(count_orphans(&keep, &deps, &alt, &edges, 3), (1, 2));
    assert_eq!(
        try_count_orphans(&keep, &deps, &alt, &[(0, 1), (0, 2)], 3),
        Ok((0, u32::MAX))
    );
}

#[test]
fn short_leases_refused_typed() {
    let (keep, deps, alt, edges) = corpus();
    assert!(matches!(
        try_count_orphans(&[], &deps, &alt, &edges, 3),
        Err(RetractError::LengthMismatch { what: "keep", .. })
    ));
    assert!(matches!(
        try_count_orphans(&keep, &[], &alt, &edges, 3),
        Err(RetractError::LengthMismatch {
            what: "derived_deps",
            ..
        })
    ));
    assert!(matches!(
        try_count_orphans(&keep, &deps, &alt[..1], &edges, 3),
        Err(RetractError::LengthMismatch {
            what: "alt_support",
            ..
        })
    ));
}

#[test]
fn forged_facts_and_edges_refused_typed() {
    let (keep, deps, alt, _) = corpus();
    assert!(matches!(
        try_count_orphans(&keep, &deps, &alt, &[(0, 99)], 3),
        Err(RetractError::IndexOutOfRange {
            index: 99,
            bound: 3
        })
    ));
    assert!(matches!(
        try_count_orphans(&keep, &deps, &alt, &[(u32::MAX, 1)], 3),
        Err(RetractError::IndexOutOfRange { .. })
    ));
    assert_eq!(
        try_count_orphans(&keep, &deps, &alt, &[], usize::MAX),
        Err(RetractError::Overflow)
    );
    // Legacy form fails closed: never the clean (0, MAX) law, never a panic.
    assert_eq!(
        count_orphans(&keep, &deps, &alt, &[(0, 99)], 3),
        (u32::MAX, 0)
    );
    assert_eq!(count_orphans(&[], &deps, &alt, &[], 3), (u32::MAX, 0));
}

#[test]
fn control_journal_accepts_disjoint_and_repeated_names() {
    let mut j = Journal::new();
    j.write(1, b"refs/heads/a", [1u8; 20], 0).unwrap();
    j.write(2, b"refs/heads/ab", [2u8; 20], 0).unwrap(); // prefix without '/' is no conflict
    j.write(3, b"refs/heads/a", [3u8; 20], 1).unwrap(); // same name = update, no conflict
    j.write(4, b"refs/agents/a/b", [4u8; 20], 0).unwrap();
}

#[test]
fn journal_df_conflicts_refused() {
    let mut j = Journal::new();
    j.write(1, b"refs/heads/a", [1u8; 20], 0).unwrap();
    let e = j.write(2, b"refs/heads/a/b", [2u8; 20], 0).unwrap_err();
    assert_eq!(e.kind, RefusalKind::NameConflict);

    let mut j = Journal::new();
    j.write(1, b"refs/heads/x/y", [1u8; 20], 0).unwrap();
    let e = j.write(2, b"refs/heads/x", [2u8; 20], 0).unwrap_err();
    assert_eq!(e.kind, RefusalKind::NameConflict);

    // Refused write left no record: the non-conflicting name still lands.
    j.write(3, b"refs/heads/z", [3u8; 20], 0).unwrap();
}
