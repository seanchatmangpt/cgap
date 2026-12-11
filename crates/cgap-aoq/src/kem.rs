//! KEM host-facade seam (ruling R-K1: crypto bodies live in cgap-crypto;
//! cgap-aoq hosts the seam only). Admission flip (2026-11-04, v26.11.6
//! PQC lane 13): kernel id 1 = the REAL ML-KEM-768 kernel
//! (`cgap_crypto::kem`, FIPS 203 final — deterministic `keygen(d,z)` /
//! `encaps(ek,m)` / infallible cmov decaps; widths EK 1184 / DK 2400 /
//! CT 1088 / SS 32). `ADMITTED_KEM_MAX` was 0: every call was a typed
//! [`AoqError::KemKernelNotAdmitted`] refusal. It is now 1 and the two
//! calls delegate through the kernel; wrong-width inputs refuse typed —
//! loud, never quiet.

use crate::error::AoqError;
use cgap_crypto::kem as kernel;
use cgap_crypto::zeroize::Zeroizing;

/// KEM shared secret that wipes its storage on drop (B54). Derefs to
/// `[u8; 32]`, so reads and comparisons keep working; the secret is
/// zeroed when the wrapper drops. Same `zeroize` primitive as the
/// session keys (re-exported by cgap-crypto: no new dependency edge).
pub type SharedSecret = Zeroizing<[u8; 32]>;

/// Highest admitted KEM kernel id: 1 = ML-KEM-768 (FIPS 203 final,
/// `cgap_crypto::kem`).
pub const ADMITTED_KEM_MAX: u32 = 1;

/// Encapsulate to a peer encapsulation key (`peer_pk`: ML-KEM-768 ek,
/// exactly 1184 bytes) with caller-supplied fresh entropy `m` (FIPS 203
/// Algorithm 17 randomness). Pure and deterministic given `(ek, m)`, so
/// KATs are reproducible; `m` MUST be 32 fresh CSPRNG bytes per call in
/// production. Deriving `m` from `ek` is refused by construction: there
/// is no entropy-free path in this facade.
///
/// Returns `(ct, ss)`.
///
/// # Errors
/// [`AoqError::KemKernelNotAdmitted`] for any `kernel_id` above
/// [`ADMITTED_KEM_MAX`]; [`AoqError::KemShapeMismatch`] for a
/// non-1184-byte `peer_pk` (checked before the kernel is touched).
pub fn encapsulate_with_entropy(
    kernel_id: u32,
    peer_pk: &[u8],
    m: &[u8; 32],
) -> Result<([u8; kernel::CT_LEN], SharedSecret), AoqError> {
    if kernel_id > ADMITTED_KEM_MAX {
        return Err(AoqError::KemKernelNotAdmitted { kernel_id });
    }
    let ek: &[u8; kernel::EK_LEN] = peer_pk
        .try_into()
        .map_err(|_| AoqError::KemShapeMismatch { got: peer_pk.len() })?;
    let mut ct = [0u8; kernel::CT_LEN];
    let mut ss: SharedSecret = Zeroizing::new([0u8; kernel::SS_LEN]);
    kernel::encaps(ek, m, &mut ct, &mut ss);
    Ok((ct, ss))
}

/// Decapsulate a ciphertext (`ct`: exactly 1088 bytes) under a
/// decapsulation key (`dk`: exactly 2400 bytes). Infallible FO
/// semantics: a corrupted ct yields the deterministic rejection
/// pseudosecret (FIPS 203 §7.3), never an error.
///
/// # Errors
/// [`AoqError::KemKernelNotAdmitted`] above [`ADMITTED_KEM_MAX`];
/// [`AoqError::KemShapeMismatch`] for a non-2400 dk or non-1088 ct.
pub fn decapsulate(kernel_id: u32, dk: &[u8], ct: &[u8]) -> Result<SharedSecret, AoqError> {
    if kernel_id > ADMITTED_KEM_MAX {
        return Err(AoqError::KemKernelNotAdmitted { kernel_id });
    }
    let dk: &[u8; kernel::DK_LEN] = dk
        .try_into()
        .map_err(|_| AoqError::KemShapeMismatch { got: dk.len() })?;
    let ct: &[u8; kernel::CT_LEN] = ct
        .try_into()
        .map_err(|_| AoqError::KemShapeMismatch { got: ct.len() })?;
    Ok(Zeroizing::new(kernel::decaps(dk, ct)))
}
