//! W316 court (V2611-4268): the bridge KDF never yields a silent zero key.
//!
//! - A real handshake through `BridgeKem` (real ML-KEM-768 + chatman KDF)
//!   succeeds with non-zero, direction-split keys: the lawful session.rs
//!   KDF inputs (EK_BYTES = 1184, CT_BYTES = 1088, 10-part fingerprint)
//!   fit the bridge stack bound.
//! - An oversize input is a typed `KdfFault::InputTooLarge`, and the
//!   infallible trait path returns the all-zero REFUSED sentinel.
//! - `Session::step` treats that sentinel as `KemRefused { op: 2 }` and
//!   aborts the handshake with no state mutation.
//!
//! Anti-vacuity: shrinking `KDF_BUF_MAX` back to the old 8x40 bound makes
//! the handshake test fail with `KemRefused { op: 2 }`; removing
//! `kdf_checked` in session.rs makes the sentinel test install a zero key.

use cgap_aoq::codec;
use cgap_aoq::header::{AoqHeader, SIZE_BYTES};
use cgap_aoq::session::{
    self as sess, FrameKind, KemSeam, Session, SessionError, SessionState, CT_BYTES, EK_BYTES,
    SS_BYTES,
};
use cgap_ffi::aoq_bridge::{bridge_kdf, BridgeKem, KdfFault, OsEntropy};

const KEY: [u8; 32] = [0x42; 32];
const EPOCH: u16 = 1;
const KEY_ID: u64 = 0xA0_71;

fn ek_frame(ek: &[u8; EK_BYTES]) -> Vec<u8> {
    let mut buf = vec![0u8; SIZE_BYTES + 1 + EK_BYTES];
    let h = AoqHeader::new(EPOCH, KEY_ID, 0, 0);
    codec::encode(&h, &mut buf).expect("encode");
    buf[SIZE_BYTES] = FrameKind::HandshakeEk.id();
    buf[SIZE_BYTES + 1..].copy_from_slice(ek);
    buf
}

/// Hand-written real `KemSeam`: real ML-KEM via `BridgeKem`, but `kdf`
/// always refuses (returns the REFUSED sentinel).
struct RefusingKdf(BridgeKem);

impl KemSeam for RefusingKdf {
    fn encapsulate(
        &self,
        ek: &[u8; EK_BYTES],
    ) -> Result<([u8; CT_BYTES], [u8; SS_BYTES]), SessionError> {
        self.0.encapsulate(ek)
    }

    fn decapsulate(&self, dk: &[u8], ct: &[u8; CT_BYTES]) -> Result<[u8; SS_BYTES], SessionError> {
        self.0.decapsulate(dk, ct)
    }

    fn kdf(&self, _parts: &[&[u8]]) -> [u8; 32] {
        [0u8; 32]
    }
}

#[test]
fn real_handshake_through_bridge_has_nonzero_keys() {
    let bridge = BridgeKem::new(KEY, OsEntropy);
    let (ek, _dk) = bridge.keypair().expect("entropy");
    let mut s = Session::new(&bridge, EPOCH, KEY_ID, 0);
    let buf = ek_frame(&ek);
    let frame = sess::parse_frame(&buf).expect("parse");
    s.step(&frame)
        .expect("lawful handshake must not hit KDF refusal");
    assert_eq!(s.state(), SessionState::HandshakeWait);
    assert_ne!(*s.send_key_ref(), [0u8; 32]);
    assert_ne!(*s.recv_key_ref(), [0u8; 32]);
    assert_ne!(s.send_key_ref(), s.recv_key_ref(), "direction split");
    assert_ne!(s.transcript(), [0u8; 32]);
    assert_ne!(
        s.fingerprint(),
        [0u8; 32],
        "10-part fingerprint fits the bound"
    );
}

#[test]
fn max_lawful_inputs_fit_bridge_bound() {
    let ek = [0xA5u8; EK_BYTES];
    let ct = [0x5Au8; CT_BYTES];
    let h = [3u8; 32];
    let digest = bridge_kdf(&KEY, &[sess::CTX_CONFIRM, &h, &h, &ct]).expect("confirm");
    assert_ne!(digest, [0u8; 32]);
    let digest = bridge_kdf(&KEY, &[sess::CTX_TRANSCRIPT, &ek, &h, &[0u8; 2]]).expect("transcript");
    assert_ne!(digest, [0u8; 32]);
}

#[test]
fn oversize_input_is_refused_never_silent_zero_key() {
    let big = [0u8; 8192];
    assert_eq!(bridge_kdf(&KEY, &[&big]), Err(KdfFault::InputTooLarge));
    let bridge = BridgeKem::new(KEY, OsEntropy);
    assert_eq!(bridge.kdf(&[&big]), [0u8; 32], "REFUSED sentinel, no panic");
}

#[test]
fn session_aborts_on_kdf_sentinel_without_mutation() {
    let inner = BridgeKem::new(KEY, OsEntropy);
    let (ek, _dk) = inner.keypair().expect("entropy");
    let kem = RefusingKdf(inner);
    let mut s = Session::new(&kem, EPOCH, KEY_ID, 0);
    let before = (
        s.state(),
        *s.send_key_ref(),
        *s.recv_key_ref(),
        s.transcript(),
        s.ordinal(),
    );
    let buf = ek_frame(&ek);
    let frame = sess::parse_frame(&buf).expect("parse");
    assert_eq!(s.step(&frame), Err(SessionError::KemRefused { op: 2 }));
    let after = (
        s.state(),
        *s.send_key_ref(),
        *s.recv_key_ref(),
        s.transcript(),
        s.ordinal(),
    );
    assert_eq!(before, after, "refusal must not mutate the session");
    assert_eq!(s.state(), SessionState::HandshakeInit);
}
