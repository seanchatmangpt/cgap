//! W56 regression court — ML-DSA-65 t0 fold decode (signing_key_from_dk).
//!
//! Defect (root-caused 2026-11-28, evidence in the lane receipt): Power2Round
//! lawfully yields t0 = +2^12; pack_t0's 13-bit stream stores (t0 + 2^12)
//! mod 2^13, folding +2^12 to byte value 0; signing_key_from_dk decoded 0 as
//! −2^12. `mldsa::sign` consumes the dk-decoded key while `verify` uses t1
//! from ek, so keys carrying a +2^12 t0 coefficient produced signatures their
//! own public key refused (fmam verify_multiparty 0xE503; W11 witnessed seed
//! [0x00;32] and [0x2B;32] with rnd [7u8;32]). Pre-fix scan on the probe
//! frame below: 32/64 (seed, rnd) combos failed for the two fold-bearing
//! seeds, 0/192 for fold-free siblings; a true-t0 signature verified where
//! the folded-key signature failed, with identical c_tilde and z.
//!
//! The fix remaps decoded −2^12 back to +2^12 in signing_key_from_dk (the
//! decode-side inverse of the fold; sk bytes unchanged, ACVP keyGen KAT
//! pinned). Anti-vacuity pin: `w56_w11_seeds_now_verify` asserts round-trip
//! success on (seed, rnd) combos that FAILED before the fix.

use cgap_crypto::mldsa::{
    compute_mu, cond_add_q, derive_key_seeds, expand_a_row_hat, expand_s_poly, intt_tomont, keygen,
    ntt, pointwise_montgomery, power2round, reduce32, sign, signing_key_from_dk, verify, K, L,
    MU_BYTES, N, PK_BYTES, SIG_BYTES, SK_BYTES, TR_BYTES,
};

/// Probe frame in the fmam PCCf shape (736 bytes, deterministic content).
fn probe_frame() -> [u8; 736] {
    let mut msg = [0u8; 736];
    for (i, b) in msg.iter_mut().enumerate() {
        *b = (i as u32 * 0x9E + 0x37) as u8;
    }
    msg
}

fn keypair(seed_byte: u8) -> ([u8; PK_BYTES], [u8; SK_BYTES]) {
    let seed = [seed_byte; 32];
    let mut ek = [0u8; PK_BYTES];
    let mut dk = [0u8; SK_BYTES];
    keygen(&seed, &mut ek, &mut dk);
    (ek, dk)
}

/// mu exactly as the fmam consumer derives it (tr from dk, then H(tr || M')).
fn mu_for(dk: &[u8; SK_BYTES], msg: &[u8]) -> [u8; MU_BYTES] {
    let tr: [u8; TR_BYTES] = dk[64..64 + TR_BYTES].try_into().expect("dk tr slice");
    compute_mu(&tr, msg)
}

/// Independent recomputation of keygen's internal t0 (before the byte fold),
/// mirroring `keygen` primitive-by-primitive — this is what gives the
/// round-trip court its teeth: the decoded sk must equal this exactly.
fn internal_t0(xi: &[u8; 32]) -> [[i32; N]; K] {
    let (rho, sigma, _k_seed) = derive_key_seeds(xi);
    let mut s1 = [[0i32; N]; L];
    let mut s2 = [[0i32; N]; K];
    for (j, p) in s1.iter_mut().enumerate() {
        expand_s_poly(&sigma, j as u16, p);
    }
    for (i, p) in s2.iter_mut().enumerate() {
        expand_s_poly(&sigma, L as u16 + i as u16, p);
    }
    let mut s1hat = [[0i32; N]; L];
    for (sh, p) in s1hat.iter_mut().zip(&s1) {
        *sh = *p;
        ntt(sh);
    }
    let mut mat = [[0i32; N]; K * L];
    let mut t0 = [[0i32; N]; K];
    for r in 0..K {
        for c in 0..L {
            expand_a_row_hat(&rho, ((r << 8) | c) as u16, &mut mat[r * L + c]);
        }
        let mut acc = [0i32; N];
        let mut term = [0i32; N];
        for j in 0..L {
            pointwise_montgomery(&mut term, &mat[r * L + j], &s1hat[j]);
            for (a, t) in acc.iter_mut().zip(&term) {
                *a += t;
            }
        }
        intt_tomont(&mut acc);
        for i2 in 0..N {
            let t = cond_add_q(reduce32(acc[i2] + s2[r][i2]));
            t0[r][i2] = power2round(t).1;
        }
    }
    t0
}

