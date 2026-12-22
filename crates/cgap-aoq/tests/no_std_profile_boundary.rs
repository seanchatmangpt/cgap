//! Integration boundary court for `cgap-aoq`'s default `no_std` AOQ4 header surface.
//!
//! Verifies:
//! - `Aoq4HotHeader` is 64 B (64-byte aligned, `size % 64 == 0`) and matches `HOT_LEN`.
//! - `Aoq4AnchorHeader` is 128 B (`size % 64 == 0`) and matches `ANCHOR_LEN`.
//! - `validate_profile` admits only the two pinned Level-5 profiles (`0xC2A0`, `0xC2A1`).
//! - `Aoq4HotHeader::decode` enforces `payload_byte_len % 64 == 0`, magic, version, and flags.
//! - `Aoq4AnchorHeader::for_slab` computes digests exclusively from `aoq4_kdf::sha512`
//!   (full 64 B `slab_sha512`, plus first 32 B of SHA-512 for the two auxiliary anchor slots)
//!   with zero reliance on legacy digest prefixes.

use cgap_aoq::aoq4_header::{
    Aoq4AnchorHeader, Aoq4HotHeader, Aoq4Refusal, ANCHOR_LEN, FLAG_SHA512_ANCHOR, HOT_LEN, MAGIC,
    OFF_EPOCH_ID, OFF_HEADER_GMAC_TAG, OFF_LEASE_NULLIFIER, OFF_ONTOLOGY_ANCHOR, OFF_SLAB_SHA512,
    OFF_WIRE_VERSION, PROFILE_CNSA2_PURE_L5, PROFILE_NATO_EU_HYBRID_L5, RESERVED_MASK,
    WIRE_VERSION, check_flags, validate_profile,
};
use cgap_aoq::aoq4_kdf::sha512;

fn sample_hot_header(profile_id: u16, payload_byte_len: u64) -> Aoq4HotHeader {
    let mut header = Aoq4HotHeader {
        magic: MAGIC,
        wire_version: WIRE_VERSION,
        frame_flags: FLAG_SHA512_ANCHOR,
        profile_id,
        opcode_or_refusal: 0x0001,
        triage_or_band: 0,
        epoch_id: 7,
        sequence_no: 42,
        payload_byte_len,
        route_tag: 0x0102_0304_0506_0708,
        header_gmac_tag: [0xA5; 16],
    };
    header.set_triage();
    header
}

#[test]
fn aoq4_header_and_anchor_sizes_are_64_byte_multiples() {
    assert_eq!(core::mem::size_of::<Aoq4HotHeader>(), 64);
    assert_eq!(core::mem::size_of::<Aoq4HotHeader>(), HOT_LEN);
    assert_eq!(core::mem::size_of::<Aoq4HotHeader>() % 64, 0);
    assert_eq!(core::mem::align_of::<Aoq4HotHeader>(), 64);

    assert_eq!(core::mem::size_of::<Aoq4AnchorHeader>(), 128);
    assert_eq!(core::mem::size_of::<Aoq4AnchorHeader>(), ANCHOR_LEN);
    assert_eq!(core::mem::size_of::<Aoq4AnchorHeader>() % 64, 0);

    assert_eq!(
        core::mem::offset_of!(Aoq4HotHeader, wire_version),
        OFF_WIRE_VERSION
    );
    assert_eq!(
        core::mem::offset_of!(Aoq4HotHeader, epoch_id),
        OFF_EPOCH_ID
    );
    assert_eq!(
        core::mem::offset_of!(Aoq4HotHeader, header_gmac_tag),
        OFF_HEADER_GMAC_TAG
    );

    assert_eq!(
        core::mem::offset_of!(Aoq4AnchorHeader, slab_sha512),
        OFF_SLAB_SHA512
    );
    assert_eq!(
        core::mem::offset_of!(Aoq4AnchorHeader, ontology_anchor_256),
        OFF_ONTOLOGY_ANCHOR
    );
    assert_eq!(
        core::mem::offset_of!(Aoq4AnchorHeader, lease_nullifier_256),
        OFF_LEASE_NULLIFIER
    );
}

