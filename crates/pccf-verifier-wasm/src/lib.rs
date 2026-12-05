//! `pccf-verifier-wasm` — client/edge verifier for the 736-byte PCCf frame.
//!
//! # Why this crate exists
//!
//! `graphlaw.wasm` is ~63 MB because `frozen-duckdb` is unconditionally linked
//! (graphlaw `Cargo.toml` repo law: DuckDB is not a cargo feature). Browser and
//! edge hosts must not ship that artifact for a 736-byte envelope check.
//!
//! Server-side admission is not implemented in graphlaw: `/Users/sac/graphlaw/src/pccf.rs`
//! holds only the 736-byte layout/length check (`parse_pccf`); the `admit_pccf` stub
//! was removed. This crate is the thin client twin of that length/layout check.
//!
//! # Decision: standalone crate, not inside `cgap-ocel2`
//!
//! `cgap-ocel2` path-depends on `cgap-ffi` / `cgap-arrow` / `cgap-parquet` /
//! `cgap-blake3` / `cgap-p28`. That surface cannot hit the `<250 KB` wasm
//! budget. Marking SoT remains in those crates; this verifier only reads the
//! `u64` marking field from the wire header.
//!
//! Stub uses `std` for host courts + wasm-bindgen. A later `no_std` + wee_alloc
//! pass is allowed only if the measured `*.wasm` stays under 250 000 bytes.

#![forbid(unsafe_code)]

use wasm_bindgen::prelude::wasm_bindgen;

pub mod envelope;

pub use envelope::{
    compute_envelope_digest, seal_envelope, PccfVerifyRefusal, PccfView, PCCF_BULLETPROOF_LEN,
    PCCF_DIGEST_DOMAIN, PCCF_HEADER_LEN, PCCF_LEN, PCCF_MAGIC,
};

/// JS/wasm-bindgen entry: `Ok(())` or a stable refusal string.
#[wasm_bindgen(js_name = verifyPccfEnvelope)]
pub fn verify_pccf_envelope(bytes: &[u8]) -> Result<(), String> {
    envelope::verify_envelope(bytes).map_err(|e| match e {
        PccfVerifyRefusal::BadLength { got } => {
            format!("PCCF-R01 BadLength got={got} want={PCCF_LEN}")
        }
        PccfVerifyRefusal::BadMagic => "PCCF-R02 BadMagic".to_string(),
        PccfVerifyRefusal::BadDigest => "PCCF-R03 BadDigest".to_string(),
    })
}

/// Seal a 736-byte PCCf envelope (writes magic header + BLAKE3 digest) and return it.
#[wasm_bindgen(js_name = sealPccfEnvelope)]
pub fn seal_pccf_envelope(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() != PCCF_LEN {
        return Err(format!(
            "PCCF-R01 BadLength got={} want={PCCF_LEN}",
            bytes.len()
        ));
    }
    let mut frame = [0u8; PCCF_LEN];
    frame.copy_from_slice(bytes);
    envelope::seal_envelope(&mut frame);
    Ok(frame.to_vec())
}

/// Constant for hosts that want the pinned length without parsing.
#[wasm_bindgen(js_name = pccfLen)]
pub fn pccf_len() -> usize {
    PCCF_LEN
}
