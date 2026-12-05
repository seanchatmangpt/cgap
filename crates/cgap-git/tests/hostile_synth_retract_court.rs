//! W167 hostile-input court: tree_synth path width, retract CSR/length
//! validation, ref_store name syntax + D/F conflicts. Real collaborators,
//! final-state assertions, no mocks. Every hostile input must yield a typed
//! error (or a refusal), never a panic.

use cgap_git::ref_store::{RefStore, RefusalKind, SealRegister};
use cgap_git::retract::{
    build_csr, revert_cascade, try_cascade_oracle_rounds, try_compact_lanes, try_keep_mask_swar,
    try_project_delta_roots, validate_csr, RetractError,
};
use cgap_git::tree_synth::{
    frame_len, synthesize, try_encode_path, Coord, Namespace, TreeSynthError, PATH_BUF,
};

fn fake_hash(b: &[u8]) -> [u8; 32] {
    let mut d = [0u8; 32];
    for (i, x) in b.iter().enumerate() {
        d[i % 32] ^= x.wrapping_add(i as u8);
    }
    d
}

// ---- tree_synth -----------------------------------------------------

#[test]
fn forged_max_coordinates_do_not_panic_and_fit() {
    let c = Coord::new(u64::MAX, u64::MAX, u64::MAX);
    let mut buf = [0u8; PATH_BUF];
    let n = try_encode_path(Namespace::Receipts, c, &mut buf).unwrap();
    // "/receipts/" + 3 * 20 digits + 2 dashes
    assert_eq!(n, 10 + 60 + 2);
    assert!(n > 64, "the old 64-byte buffer could not hold this path");
    let mut coords = [(Namespace::Receipts, c), (Namespace::Facts, c)];
    let need = frame_len(&coords).unwrap();
    let mut out = vec![0u8; need];
    assert_eq!(synthesize(&mut coords, &mut out, fake_hash), Ok(need));
}

#[test]
fn synthesize_short_buffer_is_typed_overflow() {
    let mut coords = [(Namespace::Facts, Coord::new(u64::MAX, u64::MAX, u64::MAX))];
    let mut out = [0u8; 10];
    assert!(matches!(
        synthesize(&mut coords, &mut out, fake_hash),
        Err(TreeSynthError::BufferOverflow { .. })
    ));
}

#[test]
fn control_small_coordinates_roundtrip() {
    let mut coords = [(Namespace::Facts, Coord::new(1, 2, 3))];
    let need = frame_len(&coords).unwrap();
    let mut out = vec![0u8; need];
    assert_eq!(synthesize(&mut coords, &mut out, fake_hash), Ok(need));
    assert!(out.windows(12).any(|w| w == b"/facts/1-2-3"));
}

// ---- retract --------------------------------------------------------

#[test]
fn mismatched_lengths_are_typed() {
    let mut keep = [0u64; 2];
    assert!(matches!(
        try_keep_mask_swar(&[0, 0], &[0], &[0u32; 128], 128, &mut keep),
        Err(RetractError::LengthMismatch {
            what: "del_mask",
            ..
        })
    ));
    let mut short_keep = [0u64; 1];
    assert!(matches!(
        try_keep_mask_swar(&[0, 0], &[0, 0], &[0u32; 128], 128, &mut short_keep),
        Err(RetractError::LengthMismatch { what: "keep", .. })
    ));
    // facts beyond the mask capacity
    assert!(matches!(
        try_keep_mask_swar(&[0, 0], &[0, 0], &[0u32; 128], 129, &mut keep),
        Err(RetractError::IndexOutOfRange { .. })
    ));
}

#[test]
fn alt_support_shorter_than_words_does_not_panic() {
    // lo > alt_support.len() for word 1: the old `alt_support[lo..hi]` panicked.
    let mut keep = [0u64; 2];
    try_keep_mask_swar(&[0, 0], &[0, 0], &[1u32; 3], 3, &mut keep).unwrap();
    assert_eq!(keep[0], 0b111);
    assert_eq!(keep[1], 0);
}

#[test]
fn build_csr_short_fill_is_typed() {
    let mut counts = [0u32; 4];
    let mut fill = [0u32; 1];
    let mut adj = [0u32; 2];
    assert!(matches!(
        build_csr(&[(0, 1)], 3, &mut counts, &mut fill, &mut adj),
        Err(RetractError::LengthMismatch { what: "fill", .. })
    ));
}

#[test]
fn forged_csr_is_refused_up_front() {
    // non-monotone counts
    assert_eq!(
        validate_csr(&[0, 2, 1, 2], &[1, 2], 3),
        Err(RetractError::CsrInvalid { at: 2 })
    );
    // tail beyond adj
    assert!(matches!(
        validate_csr(&[0, 1, 5, 5], &[1, 2], 3),
        Err(RetractError::CsrInvalid { .. })
    ));
    // adj entry out of range
    assert!(matches!(
        validate_csr(&[0, 1, 1, 1], &[99], 3),
        Err(RetractError::IndexOutOfRange {
            index: 99,
            bound: 3
        })
    ));
}

#[test]
fn revert_cascade_with_forged_csr_is_typed_not_panic() {
    let facts = 3usize;
    let counts = [0u32, 1, 2, 2];
    let adj = [77u32, 2]; // 77 is out of range
    let mut purged = [0u64; 1];
    let mut keep = [0u64; 1];
    let mut wl = [0u32; 3];
    let mut out = [0u32; 65];
    let r = revert_cascade(
        &[0b110],
        &[0b001],
        &[0u32; 3],
        facts,
        &counts,
        &adj,
        &mut purged,
        &mut keep,
        &mut wl,
        0,
        &mut out,
    );
    assert!(matches!(
        r,
        Err(RetractError::IndexOutOfRange { index: 77, .. })
    ));
}