/// ANTI-VACUITY PIN: these exact (seed, rnd) combos produced sign(Ok) but
/// verify(false) on the unfixed crate (pre-fix scan receipt). Both W11
/// rnd observations ([7u8;32]) and the scan hit rnd [1u8;32] are pinned.
#[test]
fn w56_w11_seeds_now_verify() {
    let msg = probe_frame();
    for seed_byte in [0u8, 43] {
        let (ek, dk) = keypair(seed_byte);
        let mu = mu_for(&dk, &msg);
        for k in [7u8, 1] {
            let sig = sign(&dk, &mu, &[k; 32])
                .expect("seal must succeed (pre-fix failure was on verify, not sign)");
            assert!(
                verify(&ek, &mu, &sig),
                "seed [{seed_byte};32] rnd [{k};32]: signature must verify under its own key"
            );
        }
    }
}

/// The exact defect law, full seed-byte domain: the dk-decoded t0 must equal
/// keygen's internal t0 for every key (decode is the exact inverse of the
/// pack fold; −2^12 never appears because it is outside the lawful
/// Power2Round range).
#[test]
fn w56_decode_pack_roundtrip_all_seed_bytes() {
    for seed_byte in 0..=255u8 {
        let seed = [seed_byte; 32];
        let (_ek, dk) = keypair(seed_byte);
        let decoded = signing_key_from_dk(&dk);
        let internal = internal_t0(&seed);
        assert_eq!(
            decoded.t0, internal,
            "seed byte {seed_byte}: dk-decoded t0 must equal keygen internal t0"
        );
    }
}

/// Ten sibling seeds round-trip through seal/verify (includes seed byte 44,
/// which carries its own +2^12 fold position and therefore exercises the fix
/// on a third affected key).
#[test]
fn w56_ten_sibling_seeds_round_trip() {
    let msg = probe_frame();
    for seed_byte in [1u8, 2, 3, 7, 11, 42, 44, 255, 5, 9] {
        let (ek, dk) = keypair(seed_byte);
        let mu = mu_for(&dk, &msg);
        let sig = sign(&dk, &mu, &[7u8; 32]).expect("seal must succeed");
        assert!(
            verify(&ek, &mu, &sig),
            "sibling seed [{seed_byte};32]: signature must verify under its own key"
        );
    }
}

/// Hostile-input teeth: flipping any signature region still refuses.
#[test]
fn w56_flipped_signature_regions_refused() {
    let msg = probe_frame();
    let (ek, dk) = keypair(5); // fold-free sibling
    let mu = mu_for(&dk, &msg);
    let sig = sign(&dk, &mu, &[7u8; 32]).expect("seal must succeed");
    assert!(verify(&ek, &mu, &sig));

    // c_tilde region (bytes 0..48): flip one bit.
    let mut tampered = sig;
    tampered[17] ^= 0x10;
    assert!(!verify(&ek, &mu, &tampered), "flipped c_tilde must refuse");

    // z region (bytes 48..3248): flip one bit.
    let mut tampered = sig;
    tampered[1000] ^= 0x01;
    assert!(!verify(&ek, &mu, &tampered), "flipped z must refuse");

    // hint region (bytes 3248..3309): flip one bit.
    let mut tampered = sig;
    tampered[SIG_BYTES - 20] ^= 0x80;
    assert!(!verify(&ek, &mu, &tampered), "flipped hint must refuse");

    // zero hint count bytes (drop a hint position's count) must refuse.
    let mut tampered = sig;
    tampered[48 + 5 * 640] = tampered[48 + 5 * 640].wrapping_add(1);
    assert!(
        !verify(&ek, &mu, &tampered),
        "corrupt hint count must refuse"
    );
}

/// Wrong public key must refuse (sibling key, same frame).
#[test]
fn w56_wrong_public_key_refused() {
    let msg = probe_frame();
    let (_ek_other, dk) = keypair(5);
    let (ek_wrong, _dk_other) = keypair(6);
    let mu = mu_for(&dk, &msg);
    let sig = sign(&dk, &mu, &[7u8; 32]).expect("seal must succeed");
    assert!(
        !verify(&ek_wrong, &mu, &sig),
        "foreign public key must refuse"
    );
}
