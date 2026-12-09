// AOQ4 KD-07 close (lane L-KD7C): profile-bound session key schedule, mirror of
// fmam-aoq4 src/keyschedule.rs. Every law cites its fmam file:line; the derivation
// runs over cgap's OWN SHA-512/HMAC/HKDF primitives (src/aoq4_kdf.rs) so the two
// implementations share no code — that is what makes the golden-byte differential
// court (tests/aoq4_frame_differential_court.rs) load-bearing.
// salt = N_I||N_R, IKM = raw_ss, info = "AOQ4-v26.12.8/" || label || profile_id_be2 || transcript_hash
// (fmam keyschedule.rs:9, 99-106, 109-158).
use crate::aoq4_header::PROFILE_CNSA2_PURE_L5;
use crate::aoq4_header::PROFILE_NATO_EU_HYBRID_L5;
use crate::aoq4_kdf::{Sha512, hkdf_expand_sha512, hkdf_extract_sha512};
use crate::aoq4_refusal::{Aoq4Refusal, Aoq4Result};
use alloc::vec::Vec;

pub const INFO_PREFIX: &[u8] = b"AOQ4-v26.12.8/"; // fmam keyschedule.rs:9
pub const LABEL_K_I2R: &str = "k_i2r";
pub const LABEL_K_R2I: &str = "k_r2i";
pub const LABEL_IV_I2R: &str = "iv_i2r";
pub const LABEL_IV_R2I: &str = "iv_r2i";

/// Running SHA-512 handshake transcript (fmam keyschedule.rs:16-33; this mirror
/// holds cgap's own incremental SHA-512 instead of the sha2 crate).
#[derive(Clone, Default)]
pub struct Transcript {
    h: Sha512,
}

