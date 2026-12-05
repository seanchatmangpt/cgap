//! Release-mode length guards on the multi-chunk entry points: a wrong-length
//! input must take the scalar fallback (no OOB read, no panic) and the exact
//! 4096/8192/4x<=1024 control must match the scalar reference.

use cgap_blake3::hash_chunk;
use cgap_blake3::multi_chunk::{
    compress_chunks_4way, compress_chunks_4way_x2, hash_blocks_4way_independent,
};

fn pattern(n: usize) -> Vec<u8> {
    (0..n)
        .map(|i| (i.wrapping_mul(31) ^ (i >> 3)) as u8)
        .collect()
}

fn scalar_4way(data: &[u8], base: u64) -> [[u32; 16]; 4] {
    let mut out = [[0u32; 16]; 4];
    for l in 0..4 {
        out[l] = hash_chunk(&data[l * 1024..(l + 1) * 1024], base + l as u64, false);
    }
    out
}

#[test]
fn compress_4way_control_4096_matches_scalar() {
    let data = pattern(4096);
    assert_eq!(compress_chunks_4way(&data, 7), scalar_4way(&data, 7));
}

#[test]
fn compress_4way_short_slices_fall_back_without_oob() {
    let data = pattern(4096);
    for len in [0usize, 1, 63, 1023, 1024, 3072, 3073, 4095] {
        let got = compress_chunks_4way(&data[..len], 3);
        // Fallback contract: each lane hashes its clamped in-bounds window.
        for (l, lane_hash) in got.iter().enumerate() {
            let s = (l * 1024).min(len);
            let e = ((l + 1) * 1024).min(len);
            assert_eq!(
                *lane_hash,
                hash_chunk(&data[s..e], 3 + l as u64, false),
                "len {len} lane {l}"
            );
        }
    }
}

#[test]
fn compress_4way_oversize_does_not_panic() {
    let data = pattern(5000);
    let got = compress_chunks_4way(&data, 0);
    assert_eq!(got, scalar_4way(&data[..4096], 0));
}

#[test]
fn compress_4way_x2_control_and_short() {
    let data = pattern(8192);
    let got = compress_chunks_4way_x2(&data, 5);
    assert_eq!(got[0], scalar_4way(&data[..4096], 5));
    assert_eq!(got[1], scalar_4way(&data[4096..], 9));

    let short = compress_chunks_4way_x2(&data[..5000], 5);
    assert_eq!(short[0], scalar_4way(&data[..4096], 5));
    assert_eq!(short[1], compress_chunks_4way(&data[4096..5000], 9));

    let _ = compress_chunks_4way_x2(&data[..10], 0);
}

fn digest(p: &[u8]) -> [u8; 32] {
    let w = hash_chunk(p, 0, true);
    let mut d = [0u8; 32];
    for i in 0..8 {
        d[i * 4..(i + 1) * 4].copy_from_slice(&w[i].to_le_bytes());
    }
    d
}

#[test]
fn independent_control_matches_scalar() {
    let data = pattern(1024);
    let ps: [&[u8]; 4] = [&data[..0], &data[..1], &data[..65], &data[..1024]];
    let got = hash_blocks_4way_independent(&ps);
    for l in 0..4 {
        assert_eq!(got[l], digest(ps[l]), "lane {l}");
    }
}

#[test]
fn independent_wrong_count_or_oversize_falls_back() {
    let data = pattern(2000);
    // Fewer than 4 payloads: missing lanes hash as empty.
    let two: [&[u8]; 2] = [&data[..10], &data[..20]];
    let got = hash_blocks_4way_independent(&two);
    assert_eq!(got[0], digest(&data[..10]));
    assert_eq!(got[1], digest(&data[..20]));
    assert_eq!(got[2], digest(&[]));
    assert_eq!(got[3], digest(&[]));

    // Oversize payload is truncated to 1024; extra payloads ignored.
    let five: [&[u8]; 5] = [
        &data[..2000],
        &data[..1],
        &data[..2],
        &data[..3],
        &data[..4],
    ];
    let got = hash_blocks_4way_independent(&five);
    assert_eq!(got[0], digest(&data[..1024]));
    assert_eq!(got[3], digest(&data[..3]));

    let none: [&[u8]; 0] = [];
    let _ = hash_blocks_4way_independent(&none);
}
