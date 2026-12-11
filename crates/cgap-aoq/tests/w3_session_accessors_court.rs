//! W3-03 / B56 court: session key accessors and KEM/RNG seams no longer force
//! unwiped `Copy` secrets on callers.
//!
//! Chicago: a REAL handshake (hand-written hash-based `KemSeam`, the same
//! construction `l02_session_wipe_court.rs` uses) drives a session to
//! Established; assertions are on final state (types, addresses, bytes
//! read back from storage after the real `Drop` glue).
//!
//! Red Witness (in-test, non-vacuity):
//! 1. The `is_copy!` probe is applied to the LEGACY `send_key()` (raw
//!    `[u8; 32]`) and must say `true`; if the new accessors regressed to a
//!    raw array return the same probe flips them to `true` and the
//!    non-Copy assertions fail.
//! 2. An undropped control `Zeroizing` still holds its bytes, so the zero
//!    seen after drop is the wipe, not a bad read.

use cgap_aoq::codec;
use cgap_aoq::header::AoqHeader;
use cgap_aoq::session::{
    confirm_tag, derive, derive_wiped, parse_frame, transcript_tag, FrameKind, KemSeam,
    RandomnessSeam, Session, SessionError, SessionState, CTX_HANDSHAKE, CTX_RECV, CT_BYTES,
    EK_BYTES, FINISH_BODY_BYTES, SS_BYTES,
};
use core::marker::PhantomData;
use core::mem::{size_of, ManuallyDrop};

// ---- Copy probe (autoref specialization; true iff T: Copy) ----
struct Probe<T>(PhantomData<T>);
trait ViaCopy {
    fn is_copy(&self) -> bool {
        true
    }
}
impl<T: Copy> ViaCopy for Probe<T> {}
trait ViaOther {
    fn is_copy(&self) -> bool {
        false
    }
}
impl<T> ViaOther for &Probe<T> {}
fn probe<T>(_: &T) -> Probe<T> {
    Probe(PhantomData)
}
macro_rules! is_copy {
    ($e:expr) => {{
        let v = $e;
        (&probe(&v)).is_copy()
    }};
}

