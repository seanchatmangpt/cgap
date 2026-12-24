//! cgap-aoq — AoQ (Append-only Queue) kernel.
//!
//! Registration history (disclosed per fanout SLA law):
//! - `lib.rs` was absent at AB-7 lane start (AB-1 skeleton ownership);
//!   AB-7 created it minimally (error only), then AB-6 landed
//!   header.rs/codec.rs/generated_aoq_header_layout.rs alongside.
//! - Reconciled by AB-7 (this revision): ALL landed modules registered —
//!   AB-1 supersedes at integration.

#![no_std]
#![forbid(unsafe_code)]

// [2026-11-03 AB-7] chain.rs header-agnostic rewrite (R-H1) landed;
// re-registered by AB-7. Disclosed in ab-7-chain-session.md.
#[cfg(any(feature = "crypto", feature = "pqc"))]
pub mod aead;
pub mod bis_export_guard;
pub mod cbom_17_model;
pub mod chain;
pub mod cnsa2_allowlist;
pub mod codec;
pub mod cra_art14_sla;
pub mod dcat_uri_guard;
pub mod learned_hand_gate;
pub mod error;
pub mod generated_aoq_header_layout;
pub mod header;
#[cfg(any(feature = "crypto", feature = "pqc"))]
pub mod kem;
// session.rs landed (AB-7, 21:58); registration restored by AB-1.
#[cfg(any(feature = "crypto", feature = "pqc"))]
pub mod session;
// Q6 M2b (P-f scope): peer identity pin-table over the fp/2 fingerprint
// image; TOFU / Pinned / typed fail-closed refusal, no new deps.
pub mod pin_table;
// RX-4: reusable release-profile detector + anti-DCE fence (AF-25 axis 2
// loud-SKIP pattern + AF-10 G1b black_box, generalized).
pub mod profile_guard;
// AB-8 (PG-A2 wire seam): window verification + 5-segment scatter writer.
pub mod verify;
pub mod writer;
// ZP-21 (RFC-0089 §8.4): CBMQS qualification certificate types +
// canonical JSON emitters + issue/verify law, behind the `cert`
// feature. Zero dependencies; the BLAKE3 substrate is injected
// (`*_with` seam forms). alloc-using under the feature; the default
// embedded surface stays no-dep / no-alloc.
#[cfg(feature = "cert")]
pub mod rfc0089_certificate;
// L56 (v26.11.5): PQC composite-seal facade — typed delegation to
// cgap-crypto's pqc_seal kernel (R-K1: the crypto body stays in
// cgap-crypto; cgap-aoq hosts the facade only, zero crypto logic here).
// `pqc_seal` returns an owned buffer, so this surface is alloc-using and
// rides the `pqc` feature (same gating precedent as `cert`); the default
// embedded surface stays no-alloc / no_std.
#[cfg(any(feature = "pqc", feature = "aoq4-frame"))]
extern crate alloc;
#[cfg(feature = "pqc")]
pub mod pqc_seal;
// AOQ4 v26.12.8 (lane C02/C03): second implementation of the AOQ4 header + HKDF-SHA-512 and the
// nullifier directory store; differential courts pin them to fmam-aoq4. nullifier_dir_store is
// lane C03's file, declared here (integrate resolves).
pub mod aoq4_header;
pub mod aoq4_kdf;
// std-using (fs + fsync): rides the `nullifier-fs` feature like `cert`/`pqc`; default build stays core-only.
#[cfg(feature = "nullifier-fs")]
pub mod nullifier_dir_store;
// AOQ4 v26.12.8 KD-07 close (lane L-KD7C): second implementation of the frame
// layer — full refusal namespace, session key schedule, AES-256-GMAC, 4-state
// session automaton, seal/open — differentially pinned to fmam-aoq4's committed
// sealed-byte goldens (tests/aoq4_frame_differential_court.rs, cross-repo
// fail-closed read). Alloc + aes-gcm-using: rides the new `aoq4-frame` feature
// (same gating precedent as `cert`/`pqc`); the default embedded surface stays
// no_std / cgap-crypto-only. `admit_anchored` additionally needs the durable
// nullifier store, so it rides `nullifier-fs` too.
#[cfg(feature = "aoq4-frame")]
pub mod aoq4_refusal;
#[cfg(feature = "aoq4-frame")]
pub mod aoq4_keyschedule;
#[cfg(feature = "aoq4-frame")]
pub mod aoq4_gmac;
#[cfg(feature = "aoq4-frame")]
pub mod aoq4_session;
#[cfg(feature = "aoq4-frame")]
pub mod aoq4_frame;
