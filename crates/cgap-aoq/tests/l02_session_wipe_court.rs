//! L02-cgap court: `Session` traffic keys are wiped when the session drops.
//!
//! Chicago: a REAL handshake (hash-based `KemSeam` hand-written collaborator,
//! the same construction `session_courts.rs` uses) drives the session to
//! Established so `send_key`/`recv_key` hold derived, non-zero material. The
//! session lives in a `ManuallyDrop` slot so its backing storage survives the
//! drop: the court locates each key inside the struct's own bytes, runs the
//! real `Drop` glue (`ManuallyDrop::drop`), then reads the same storage back
//! through a raw pointer and asserts the key bytes are zero.
//!
//! Red Witness (planted fault, in-test): an identical second session that is
//! NEVER dropped must still hold its key bytes at the same offsets. That
//! proves the scan reads live storage and that the zero observed after the
//! drop is caused by the wipe, not by a stale or wrong read. On the
//! pre-L02 code (no `Drop` on `Session`) the post-drop assertion fails
//! because `ManuallyDrop::drop` runs no wipe and the keys stay resident.
//!
//! Disclosure: the scan reads the whole struct as bytes with
//! `read_volatile`; padding bytes are read as `u8` (unspecified but
//! initialised-in-practice stack memory). Only the located 32-byte key
//! windows are asserted.

use cgap_aoq::codec;
use cgap_aoq::header::AoqHeader;
use cgap_aoq::session::{
    confirm_tag, derive, parse_frame, transcript_tag, FrameKind, KemSeam, Session, SessionError,
    SessionState, CTX_HANDSHAKE, CTX_RECV, CT_BYTES, EK_BYTES, FINISH_BODY_BYTES, SS_BYTES,
};
use core::mem::{size_of, ManuallyDrop};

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

const KEM: TestKem = TestKem;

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

/// Byte offsets inside the session struct where `needle` (32 bytes) sits.
fn find_offsets(base: *const u8, size: usize, needle: &[u8; 32]) -> Vec<usize> {
    let mut hits = Vec::new();
    for off in 0..=size - 32 {
        let mut all = true;
        for (i, want) in needle.iter().enumerate() {
            // SAFETY: base..base+size is the live storage of one Session.
            let got = unsafe { core::ptr::read_volatile(base.add(off + i)) };
            if got != *want {
                all = false;
                break;
            }
        }
        if all {
            hits.push(off);
        }
    }
    hits
}

fn window_is_zero(base: *const u8, off: usize) -> bool {
    (0..32).all(|i| {
        // SAFETY: off + 32 <= size_of::<Session>(); storage still allocated
        // (ManuallyDrop slot), only its contents were dropped.
        unsafe { core::ptr::read_volatile(base.add(off + i)) == 0 }
    })
}

#[test]
fn session_keys_are_zeroed_in_backing_storage_on_drop() {
    let size = size_of::<Session<'static, TestKem>>();

    // Control: identical session, never dropped.
    let mut control = ManuallyDrop::new(established(1));
    let control_send = *control.send_key_ref();
    let control_recv = *control.recv_key_ref();
    assert_ne!(control_send, [0u8; 32], "handshake derived a send key");
    assert_ne!(control_recv, [0u8; 32], "handshake derived a recv key");
    assert_ne!(control_send, control_recv, "direction-split keys differ");
    let control_base = &mut *control as *mut Session<'static, TestKem> as *const u8;
    let c_send = find_offsets(control_base, size, &control_send);
    let c_recv = find_offsets(control_base, size, &control_recv);
    assert_eq!(c_send.len(), 1, "send_key resident exactly once: {c_send:?}");
    assert_eq!(c_recv.len(), 1, "recv_key resident exactly once: {c_recv:?}");

    // Subject: same construction, then the real Drop glue.
    let mut slot = ManuallyDrop::new(established(1));
    assert_eq!(*slot.send_key_ref(), control_send, "deterministic handshake");
    let base = &mut *slot as *mut Session<'static, TestKem> as *const u8;
    let s_send = find_offsets(base, size, &control_send);
    let s_recv = find_offsets(base, size, &control_recv);
    assert_eq!((s_send.len(), s_recv.len()), (1, 1), "keys resident pre-drop");
    assert!(!window_is_zero(base, s_send[0]) && !window_is_zero(base, s_recv[0]));

    // SAFETY: `slot` is dropped exactly once and never used as a value again;
    // only raw reads of its (still allocated) storage follow.
    unsafe { ManuallyDrop::drop(&mut slot) };

    assert!(
        window_is_zero(base, s_send[0]),
        "send_key bytes survived Session drop at offset {}",
        s_send[0]
    );
    assert!(
        window_is_zero(base, s_recv[0]),
        "recv_key bytes survived Session drop at offset {}",
        s_recv[0]
    );

    // Red Witness: the undropped control still holds its keys, so the zero
    // above is the wipe, not a bad read.
    assert!(
        !window_is_zero(control_base, c_send[0]) && !window_is_zero(control_base, c_recv[0]),
        "control session lost its keys without a drop: scan is not reading live storage"
    );
    assert_eq!(*control.send_key_ref(), control_send);
}
