//! AOQ1 header codec — 64-byte envelope encode/decode, alloc-free.
//!
//! Wire law (R-1 ruling, landed field table): little-endian per the generated
//! layout; FNV-1a32 digest over the half-open span `[0x00, 0x3C)` stored
//! at `0x3C`; reserved tail `[0x18, 0x3C)` zero on write,
//! ignored-but-digest-covered on read (IPC1 zero-tail discipline).
//! Framing/payload semantics are out of scope here (R-H2: IpcError reuse
//! at the AB-8 integration seam); this codec speaks header law only.

use crate::error::AoqError;
use crate::header::{AoqHeader, Epoch, UnknownEpoch, MAGIC, SIZE_BYTES, VERSION};

/// FNV-1a32 (32-bit FNV-1: multiply then xor). Not a cryptographic
/// primitive — it is the header integrity digest named by the landed graph
/// (`aoq:hf-header-digest`, WireKind::Fnv1a32); cryptographic digest
/// bodies remain cgap-crypto/cgap-blake3 territory (R-K1).
#[must_use]
#[inline]
pub const fn fnv1a32(data: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    let mut i = 0;
    while i < data.len() {
        hash ^= data[i] as u32;
        hash = hash.wrapping_mul(0x0100_0193);
        i += 1;
    }
    hash
}

/// Encode the header into `out` (first `SIZE_BYTES` bytes), digest
/// included. The reserved tail is written as zeros (reserved-zero law);
/// the digest covers
/// `[0x00, 0x3C)` and lands at `0x3C`.
///
/// # Errors
/// [`AoqError::BufferTooShort`] when `out` is shorter than the envelope.
#[inline]
pub fn encode(header: &AoqHeader, out: &mut [u8]) -> Result<(), AoqError> {
    if out.len() < SIZE_BYTES {
        return Err(AoqError::BufferTooShort {
            got: u16::try_from(out.len()).unwrap_or(u16::MAX),
        });
    }
    out[0..4].copy_from_slice(&header.magic.to_le_bytes());
    out[4..6].copy_from_slice(&header.version.to_le_bytes());
    out[6..8].copy_from_slice(&header.epoch.to_le_bytes());
    out[8..16].copy_from_slice(&header.key_id.to_le_bytes());
    out[16..20].copy_from_slice(&header.frame_ordinal.to_le_bytes());
    out[20..24].copy_from_slice(&header.seq.to_le_bytes());
    // Reserved-zero write law (aoq:hf-reserved): zeros on write,
    // ignored-but-digest-covered on read.
    out[24..60].fill(0);
    let digest = fnv1a32(&out[0..60]);
    out[60..64].copy_from_slice(&digest.to_le_bytes());
    Ok(())
}

/// Decode a header from `buf` (first `SIZE_BYTES` bytes), verifying magic,
/// version, epoch, the FNV-1a32 digest, the mode byte (offset 24, one of
/// `0x00/0x01/0x02/0x03/0x80`), and the zero reserved span `[25..60)`
/// — in that order after epoch.
///
/// # Errors
/// Typed [`AoqError`] refusals, integer fields only.
#[inline]
pub fn decode(buf: &[u8]) -> Result<AoqHeader, AoqError> {
    if buf.len() < SIZE_BYTES {
        return Err(AoqError::HeaderTooShort {
            got: u16::try_from(buf.len()).unwrap_or(u16::MAX),
        });
    }
    let magic = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    if magic != MAGIC {
        return Err(AoqError::BadMagic { got: magic });
    }
    let version = u16::from_le_bytes([buf[4], buf[5]]);
    if version != VERSION {
        return Err(AoqError::UnsupportedVersion { got: version });
    }
    let epoch_raw = u16::from_le_bytes([buf[6], buf[7]]);
    // Epoch validation against the closed enum; the header struct carries
    // the raw u16 (Epoch::Retired is a read-only sentinel, R-1 law).
    if let Err(UnknownEpoch(raw)) = Epoch::try_from(epoch_raw) {
        return Err(AoqError::UnknownEpochWire { got: raw });
    }
    let key_id = u64::from_le_bytes([
        buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15],
    ]);
    let frame_ordinal = u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]);
    let seq = u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]);
    // Check order (fmam bank_06 verify): digest, then mode, then reserved.
    let mut reserved = [0u8; 36];
    reserved.copy_from_slice(&buf[24..60]);
    let stored = u32::from_le_bytes([buf[60], buf[61], buf[62], buf[63]]);
    let computed = fnv1a32(&buf[0..60]);
    if stored != computed {
        return Err(AoqError::DigestMismatch {
            expected: stored,
            got: computed,
        });
    }
    // Byte 24 = AoQ1 mode byte; closed set.
    let mode = buf[24];
    if !matches!(mode, 0x00 | 0x01 | 0x02 | 0x03 | 0x80) {
        return Err(AoqError::UnknownMode(mode));
    }
    // Bytes [25..60) must be zero.
    if buf[25..60].iter().any(|&b| b != 0) {
        return Err(AoqError::ReservedNonZero);
    }
    Ok(AoqHeader {
        magic,
        version,
        epoch: epoch_raw,
        key_id,
        frame_ordinal,
        seq,
        reserved,
        header_digest: stored,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a digest-valid 64-byte header with a valid epoch, then apply
    /// `mutate` to bytes `[0..60)` and re-seal the digest.
    fn sealed(mutate: impl FnOnce(&mut [u8; 64])) -> [u8; 64] {
        let mut buf = [0u8; 64];
        buf[0..4].copy_from_slice(&MAGIC.to_le_bytes());
        buf[4..6].copy_from_slice(&VERSION.to_le_bytes());
        let epoch = (0u16..=64)
            .find(|e| Epoch::try_from(*e).is_ok())
            .unwrap_or(0);
        buf[6..8].copy_from_slice(&epoch.to_le_bytes());
        mutate(&mut buf);
        let d = fnv1a32(&buf[0..60]);
        buf[60..64].copy_from_slice(&d.to_le_bytes());
        buf
    }

    #[test]
    fn allowed_modes_decode() {
        for m in [0x00u8, 0x01, 0x02, 0x03, 0x80] {
            let b = sealed(|b| b[24] = m);
            assert_eq!(decode(&b).map(|h| h.reserved[0]), Ok(m));
        }
    }

    #[test]
    fn unknown_mode_refused() {
        for m in [0x04u8, 0x7F, 0x81, 0xFF] {
            let b = sealed(|b| b[24] = m);
            assert_eq!(decode(&b), Err(AoqError::UnknownMode(m)));
        }
    }

    #[test]
    fn reserved_nonzero_refused_at_every_offset() {
        for i in 25..60 {
            let b = sealed(|b| b[i] = 1);
            assert_eq!(decode(&b), Err(AoqError::ReservedNonZero), "offset {i}");
        }
    }

    #[test]
    fn digest_checked_before_mode_and_reserved() {
        let mut b = sealed(|_| {});
        b[24] = 0x7F;
        b[30] = 1;
        assert!(matches!(
            decode(&b),
            Err(AoqError::DigestMismatch { .. })
        ));
    }

    #[test]
    fn mode_checked_before_reserved() {
        let b = sealed(|b| {
            b[24] = 0x7F;
            b[30] = 1;
        });
        assert_eq!(decode(&b), Err(AoqError::UnknownMode(0x7F)));
    }

    #[test]
    fn encode_output_decodes() {
        let b = sealed(|_| {});
        let h = decode(&b).expect("canonical header");
        let mut out = [0xAAu8; 64];
        assert_eq!(encode(&h, &mut out), Ok(()));
        assert_eq!(out, b);
    }
}
