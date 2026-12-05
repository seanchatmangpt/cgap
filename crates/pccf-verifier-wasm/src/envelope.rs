//! 736-byte PCCf hot-path envelope layout + structural verify.
//!
//! Wire SoT: `/Users/sac/cindy/docs/sjira/v26.11.19/receipts/L-pccf-736-envelope.md`
//! (`64 B header + 672 B Bulletproof = 736 B` exact).
//!
//! This module is **structural only** (length / field spans). Bulletproof
//! open and BLAKE3 MAC checks land behind later features; they must not pull
//! `graphlaw` or `frozen-duckdb`.

#![allow(dead_code)]

/// Exact hot-path frame length.
pub const PCCF_LEN: usize = 736;
/// Header span (bytes 0..64).
pub const PCCF_HEADER_LEN: usize = 64;
/// Bulletproof body span (bytes 64..736).
pub const PCCF_BULLETPROOF_LEN: usize = 672;

const _: () = assert!(PCCF_HEADER_LEN + PCCF_BULLETPROOF_LEN == PCCF_LEN);

/// Offsets (little-endian) pinned by L-pccf-736-envelope.
pub const OFF_MARKING: usize = 0;
pub const OFF_AID: usize = 8;
pub const OFF_EPOCH_DIGEST: usize = 24;
pub const OFF_EPOCH_GAMMA: usize = 56;
pub const OFF_BULLETPROOF: usize = 64;

/// Magic header tag placed in `epoch_gamma` (bytes 56..64).
pub const PCCF_MAGIC: [u8; 8] = *b"PCCF0001";
/// Domain separator for the BLAKE3 envelope digest.
pub const PCCF_DIGEST_DOMAIN: &[u8] = b"pccf-envelope-v1";

/// Typed structural + cryptographic refusal. Append-only; codes stay stable across the wasm ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PccfVerifyRefusal {
    /// Frame length ≠ 736.
    BadLength { got: usize },
    /// Header magic bytes (56..64) ≠ `PCCF0001`.
    BadMagic,
    /// BLAKE3 digest in `epoch_anchor_digest` (24..56) does not match payload.
    BadDigest,
}

/// Compute the canonical 32-byte BLAKE3 digest over a 736-byte PCCf envelope
/// (covering `0..24` and `56..736` with domain separator `pccf-envelope-v1`).
pub fn compute_envelope_digest(bytes: &[u8; PCCF_LEN]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(PCCF_DIGEST_DOMAIN);
    hasher.update(&bytes[0..OFF_EPOCH_DIGEST]);
    hasher.update(&bytes[OFF_EPOCH_GAMMA..PCCF_LEN]);
    *hasher.finalize().as_bytes()
}

/// Seal a 736-byte PCCf envelope in place: writes `PCCF_MAGIC` to `56..64`
/// and the BLAKE3 digest to `24..56`.
pub fn seal_envelope(bytes: &mut [u8; PCCF_LEN]) {
    bytes[OFF_EPOCH_GAMMA..OFF_EPOCH_GAMMA + 8].copy_from_slice(&PCCF_MAGIC);
    let digest = compute_envelope_digest(bytes);
    bytes[OFF_EPOCH_DIGEST..OFF_EPOCH_DIGEST + 32].copy_from_slice(&digest);
}

/// Structural + cryptographic verify:
/// 1. Exact length == 736 bytes
/// 2. Valid magic header (`PCCF0001` at bytes 56..64)
/// 3. Valid BLAKE3 digest at bytes 24..56 over the rest of the frame
///
/// Rejects `[0u8; 736]` and any 1-bit flip anywhere in the 736-byte envelope.
pub fn verify_envelope(bytes: &[u8]) -> Result<(), PccfVerifyRefusal> {
    if bytes.len() != PCCF_LEN {
        return Err(PccfVerifyRefusal::BadLength { got: bytes.len() });
    }
    let frame: &[u8; PCCF_LEN] = bytes.try_into().expect("length checked above");
    if frame[OFF_EPOCH_GAMMA..OFF_EPOCH_GAMMA + 8] != PCCF_MAGIC {
        return Err(PccfVerifyRefusal::BadMagic);
    }
    let expected = compute_envelope_digest(frame);
    let mut diff = 0u8;
    for (a, b) in frame[OFF_EPOCH_DIGEST..OFF_EPOCH_DIGEST + 32]
        .iter()
        .zip(expected.iter())
    {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err(PccfVerifyRefusal::BadDigest);
    }
    Ok(())
}