#[test]
fn hot_header_roundtrip_and_profile_boundary() {
    assert_eq!(validate_profile(PROFILE_CNSA2_PURE_L5), Ok(()));
    assert_eq!(validate_profile(PROFILE_NATO_EU_HYBRID_L5), Ok(()));
    assert_eq!(
        validate_profile(0x0000),
        Err(Aoq4Refusal::ProfileDowngradeForbidden)
    );
    assert_eq!(
        validate_profile(0xC2A2),
        Err(Aoq4Refusal::ProfileDowngradeForbidden)
    );

    // Distinct from `aoq-wire` profile IDs (`0x0014`/`0x0015`): `cgap-aoq` admits only `0xC2A0`/`0xC2A1`.
    for invalid_profile_id in [0x0000u16, 0x0014, 0x0015, 0xFFFF] {
        assert_eq!(
            validate_profile(invalid_profile_id),
            Err(Aoq4Refusal::ProfileDowngradeForbidden)
        );
        let invalid_wire = sample_hot_header(invalid_profile_id, 256).encode();
        assert_eq!(
            Aoq4HotHeader::decode(&invalid_wire),
            Err(Aoq4Refusal::ProfileDowngradeForbidden)
        );
    }

    assert_ne!(PROFILE_CNSA2_PURE_L5, PROFILE_NATO_EU_HYBRID_L5);

    let header = sample_hot_header(PROFILE_CNSA2_PURE_L5, 256);
    let wire = header.encode();
    assert_eq!(wire.len(), HOT_LEN);
    assert_eq!(&wire[..4], b"AOQ4");
    assert_eq!(Aoq4HotHeader::decode(&wire), Ok(header));

    let hybrid_header = sample_hot_header(PROFILE_NATO_EU_HYBRID_L5, 256);
    let hybrid_wire = hybrid_header.encode();
    assert_eq!(hybrid_wire.len(), HOT_LEN);
    assert_eq!(&hybrid_wire[..4], b"AOQ4");
    assert_eq!(Aoq4HotHeader::decode(&hybrid_wire), Ok(hybrid_header));
    assert_ne!(hybrid_header.profile_id, header.profile_id);

    // Zero-length payload (`0 % 64 == 0`) accepted cleanly on a valid profile header.
    let zero_payload = sample_hot_header(PROFILE_CNSA2_PURE_L5, 0);
    let zero_payload_wire = zero_payload.encode();
    assert_eq!(Aoq4HotHeader::decode(&zero_payload_wire), Ok(zero_payload));

    // Truncated inputs rejected fail-closed.
    assert_eq!(
        Aoq4HotHeader::decode(&[]),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    assert_eq!(
        Aoq4HotHeader::decode(&[0u8; 63]),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );

    // Corrupted magic rejected fail-closed.
    let mut bad_magic = wire;
    bad_magic[..4].copy_from_slice(b"AOQ1");
    assert_eq!(
        Aoq4HotHeader::decode(&bad_magic),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );

    // Non-64-byte-aligned payload rejected fail-closed.
    let unaligned_63 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 63).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_63),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let mut bad_len = sample_hot_header(PROFILE_CNSA2_PURE_L5, 65).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&bad_len),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_127 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 127).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_127),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_129 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 129).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_129),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_191 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 191).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_191),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_255 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 255).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_255),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_257 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 257).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_257),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_319 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 319).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_319),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_383 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 383).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_383),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_447 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 447).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_447),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_511 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 511).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_511),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_513 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 513).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_513),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_575 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 575).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_575),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_639 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 639).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_639),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_641 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 641).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_641),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_703 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 703).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_703),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_767 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 767).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_767),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_769 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 769).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_769),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_831 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 831).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_831),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_895 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 895).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_895),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_959 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 959).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_959),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1023 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1023).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1023),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1087 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1087).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1087),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1151 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1151).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1151),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1215 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1215).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1215),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1279 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1279).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1279),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1343 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1343).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1343),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1407 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1407).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1407),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1471 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1471).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1471),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1535 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1535).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1535),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1599 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1599).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1599),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1663 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1663).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1663),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1727 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1727).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1727),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1791 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1791).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1791),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1855 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1855).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1855),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    let unaligned_1919 = sample_hot_header(PROFILE_CNSA2_PURE_L5, 1919).encode();
    assert_eq!(
        Aoq4HotHeader::decode(&unaligned_1919),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );

    // Reserved flag bit rejected fail-closed.
    assert_eq!(
        check_flags(RESERVED_MASK),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    bad_len[0x06] = 0x40;
    assert_eq!(
        Aoq4HotHeader::decode(&bad_len),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
}

#[test]
fn anchor_uses_full_sha512_slab_and_no_legacy_digest_prefix() {
    let slab = b"no_std-profile-boundary-slab-bytes";
    let ttl = b"@prefix ex: <urn:example:boundary> .";
    let lease = b"phi-lease-boundary-epoch-7";

    let anchor = Aoq4AnchorHeader::for_slab(slab, ttl, lease);
    let expected_slab = sha512(slab);
    let expected_ttl = sha512(ttl);
    let expected_lease = sha512(lease);

    assert_eq!(anchor.slab_sha512.len(), 64);
    assert_eq!(anchor.slab_sha512, expected_slab);
    assert_ne!(&anchor.slab_sha512[32..64], &[0u8; 32]);

    assert_eq!(core::mem::size_of_val(&anchor.ontology_anchor_256), 32);
    assert_eq!(anchor.ontology_anchor_256.len(), 32);
    assert_eq!(anchor.ontology_anchor_256, expected_ttl[..32]);

    assert_eq!(core::mem::size_of_val(&anchor.lease_nullifier_256), 32);
    assert_eq!(anchor.lease_nullifier_256.len(), 32);
    assert_eq!(anchor.lease_nullifier_256, expected_lease[..32]);
    assert_ne!(anchor.ontology_anchor_256, anchor.lease_nullifier_256);

    // Distinct domain tags yield distinct 32-byte auxiliary anchor digests.
    let tagged_anchor = Aoq4AnchorHeader::for_slab(
        slab,
        b"aoq4:ontology-anchor:v1",
        b"aoq4:lease-nullifier:v1",
    );
    assert_eq!(tagged_anchor.ontology_anchor_256.len(), 32);
    assert_eq!(tagged_anchor.lease_nullifier_256.len(), 32);
    assert_ne!(
        tagged_anchor.ontology_anchor_256,
        tagged_anchor.lease_nullifier_256
    );

    let anchor_wire = anchor.encode();
    assert_eq!(anchor_wire.len(), ANCHOR_LEN);
    assert_eq!(
        &anchor_wire[OFF_SLAB_SHA512..OFF_SLAB_SHA512 + 64],
        &expected_slab[..]
    );
    assert_eq!(
        &anchor_wire[OFF_SLAB_SHA512 + 32..OFF_SLAB_SHA512 + 64],
        &expected_slab[32..64]
    );
    let decoded = Aoq4AnchorHeader::decode(&anchor_wire)
        .expect("encoded anchor header must decode cleanly");
    assert_eq!(decoded, anchor);
    assert_eq!(&decoded.slab_sha512[32..64], &expected_slab[32..64]);
    assert_ne!(&decoded.slab_sha512[32..64], &[0u8; 32]);
    assert_eq!(
        Aoq4AnchorHeader::decode(&anchor_wire[..ANCHOR_LEN - 1]),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
    assert_eq!(
        Aoq4AnchorHeader::decode(&[]),
        Err(Aoq4Refusal::HeaderOrOpcodeInvalid)
    );
}

#[test]
fn hot_header_rejects_every_reserved_flag_bit_fail_closed() {
    let mut seen_mask = 0u16;
    for bit in 0u16..16 {
        let flag = 1u16 << bit;
        if flag & RESERVED_MASK == 0 {
            continue;
        }
        seen_mask |= flag;

        assert_eq!(
            check_flags(flag),
            Err(Aoq4Refusal::HeaderOrOpcodeInvalid),
            "reserved bit {bit} ({flag:#06x}) must be refused"
        );
        assert_eq!(
            check_flags(FLAG_SHA512_ANCHOR | flag),
            Err(Aoq4Refusal::HeaderOrOpcodeInvalid),
            "reserved bit {bit} combined with valid flag must be refused"
        );

        let mut header = sample_hot_header(PROFILE_CNSA2_PURE_L5, 64);
        header.frame_flags = flag;
        assert_eq!(
            Aoq4HotHeader::decode(&header.encode()),
            Err(Aoq4Refusal::HeaderOrOpcodeInvalid),
            "decode must refuse reserved bit {bit} ({flag:#06x})"
        );

        header.frame_flags = FLAG_SHA512_ANCHOR | flag;
        assert_eq!(
            Aoq4HotHeader::decode(&header.encode()),
            Err(Aoq4Refusal::HeaderOrOpcodeInvalid),
            "decode must refuse reserved bit {bit} combined with valid flag"
        );
    }
    assert_eq!(seen_mask, RESERVED_MASK);

    // Complement (all defined flag bits) passes without silent masking.
    let mut valid = sample_hot_header(PROFILE_CNSA2_PURE_L5, 64);
    valid.frame_flags = !RESERVED_MASK;
    assert_eq!(check_flags(valid.frame_flags), Ok(()));
    assert_eq!(
        Aoq4HotHeader::decode(&valid.encode()).map(|h| h.frame_flags),
        Ok(!RESERVED_MASK)
    );
}
