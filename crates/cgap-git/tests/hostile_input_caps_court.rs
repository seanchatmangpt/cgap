//! Court W123: hostile-input caps in pack varint header and `.cgap-dag`
//! depth reduction. Every case must be a typed `Err`, never a panic.

use cgap_git::dag::{
    decode_dag_file, DagError, DAG_ENTRY_SIZE, DAG_FORMAT_VERSION, DAG_HEADER_SIZE, DAG_MAGIC,
};
use cgap_git::pack_write::{parse_pack_v2, sha1};
use cgap_git::GitError;

/// Build a one-entry pack whose single object header is `header` followed by
/// `pad` zero bytes, sealed with a valid SHA-1 trailer.
fn forge_pack(header: &[u8], pad: usize) -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(b"PACK");
    p.extend_from_slice(&2u32.to_be_bytes());
    p.extend_from_slice(&1u32.to_be_bytes());
    p.extend_from_slice(header);
    p.extend(core::iter::repeat(0u8).take(pad));
    let t = sha1(&p);
    p.extend_from_slice(&t);
    p
}

#[test]
fn eleven_byte_size_varint_is_bad_varint() {
    // blob (type 3), continuation on every byte but the 11th.
    let mut h = vec![0xB0u8];
    h.extend(core::iter::repeat(0x80u8).take(9));
    h.push(0x00);
    assert_eq!(h.len(), 11);
    let pack = forge_pack(&h, 8);
    assert_eq!(parse_pack_v2(&pack).unwrap_err(), GitError::BadVarint);
}

/// Blob header: first byte continues, 8 continuation bytes (shifts 4..=53),
/// then the byte read at shift 60.
fn shift60_header(last: u8) -> Vec<u8> {
    let mut h = vec![0xB0u8];
    h.extend(core::iter::repeat(0x80u8).take(8));
    h.push(last);
    h
}

#[test]
fn shift_60_high_bits_refused_control_passes_varint() {
    // 0x7F at shift 60 would drop bits above 63: refused.
    let pack = forge_pack(&shift60_header(0x7F), 8);
    assert_eq!(parse_pack_v2(&pack).unwrap_err(), GitError::BadVarint);
    // 0x10 is the smallest overflowing payload.
    let pack = forge_pack(&shift60_header(0x10), 8);
    assert_eq!(parse_pack_v2(&pack).unwrap_err(), GitError::BadVarint);
    // Control: 0x0F fits in 4 bits, passes the varint, then hits the size cap.
    let pack = forge_pack(&shift60_header(0x0F), 8);
    assert_eq!(parse_pack_v2(&pack).unwrap_err(), GitError::SizeOverflow);
}

#[test]
fn declared_size_above_one_gib_is_size_overflow() {
    let size: u64 = (1u64 << 30) + 1; // > DEFAULT_MAX_OUT, <= u32::MAX
    let mut h = vec![0x30u8 | (size & 0x0F) as u8];
    let mut rest = size >> 4;
    let mut first = true;
    while rest != 0 {
        if first {
            h[0] |= 0x80;
            first = false;
        } else {
            let last = h.len() - 1;
            h[last] |= 0x80;
        }
        h.push((rest & 0x7F) as u8);
        rest >>= 7;
    }
    let pack = forge_pack(&h, 8);
    assert_eq!(parse_pack_v2(&pack).unwrap_err(), GitError::SizeOverflow);
}

#[test]
fn dag_depth_u32_max_is_depth_overflow() {
    // 2 leaves + 1 internal node (2L-1 law), leaf depths u32::MAX.
    let mut f = Vec::new();
    f.extend_from_slice(&DAG_MAGIC);
    f.extend_from_slice(&DAG_FORMAT_VERSION.to_be_bytes());
    f.extend_from_slice(&[0u8; 32]); // root
    f.extend_from_slice(&[0u8; 20]); // parent oid
    f.extend_from_slice(&2u32.to_be_bytes());
    f.extend_from_slice(&3u32.to_be_bytes());
    assert_eq!(f.len(), DAG_HEADER_SIZE);
    for _ in 0..3 {
        f.extend_from_slice(&u32::MAX.to_be_bytes());
        f.extend_from_slice(&[7u8; 32]);
    }
    assert_eq!(f.len(), DAG_HEADER_SIZE + 3 * DAG_ENTRY_SIZE);
    let t = sha1(&f);
    f.extend_from_slice(&t);
    assert_eq!(decode_dag_file(&f).unwrap_err(), DagError::DepthOverflow);
}
