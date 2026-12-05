//! Session pin wiring court: the handshake verifies the peer fingerprint
//! against a configured [`PinTable`]. Matching pin admits, mismatched pin
//! refuses typed with the session byte-identical. Anti-vacuity: the
//! mismatch leg uses the same table, key id and code path as the admit
//! leg and differs only in the encapsulation key.

use cgap_aoq::codec;
use cgap_aoq::header::AoqHeader;
use cgap_aoq::pin_table::PinTable;
use cgap_aoq::session::{
    parse_frame, FrameKind, KemSeam, Session, SessionError, SessionState, CT_BYTES, EK_BYTES,
    SS_BYTES,
};

fn mix32(parts: &[&[u8]]) -> [u8; 32] {
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    let mut b: u64 = 0x9e37_79b9_7f4a_7c15;
    for part in parts {
        for &byte in *part {
            a ^= u64::from(byte);
            a = a.wrapping_mul(0x100_0000_01b3);
            b = (b ^ (u64::from(byte) | 1)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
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
        for i in 0..CT_BYTES {
            ct[i] = chunk[i % 32];
            if i % 32 == 31 {
                chunk = mix32(&[b"cgap-test/ct2", &chunk]);
            }
        }
        Ok((ct, ss))
    }

    fn decapsulate(
        &self,
        _dk: &[u8],
        _ct: &[u8; CT_BYTES],
    ) -> Result<[u8; SS_BYTES], SessionError> {
        Err(SessionError::KemRefused { op: 1 })
    }

    fn kdf(&self, parts: &[&[u8]]) -> [u8; 32] {
        mix32(parts)
    }
}

const KEM: TestKem = TestKem;
const KEY_ID: u64 = 7;

fn ek_frame(seed: u8) -> Vec<u8> {
    let mut ek = [seed; EK_BYTES];
    ek[1183] = seed ^ 0xa5;
    let mut buf = vec![0u8; 64 + 1 + EK_BYTES];
    codec::encode(&AoqHeader::new(0, KEY_ID, 0, 0), &mut buf).unwrap();
    buf[64] = FrameKind::HandshakeEk.id();
    buf[65..].copy_from_slice(&ek);
    buf
}

/// Drive the handshake: Ek step then the session's own Finish emission.
fn handshake(s: &mut Session<'_, TestKem>, seed: u8) -> Result<(), SessionError> {
    s.step(&parse_frame(&ek_frame(seed)).unwrap())?;
    let mut fin = vec![0u8; 64 + 1 + 1104];
    s.emit_finish(&mut fin).unwrap();
    s.step(&parse_frame(&fin).unwrap())
}

#[test]
fn matching_pin_admits_mismatched_pin_refused() {
    let mut table = PinTable::new();

    // First use: TOFU records the pin and admits.
    {
        let mut s = Session::new(&KEM, 0, KEY_ID, 0).with_pin_table(&mut table);
        handshake(&mut s, 1).unwrap();
        assert_eq!(s.state(), SessionState::Established);
    }
    assert_eq!(table.len(), 1);
    let pinned = table.pin_for(KEY_ID).expect("pin recorded");

    // Same peer identity again: matching pin admits.
    {
        let mut s = Session::new(&KEM, 0, KEY_ID, 0).with_pin_table(&mut table);
        handshake(&mut s, 1).unwrap();
        assert_eq!(s.state(), SessionState::Established);
    }

    // Different transcript under the same key id: pin mismatch refused,
    // session unchanged, table unchanged.
    {
        let mut s = Session::new(&KEM, 0, KEY_ID, 0).with_pin_table(&mut table);
        s.step(&parse_frame(&ek_frame(2)).unwrap()).unwrap();
        let mut fin = vec![0u8; 64 + 1 + 1104];
        s.emit_finish(&mut fin).unwrap();
        let fp = s.fingerprint();
        let err = s.step(&parse_frame(&fin).unwrap()).unwrap_err();
        assert_eq!(err, SessionError::PinRefused);
        assert_eq!(s.state(), SessionState::HandshakeWait);
        assert_eq!(s.fingerprint(), fp, "pin refusal mutated the session");
    }
    assert_eq!(table.pin_for(KEY_ID), Some(pinned));
    assert_eq!(table.len(), 1);
}

#[test]
fn no_table_default_admits_unchanged() {
    let mut s = Session::new(&KEM, 0, KEY_ID, 0);
    handshake(&mut s, 2).unwrap();
    assert_eq!(s.state(), SessionState::Established);
}
