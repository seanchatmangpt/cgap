# AOQ4 Header Offsets

Wire law for the AOQ4 frame (v26.12.8, wave-2 contract R1-R4). Hand-authored
projection of the contract; `include/cgap_aoq4.h` and
`crates/cgap-arrow/src/status_band_v4.rs` carry the same values and are
pinned together by `crates/cgap-arrow/tests/status_band_v4_tri_court.rs`.
AOQ1 (`docs/aoq-header-offsets.md`) is unchanged.

## Hot header (64 bytes)

`#[repr(C, align(64))]`, little-endian, zero padding, no `repr(packed)`.

| Offset | Size | Align | Wire kind | Field |
|-------:|-----:|------:|-----------|-------|
| 0x00 | 4 | 1 | bytes | `magic` = "AOQ4" |
| 0x04 | 2 | 2 | u16 | `wire_version` = 4 |
| 0x06 | 2 | 2 | u16 | `frame_flags` |
| 0x08 | 2 | 2 | u16 | `profile_id` |
| 0x0A | 2 | 2 | u16 | `opcode_or_refusal` |
| 0x0C | 4 | 4 | u32 | `triage_or_band` |
| 0x10 | 8 | 8 | u64 | `epoch_id` |
| 0x18 | 8 | 8 | u64 | `sequence_no` |
| 0x20 | 8 | 8 | u64 | `payload_byte_len` (multiple of 64) |
| 0x28 | 8 | 8 | u64 | `route_tag` |
| 0x30 | 16 | 16 | bytes | `header_gmac_tag` |

`triage_or_band` is FNV-1a32 over bytes `[0x00,0x0C)` followed by
`[0x10,0x30)` for data frames, or a `0x4347B00x` band value on
conformance and refusal frames.

## Anchor header (128 bytes, present iff `frame_flags & 0x0001`)

| Offset | Size | Field |
|-------:|-----:|-------|
| 0x40 | 64 | `slab_sha512` |
| 0x80 | 32 | `ontology_anchor_256` (SHA-512 of `aoq_v4.ttl`, first 32 bytes) |
| 0xA0 | 32 | `lease_nullifier_256` (SHA-512 of the phi lease, first 32 bytes) |

The payload slab starts at 0x40 without an anchor and at 0xC0 with one;
both are 64-aligned.

## GMAC AAD ranges

| Case | AAD bytes | Length |
|------|-----------|-------:|
| No anchor | `[0x00,0x30)` | 48 |
| Anchor flag set | `[0x00,0x30)` then `[0x40,0xC0)` | 176 |

The tag is AES-256-GMAC; the per-frame IV is the base IV with the sequence
number XORed into its last 8 bytes.

## frame_flags (u16)

| Bit | Name |
|----:|------|
| 0x0001 | `SHA512_ANCHOR` |
| 0x0002 | `PCCF_V2_768` |
| 0x0004 | `ARROW_SLAB` |
| 0x0008 | `BLIND_ROUTE` |
| 0x0010 | `REKEY_BOUNDARY` |
| 0x0020 | `REFUSAL_FRAME` |
| 0xFFC0 | reserved, must be zero |

## Profile ids (data values, never opcodes)

| Value | Name |
|------:|------|
| 0xC2A0 | `CNSA2_PURE_L5` |
| 0xC2A1 | `NATO_EU_HYBRID_L5` |

## Status band (0x4347B001..B008)

| Wire value | Name | Label |
|-----------|------|-------|
| 0x4347B001 | `HEADER_GEOMETRY_VALID` | Header Geometry Valid |
| 0x4347B002 | `ARROW_ABI_64B_ALIGNMENT_VALID` | Arrow ABI 64B Alignment Valid |
| 0x4347B003 | `CRYPTO_TRUST_LOCKED` | CryptoTrust 0xC2A0/0xC2A1 Locked |
| 0x4347B004 | `AES256_GMAC_SHA512_VERIFIED` | AES-256-GMAC+SHA-512 Verified |
| 0x4347B005 | `PHI_LEASE_NULLIFIER_ADMITTED` | Phi_lease Atomic Nullifier Admitted |
| 0x4347B006 | `PCCF_V2_HASH_LADDER_VERIFIED` | PccfV2 Hash Ladder Verified |
| 0x4347B007 | `BLIND_ROUTE_RELAY_ADMITTED` | Blind-Route Relay Admitted |
| 0x4347B008 | `FULL_4STATE_CONFORMANCE_SEAL` | Full 4-State Conformance Seal |

## Refusals and FM-AOQ4 mapping (0xE580 + n)

| Failure mode | Refusal | Name | Band cleared on success |
|--------------|--------:|------|-------------------------|
| FM-AOQ4-001 | 0xE581 | `HEADER_OR_OPCODE_INVALID` | 0x4347B001, 0x4347B002 |
| FM-AOQ4-002 | 0xE582 | `STATE_MACHINE_VIOLATION` | 0x4347B008 |
| FM-AOQ4-003 | 0xE583 | `GMAC_OR_SHA512_AUTH_FAIL` | 0x4347B004 |
| FM-AOQ4-004 | 0xE584 | `SEQUENCE_REPLAY_OR_EPOCH` | 0x4347B008 |
| FM-AOQ4-005 | 0xE585 | `PHI_LEASE_SPENT_OR_EXPIRED` | 0x4347B005 |
| FM-AOQ4-006 | 0xE586 | `BUDGET_OR_CAPACITY_OVERFLOW` | 0x4347B008 |
| FM-AOQ4-007 | 0xE587 | `PROFILE_DOWNGRADE_FORBIDDEN` | 0x4347B003 |
| FM-AOQ4-008 | 0xE588 | `UNSEEDED_CRYPTO_CONTEXT` | 0x4347B003 |
| FM-AOQ4-009 | 0xE589 | `KEM_OR_COLD_WITNESS_PARAM` | 0x4347B003 |
| FM-AOQ4-010 | 0xE58A | `QUORUM_DISTINCT_SIGNER_FAIL` | 0x4347B007 |
| FM-AOQ4-011 | 0xE58B | `ONTOLOGY_OR_CANONICAL_SYNTAX` | 0x4347B001 |
| FM-AOQ4-012 | 0xE58C | `PCCF_LADDER_PROOF_INVALID` | 0x4347B006 |

The band column names the conformance band the refusal blocks; it is a
documentation mapping, not a wire field. Refusals are never carried in
band words: refusal frames set `REFUSAL_FRAME` and put the 0xE58x code in
`opcode_or_refusal`.

## See Also

- `docs/aoq-header-offsets.md` (AOQ1, unchanged)
- `include/cgap_aoq4.h`
- `crates/cgap-arrow/src/status_band_v4.rs`
