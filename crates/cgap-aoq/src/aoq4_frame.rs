// AOQ4 KD-07 close (lane L-KD7C): frame assembly, mirror of fmam-aoq4
// src/frame.rs — seal/open with ordered validation; the payload is released only
// after the GMAC verifies (fmam frame.rs:1-2 header law). Order:
// length/alignment -> header decode -> state -> seq/epoch -> anchor SHA-512 -> GMAC.
// Header/anchor/flag/KDF primitives come from the landed cgap aoq4_header.rs /
// aoq4_kdf.rs (reused, not reimplemented); the GMAC is the pinned aes-gcm 0.11.1.
// NOT mirrored (disclosed): fmam frame.rs:270-280 verify_frame_pccf — cgap-aoq
// has no pccf_v2 module and pccf is outside this lane's lease; the E58C code
// exists in the closed refusal namespace so the wire vocabulary is unchanged.
use crate::aoq4_gmac::{frame_iv, gmac_tag, gmac_verify};
use crate::aoq4_header::{
    ANCHOR_LEN, FLAG_REFUSAL_FRAME, FLAG_SHA512_ANCHOR, HOT_LEN, Aoq4AnchorHeader, Aoq4HotHeader,
    check_flags, fnv_triage,
};
use crate::aoq4_kdf::sha512;
use crate::aoq4_keyschedule::SessionKeys;
use crate::aoq4_refusal::{Aoq4Refusal, Aoq4Result};
use crate::aoq4_session::{Event, Session, State};
use crate::alloc::vec::Vec;

/// Configured maximum payload slab length in bytes (fmam frame.rs:15).
pub const MAX_PAYLOAD_LEN: usize = 1 << 20;
/// Configured maximum binding space; 65537 and above overflow (E586)
/// (fmam frame.rs:17).
pub const MAX_BINDING_SPACE: usize = 65536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aoq4Frame {
    pub hot: Aoq4HotHeader,
    pub anchor: Option<Aoq4AnchorHeader>,
    pub payload: Vec<u8>,
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut acc = 0u8;
    for (x, y) in a.iter().zip(b) {
        acc |= x ^ y;
    }
    acc == 0
} // fmam frame.rs:26-35

/// Binding-space bound check: more than MAX_BINDING_SPACE entries -> E586
/// (fmam frame.rs:37-43).
pub fn check_binding_space(n: usize) -> Aoq4Result<()> {
    if n > MAX_BINDING_SPACE {
        return Err(Aoq4Refusal::BudgetOrCapacityOverflow);
    }
    Ok(())
}

fn aad_for(hot: &Aoq4HotHeader, anchor: Option<&Aoq4AnchorHeader>) -> Vec<u8> {
    let mut aad = Vec::with_capacity(48 + ANCHOR_LEN);
    aad.extend_from_slice(&hot.aad_hot());
    if let Some(a) = anchor {
        aad.extend_from_slice(&a.encode());
    }
    aad
} // fmam frame.rs:45-52 (AAD law: aad_hot[0x00..0x30] || anchor[128B])

fn dir_material(keys: &SessionKeys, dir_i2r: bool) -> (&[u8; 32], &[u8; 12]) {
    if dir_i2r {
        (&keys.k_i2r, &keys.iv_i2r)
    } else {
        (&keys.k_r2i, &keys.iv_r2i)
    }
} // fmam frame.rs:54-60

impl Aoq4Frame {
    /// Seal: validate, triage (FNV), anchor (SHA-512 of slab), then GMAC over the
    /// AAD. A frame without the anchor flag may carry no payload (E581): its
    /// 48-byte AAD would not cover the payload bytes. See
    /// [`Aoq4Frame::seal_unanchored_unauthenticated_payload`] (fmam frame.rs:63-68).
    pub fn seal(&mut self, keys: &SessionKeys, dir_i2r: bool) -> Aoq4Result<Vec<u8>> {
        self.seal_inner(keys, dir_i2r, false)
    }

    /// Explicit opt-in for blind-relay / pre-triage producers: seals a plain frame
    /// whose payload the GMAC does NOT cover. The receiver must use the matching
    /// explicit `open_` variant (KD-20; fmam frame.rs:70-78).
    pub fn seal_unanchored_unauthenticated_payload(
        &mut self,
        keys: &SessionKeys,
        dir_i2r: bool,
    ) -> Aoq4Result<Vec<u8>> {
        self.seal_inner(keys, dir_i2r, true)
    }

