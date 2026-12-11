//! W3-02 / B55 court: aoq4_kdf wipes its secret-bearing intermediates.
//!
//! 1. Known-answer regression (RFC 4231 HMAC-SHA-512 cases 1, 2, 6; HKDF block
//!    structure) proves the zeroizing refactor kept outputs byte-identical.
//! 2. Observed wipe: a `Sha512` that absorbed key material is dropped in place
//!    (`ManuallyDrop` + `drop_in_place`) and its bytes are re-read with
//!    `read_volatile`; only struct padding may remain nonzero.
//! 3. Source gate: each intermediate that cannot be observed from outside
//!    (key block, ipad, opad, inner digest, T block, schedule, compress copy)
//!    must be declared `Zeroizing`; the scanner is proven non-vacuous by
//!    running it on a planted-fault copy of the source.
//!
//! UNOBSERVABLE honestly: the HMAC/HKDF stack locals (`k`, `ipad`, `opad`,
//! `inner_d`, `t`, `w`) die with their frames; reading a dead frame is
//! undefined, so for those the source gate is the only witness. The array
//! returned by `hmac_sha512` / `hkdf_extract_sha512` is a plain copy owned by
//! the caller; `hkdf_extract_sha512_z` returns the wiped-on-drop form.

use cgap_aoq::aoq4_kdf::*;
use std::mem::{size_of, ManuallyDrop};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

const SRC: &str = include_str!("../src/aoq4_kdf.rs");

#[test]
fn rfc4231_hmac_sha512_known_answers() {
    assert_eq!(
        hex(&hmac_sha512(&[0x0b; 20], b"Hi There")),
        "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cde\
         daa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854"
    );
    assert_eq!(
        hex(&hmac_sha512(b"Jefe", b"what do ya want for nothing?")),
        "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea250554\
         9758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"
    );
    // Case 6: key longer than the block (hash-the-key path).
    assert_eq!(
        hex(&hmac_sha512(
            &[0xaa; 131],
            b"Test Using Larger Than Block-Size Key - Hash Key First"
        )),
        "80b24263c7c1a3ebb71493c1dd7be8b49b46d1f41b4aeec1121b013783f8f352\
         6b56d037e05f2598bd0fd2215d6a1e5295e64f73f63f0aec8b915a985d786598"
    );
}

#[test]
fn hkdf_blocks_follow_rfc5869_structure() {
    let ikm = [0x0bu8; 22];
    let salt: Vec<u8> = (0u8..13).collect();
    let info = b"w3-02 info";
    let prk = hkdf_extract_sha512(&salt, &ikm);
    assert_eq!(prk, hmac_sha512(&salt, &ikm), "extract is HMAC(salt, ikm)");
    assert_eq!(prk, *hkdf_extract_sha512_z(&salt, &ikm), "wrapped PRK is byte-identical");
    // empty salt == HashLen zero bytes
    assert_eq!(hkdf_extract_sha512(b"", &ikm), hmac_sha512(&[0u8; 64], &ikm));

    let mut okm = vec![0u8; 150];
    hkdf_expand_sha512(&prk, info, &mut okm).unwrap();
    let mut m1 = info.to_vec();
    m1.push(1);
    let t1 = hmac_sha512(&prk, &m1);
    assert_eq!(&okm[..64], &t1[..]);
    let mut m2 = t1.to_vec();
    m2.extend_from_slice(info);
    m2.push(2);
    let t2 = hmac_sha512(&prk, &m2);
    assert_eq!(&okm[64..128], &t2[..]);
    let mut m3 = t2.to_vec();
    m3.extend_from_slice(info);
    m3.push(3);
    let t3 = hmac_sha512(&prk, &m3);
    assert_eq!(&okm[128..], &t3[..22]);
}

/// Bytes of `*p` that are not struct padding, read volatilely.
fn nonzero_bytes(p: *const Sha512) -> usize {
    let base = p as *const u8;
    (0..size_of::<Sha512>())
        // SAFETY: the value is still live storage (ManuallyDrop); u8 reads.
        .filter(|&i| unsafe { core::ptr::read_volatile(base.add(i)) } != 0)
        .count()
}

#[test]
fn sha512_state_is_wiped_on_drop() {
    // Fields: h 64 + buf 128 + fill usize + total u128; the rest is padding.
    let padding = size_of::<Sha512>() - (64 + 128 + size_of::<usize>() + 16);
    let mut h = ManuallyDrop::new(Sha512::new());
    // Absorb an HMAC-style key-derived block plus a partial tail so both the
    // chaining state and the buffered block hold secret-derived bytes.
    h.update(&[0xA5u8 ^ 0x36; 128]);
    h.update(&[0xC3u8; 77]);
    let before = nonzero_bytes(&*h as *const Sha512);
    assert!(before >= 100, "non-vacuity: state holds secret bytes ({before})");
    // SAFETY: dropped exactly once; storage stays valid under ManuallyDrop.
    unsafe { ManuallyDrop::drop(&mut h) };
    let after = nonzero_bytes(&*h as *const Sha512);
    assert!(
        after <= padding,
        "Sha512 not wiped on drop: {after} nonzero bytes > {padding} padding bytes"
    );
}

/// Declaration lines that must carry `Zeroizing` (unobservable intermediates).
const MUST_WRAP: [&str; 9] = [
    "let mut k = Zeroizing::new(",
    "let kd = Zeroizing::new(sha512(key))",
    "let mut ipad = Zeroizing::new(",
    "let mut opad = Zeroizing::new(",
    "let inner_d = Zeroizing::new(",
    "let mut t = Zeroizing::new(",
    "let mut w = Zeroizing::new(",
    "let b = Zeroizing::new(self.buf)",
    "-> Zeroizing<[u8; 64]>",
];

fn unwrapped(src: &str) -> Vec<&'static str> {
    MUST_WRAP.iter().copied().filter(|m| !src.contains(m)).collect()
}

#[test]
fn intermediates_are_declared_zeroizing_and_gate_is_non_vacuous() {
    assert_eq!(unwrapped(SRC), Vec::<&str>::new(), "intermediate lost its Zeroizing wrapper");
    assert!(SRC.contains("impl Drop for Sha512"), "Sha512 lost its wipe-on-drop");

    // Red Witness: plant the fault (strip one wrapper) in a copy; gate must fire.
    let planted = SRC.replacen("let mut ipad = Zeroizing::new(", "let mut ipad = (", 1);
    assert_ne!(planted, SRC, "plant did not change the source");
    assert_eq!(unwrapped(&planted), vec!["let mut ipad = Zeroizing::new("], "gate failed to flip");
    let planted2 = SRC.replacen("let mut t = Zeroizing::new(", "let mut t = (", 1);
    assert_eq!(unwrapped(&planted2), vec!["let mut t = Zeroizing::new("]);
}
