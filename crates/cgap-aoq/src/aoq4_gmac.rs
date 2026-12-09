// AOQ4 KD-07 close (lane L-KD7C): AES-256-GMAC header authentication, mirror of
// fmam-aoq4 src/gmac.rs:1-42 over the SAME pinned aes-gcm crate (0.11.1,
// default-features off, aes+alloc+zeroize — fmam Cargo.toml:37). The goldens pin
// the tag bytes (python stdlib + `openssl mac ... GMAC` oracle).
// Wire law: R4 header_gmac_tag = AES-256-GMAC (GCM, empty plaintext, 96-bit IV,
// 128-bit tag).
use crate::aoq4_refusal::{Aoq4Refusal, Aoq4Result};
use aes_gcm::aead::{AeadInOut, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce, Tag};

/// Compute the 16-byte GMAC tag over `aad` (no plaintext) (fmam gmac.rs:8-16).
pub fn gmac_tag(key: &[u8; 32], iv: &[u8; 12], aad: &[u8]) -> [u8; 16] {
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(*key));
    let mut empty: [u8; 0] = [];
    // Err only on AAD length overflow (> 2^36 bytes); an all-zero tag then fails every verify.
    match cipher.encrypt_inout_detached(&Nonce::from(*iv), aad, (&mut empty[..]).into()) {
        Ok(t) => t.into(),
        Err(_) => [0u8; 16],
    }
}

/// Constant-time verify. Primitive: aes-gcm `decrypt_inout_detached` over an empty
/// buffer, whose tag comparison is the RustCrypto constant-time compare (subtle
/// `ct_eq`), so no early-exit byte compare exists in this crate. Mismatch -> E583
/// (fmam gmac.rs:18-32).
pub fn gmac_verify(key: &[u8; 32], iv: &[u8; 12], aad: &[u8], tag: &[u8; 16]) -> Aoq4Result<()> {
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(*key));
    let mut empty: [u8; 0] = [];
    cipher
        .decrypt_inout_detached(
            &Nonce::from(*iv),
            aad,
            (&mut empty[..]).into(),
            &Tag::from(*tag),
        )
        .map_err(|_| Aoq4Refusal::AuthFail)
}

/// Per-frame IV: XOR `sequence_no` (little-endian, matching header endianness)
/// into iv[4..12] (fmam gmac.rs:34-41; manifest `frame_iv_xor_span=[4,12]`).
pub fn frame_iv(base_iv: &[u8; 12], sequence_no: u64) -> [u8; 12] {
    let mut iv = *base_iv;
    for (b, s) in iv[4..12].iter_mut().zip(sequence_no.to_le_bytes()) {
        *b ^= s;
    }
    iv
}
