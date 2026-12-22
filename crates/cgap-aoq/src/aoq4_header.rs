// AOQ4 v26.12.8 lane C02 cgap-aoq-header-kdf: 64B hot header + 128B anchor (port of fmam-aoq4).
// Independent second implementation; differential court: tests/aoq4_differential_court.rs.
use crate::aoq4_kdf::sha512;

/// AOQ4 refusal subset used by the header/KDF surface (0xE580 + n).
#[repr(u16)]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Aoq4Refusal {
    HeaderOrOpcodeInvalid = 0xE581,
    BudgetOrCapacityOverflow = 0xE586,
    ProfileDowngradeForbidden = 0xE587,
}

impl Aoq4Refusal {
    #[must_use]
    pub const fn code(self) -> u16 {
        self as u16
    }
}

pub type Aoq4Result<T> = Result<T, Aoq4Refusal>;

pub const HOT_LEN: usize = 64;
pub const MAGIC: [u8; 4] = *b"AOQ4";
pub const WIRE_VERSION: u16 = 4;

pub const OFF_MAGIC: usize = 0x00;
pub const OFF_WIRE_VERSION: usize = 0x04;
pub const OFF_FRAME_FLAGS: usize = 0x06;
pub const OFF_PROFILE_ID: usize = 0x08;
pub const OFF_OPCODE_OR_REFUSAL: usize = 0x0A;
pub const OFF_TRIAGE_OR_BAND: usize = 0x0C;
pub const OFF_EPOCH_ID: usize = 0x10;
pub const OFF_SEQUENCE_NO: usize = 0x18;
pub const OFF_PAYLOAD_BYTE_LEN: usize = 0x20;
pub const OFF_ROUTE_TAG: usize = 0x28;
pub const OFF_HEADER_GMAC_TAG: usize = 0x30;

pub const FLAG_SHA512_ANCHOR: u16 = 0x0001;
pub const FLAG_PCCF_V2_768: u16 = 0x0002;
/// Owner of the `0x0004` bit in the AOQ4 header flag namespace. The
/// ash_graphlaw P28S `.oabi` flag registry uses `0x0004` for "transpiled"
/// in a separate namespace. Cross-family bit reuse requires an explicit
/// ruling. Never reuse the bit silently. New flag bits land in cgap-aoq
/// first.
pub const FLAG_ARROW_SLAB: u16 = 0x0004;
pub const FLAG_BLIND_ROUTE: u16 = 0x0008;
pub const FLAG_REKEY_BOUNDARY: u16 = 0x0010;
pub const FLAG_REFUSAL_FRAME: u16 = 0x0020;
pub const RESERVED_MASK: u16 = 0xFFC0;

pub const PROFILE_CNSA2_PURE_L5: u16 = 0xC2A0;
pub const PROFILE_NATO_EU_HYBRID_L5: u16 = 0xC2A1;

/// Refuse any frame with a reserved (non-zero) flag bit.
pub fn check_flags(flags: u16) -> Aoq4Result<()> {
    if flags & RESERVED_MASK != 0 {
        return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
    }
    Ok(())
}

/// Admit only the two pinned Level-5 profile ids (E587 otherwise).
pub fn validate_profile(id: u16) -> Aoq4Result<()> {
    match id {
        PROFILE_CNSA2_PURE_L5 | PROFILE_NATO_EU_HYBRID_L5 => Ok(()),
        _ => Err(Aoq4Refusal::ProfileDowngradeForbidden),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, align(64))]
pub struct Aoq4HotHeader {
    pub magic: [u8; 4],
    pub wire_version: u16,
    pub frame_flags: u16,
    pub profile_id: u16,
    pub opcode_or_refusal: u16,
    pub triage_or_band: u32,
    pub epoch_id: u64,
    pub sequence_no: u64,
    pub payload_byte_len: u64,
    pub route_tag: u64,
    pub header_gmac_tag: [u8; 16],
}

const _: () = {
    assert!(core::mem::size_of::<Aoq4HotHeader>() == 64);
    assert!(core::mem::align_of::<Aoq4HotHeader>() == 64);
    assert!(core::mem::offset_of!(Aoq4HotHeader, wire_version) == OFF_WIRE_VERSION);
    assert!(core::mem::offset_of!(Aoq4HotHeader, epoch_id) == OFF_EPOCH_ID);
    assert!(core::mem::offset_of!(Aoq4HotHeader, header_gmac_tag) == OFF_HEADER_GMAC_TAG);
};

