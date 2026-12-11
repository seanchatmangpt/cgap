//! W3-01 / B54 court: the cgap-aoq KEM facade returns shared secrets inside
//! `Zeroizing`, so the storage is wiped on drop. Real ML-KEM-768 kernel.
//!
//! Method (mirrors l02_session_wipe_court): the secret lives in a
//! `ManuallyDrop` slot so its backing storage outlives the drop glue; the
//! test runs the real drop (`ManuallyDrop::drop`) and reads the same storage
//! back with a volatile read.
//!
//! Red Witness: a control slot holding a bare `[u8; 32]` copy of the same
//! secret (exactly what the pre-B54 facade returned) is dropped the same way
//! and MUST still hold the secret. A wipe check that passes on the bare copy
//! would be vacuous. A second witness feeds a planted bare-return source
//! line to the static gate, which MUST refuse it.

use cgap_aoq::kem::{decapsulate, encapsulate_with_entropy, SharedSecret};
use cgap_crypto::kem as kernel;
use cgap_crypto::zeroize::Zeroizing;
use core::mem::ManuallyDrop;

fn keypair() -> ([u8; kernel::EK_LEN], [u8; kernel::DK_LEN]) {
    let mut ek = [0u8; kernel::EK_LEN];
    let mut dk = [0u8; kernel::DK_LEN];
    kernel::keygen(&[7u8; 32], &[9u8; 32], &mut ek, &mut dk);
    (ek, dk)
}

/// Compile-time type pin: only a `Zeroizing<[u8; 32]>` satisfies this.
fn pin(_: &Zeroizing<[u8; 32]>) {}

/// Read the 32 bytes behind a `ManuallyDrop` slot after its drop glue ran.
fn read_back<T>(slot: &ManuallyDrop<T>, offset_of_array: impl Fn(&T) -> *const u8) -> [u8; 32] {
    let p = offset_of_array(&**slot);
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        // SAFETY: the slot is a live stack allocation owned by the caller;
        // ManuallyDrop::drop ran destructors but did not free the storage.
        *b = unsafe { core::ptr::read_volatile(p.add(i)) };
    }
    out
}

#[test]
fn return_types_are_zeroizing() {
    let (ek, dk) = keypair();
    let (ct, ss) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    pin(&ss);
    let dec = decapsulate(1, &dk, &ct).expect("decaps");
    pin(&dec);
    let _alias: &SharedSecret = &dec;
    assert_eq!(*dec, *ss, "roundtrip secret must agree through Deref");
    assert_ne!(*ss, [0u8; 32], "secret must be live before drop");
}

#[test]
fn encaps_and_decaps_secrets_are_zeroed_on_drop() {
    let (ek, dk) = keypair();
    let (ct, ss_enc) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    let ss_dec = decapsulate(1, &dk, &ct).expect("decaps");
    assert_eq!(*ss_enc, *ss_dec);
    let live = *ss_dec;
    assert_ne!(live, [0u8; 32]);

    for secret in [ss_enc, ss_dec] {
        let mut slot = ManuallyDrop::new(secret);
        assert_eq!(read_back(&slot, |s| (&**s).as_ptr()), live, "live before drop");
        // SAFETY: dropped exactly once; storage read back afterwards only.
        unsafe { ManuallyDrop::drop(&mut slot) };
        assert_eq!(
            read_back(&slot, |s| (&**s).as_ptr()),
            [0u8; 32],
            "shared secret storage must be zero after drop"
        );
    }
}

/// Red Witness: the bare `[u8; 32]` the old facade returned is NOT wiped by
/// the same drop sequence, so the zero check above is non-vacuous.
#[test]
fn red_witness_bare_array_survives_drop() {
    let (ek, _dk) = keypair();
    let (_ct, ss) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    let bare: [u8; 32] = *ss;
    assert_ne!(bare, [0u8; 32]);
    let mut slot = ManuallyDrop::new(bare);
    // SAFETY: dropped exactly once; a [u8; 32] has no drop glue.
    unsafe { ManuallyDrop::drop(&mut slot) };
    assert_eq!(
        read_back(&slot, |s| s.as_ptr()),
        bare,
        "RED WITNESS: a bare array keeps the secret; the wipe check can fail"
    );
}

/// Undropped Zeroizing control: two `Zeroizing` secrets built from the same
/// encapsulation; one is dropped, the other is held in a `ManuallyDrop` slot
/// that is never dropped. The same read path must see zeros in the first and
/// the full secret in the second, so a read that always returns zeros (or a
/// drop that wipes shared storage) cannot pass.
#[test]
fn undropped_zeroizing_control_keeps_secret_while_dropped_twin_is_wiped() {
    let (ek, dk) = keypair();
    let (ct, ss_enc) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    let twin = decapsulate(1, &dk, &ct).expect("decaps");
    let live = *ss_enc;
    assert_ne!(live, [0u8; 32]);
    assert_eq!(*twin, live);

    let mut dropped = ManuallyDrop::new(twin);
    let control = ManuallyDrop::new(ss_enc); // never dropped
    // SAFETY: dropped exactly once; storage read back afterwards only.
    unsafe { ManuallyDrop::drop(&mut dropped) };
    assert_eq!(read_back(&dropped, |s| (&**s).as_ptr()), [0u8; 32], "dropped twin must be wiped");
    assert_eq!(
        read_back(&control, |s| (&**s).as_ptr()),
        live,
        "RED WITNESS: undropped Zeroizing control must still hold the secret"
    );
}

/// Static gate: no `pub fn` in the facade returns a bare `[u8; 32]` secret.
/// `Ok(())` iff the source has no bare-secret return.
fn bare_return_verdict(src: &str) -> Result<(), String> {
    for (n, line) in src.lines().enumerate() {
        let l = line.trim();
        if l.starts_with("//") {
            continue;
        }
        let bare = l.contains("Result<[u8; 32], AoqError>")
            || l.contains("[u8; kernel::CT_LEN], [u8; 32])")
            || l.contains("[u8; 32]), AoqError>");
        if bare {
            return Err(format!("line {}: bare [u8; 32] secret return: {l}", n + 1));
        }
    }
    if !src.contains("Zeroizing") {
        return Err("kem.rs does not mention Zeroizing".into());
    }
    Ok(())
}

#[test]
fn static_gate_accepts_real_source_and_refuses_planted_fault() {
    let src = include_str!("../src/kem.rs");
    assert_eq!(bare_return_verdict(src), Ok(()), "real kem.rs must pass");

    // Red Witness: plant the pre-B54 signature; the gate must fire.
    let planted = src.replace("Result<SharedSecret, AoqError>", "Result<[u8; 32], AoqError>");
    assert_ne!(planted, src, "plant must change the source");
    assert!(
        bare_return_verdict(&planted).is_err(),
        "RED WITNESS: planted bare return must be refused"
    );

    let planted_enc = src.replace(
        "[u8; kernel::CT_LEN], SharedSecret)",
        "[u8; kernel::CT_LEN], [u8; 32])",
    );
    assert_ne!(planted_enc, src);
    assert!(bare_return_verdict(&planted_enc).is_err());
}
