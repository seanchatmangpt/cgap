// AOQ4 v26.12.8 lane L18: status band B001..B008 table (hand-authored from contract R2).
//
//! AOQ4 status band (contract R2, band 0x4347B001..B008). Sibling of the
//! AOQ1 A-band table in `status_band.rs`, which is untouched. Parity with
//! `include/cgap_aoq4.h` is pinned by `tests/status_band_v4_tri_court.rs`.
//!
//! no_std-safe: a plain const slice table, no alloc, no std paths.

/// AOQ4 status band: (wire word, symbolic name), slot i holds 0x4347B001 + i.
pub const STATUS_BAND_V4: &[(u32, &str)] = &[
    (0x4347B001, "HEADER_GEOMETRY_VALID"),
    (0x4347B002, "ARROW_ABI_64B_ALIGNMENT_VALID"),
    (0x4347B003, "CRYPTO_TRUST_LOCKED"),
    (0x4347B004, "AES256_GMAC_SHA512_VERIFIED"),
    (0x4347B005, "PHI_LEASE_NULLIFIER_ADMITTED"),
    (0x4347B006, "PCCF_V2_HASH_LADDER_VERIFIED"),
    (0x4347B007, "BLIND_ROUTE_RELAY_ADMITTED"),
    (0x4347B008, "FULL_4STATE_CONFORMANCE_SEAL"),
];

/// Name of an AOQ4 band word, or `None` outside the band.
pub fn name_v4(word: u32) -> Option<&'static str> {
    let mut i = 0;
    while i < STATUS_BAND_V4.len() {
        if STATUS_BAND_V4[i].0 == word {
            return Some(STATUS_BAND_V4[i].1);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_is_eight_in_contiguous_order() {
        assert_eq!(STATUS_BAND_V4.len(), 8);
        for (i, (word, _)) in STATUS_BAND_V4.iter().enumerate() {
            assert_eq!(*word, 0x4347B001 + i as u32, "slot {i} must be contiguous");
        }
    }

    #[test]
    fn name_lookup_hits_and_misses() {
        assert_eq!(name_v4(0x4347B008), Some("FULL_4STATE_CONFORMANCE_SEAL"));
        assert_eq!(name_v4(0x4347A001), None);
        assert_eq!(name_v4(0x4347B009), None);
    }
}