fn mix32(parts: &[&[u8]]) -> [u8; 32] {
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut b: u64 = 0x9e37_79b9_7f4a_7c15;
    for part in parts {
        for &byte in *part {
            a ^= byte as u64;
            a = a.wrapping_mul(0x100_0000_01b3);
            b = (b ^ ((byte as u64) | 1)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
    }
    let mut out = [0u8; 32];
    for (i, chunk) in out.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let v = if i % 2 == 0 {
            a.wrapping_add(i as u64)
        } else {
            b.wrapping_add(i as u64)
        };
        chunk.copy_from_slice(&v.to_le_bytes());
    }
    out
}

struct TestKem;
impl KemSeam for TestKem {
    fn encapsulate(
        &self,
        ek: &[u8; EK_BYTES],
    ) -> Result<([u8; CT_BYTES], [u8; SS_BYTES]), SessionError> {
        let ss = mix32(&[b"cgap-test/ss", ek]);
        let mut ct = [0u8; CT_BYTES];
        let mut chunk = mix32(&[b"cgap-test/ct", ek]);
        let mut i = 0;
        while i < CT_BYTES {
            ct[i] = chunk[i % 32];
            if i % 32 == 31 {
                chunk = mix32(&[b"cgap-test/ct2", &chunk]);
            }
            i += 1;
        }
        Ok((ct, ss))
    }

    fn decapsulate(&self, dk: &[u8], ct: &[u8; CT_BYTES]) -> Result<[u8; SS_BYTES], SessionError> {
        if dk.len() != EK_BYTES {
            return Err(SessionError::KemRefused { op: 1 });
        }
        let mut ek = [0u8; EK_BYTES];
        ek.copy_from_slice(dk);
        let (expect, ss) = self.encapsulate(&ek)?;
        if ct != &expect {
            return Err(SessionError::KemRefused { op: 1 });
        }
        Ok(ss)
    }

    fn kdf(&self, parts: &[&[u8]]) -> [u8; 32] {
        mix32(parts)
    }
}

/// Real (hand-written) randomness seam: constant non-zero entropy.
#[derive(Debug)]
struct FixedSeam;
impl RandomnessSeam for FixedSeam {
    fn fill32(&self) -> [u8; 32] {
        [0x5a; 32]
    }
}

static KEM: TestKem = TestKem;

fn ek_of(seed: u8) -> [u8; EK_BYTES] {
    let mut k = [seed; EK_BYTES];
    k[1183] = seed ^ 0xa5;
    k
}

fn established(seed: u8) -> Session<'static, TestKem> {
    let mut s = Session::new(&KEM, 0, 7, 0);
    let ek = ek_of(seed);

    let mut hs = vec![0u8; 64 + 1 + EK_BYTES];
    codec::encode(&AoqHeader::new(0, 7, 0, 0), &mut hs).unwrap();
    hs[64] = FrameKind::HandshakeEk.id();
    hs[65..].copy_from_slice(&ek);
    s.step(&parse_frame(&hs).unwrap()).unwrap();

    let (ct, ss) = KEM.encapsulate(&ek).unwrap();
    let transcript = transcript_tag(&KEM, &ek, &ss, 0);
    let hs_master = derive(&KEM, CTX_HANDSHAKE, &ss, &ek);
    let recv = KEM.kdf(&[CTX_RECV, &hs_master]);
    let tag = confirm_tag(&KEM, &recv, &transcript, &ct);
    let mut fin = vec![0u8; 64 + 1 + FINISH_BODY_BYTES];
    codec::encode(&AoqHeader::new(0, 7, 1, 0), &mut fin).unwrap();
    fin[64] = FrameKind::HandshakeFinish.id();
    fin[65..65 + CT_BYTES].copy_from_slice(&ct);
    fin[65 + CT_BYTES..].copy_from_slice(&tag);
    s.step(&parse_frame(&fin).unwrap()).unwrap();

    assert_eq!(s.state(), SessionState::Established);
    s
}

// The legacy accessor is deprecated (B56) but this court must still prove it
// is the raw-Copy witness the non-Copy assertions are measured against.
#[allow(deprecated)]
#[test]
fn wiped_accessors_are_not_copy_and_legacy_probe_is_live() {
    let s = established(1);
    // Red Witness: the probe sees the legacy raw array as Copy.
    assert!(
        is_copy!(s.send_key()),
        "probe is vacuous: legacy raw [u8;32] must read as Copy"
    );
    // The new owned accessors must NOT be Copy (Zeroizing wrapper).
    assert!(!is_copy!(s.send_key_wiped()), "send_key_wiped is Copy");
    assert!(!is_copy!(s.recv_key_wiped()), "recv_key_wiped is Copy");
    let (ct_ss, _) = (KEM.encapsulate_wiped(&ek_of(1)).unwrap(), ());
    assert!(!is_copy!(ct_ss.1), "encapsulate_wiped shared secret is Copy");
    assert!(!is_copy!(FixedSeam.fill32_wiped()), "fill32_wiped is Copy");
    assert!(
        !is_copy!(derive_wiped(&KEM, CTX_HANDSHAKE, &[1u8; 32], &ek_of(1))),
        "derive_wiped is Copy"
    );
}

// Legacy parity leg deliberately calls the deprecated accessors.
#[allow(deprecated)]
#[test]
fn wiped_and_borrowed_accessors_carry_the_same_key_bytes() {
    let s = established(2);
    assert_ne!(*s.send_key_ref(), [0u8; 32]);
    assert_ne!(*s.recv_key_ref(), [0u8; 32]);
    assert_ne!(s.send_key_ref(), s.recv_key_ref(), "direction split");
    assert_eq!(*s.send_key_wiped(), *s.send_key_ref());
    assert_eq!(*s.recv_key_wiped(), *s.recv_key_ref());
    assert_eq!(*s.send_key_wiped(), s.send_key(), "legacy parity");
    assert_eq!(*s.recv_key_wiped(), s.recv_key(), "legacy parity");
}

