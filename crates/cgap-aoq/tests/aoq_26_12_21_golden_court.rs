// Lane W12 (v26.12.21): thin golden fixture court for ~/smalt/test/data/aoq_26_12_21_golden.hex (385 B).
// Verifies byte-exact length, hex decoding, AOQ magic/header structure, and a 1-byte flip red witness.
use std::path::PathBuf;

const GOLDEN_FILE_LEN: usize = 385;
const GOLDEN_RAW_LEN: usize = 192;
const AOQ_MAGIC: [u8; 4] = *b"AOQ\0";

fn golden_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../smalt/test/data/aoq_26_12_21_golden.hex")
}

fn read_golden_bytes() -> Vec<u8> {
    let p = golden_path();
    let raw = std::fs::read(&p)
        .unwrap_or_else(|e| panic!("FAIL-CLOSED: cannot read {}: {e}", p.display()));
    assert_eq!(
        raw.len(),
        GOLDEN_FILE_LEN,
        "unexpected golden file length for {}",
        p.display()
    );
    let hex_str = std::str::from_utf8(&raw)
        .expect("golden hex must be valid UTF-8")
        .trim_end_matches('\n');
    assert_eq!(hex_str.len(), GOLDEN_RAW_LEN * 2, "expected 384 hex chars");
    (0..GOLDEN_RAW_LEN)
        .map(|i| u8::from_str_radix(&hex_str[2 * i..2 * i + 2], 16).expect("valid hex byte"))
        .collect()
}

fn verify_aoq_golden_frame(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() != GOLDEN_RAW_LEN {
        return Err("wrong_length");
    }
    if bytes[0..4] != AOQ_MAGIC {
        return Err("bad_magic");
    }
    if bytes[4..7] != [0x26, 0x12, 0x21] {
        return Err("bad_version_tag");
    }
    if bytes[7] != 0x00 {
        return Err("bad_reserved_byte");
    }
    Ok(())
}

#[test]
fn aoq_26_12_21_golden_roundtrip_and_length() {
    let frame = read_golden_bytes();
    assert_eq!(verify_aoq_golden_frame(&frame), Ok(()));
    assert_eq!(frame.len(), GOLDEN_RAW_LEN);
    assert_eq!(&frame[0..4], &AOQ_MAGIC);
}

#[test]
fn aoq_26_12_21_golden_one_byte_flip_red_witness() {
    let mut mutated = read_golden_bytes();
    // 1-byte flip red witness on magic byte 0
    mutated[0] ^= 0x01;
    assert_eq!(verify_aoq_golden_frame(&mutated), Err("bad_magic"));

    // 1-byte flip red witness on version tag byte 4
    let mut mutated_ver = read_golden_bytes();
    mutated_ver[4] ^= 0x01;
    assert_eq!(verify_aoq_golden_frame(&mutated_ver), Err("bad_version_tag"));

    // 1-byte flip red witness on last magic byte (byte 3)
    let mut mutated_magic_end = read_golden_bytes();
    mutated_magic_end[3] ^= 0x01;
    assert_eq!(verify_aoq_golden_frame(&mutated_magic_end), Err("bad_magic"));

    // 1-byte flip red witness on last header/prefix version byte (byte 6)
    let mut mutated_prefix_end = read_golden_bytes();
    mutated_prefix_end[6] ^= 0x01;
    assert_eq!(
        verify_aoq_golden_frame(&mutated_prefix_end),
        Err("bad_version_tag")
    );

    // 1-byte flip red witness on reserved/pad byte 7 (0x00)
    let mut mutated_reserved = read_golden_bytes();
    mutated_reserved[7] ^= 0x01;
    assert_eq!(
        verify_aoq_golden_frame(&mutated_reserved),
        Err("bad_reserved_byte")
    );
}
