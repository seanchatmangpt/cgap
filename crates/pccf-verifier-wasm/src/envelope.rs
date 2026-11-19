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

/// Typed structural refusal. Append-only; codes stay stable across the wasm ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PccfVerifyRefusal {
    /// Frame length ≠ 736.
    BadLength { got: usize },
}

/// Pure structural verify: length fence only at stub stage.
///
/// Later: reserved bits, γ=0, Bulletproof open (dalek v4), BLAKE3 MAC vs
/// epoch root. Never calls graphlaw. Never links duckdb.
pub fn verify_envelope(bytes: &[u8]) -> Result<(), PccfVerifyRefusal> {
    if bytes.len() != PCCF_LEN {
        return Err(PccfVerifyRefusal::BadLength { got: bytes.len() });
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

    #[test]
    fn exact_736_admits() {
        let frame = [0u8; PCCF_LEN];
        assert!(verify_envelope(&frame).is_ok());
        let view = PccfView::from_verified(&frame);
        assert_eq!(view.marking_le(), 0);
        assert_eq!(view.bulletproof().len(), 672);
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
