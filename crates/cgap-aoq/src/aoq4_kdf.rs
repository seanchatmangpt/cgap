// AOQ4 v26.12.8 lane C02 cgap-aoq-header-kdf: re-exports the shared zero-dep
// FIPS 180-4 SHA-512 / HMAC / HKDF substrate from `cgap-sha512` (v26.12.22).
use crate::aoq4_header::{Aoq4Refusal, Aoq4Result};

pub use cgap_sha512::{
    Sha512, hkdf_extract_sha512, hkdf_extract_sha512_z, hmac_sha512, sha512,
};

/// HKDF-Expand; out.len() > 255*64 refuses with E586.
pub fn hkdf_expand_sha512(prk: &[u8; 64], info: &[u8], out: &mut [u8]) -> Aoq4Result<()> {
    cgap_sha512::hkdf_expand_sha512(prk, info, out)
        .map_err(|()| Aoq4Refusal::BudgetOrCapacityOverflow)
}
