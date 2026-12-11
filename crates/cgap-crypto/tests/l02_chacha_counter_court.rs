//! L02-cgap courts: ChaCha20 block-counter overflow is a typed refusal, and
//! the RFC 8439 vectors still hold on the zeroizing block path.
//!
//! Law (RFC 8439 section 2.3): the block counter is a 32-bit word; wrapping
//! it re-emits keystream under one key/nonce (two-time pad). The pre-L02
//! `chacha20_xor_stream` used `wrapping_add` and silently did exactly that.
//!
//! Red Witnesses (each fails on the unchanged code):
//! - `chacha20_xor_stream` returned `()`, so every `Result` assertion here
//!   fails to compile/run on the old kernel;
//! - the planted-fault control below computes what the OLD wrap semantics
//!   produced (block 2 of a counter-MAX stream equals block counter 0) and
//!   proves that value differs from the refusal outcome: the buffer must be
//!   untouched, not carry wrapped keystream.

use cgap_crypto::chacha::{chacha20_block, chacha20_xor_stream, CounterOverflow};

fn hex(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

const KEY: [u8; 32] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
    0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d,
    0x1e, 0x1f,
];

#[test]
fn counter_max_single_block_is_lawful() {
    let nonce = [0x22u8; 12];
    let mut buf = [0u8; 64];
    chacha20_xor_stream(&KEY, &nonce, u32::MAX, &mut buf).expect("one block at MAX is lawful");
    assert_eq!(buf, chacha20_block(&KEY, u32::MAX, &nonce));
}

#[test]
fn counter_overflow_is_refused_and_buffer_untouched() {
    let nonce = [0x22u8; 12];
    // 65 bytes at counter MAX needs blocks MAX and MAX+1: overflow.
    let mut buf = [0xC3u8; 65];
    let r = chacha20_xor_stream(&KEY, &nonce, u32::MAX, &mut buf);
    assert_eq!(r, Err(CounterOverflow));
    assert!(buf.iter().all(|&b| b == 0xC3), "refusal must not write");

    // Two full blocks starting at MAX: second block would wrap to counter 0.
    let mut two = [0u8; 128];
    assert_eq!(
        chacha20_xor_stream(&KEY, &nonce, u32::MAX, &mut two),
        Err(CounterOverflow)
    );
    assert!(two.iter().all(|&b| b == 0), "refusal must not write");

    // Planted-fault control: the retired wrap semantics would have placed
    // block(counter 0) in the second block. That keystream is real and
    // non-zero, so an all-zero buffer proves it was NOT emitted.
    let wrapped = chacha20_block(&KEY, 0, &nonce);
    assert!(wrapped.iter().any(|&b| b != 0));
    assert_ne!(&two[64..], &wrapped[..]);

    // Boundary: the last lawful 2-block stream starts one below MAX.
    let mut ok = [0u8; 128];
    chacha20_xor_stream(&KEY, &nonce, u32::MAX - 1, &mut ok).expect("MAX-1 + 2 blocks fits");
    assert_eq!(&ok[..64], &chacha20_block(&KEY, u32::MAX - 1, &nonce)[..]);
    assert_eq!(&ok[64..], &chacha20_block(&KEY, u32::MAX, &nonce)[..]);
}

#[test]
fn empty_buffer_never_overflows() {
    let nonce = [0u8; 12];
    let mut empty: [u8; 0] = [];
    assert_eq!(chacha20_xor_stream(&KEY, &nonce, u32::MAX, &mut empty), Ok(()));
}

/// RFC 8439 section 2.3.2 block function vector (regression over the
/// zeroizing block path).
#[test]
fn rfc8439_2_3_2_block_vector() {
    let nonce: [u8; 12] = hex("000000090000004a00000000").try_into().unwrap();
    let want = hex(
        "10f1e7e4d13b5915500fdd1fa32071c4 c7d1f4c733c068030422aa9ac3d46c4e \
         d2826446079faa0914c2d705d98b02a2 b5129cd1de164eb9cbd083e8a2503c4e",
    );
    assert_eq!(chacha20_block(&KEY, 1, &nonce).as_slice(), &want[..]);
}

/// RFC 8439 section 2.4.2 sunscreen encryption vector, counter 1.
#[test]
fn rfc8439_2_4_2_sunscreen_vector() {
    let nonce: [u8; 12] = hex("000000000000004a00000000").try_into().unwrap();
    let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you \
                      only one tip for the future, sunscreen would be it.";
    let mut buf = plaintext.to_vec();
    chacha20_xor_stream(&KEY, &nonce, 1, &mut buf).unwrap();
    let want = hex(
        "6e2e359a2568f98041ba0728dd0d6981 e97e7aec1d4360c20a27afccfd9fae0b \
         f91b65c5524733ab8f593dabcd62b357 1639d624e65152ab8f530c359f0861d8 \
         07ca0dbf500d6a6156a38e088a22b65e 52bc514d16ccf806818ce91ab7793736 \
         5af90bbf74a35be6b40b8eedf2785e42 874d",
    );
    assert_eq!(buf, want);
    // Flip control: one wrong key byte must change the ciphertext.
    let mut bad_key = KEY;
    bad_key[0] ^= 1;
    let mut buf2 = plaintext.to_vec();
    chacha20_xor_stream(&bad_key, &nonce, 1, &mut buf2).unwrap();
    assert_ne!(buf2, want);
}