fn rd16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn rd32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn rd64(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

/// FNV-1a 32 over bytes 0x00..0x0C || 0x10..0x30 of an encoded hot header.
pub fn fnv_triage(bytes: &[u8; 64]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in bytes[0x00..0x0C].iter().chain(bytes[0x10..0x30].iter()) {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

impl Aoq4HotHeader {
    pub fn encode(&self) -> [u8; 64] {
        let mut o = [0u8; 64];
        o[OFF_MAGIC..OFF_MAGIC + 4].copy_from_slice(&self.magic);
        o[OFF_WIRE_VERSION..OFF_WIRE_VERSION + 2].copy_from_slice(&self.wire_version.to_le_bytes());
        o[OFF_FRAME_FLAGS..OFF_FRAME_FLAGS + 2].copy_from_slice(&self.frame_flags.to_le_bytes());
        o[OFF_PROFILE_ID..OFF_PROFILE_ID + 2].copy_from_slice(&self.profile_id.to_le_bytes());
        o[OFF_OPCODE_OR_REFUSAL..OFF_OPCODE_OR_REFUSAL + 2]
            .copy_from_slice(&self.opcode_or_refusal.to_le_bytes());
        o[OFF_TRIAGE_OR_BAND..OFF_TRIAGE_OR_BAND + 4]
            .copy_from_slice(&self.triage_or_band.to_le_bytes());
        o[OFF_EPOCH_ID..OFF_EPOCH_ID + 8].copy_from_slice(&self.epoch_id.to_le_bytes());
        o[OFF_SEQUENCE_NO..OFF_SEQUENCE_NO + 8].copy_from_slice(&self.sequence_no.to_le_bytes());
        o[OFF_PAYLOAD_BYTE_LEN..OFF_PAYLOAD_BYTE_LEN + 8]
            .copy_from_slice(&self.payload_byte_len.to_le_bytes());
        o[OFF_ROUTE_TAG..OFF_ROUTE_TAG + 8].copy_from_slice(&self.route_tag.to_le_bytes());
        o[OFF_HEADER_GMAC_TAG..OFF_HEADER_GMAC_TAG + 16].copy_from_slice(&self.header_gmac_tag);
        o
    }

    /// Order: length, magic, version, reserved flag bits, profile, payload%64.
    /// Does NOT verify the GMAC. Trailing bytes beyond 64 are ignored.
    pub fn decode(b: &[u8]) -> Aoq4Result<Self> {
        if b.len() < HOT_LEN || b[OFF_MAGIC..OFF_MAGIC + 4] != MAGIC {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        if rd16(b, OFF_WIRE_VERSION) != WIRE_VERSION {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        let frame_flags = rd16(b, OFF_FRAME_FLAGS);
        check_flags(frame_flags)?;
        let profile_id = rd16(b, OFF_PROFILE_ID);
        validate_profile(profile_id)?;
        let payload_byte_len = rd64(b, OFF_PAYLOAD_BYTE_LEN);
        if payload_byte_len % 64 != 0 {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        let mut magic = [0u8; 4];
        magic.copy_from_slice(&b[OFF_MAGIC..OFF_MAGIC + 4]);
        let mut header_gmac_tag = [0u8; 16];
        header_gmac_tag.copy_from_slice(&b[OFF_HEADER_GMAC_TAG..OFF_HEADER_GMAC_TAG + 16]);
        Ok(Self {
            magic,
            wire_version: WIRE_VERSION,
            frame_flags,
            profile_id,
            opcode_or_refusal: rd16(b, OFF_OPCODE_OR_REFUSAL),
            triage_or_band: rd32(b, OFF_TRIAGE_OR_BAND),
            epoch_id: rd64(b, OFF_EPOCH_ID),
            sequence_no: rd64(b, OFF_SEQUENCE_NO),
            payload_byte_len,
            route_tag: rd64(b, OFF_ROUTE_TAG),
            header_gmac_tag,
        })
    }

    /// GMAC AAD for the hot header: encoded bytes 0x00..0x30.
    pub fn aad_hot(&self) -> [u8; 48] {
        let e = self.encode();
        let mut a = [0u8; 48];
        a.copy_from_slice(&e[..OFF_HEADER_GMAC_TAG]);
        a
    }

    /// Set triage_or_band to the FNV-1a32 triage of this header (data frames).
    pub fn set_triage(&mut self) {
        self.triage_or_band = fnv_triage(&self.encode());
    }
}

pub const ANCHOR_LEN: usize = 128;
pub const OFF_SLAB_SHA512: usize = 0x00;
pub const OFF_ONTOLOGY_ANCHOR: usize = 0x40;
pub const OFF_LEASE_NULLIFIER: usize = 0x60;

/// 128-byte anchor at frame offset 0x40 iff `FLAG_SHA512_ANCHOR`.
///
/// Layout budget (`ANCHOR_LEN == 128 B`):
/// - `slab_sha512`: full 64 B (`[u8; 64]`) SHA-512 digest of the slab.
/// - `ontology_anchor_256` & `lease_nullifier_256`: 32 B truncation boundary
///   (`first32(&sha512(...))`) to fit both anchors inside the fixed 128 B v1
///   anchor header (`64 + 32 + 32 = 128 B`), pending `v2` header expansion
///   to carry full 64 B (`[u8; 64]`) digests for both fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aoq4AnchorHeader {
    pub slab_sha512: [u8; 64],
    pub ontology_anchor_256: [u8; 32],
    pub lease_nullifier_256: [u8; 32],
}

/// Intentional 32 B truncation boundary (`SHA-512[..32]`) for `ontology_anchor_256`
/// and `lease_nullifier_256` inside the 128 B v1 anchor header, pending `v2`
/// header expansion.
fn first32(d: &[u8; 64]) -> [u8; 32] {
    let mut o = [0u8; 32];
    o.copy_from_slice(&d[..32]);
    o
}

impl Aoq4AnchorHeader {
    pub fn encode(&self) -> [u8; ANCHOR_LEN] {
        let mut o = [0u8; ANCHOR_LEN];
        o[OFF_SLAB_SHA512..OFF_SLAB_SHA512 + 64].copy_from_slice(&self.slab_sha512);
        o[OFF_ONTOLOGY_ANCHOR..OFF_ONTOLOGY_ANCHOR + 32].copy_from_slice(&self.ontology_anchor_256);
        o[OFF_LEASE_NULLIFIER..OFF_LEASE_NULLIFIER + 32].copy_from_slice(&self.lease_nullifier_256);
        o
    }

    pub fn decode(b: &[u8]) -> Aoq4Result<Self> {
        if b.len() < ANCHOR_LEN {
            return Err(Aoq4Refusal::HeaderOrOpcodeInvalid);
        }
        let mut s = Self {
            slab_sha512: [0; 64],
            ontology_anchor_256: [0; 32],
            lease_nullifier_256: [0; 32],
        };
        s.slab_sha512.copy_from_slice(&b[OFF_SLAB_SHA512..OFF_SLAB_SHA512 + 64]);
        s.ontology_anchor_256.copy_from_slice(&b[OFF_ONTOLOGY_ANCHOR..OFF_ONTOLOGY_ANCHOR + 32]);
        s.lease_nullifier_256.copy_from_slice(&b[OFF_LEASE_NULLIFIER..OFF_LEASE_NULLIFIER + 32]);
        Ok(s)
    }

    /// slab_sha512 = SHA-512(slab); ontology anchor = SHA-512(ttl)[0..32];
    /// lease nullifier = SHA-512(phi_lease)[0..32].
    pub fn for_slab(slab: &[u8], ontology_ttl: &[u8], phi_lease: &[u8]) -> Self {
        Self {
            slab_sha512: sha512(slab),
            // 32 B truncation boundary (`first32(&sha512(...))`) pending `v2` header expansion.
            ontology_anchor_256: first32(&sha512(ontology_ttl)),
            lease_nullifier_256: first32(&sha512(phi_lease)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_slab_sha512_is_full_64_bytes_and_truncates_auxiliary_anchors_to_32b() {
        let slab = b"aoq4-slab-payload-full-sha512-verification";
        let ontology_ttl = b"@prefix ex: <urn:example:> .";
        let phi_lease = b"lease-phi-epoch-4";

        let anchor = Aoq4AnchorHeader::for_slab(slab, ontology_ttl, phi_lease);
        let expected_slab: [u8; 64] = sha512(slab);
        let expected_ont_full: [u8; 64] = sha512(ontology_ttl);
        let expected_lease_full: [u8; 64] = sha512(phi_lease);

        assert_eq!(core::mem::size_of_val(&anchor.slab_sha512), 64);
        assert_eq!(anchor.slab_sha512.len(), 64);
        assert_eq!(anchor.slab_sha512, expected_slab);
        assert_ne!(anchor.slab_sha512[32..64], [0u8; 32]);

        assert_eq!(core::mem::size_of_val(&anchor.ontology_anchor_256), 32);
        assert_eq!(anchor.ontology_anchor_256, expected_ont_full[..32]);

        assert_eq!(core::mem::size_of_val(&anchor.lease_nullifier_256), 32);
        assert_eq!(anchor.lease_nullifier_256, expected_lease_full[..32]);

        let wire = anchor.encode();
        assert_eq!(&wire[OFF_SLAB_SHA512..OFF_SLAB_SHA512 + 64], &expected_slab[..]);
        let decoded = Aoq4AnchorHeader::decode(&wire).expect("valid 128B anchor");
        assert_eq!(decoded, anchor);
    }

    #[test]
    fn header_and_anchor_struct_sizes() {
        assert_eq!(core::mem::size_of::<Aoq4HotHeader>(), 64);
        assert_eq!(core::mem::size_of::<Aoq4HotHeader>() % 64, 0);
        assert_eq!(core::mem::size_of::<Aoq4AnchorHeader>(), 128);
        assert_eq!(core::mem::size_of::<Aoq4AnchorHeader>() % 64, 0);
    }
}