/// View over a verified 736-byte frame (borrowed).
#[derive(Debug, Clone, Copy)]
pub struct PccfView<'a> {
    raw: &'a [u8; PCCF_LEN],
}

impl<'a> PccfView<'a> {
    /// Parse after [`verify_envelope`].
    pub fn from_verified(bytes: &'a [u8; PCCF_LEN]) -> Self {
        Self { raw: bytes }
    }

    pub fn marking_le(&self) -> u64 {
        let mut buf = [0u8; 8];
        buf.copy_from_slice(&self.raw[OFF_MARKING..OFF_MARKING + 8]);
        u64::from_le_bytes(buf)
    }

    pub fn aid_slot(&self) -> &'a [u8] {
        &self.raw[OFF_AID..OFF_AID + 16]
    }

    pub fn epoch_anchor_digest(&self) -> &'a [u8] {
        &self.raw[OFF_EPOCH_DIGEST..OFF_EPOCH_DIGEST + 32]
    }

    pub fn epoch_gamma(&self) -> &'a [u8] {
        &self.raw[OFF_EPOCH_GAMMA..OFF_EPOCH_GAMMA + 8]
    }

    pub fn bulletproof(&self) -> &'a [u8] {
        &self.raw[OFF_BULLETPROOF..OFF_BULLETPROOF + PCCF_BULLETPROOF_LEN]
    }
}

#[cfg(test)]
mod courts {
    use super::*;

    fn make_sealed_frame(marking: u64) -> [u8; PCCF_LEN] {
        let mut frame = [0u8; PCCF_LEN];
        frame[OFF_MARKING..OFF_MARKING + 8].copy_from_slice(&marking.to_le_bytes());
        frame[OFF_AID..OFF_AID + 16].fill(0xA1);
        frame[OFF_BULLETPROOF..PCCF_LEN].fill(0xB3);
        seal_envelope(&mut frame);
        frame
    }

    #[test]
    fn sealed_736_admits() {
        let frame = make_sealed_frame(42);
        assert!(verify_envelope(&frame).is_ok());
        let view = PccfView::from_verified(&frame);
        assert_eq!(view.marking_le(), 42);
        assert_eq!(view.bulletproof().len(), 672);
    }

    #[test]
    fn all_zero_736_refuses() {
        let frame = [0u8; PCCF_LEN];
        assert_eq!(verify_envelope(&frame), Err(PccfVerifyRefusal::BadMagic));
    }

    #[test]
    fn one_bit_flip_anywhere_refuses() {
        let valid = make_sealed_frame(123_456);
        assert!(verify_envelope(&valid).is_ok());
        for byte_idx in [0, 7, 8, 23, 24, 55, 56, 63, 64, 400, 735] {
            let mut mutated = valid;
            mutated[byte_idx] ^= 0x01;
            assert!(
                verify_envelope(&mutated).is_err(),
                "flip at byte {byte_idx} must refuse"
            );
        }
    }

    #[test]
    fn wrong_length_refuses() {
        assert_eq!(
            verify_envelope(&[0u8; 735]),
            Err(PccfVerifyRefusal::BadLength { got: 735 })
        );
        assert_eq!(
            verify_envelope(&[0u8; 737]),
            Err(PccfVerifyRefusal::BadLength { got: 737 })
        );
    }

    #[test]
    fn layout_arithmetic_holds() {
        assert_eq!(PCCF_HEADER_LEN + PCCF_BULLETPROOF_LEN, PCCF_LEN);
        assert_eq!(OFF_BULLETPROOF, 64);
    }
}
