//! Fresh-entropy court for the cgap-aoq KEM facade: `m` is caller-supplied,
//! never derived from the public key. Real ML-KEM-768 kernel, no mocks.
//! Anti-vacuity: re-deriving `m` from `ek` inside the facade would make the
//! two-different-m leg produce equal ciphertexts and fail.

use cgap_aoq::kem::{decapsulate, encapsulate_with_entropy};
use cgap_crypto::kem as kernel;

#[test]
fn fresh_m_governs_ciphertext_and_roundtrips() {
    let mut ek = [0u8; kernel::EK_LEN];
    let mut dk = [0u8; kernel::DK_LEN];
    kernel::keygen(&[7u8; 32], &[9u8; 32], &mut ek, &mut dk);

    let m1 = [1u8; 32];
    let m2 = [2u8; 32];
    let (ct1, ss1) = encapsulate_with_entropy(1, &ek, &m1).expect("encaps m1");
    let (ct1b, ss1b) = encapsulate_with_entropy(1, &ek, &m1).expect("encaps m1 again");
    let (ct2, ss2) = encapsulate_with_entropy(1, &ek, &m2).expect("encaps m2");

    assert_eq!(ct1, ct1b, "same (ek, m) must be byte-identical");
    assert_eq!(ss1, ss1b);
    assert_ne!(ct1, ct2, "different m must give different ciphertext");
    assert_ne!(ss1, ss2, "different m must give different shared secret");

    assert_eq!(decapsulate(1, &dk, &ct1).expect("decaps 1"), ss1);
    assert_eq!(decapsulate(1, &dk, &ct2).expect("decaps 2"), ss2);
}