#[test]
fn control_revert_cascade_valid_input_survivors() {
    // chain 0 -> 1 -> 2, delete 0, no alt support: everything derived dies.
    let mut counts = [0u32; 4];
    let mut fill = [0u32; 3];
    let mut adj = [0u32; 2];
    build_csr(&[(0, 1), (1, 2)], 3, &mut counts, &mut fill, &mut adj).unwrap();
    let mut purged = [0u64; 1];
    let mut keep = [0u64; 1];
    let mut wl = [0u32; 3];
    let mut out = [0u32; 65];
    let n = revert_cascade(
        &[0b110],
        &[0b001],
        &[0u32; 3],
        3,
        &counts,
        &adj,
        &mut purged,
        &mut keep,
        &mut wl,
        0,
        &mut out,
    )
    .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn project_delta_roots_forged_coordinate_refused_all_or_nothing() {
    let mut mask = [0u64; 1];
    assert_eq!(
        try_project_delta_roots(&[1, 64], &mut mask),
        Err(RetractError::IndexOutOfRange {
            index: 64,
            bound: 64
        })
    );
    assert_eq!(mask, [0], "refusal must not partially mutate");
    try_project_delta_roots(&[1, 63], &mut mask).unwrap();
    assert_eq!(mask[0], (1 << 1) | (1 << 63));
}

#[test]
fn oracle_arena_and_edges_are_typed() {
    let big = vec![0u64; 4097];
    let mut out = vec![0u32; 4097 * 64 + 1];
    assert!(matches!(
        try_cascade_oracle_rounds(&big, &big, &[], 0, &[], &mut out),
        Err(RetractError::ArenaExceeded {
            words: 4097,
            max: 4096
        })
    ));
    let mut out = [0u32; 65];
    assert!(matches!(
        try_cascade_oracle_rounds(&[0], &[0], &[0u32; 2], 2, &[(0, 9)], &mut out),
        Err(RetractError::EdgeOutOfRange { .. })
    ));
    // control
    let n =
        try_cascade_oracle_rounds(&[0b10], &[0b01], &[0u32; 2], 2, &[(0, 1)], &mut out).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn compact_lanes_short_out_and_base_overflow_typed() {
    let mut out = [0u32; 4];
    assert!(try_compact_lanes(&[u64::MAX], 0, &mut out).is_err());
    assert!(try_compact_lanes(&[u64::MAX], u32::MAX, &mut out).is_err());
    let mut ok = [0u32; 65];
    assert_eq!(try_compact_lanes(&[0b1010], 0, &mut ok), Ok(2));
    assert_eq!(&ok[..2], &[1, 3]);
}

// ---- ref_store ------------------------------------------------------

#[test]
fn hostile_ref_names_rejected() {
    let hostile: &[&[u8]] = &[
        b"refs/heads/",
        b"refs/heads/a/",
        b"refs/heads/a//b",
        b"refs/heads/a/../b",
        b"refs/heads/..",
        b"refs/heads/a.lock",
        b"refs/heads/a.lock/b",
        b"refs/heads/a\0b",
        b"refs/heads/a\x07b",
        b"refs/heads/a b",
        b"refs/heads/a\\b",
        b"refs/heads/a@{1}",
        b"refs/heads/a~1",
        b"refs/agents/",
        b"refs/tags/x",
        b"",
    ];
    for name in hostile {
        assert!(!RefStore::namespace_ok(name), "accepted {:?}", name);
        let mut s = RefStore::new();
        let e = s.create(name, [0u8; 20]).unwrap_err();
        assert_eq!(e.kind, RefusalKind::BadNamespace, "{:?}", name);
        assert!(s.is_empty());
    }
}

#[test]
fn control_good_ref_names_accepted() {
    for name in [
        &b"refs/heads/main"[..],
        b"refs/agents/a1/work",
        b"refs/heads/feat-x_1.2",
    ] {
        assert!(RefStore::namespace_ok(name));
    }
    let mut s = RefStore::new();
    s.create(b"refs/heads/main", [1u8; 20]).unwrap();
    assert_eq!(s.len(), 1);
}

#[test]
fn directory_file_conflicts_refused_both_ways() {
    let mut s = RefStore::new();
    s.create(b"refs/heads/a", [1u8; 20]).unwrap();
    let e = s.create(b"refs/heads/a/b", [2u8; 20]).unwrap_err();
    assert_eq!(e.kind, RefusalKind::NameConflict);

    let mut s2 = RefStore::new();
    s2.create(b"refs/heads/x/y", [1u8; 20]).unwrap();
    let e = s2.create(b"refs/heads/x", [2u8; 20]).unwrap_err();
    assert_eq!(e.kind, RefusalKind::NameConflict);
    // siblings with a shared textual prefix are not conflicts
    s2.create(b"refs/heads/xy", [3u8; 20]).unwrap();
    assert_eq!(s2.len(), 2);
}

#[test]
fn seal_stamp_offset_overflow_is_typed() {
    let mut r = SealRegister::new();
    let e = r.stamp(usize::MAX, &[0u8; 8]).unwrap_err();
    assert_eq!(e.kind, RefusalKind::TableFull);
    assert_eq!(r.counter(), 0, "refused stamp must not spend authority");
    assert_eq!(r.stamp(120, &[7u8; 8]), Ok(1));
}
