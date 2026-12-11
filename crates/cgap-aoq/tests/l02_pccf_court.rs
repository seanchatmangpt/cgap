//! L02-cgap court: `verify_frame_pccf` (fmam frame.rs:270-280 mirror).
//!
//! With `FLAG_PCCF_V2_768` (0x0002) set the frame payload must begin with a
//! 768-byte SHA-512 PccfV2 envelope; anything else is E58C
//! `PccfLadderProofInvalid`. Run with:
//! `cargo test -p cgap-aoq --features aoq4-frame --test l02_pccf_court`.
//!
//! Red Witnesses: on the unchanged crate `verify_frame_pccf` does not exist
//! (compile failure). Non-vacuity both ways: a well-formed sealed envelope
//! must be ADMITTED (an always-refuse verifier fails
//! `sealed_768_envelope_is_admitted`), and each planted fault (736-byte body,
//! flag clear, seal bit flip, wrong authority key, profile mismatch, bad
//! magic) must yield exactly 0xE58C.
//!
//! Scope disclosure: the hash-ladder root is not recomputed by cgap-aoq;
//! these courts pin the envelope contract only.

#![cfg(feature = "aoq4-frame")]

use cgap_aoq::aoq4_frame::{verify_frame_pccf, Aoq4Frame, PCCF_V2_LEN};
use cgap_aoq::aoq4_header::{
    Aoq4HotHeader, FLAG_PCCF_V2_768, FLAG_SHA512_ANCHOR, PROFILE_CNSA2_PURE_L5,
    PROFILE_NATO_EU_HYBRID_L5,
};
use cgap_aoq::aoq4_kdf::sha512;
use cgap_aoq::aoq4_refusal::Aoq4Refusal;

const AUTH: [u8; 64] = [0xA7; 64];

fn hot(flags: u16, profile: u16, payload_len: usize) -> Aoq4HotHeader {
    Aoq4HotHeader {
        magic: *b"AOQ4",
        wire_version: 4,
        frame_flags: flags,
        profile_id: profile,
        opcode_or_refusal: 0,
        triage_or_band: 0,
        epoch_id: 1,
        sequence_no: 1,
        payload_byte_len: payload_len as u64,
        route_tag: 0,
        header_gmac_tag: [0; 16],
    }
}

/// A well-formed, authority-sealed 768-byte envelope for `profile`.
fn envelope(profile: u16, authority: &[u8; 64]) -> Vec<u8> {
    let mut e = vec![0u8; PCCF_V2_LEN];
    e[0..4].copy_from_slice(b"PCC2");
    e[4..6].copy_from_slice(&2u16.to_le_bytes());
    e[6..8].copy_from_slice(&profile.to_le_bytes());
    e[8..16].copy_from_slice(&1u64.to_le_bytes()); // lower
    e[16..24].copy_from_slice(&1000u64.to_le_bytes()); // upper
    for (i, b) in e[0x40..0x80].iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(7).wrapping_add(3); // root_rv
    }
    let mut seal_in = Vec::new();
    seal_in.extend_from_slice(b"AOQ4-HL2-SEAL-V2");
    seal_in.extend_from_slice(&e[0..0x40]);
    seal_in.extend_from_slice(&e[0x40..0x80]);
    seal_in.extend_from_slice(authority);
    let seal = sha512(&seal_in);
    e[0x2C0..0x300].copy_from_slice(&seal);
    e
}

fn frame(flags: u16, profile: u16, payload: Vec<u8>) -> Aoq4Frame {
    Aoq4Frame {
        hot: hot(flags, profile, payload.len()),
        anchor: None,
        payload,
    }
}

const E58C: Aoq4Refusal = Aoq4Refusal::PccfLadderProofInvalid;

#[test]
fn sealed_768_envelope_is_admitted() {
    let f = frame(
        FLAG_PCCF_V2_768,
        PROFILE_CNSA2_PURE_L5,
        envelope(PROFILE_CNSA2_PURE_L5, &AUTH),
    );
    assert_eq!(verify_frame_pccf(&f, &AUTH), Ok(()));
    // The refusal code is the wire code 0xE58C.
    assert_eq!(E58C.code(), 0xE58C);
}

#[test]
fn flag_set_with_736_byte_body_is_e58c() {
    // 736 = the retired CTRT-width body: 64-aligned but not a 768 envelope.
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, vec![0x5A; 736]);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C));
    // Even the first 736 bytes of a REAL envelope are insufficient.
    let truncated = envelope(PROFILE_CNSA2_PURE_L5, &AUTH)[..736].to_vec();
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, truncated);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C));
}

