//! L19 / R3-02: `SignKeyInternal` wipes its secret fields on drop.

use cgap_crypto::mldsa::{SignKeyInternal, K, N};
use core::mem::{size_of, ManuallyDrop};

#[test]
fn sign_key_is_zeroed_after_drop() {
    let xi = [0x5Au8; 32];
    let t0 = [[0x1234i32; N]; K];
    let mut sk = ManuallyDrop::new(SignKeyInternal::from_seed_and_t0(&xi, t0));

    // Non-vacuity: before drop the secret material is non-zero.
    assert!(sk.rho.iter().any(|&b| b != 0));
    assert!(sk.k_seed.iter().any(|&b| b != 0));
    assert!(sk.t0.iter().flatten().any(|&c| c != 0));

    let ptr: *mut SignKeyInternal = &mut *sk;
    // SAFETY: `ptr` points to a live, initialized value held in ManuallyDrop,
    // so the storage stays valid after drop_in_place; the value is never
    // used or dropped again, and the post-drop read is of plain integer bytes
    // within the allocation (observation of the wipe, not a use of the value).
    let bytes = unsafe {
        core::ptr::drop_in_place(ptr);
        core::slice::from_raw_parts(ptr as *const u8, size_of::<SignKeyInternal>())
    };
    assert!(
        bytes.iter().all(|&b| b == 0),
        "secret key bytes survived drop"
    );
}