    fn seal_inner(
        &mut self,
        keys: &SessionKeys,
        dir_i2r: bool,
        allow_unbound_payload: bool,
    ) -> Aoq4Result<Vec<u8>> {
        check_flags(self.hot.frame_flags)?;
        let anchored = self.hot.frame_flags & FLAG_SHA512_ANCHOR != 0;
        if anchored != self.anchor.is_some() {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        if !anchored && !self.payload.is_empty() && !allow_unbound_payload {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        if self.payload.len() > MAX_PAYLOAD_LEN {
            return Err(Aoq4Refusal::BudgetOrCapacityOverflow);
        }
        if self.payload.len() % 64 != 0 {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        self.hot.payload_byte_len = self.payload.len() as u64;
        if self.hot.frame_flags & FLAG_REFUSAL_FRAME == 0 {
            self.hot.triage_or_band = fnv_triage(&self.hot.encode());
        }
        if let Some(a) = self.anchor.as_mut() {
            a.slab_sha512 = sha512(&self.payload);
        }
        let (key, base_iv) = dir_material(keys, dir_i2r);
        let iv = frame_iv(base_iv, self.hot.sequence_no);
        let aad = aad_for(&self.hot, self.anchor.as_ref());
        self.hot.header_gmac_tag = gmac_tag(key, &iv, &aad);
        let mut out = Vec::with_capacity(HOT_LEN + ANCHOR_LEN + self.payload.len());
        out.extend_from_slice(&self.hot.encode());
        if let Some(a) = &self.anchor {
            out.extend_from_slice(&a.encode());
        }
        out.extend_from_slice(&self.payload);
        Ok(out)
    } // fmam frame.rs:80-118 (validation order is the pinned law)

    /// True iff the frame's payload bytes are cryptographically bound by the frame
    /// itself: an anchored frame binds them through `slab_sha512` (covered by the
    /// GMAC AAD), and an empty payload has nothing to bind. A plain frame with
    /// payload bytes authenticates its header only (SPEC section 3: such frames
    /// must not cross trust boundaries or mutate state) (fmam frame.rs:120-127).
    #[must_use]
    pub fn payload_is_bound(&self) -> bool {
        self.anchor.is_some() || self.payload.is_empty()
    }
}

impl Aoq4Frame {
    /// Open: ordered validation; the session is committed and the payload released
    /// only after the GMAC verifies, so a forged frame cannot burn a sequence
    /// number. A frame without the anchor flag must carry no payload (E581), so
    /// every released payload byte is covered by the GMAC through `slab_sha512`
    /// (fmam frame.rs:129-140).
    pub fn open(
        buf: &[u8],
        keys: &SessionKeys,
        dir_i2r: bool,
        session: &mut Session,
    ) -> Aoq4Result<Aoq4Frame> {
        Self::open_inner(buf, keys, dir_i2r, session, false)
    }

    /// Explicit opt-in (blind relay / pre-triage): opens a plain frame whose
    /// payload bytes the GMAC does NOT cover. The returned frame reports
    /// `payload_is_bound() == false`; callers must not treat those bytes as
    /// authenticated or use them to mutate state (KD-20; fmam frame.rs:142-152).
    pub fn open_unanchored_unauthenticated_payload(
        buf: &[u8],
        keys: &SessionKeys,
        dir_i2r: bool,
        session: &mut Session,
    ) -> Aoq4Result<Aoq4Frame> {
        Self::open_inner(buf, keys, dir_i2r, session, true)
    }

    fn open_inner(
        buf: &[u8],
        keys: &SessionKeys,
        dir_i2r: bool,
        session: &mut Session,
        allow_unbound_payload: bool,
    ) -> Aoq4Result<Aoq4Frame> {
        if buf.len() < HOT_LEN || buf.len() % 64 != 0 {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        let hot = Aoq4HotHeader::decode(&buf[..HOT_LEN])?;
        let anchored = hot.frame_flags & FLAG_SHA512_ANCHOR != 0;
        let prefix = if anchored {
            HOT_LEN + ANCHOR_LEN
        } else {
            HOT_LEN
        };
        if hot.payload_byte_len > MAX_PAYLOAD_LEN as u64 {
            return Err(Aoq4Refusal::BudgetOrCapacityOverflow);
        }
        if (buf.len() as u64) != prefix as u64 + hot.payload_byte_len {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        if !anchored && hot.payload_byte_len > 0 && !allow_unbound_payload {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        let mut next = session.clone();
        if let Err(refusal) = next.step(Event::Data {
            i2r: dir_i2r,
            epoch: hot.epoch_id,
            seq: hot.sequence_no,
        }) {
            // Sequence exhaustion forces Rekeying inside step() before refusing
            // E584; that transition must survive the refusal (no other refusal
            // mutates state). The forced transition commits only for an authentic
            // frame: a forged tag must not flip a live session to Rekeying
            // (inverse-limits audit MEDIUM) (fmam frame.rs:180-205).
            if next.state() == State::Rekeying && session.state() != State::Rekeying {
                let anchor = if anchored {
                    Aoq4AnchorHeader::decode(&buf[HOT_LEN..prefix]).ok()
                } else {
                    None
                };
                let (key, base_iv) = dir_material(keys, dir_i2r);
                let iv = frame_iv(base_iv, hot.sequence_no);
                let aad = aad_for(&hot, anchor.as_ref());
                if (anchored == anchor.is_some())
                    && gmac_verify(key, &iv, &aad, &hot.header_gmac_tag).is_ok()
                {
                    *session = next;
                }
            }
            return Err(refusal);
        }
        let anchor = if anchored {
            Some(Aoq4AnchorHeader::decode(&buf[HOT_LEN..prefix])?)
        } else {
            None
        };
        let payload = &buf[prefix..];
        if let Some(a) = &anchor {
            let digest = sha512(payload);
            if !ct_eq(&digest, &a.slab_sha512) {
                return Err(Aoq4Refusal::AuthFail);
            }
        }
        let (key, base_iv) = dir_material(keys, dir_i2r);
        let iv = frame_iv(base_iv, hot.sequence_no);
        gmac_verify(
            key,
            &iv,
            &aad_for(&hot, anchor.as_ref()),
            &hot.header_gmac_tag,
        )?;
        // KD-11: the GMAC authenticates triage_or_band transitively (`aad_hot`
        // covers bytes 0x00..0x30, including the triage field) but not its
        // SEMANTICS — a compromised or buggy encoder can seal a valid-GMAC frame
        // carrying an arbitrary triage word. A data frame must carry the FNV triage
        // of its own header: recompute it over the decoded header and compare
        // constant-time. Mismatch -> E581 (the tag is VALID; the header is
        // semantically malformed — not E583) and the session is NOT committed.
        // Refusal frames keep opening: their triage_or_band carries a status band
        // (fmam frame.rs:227-242; prefix960_court.rs
        // refusal_and_rekey_frames_carry_geometry_words law).
        if hot.frame_flags & FLAG_REFUSAL_FRAME == 0
            && !ct_eq(
                &hot.triage_or_band.to_le_bytes(),
                &fnv_triage(&hot.encode()).to_le_bytes(),
            )
        {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        *session = next;
        Ok(Aoq4Frame {
            hot,
            anchor,
            payload: payload.to_vec(),
        })
    } // fmam frame.rs:154-249 (validation order is the pinned law)
}

/// Phi_lease admission: the anchor's lease_nullifier_256 must equal
/// SHA-512(phi_lease)[0..32] (mismatch -> E585), then the cross-process store
/// spends it (second spend -> E585) (fmam frame.rs:252-268; the store is cgap's
/// own nullifier_dir_store, whose typed spend refusal maps onto the same wire
/// codes — see aoq4_refusal.rs).
#[cfg(feature = "nullifier-fs")]
pub fn admit_anchored(
    frame: &Aoq4Frame,
    store: &crate::nullifier_dir_store::NullifierDirStore,
    phi_lease: &[u8],
) -> Aoq4Result<[u8; 32]> {
    let anchor = frame
        .anchor
        .as_ref()
        .ok_or(Aoq4Refusal::HeaderOrOpcodeInvalid)?;
    let digest = sha512(phi_lease);
    if !ct_eq(&digest[..32], &anchor.lease_nullifier_256) {
        return Err(Aoq4Refusal::LeaseSpentOrExpired);
    }
    store.spend(phi_lease).map_err(Aoq4Refusal::from)
}