impl Transcript {
    pub fn new() -> Self {
        Self { h: Sha512::new() }
    }
    pub fn absorb(&mut self, bytes: &[u8]) {
        self.h.update(bytes);
    }
    pub fn finalize(&self) -> [u8; 64] {
        self.h.clone().finalize()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct SessionKeys {
    pub k_i2r: [u8; 32],
    pub k_r2i: [u8; 32],
    pub iv_i2r: [u8; 12],
    pub iv_r2i: [u8; 12],
}

impl core::fmt::Debug for SessionKeys {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("SessionKeys(redacted)") // fmam keyschedule.rs:43-47
    }
}

impl Drop for SessionKeys {
    fn drop(&mut self) {
        // Zeroize-on-drop (fmam keyschedule.rs:49-56 uses the `zeroize` crate's
        // volatile writes). This crate is `#![forbid(unsafe_code)]` and carries no
        // zeroize dependency, so the mirror overwrites in place and pins each
        // zeroed slot with `core::hint::black_box` (stable, safe) so the zero
        // store cannot be dead-code-eliminated. The GMAC-side key copy is
        // scrubbed by aes-gcm's own `zeroize` feature (Cargo.toml, matching
        // fmam's pin exactly).
        for slot in [
            &mut self.k_i2r[..],
            &mut self.k_r2i[..],
            &mut self.iv_i2r[..],
            &mut self.iv_r2i[..],
        ] {
            for b in slot.iter_mut() {
                *b = 0;
            }
            core::hint::black_box(&*slot);
        }
    }
}

/// Initiator key-share length: 1568 (0xC2A0) or 1665 (0xC2A1, 97B P-384 || 1568)
/// (fmam keyschedule.rs:58-74).
pub fn initiator_share_len(profile_id: u16) -> Aoq4Result<usize> {
    share_len(profile_id)
}

/// Responder share/ciphertext length: 1568 (0xC2A0) or 1665 (0xC2A1).
pub fn responder_share_len(profile_id: u16) -> Aoq4Result<usize> {
    share_len(profile_id)
}

fn share_len(profile_id: u16) -> Aoq4Result<usize> {
    match profile_id {
        PROFILE_CNSA2_PURE_L5 => Ok(1568),
        PROFILE_NATO_EU_HYBRID_L5 => Ok(1665),
        _ => Err(Aoq4Refusal::ProfileDowngradeForbidden),
    }
}

/// Raw shared-secret length: 32 (0xC2A0) or 80 = 48||32 (0xC2A1)
/// (fmam keyschedule.rs:76-83).
pub fn raw_ss_len(profile_id: u16) -> Aoq4Result<usize> {
    match profile_id {
        PROFILE_CNSA2_PURE_L5 => Ok(32),
        PROFILE_NATO_EU_HYBRID_L5 => Ok(80),
        _ => Err(Aoq4Refusal::ProfileDowngradeForbidden),
    }
}

/// Validate peer share length for the profile; mismatch -> E589
/// (fmam keyschedule.rs:85-97).
pub fn check_share_len(profile_id: u16, share: &[u8], initiator: bool) -> Aoq4Result<()> {
    let want = if initiator {
        initiator_share_len(profile_id)?
    } else {
        responder_share_len(profile_id)?
    };
    if share.len() == want {
        Ok(())
    } else {
        Err(Aoq4Refusal::KemOrColdWitnessParam)
    }
}

fn info_for(label: &str, profile_id: u16, transcript_hash: &[u8; 64]) -> Vec<u8> {
    let mut info = Vec::with_capacity(INFO_PREFIX.len() + label.len() + 2 + 64);
    info.extend_from_slice(INFO_PREFIX);
    info.extend_from_slice(label.as_bytes());
    info.extend_from_slice(&profile_id.to_be_bytes());
    info.extend_from_slice(transcript_hash);
    info
} // fmam keyschedule.rs:99-106

/// Derive directional keys/IVs. unseeded -> E588; unknown profile -> E587; bad
/// raw_ss length -> E589 (fmam keyschedule.rs:108-158; the committed goldens pin
/// the output bytes byte-for-byte).
pub fn derive_session_keys(
    profile_id: u16,
    n_i: &[u8; 32],
    n_r: &[u8; 32],
    raw_ss: &[u8],
    transcript_hash: &[u8; 64],
    seeded: bool,
) -> Aoq4Result<SessionKeys> {
    if !seeded {
        return Err(Aoq4Refusal::UnseededCryptoContext);
    }
    let want = raw_ss_len(profile_id)?;
    if raw_ss.len() != want {
        return Err(Aoq4Refusal::KemOrColdWitnessParam);
    }
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(n_i);
    salt[32..].copy_from_slice(n_r);
    let mut prk = hkdf_extract_sha512(&salt, raw_ss);
    let mut keys = SessionKeys {
        k_i2r: [0; 32],
        k_r2i: [0; 32],
        iv_i2r: [0; 12],
        iv_r2i: [0; 12],
    };
    let r = (|| {
        hkdf_expand_sha512(
            &prk,
            &info_for(LABEL_K_I2R, profile_id, transcript_hash),
            &mut keys.k_i2r,
        )?;
        hkdf_expand_sha512(
            &prk,
            &info_for(LABEL_K_R2I, profile_id, transcript_hash),
            &mut keys.k_r2i,
        )?;
        hkdf_expand_sha512(
            &prk,
            &info_for(LABEL_IV_I2R, profile_id, transcript_hash),
            &mut keys.iv_i2r,
        )?;
        hkdf_expand_sha512(
            &prk,
            &info_for(LABEL_IV_R2I, profile_id, transcript_hash),
            &mut keys.iv_r2i,
        )
    })();
    prk = [0u8; 64];
    core::hint::black_box(&prk); // prk.zeroize() twin (fmam keyschedule.rs:156)
    // cgap's hkdf primitives speak the aoq4_header 3-variant refusal subset (lane
    // C02 surface); lift onto the full closed namespace via the From bridge.
    r.map(|()| keys).map_err(Aoq4Refusal::from)
}