#[test]
fn borrowed_accessor_aliases_session_storage_wiped_copy_does_not() {
    let s = established(3);
    let base = &s as *const Session<'static, TestKem> as usize;
    let end = base + size_of::<Session<'static, TestKem>>();

    let sref = s.send_key_ref() as *const [u8; 32] as usize;
    let rref = s.recv_key_ref() as *const [u8; 32] as usize;
    assert!((base..end).contains(&sref), "send_key_ref points into the session");
    assert!((base..end).contains(&rref), "recv_key_ref points into the session");

    let copy = s.send_key_wiped();
    let cptr = &*copy as *const [u8; 32] as usize;
    // Red Witness: the copy lives outside the session's storage; if the
    // accessor aliased the session this containment would flip.
    assert!(
        !(base..end).contains(&cptr),
        "wiped copy must be distinct storage from the session"
    );
}

#[test]
fn wiped_key_copy_is_zero_in_storage_after_drop() {
    let s = established(4);
    let want = *s.send_key_ref();
    assert_ne!(want, [0u8; 32]);

    let control = ManuallyDrop::new(s.send_key_wiped());
    let mut slot = ManuallyDrop::new(s.send_key_wiped());
    let base = &**slot as *const [u8; 32] as *const u8;
    let cbase = &**control as *const [u8; 32] as *const u8;

    let read = |p: *const u8| -> [u8; 32] {
        let mut out = [0u8; 32];
        for (i, o) in out.iter_mut().enumerate() {
            // SAFETY: p..p+32 is inline storage of a live ManuallyDrop slot.
            *o = unsafe { core::ptr::read_volatile(p.add(i)) };
        }
        out
    };
    assert_eq!(read(base), want, "copy holds the key pre-drop");

    // SAFETY: slot dropped exactly once; only raw reads of its storage follow.
    unsafe { ManuallyDrop::drop(&mut slot) };

    assert_eq!(read(base), [0u8; 32], "wiped copy survived its drop");
    // Red Witness: the undropped control still holds the key.
    assert_eq!(read(cbase), want, "control lost its bytes: scan reads dead storage");
}

#[test]
fn seam_wiped_defaults_match_raw_seams() {
    let ek = ek_of(5);
    let (ct, ss) = KEM.encapsulate(&ek).unwrap();
    let (ct_w, ss_w) = KEM.encapsulate_wiped(&ek).unwrap();
    assert_eq!(ct, ct_w);
    assert_eq!(ss, *ss_w);
    let ss_d = KEM.decapsulate_wiped(&ek, &ct).unwrap();
    assert_eq!(ss, *ss_d);
    assert!(matches!(
        KEM.decapsulate_wiped(&ek[..10], &ct),
        Err(SessionError::KemRefused { op: 1 })
    ));
    assert_eq!(*FixedSeam.fill32_wiped(), FixedSeam.fill32());
    assert_eq!(
        *derive_wiped(&KEM, CTX_HANDSHAKE, &ss, &ek),
        derive(&KEM, CTX_HANDSHAKE, &ss, &ek),
        "derive_wiped is byte-identical to derive"
    );
}

// Debug formatting must never print traffic keys (skeptic W4-S1). Red Witness: the same check
// on a bare key array does contain the digits, proving the detector can fire.
#[test]
fn debug_formatting_redacts_traffic_keys() {
    let s = established(9);
    let send = *s.send_key_ref();
    assert_ne!(send, [0u8; 32], "fixture must hold a nonzero key");
    let shown = format!("{s:?}");
    assert!(shown.contains("<redacted>"), "{shown}");
    let needle = format!("{:?}", &send[..8]);
    let needle = needle.trim_start_matches('[').trim_end_matches(']').to_string();
    assert!(!shown.contains(&needle), "Debug leaked key bytes: {shown}");
    let bare = format!("{send:?}");
    assert!(bare.contains(&needle), "red witness: bare array must show the bytes");
}
