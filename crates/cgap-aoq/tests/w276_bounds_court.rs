//! W276 court (V2611-4165..4167): verify/codec/chain bounds are typed, never
//! panic or wrap. Chicago: real encode -> real verify over real byte windows.
//!
//! Anti-vacuity: (a) reverting `ResumptionToken::from_bytes` to accept any
//! `links` flips `token_over_cap_is_rejected` red; (b) reverting the
//! `u16::try_from` clamp in codec/verify to `as u16` makes
//! `oversize_lengths_clamp_to_u16_max` observe a wrapped value (65536 -> 0)
//! instead of `u16::MAX`; (c) reverting the checked_add chain on a 32-bit
//! target wraps `body_len = u32::MAX` into a bounds pass.

use cgap_aoq::chain::{ResumptionToken, TOKEN_LINKS_CAP};
use cgap_aoq::codec;
use cgap_aoq::error::AoqError;
use cgap_aoq::header::{AoqHeader, SIZE_BYTES};
use cgap_aoq::verify::{
    verify_window, BODY_LEN_AT, CONTINUATION, HEADER_AT, META_SPAN_W64, TAG_AT, TAG_BYTES,
};

const TAG: [u8; TAG_BYTES] = [0xA5; TAG_BYTES];

fn window(body_len: u32, total: usize) -> Vec<u8> {
    let mut w = vec![0u8; total];
    w[0..4].copy_from_slice(&CONTINUATION.to_le_bytes());
    w[4..8].copy_from_slice(&META_SPAN_W64.to_le_bytes());
    let h = AoqHeader::new(0, 7, 3, 3);
    codec::encode(&h, &mut w[HEADER_AT..HEADER_AT + SIZE_BYTES]).expect("encode");
    w[BODY_LEN_AT..BODY_LEN_AT + 4].copy_from_slice(&body_len.to_le_bytes());
    w[TAG_AT..TAG_AT + TAG_BYTES].copy_from_slice(&TAG);
    w
}

#[test]
fn huge_body_len_is_typed_refusal() {
    let w = window(u32::MAX, 256);
    let r = verify_window(&w, 3, 3, &TAG);
    assert!(matches!(r, Err(AoqError::HeaderTooShort { .. })), "{r:?}");
}

#[test]
fn lawful_window_still_verifies() {
    let body_at = HEADER_AT + META_SPAN_W64 as usize;
    // verify.rs pad law: pad length = pad64(body_len) = 64 for body_len 5.
    let mut w = window(5, body_at + 5 + 64 + 8);
    let eos = body_at + 5 + 64;
    w[eos..eos + 4].copy_from_slice(&CONTINUATION.to_le_bytes());
    let v = verify_window(&w, 3, 3, &TAG).expect("lawful window");
    assert_eq!(v.body_len, 5);
    assert_eq!(v.window_len(), w.len());
}

#[test]
fn oversize_lengths_clamp_to_u16_max() {
    // 65_536 bytes would wrap to 0 under `as u16`.
    let long = vec![0u8; 65_536];
    assert_eq!(
        verify_window(&long, 0, 0, &TAG).map(|_| ()),
        Err(AoqError::BadMagic { got: 0 })
    );
    let short_but_big = {
        let mut w = vec![0u8; 70_000];
        w[0..4].copy_from_slice(&CONTINUATION.to_le_bytes());
        w[4..8].copy_from_slice(&META_SPAN_W64.to_le_bytes());
        w
    };
    // Header law refuses (BadMagic) before any length echo; the clamp is
    // exercised by the span-class refusal with an oversize span word.
    let mut spanned = short_but_big;
    spanned[4..8].copy_from_slice(&70_000u32.to_le_bytes());
    assert_eq!(
        verify_window(&spanned, 0, 0, &TAG).map(|_| ()),
        Err(AoqError::HeaderTooShort { got: u16::MAX })
    );
}

#[test]
fn token_over_cap_is_rejected() {
    let mut bytes = [0u8; 36];
    bytes[32..36].copy_from_slice(&(TOKEN_LINKS_CAP + 1).to_le_bytes());
    assert!(ResumptionToken::from_bytes(&bytes).is_none());
    bytes[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(ResumptionToken::from_bytes(&bytes).is_none());
    bytes[32..36].copy_from_slice(&TOKEN_LINKS_CAP.to_le_bytes());
    let t = ResumptionToken::from_bytes(&bytes).expect("at-cap token lawful");
    assert_eq!(t.links, TOKEN_LINKS_CAP);
}
