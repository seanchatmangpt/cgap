//! Strict `#![no_std]` zero-dependency allowlist for profile `0x0014` (`cnsa2-nss`)
//! and `0x0015` (`eu-nato-hybrid`).
//!
//! Uses a closed allowlist (never a denylist) so any unlisted variant or legacy
//! algorithm fails closed with refusal code `0xE820`.

/// Profile ID for CNSA 2.0 NSS (`cnsa2-nss`).
pub const PROFILE_CNSA2_NSS: u16 = 0x0014;
/// Profile ID for EU/NATO hybrid (`eu-nato-hybrid`).
pub const PROFILE_EU_NATO_HYBRID: u16 = 0x0015;
/// Refusal code for disallowed algorithm or unknown profile.
pub const REFUSAL_CRYPTO_DOWNGRADE: u16 = 0xE820;

/// Exact lowercase algorithm names permitted under `0x0014` (`cnsa2-nss`).
pub const CNSA2_ALLOWED_ALGS: &[&str] = &[
    "sha-512",
    "aes-256-gcm",
    "aes-256-gmac",
    "hkdf-sha-512",
    "ml-kem-1024",
    "ml-dsa-87",
    "lms",
    "xmss",
];

/// Additional algorithm names permitted only under `0x0015` (`eu-nato-hybrid`).
pub const HYBRID_EXTRA_ALGS: &[&str] = &["slh-dsa", "slh-dsa-sha2-256f"];

/// Fail-closed refusal returned by [`admit_algorithm`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowlistRefusal {
    /// Algorithm is not present in the requested profile's strict allowlist (`0xE820`).
    AlgorithmNotAllowed(u16),
    /// Profile ID is unrecognized (`0xE820`).
    UnknownProfile(u16),
}

impl AllowlistRefusal {
    /// Registry refusal code (`0xE820`).
    pub const fn code(self) -> u16 {
        REFUSAL_CRYPTO_DOWNGRADE
    }
}

/// Checks whether `alg` (exact lowercase, trimmed) is allowed under `profile_id`.
pub fn admit_algorithm(profile_id: u16, alg: &str) -> Result<(), AllowlistRefusal> {
    let trimmed = alg.trim();
    match profile_id {
        PROFILE_CNSA2_NSS => {
            if CNSA2_ALLOWED_ALGS.iter().any(|&a| a == trimmed) {
                Ok(())
            } else {
                Err(AllowlistRefusal::AlgorithmNotAllowed(REFUSAL_CRYPTO_DOWNGRADE))
            }
        }
        PROFILE_EU_NATO_HYBRID => {
            if CNSA2_ALLOWED_ALGS.iter().any(|&a| a == trimmed)
                || HYBRID_EXTRA_ALGS.iter().any(|&a| a == trimmed)
            {
                Ok(())
            } else {
                Err(AllowlistRefusal::AlgorithmNotAllowed(REFUSAL_CRYPTO_DOWNGRADE))
            }
        }
        _ => Err(AllowlistRefusal::UnknownProfile(REFUSAL_CRYPTO_DOWNGRADE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cnsa2_admits_exact_allowlist() {
        for alg in CNSA2_ALLOWED_ALGS {
            assert_eq!(admit_algorithm(PROFILE_CNSA2_NSS, alg), Ok(()));
        }
    }

    #[test]
    fn cnsa2_rejects_disallowed_and_variant_algorithms() {
        let disallowed = [
            "slh-dsa",
            "slh-dsa-sha2-256f",
            "rsa-2048",
            "ecdsa-p256",
            "sha-256",
            "ml-dsa-44",
            "ml-dsa-65",
            "ml-kem-768",
            "ed25519",
            "blake2b",
            "SHA-512",
            "",
        ];
        for alg in disallowed {
            let err = admit_algorithm(PROFILE_CNSA2_NSS, alg).unwrap_err();
            assert_eq!(err.code(), REFUSAL_CRYPTO_DOWNGRADE, "must reject {alg}");
        }
    }

    #[test]
    fn hybrid_allows_slh_dsa_and_unknown_profile_refuses() {
        assert_eq!(admit_algorithm(PROFILE_EU_NATO_HYBRID, "slh-dsa-sha2-256f"), Ok(()));
        assert_eq!(
            admit_algorithm(0x9999, "sha-512"),
            Err(AllowlistRefusal::UnknownProfile(REFUSAL_CRYPTO_DOWNGRADE))
        );
    }
}