#[test]
fn empty_and_flag_clear_are_e58c() {
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, Vec::new());
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C));
    // Valid envelope, flag clear (anchor flag only): still refused.
    let f = frame(
        FLAG_SHA512_ANCHOR,
        PROFILE_CNSA2_PURE_L5,
        envelope(PROFILE_CNSA2_PURE_L5, &AUTH),
    );
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C));
}

#[test]
fn planted_faults_in_the_768_envelope_are_each_e58c() {
    let good = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);

    // Seal bit flip.
    let mut e = good.clone();
    e[0x2C0] ^= 0x01;
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C), "seal flip");

    // Root bit flip (seal covers root_rv).
    let mut e = good.clone();
    e[0x40] ^= 0x80;
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C), "root flip");

    // Bad magic.
    let mut e = good.clone();
    e[0] = b'X';
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C), "magic");

    // Wrong authority key: seal does not verify.
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, good.clone());
    assert_eq!(verify_frame_pccf(&f, &[0xB8; 64]), Err(E58C), "authority");

    // Envelope profile differs from the frame profile (a correctly sealed
    // NATO-profile envelope inside a CNSA2 frame).
    let nato = envelope(PROFILE_NATO_EU_HYBRID_L5, &AUTH);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, nato.clone());
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C), "profile bind");
    // Control: the same envelope under its own profile is admitted.
    let f = frame(FLAG_PCCF_V2_768, PROFILE_NATO_EU_HYBRID_L5, nato);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Ok(()));
}

/// Recompute the envelope seal over the (possibly mutated) header and root
/// with `authority`, exactly as the profile witness does. After this the seal
/// is VALID for the mutated bytes, so a refusal can only come from the
/// individual content check under test, not from the seal.
fn reseal(e: &mut [u8], authority: &[u8; 64]) {
    let mut seal_in = Vec::new();
    seal_in.extend_from_slice(b"AOQ4-HL2-SEAL-V2");
    seal_in.extend_from_slice(&e[0..0x40]);
    seal_in.extend_from_slice(&e[0x40..0x80]);
    seal_in.extend_from_slice(authority);
    let seal = sha512(&seal_in);
    e[0x2C0..0x300].copy_from_slice(&seal);
}

#[test]
fn resealed_content_faults_are_each_e58c_isolated_from_the_seal() {
    // Control: re-sealing an UNMUTATED envelope is admitted, so the reseal
    // helper itself reproduces a valid seal (a wrong helper would fail here).
    let mut e = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);
    reseal(&mut e, &AUTH);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Ok(()), "reseal control");

    // Bad magic, validly sealed: only the magic check can refuse.
    let mut e = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);
    e[0] = b'X';
    reseal(&mut e, &AUTH);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C), "resealed magic");

    // Wrong version, validly sealed.
    let mut e = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);
    e[4..6].copy_from_slice(&3u16.to_le_bytes());
    reseal(&mut e, &AUTH);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C), "resealed version");

    // lower > upper, validly sealed.
    let mut e = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);
    e[8..16].copy_from_slice(&2000u64.to_le_bytes()); // lower
    e[16..24].copy_from_slice(&1000u64.to_le_bytes()); // upper
    reseal(&mut e, &AUTH);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Err(E58C), "resealed lower>upper");

    // Boundary control: lower == upper is lawful (<=), validly sealed.
    let mut e = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);
    e[8..16].copy_from_slice(&1000u64.to_le_bytes());
    reseal(&mut e, &AUTH);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Ok(()), "lower == upper");
}

/// Honest scope: the envelope seal is a keyed-by-public-value digest, not a
/// signature or MAC. Its key input is `authority_pk_sha512`, which is public,
/// so any party holding that value can mint a seal that verifies. The seal
/// binds integrity to the stated authority identity; it does NOT authenticate
/// the sender. This court pins that fact so it cannot be silently relied on.
#[test]
fn seal_is_not_authenticating_anyone_with_the_public_value_can_mint_one() {
    // An "attacker" that knows only AUTH (public) builds a fully admitted
    // envelope with arbitrary content, no secret involved.
    let mut e = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);
    e[0x40..0x80].copy_from_slice(&[0xEE; 64]); // attacker-chosen root
    reseal(&mut e, &AUTH);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, e);
    assert_eq!(
        verify_frame_pccf(&f, &AUTH),
        Ok(()),
        "forged envelope is admitted: the seal is not authenticating"
    );
}

#[test]
fn trailing_payload_after_the_envelope_is_allowed() {
    let mut p = envelope(PROFILE_CNSA2_PURE_L5, &AUTH);
    p.extend_from_slice(&[0x11; 64]);
    let f = frame(FLAG_PCCF_V2_768, PROFILE_CNSA2_PURE_L5, p);
    assert_eq!(verify_frame_pccf(&f, &AUTH), Ok(()));
}
