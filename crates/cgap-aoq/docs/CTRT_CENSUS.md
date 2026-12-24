# CTRT Census — existing surfaces vs the 26.12.9 inline ctrt block (RFC draft-chatman-aoq-aod-26-12-9)

Lane L-CTRTSPEC2 (retry of L-CTRTSPEC, 429-died), 2026-12-09. READ-ONLY investigation;
this note is the only file written. No src changes anywhere. Status vocabulary per the
no-overclaiming law: everything below is a file-read receipt with absolute paths and line
numbers. No build/test/gate was run by this lane (subagents do not run gates — the
coordinator runs them), so nothing here is claimed ALIVE beyond what the cited lines show.

Scope note: the assigned repos are /Users/sac/fmam and /Users/sac/cgap, but the landed
352B CTRT shadow the fmam crates actually verify lives in a third repo that fmam-core
links as a path dep (`/Users/sac/fmam/crates/fmam-core/Cargo.toml:55`:
`affidavit-core = { path = "../../../affidavit/affidavit-core" }`). A ctrt census that
skipped /Users/sac/affidavit would mis-count the estate, so it is included.

## 0. The RFC target (what "ctrt block" means in 26.12.9)

`/Users/sac/fmam/docs/aoq4/draft-chatman-aoq-aod-26-12-9.md` (376 lines, on disk):
- Clause 4-B row `0x0400..0x055F` (CL16..CL21, 352 B, "Inline `ctrt` Meter", line 157)
  enumerates 10 inline sub-fields, 8+8+8+8+64+64+64+64+56+8 = 352:
  8 B magic `"CTRT\0\0\0\0"`, 8 B delta `tariff_basis_cents`, 8 B cumulative
  `tariff_basis_cents`, 8 B concession floor horizon tick, 64 B charter authority root,
  64 B parent `ctrt` receipt hash, 64 B subject Merkle root, 64 B hardware-witness audit
  digest, 56 B seven 64-bit conservation counters, 8 B algebraic entanglement check-word.
- Adjacent ctrt blocks (11th/12th surfaces): `0x0560..0x057F` 32 B `ctrt` Zero-Slack Seal
  (32 zero octets, line 158); tail-seal-page unencrypted mirror of the `ctrt` Cumulative
  Receipt Digest = SHA-512(0x0400..0x055F) at `+0xF80..+0xFBF` (line 194). Counting the
  two adjacent blocks is how the task's "12 fields" reconciles with the RFC's 10 inline
  fields.
- Clause 6-C (lines 243-252) fixes sub-offsets inside the block: cumulative
  `tariff_basis_cents` at `0x0410..0x0417`, delta at `0x0408..0x040F`, concession floor
  horizon at `0x0418..0x041F`, parent `ctrt` receipt digest at `0x0460..0x049F`,
  entanglement check-word at `0x0558..0x055F` = keyed SHA-512 fold over `0x0400..0x0557`
  and U*. Conservation law: cumulative == prior cumulative + delta (no unsigned
  overflow), parent digest == prior admitted extent's ctrt digest, active logical tick
  <= concession floor horizon. Spoliation evidence under FASB ASC 450 / SOX Section 404.
- Clause 1-C "Fundamental Congruence of State and Tariff Conservation" (line 61):
  ΔS_admitted + Φ_lease + Θ_ctrt ≡ R_extent (mod Σ_PQC²), with Θ_ctrt = "the 352-byte
  monotonic commercial tariff witness binding tariff_basis_cents to SOX Section 404 and
  FASB ASC 450 audit provenance" (line 63).

## 1. Existing ctrt surfaces (five distinct layout families; zero tariff conservation landed anywhere)

### A. fmam-abi container trailer family (flag-only; trailer body opaque at this layer)
- /Users/sac/fmam/crates/fmam-abi/src/aod_codec.rs
  - :35 `FLAG_HAS_CTRT_352: u16 = 0x01` (container flag; REQUIRED on every frame via
    `REQUIRED_HEADER_FLAGS` :64, ALLOWED mask 0x00FF :56-63)
  - :26 `AOD_TRAILER_LEN = 352`; :28 `AOD_MIN_LEN = 416`; trailer = last 352 B of the
    frame starting at header field `trailer_offset` @0x18..0x1C (:451 doc, :481 offset_of)
  - :1303-1321 `trailer_bytes()` / `payload_without_trailer()`; :1390-1392
    `set_trailer(&[u8; 352])` — raw byte copy; NO structured field map at this layer
  - :787 doc: 144-byte `QuarantineReceipt` inside the CTRT trailer
- /Users/sac/fmam/crates/fmam-abi/src/quarantine.rs — the only landed byte map inside the
  fmam-abi trailer: `[0..144)` QuarantineReceipt (offset_of asserts :184-192:
  validator_kind@0, conforms@1, op_code@2, violation_count@4, lease_epoch@8,
  ontology_hash 32B@16, shape_hash 32B@48, raw_json_hash 32B@80, receipt_blake3 32B@112),
  `[144..352)` 208 B signature slot (:15-17, assert SIG_SLOT_OFFSET+SIG_SLOT_LEN==352
  :183). `QuarantineReceipt::from_trailer(&[u8; 352])` :223.
- /Users/sac/fmam/crates/fmam-abi/src/lib.rs:34 `FLAG_HAS_CTRT_352: u32 = 1<<0` — a
  SECOND, response-header flag with the same name (u32 response namespace; different bit
  semantics from the u16 container flag; registered divergence KD-10,
  /Users/sac/fmam/docs/aoq4/KNOWN_DIVERGENCES.md:25).
- /Users/sac/fmam/crates/fmam-abi/src/aoq4_abi.rs:103 (flag-family doc); cve_unlock.rs
  :23-36 (144B quarantine + 208B sig-slot seam), :154 (4-byte carrier word fmam-core
  places into the CtrtShadow and FMUM carrier).
- Consumers (flag/receipt-level, no tariff logic): /Users/sac/fmam/crates/fmam-core/src/
  bank_06_transport.rs:1521-1541 `verify_aod_ctrt_if_present` (FLAG_SHACL_RECEIPTED gate
  over QuarantineReceipt: conforms==1, violation_count==0, op_code==op_id, ontology
  ct_eq_32); /Users/sac/fmam/crates/fmam-core/src/lib.rs:453-489
  `verify_quarantine_receipt` (BLAKE3 over receipt fields + payload_without_trailer);
  bank_07_policy.rs:2578-2580 sets FLAG_HAS_CTRT_352 on every 0x0701 output
  unconditionally (flag-only, no metering); /Users/sac/fmam/crates/fmam-cli/src/
  aod_json.rs:673 projects JSON to `.aod` "with an empty CTRT trailer" (`json_to_aod`
  -> `fill_trailer = |_, _| Ok(())`).

### B. affidavit-core AodShadow — the standalone 352-byte CTRT shadow (the layout fmam actually verifies)
- /Users/sac/affidavit/affidavit-core/src/aod/layout.rs:21 `AOD_SHADOW_LEN = 352`;
  :15 `AOD_HEADER_LEN = 128`; :24 `AOD_PQC_SEAL_LEN = 152`; :33 `AOD_MIN_FILE_LEN` =
  128+352 = 480; field map :183-198, encode/decode :203-224:
  `0..64` payload_digest (SHA-512 Merkle root over 1 KiB leaves), `64..72` lease_epoch
  (u64 LE), `72..136` lease_nullifier (64 B), `136..200` folded_receipt (64 B),
  `200..352` pqc_seal (152 B: first 64 B = seal-commitment head, `[64..152)` canonical
  zero). Seal commitment :318-332 = SHA-512(DOMAIN_AOD_SEAL, payload_digest, epoch_le,
  nullifier, folded); DOMAIN_AOD_SEAL = "affidavit-core/aod/v1\0seal".
- fmam-core verification of this layout:
  /Users/sac/fmam/crates/fmam-core/src/lib.rs:359-380 (Path 3 whole-file >= 480 B;
  Path 4 :378 `len == 352` -> `verify_ctrt_352`), :399-448 `verify_ctrt_352`:
  AodShadow::decode -> seal-commitment recompute (64 B head + canonical zero [64..152))
  -> 0..10_000 salt search (row_count = salt; `CTRT_SALT_LIMIT` :397 =
  bank_05_crypto::AOD_SALT_LIMIT, bank_05_crypto.rs:121) -> trust-root pairing (legacy
  32 B + v2 64 B roots, bank_05_crypto.rs:183/:196). Adversarial courts: lib.rs:703-744
  (every-bit-flip refuses; unrecoverable salt -> 0xE503).
- /Users/sac/fmam/crates/fmam-abi/src/cve_unlock.rs:26/:154 cite the shadow/trailer seam.

### C. affidavit-core CtrtV2 — the 384-byte GMAC-sealed causal-token layout (the only landed block with a tariff field)
- /Users/sac/affidavit/affidavit-core/src/ctrt_v2.rs (623 lines, branchless, big-endian):
  :12 CTRT_V2_LEN = 384; :14 magic `CTRT` (4 B) @0x000; :16 version u16 = 2 @0x004;
  :44 flags u16 must be zero @0x006; :46 lease_epoch @0x008; :48 lease_id @0x010;
  :50 watermark @0x018; :52 parent receipt digest 64 B @0x020; :54 state delta digest
  64 B @0x060; :56 ontology hash 64 B @0x0A0; :58 exec_ticks @0x0E0; :60 elapsed_cycles
  @0x0E8; :62 `OFF_TARIFF @0x0F0` = `tariff_basis_cents` (u64 BE) — the ONLY landed
  tariff field on any wire layout; :64 verdict @0xF8; :66 modality @0xF9; :68 alg_suite
  @0xFA; :70 cap_mask @0xFC; :72 statutory_anchor 16 B @0x100; :74 reserved 16 B
  must-be-zero @0x110; :76 merkle_commitment 64 B @0x120; :78 epoch_id u32 @0x160;
  :80 GMAC IV 12 B @0x164; :82 GMAC tag 16 B @0x170..0x180; AAD = bytes 0..0x164 (:84).
  GMAC-sealed (AES-256-GMAC, crate::gmac), decode/seal/verify :182-256.
- Root-crate surface: /Users/sac/affidavit/src/wire_ctrt.rs — v1 (352 B, GMAC-less) is
  RETIRED in v26.12.8: `is_legacy_v1` -> `Refusal::LegacyV1Retired` (E50E); `inspect`
  delegates to `CtrtV2::decode_slice`; `CTRT_WIRE_SIZE = 352` is the retired width
  (:13).
- Consumers: /Users/sac/affidavit/src/handlers.rs, /Users/sac/affidavit/affidavit-wasm/
  src/ffi.rs, tests (tests/adversarial_wire_ctrt.rs, tests/court_1_bitflip_exhaustive.rs),
  benches/ctrt_hot_path.rs. NOT linked by fmam or cgap (grep: zero ctrt_v2 references in
  /Users/sac/fmam/crates and /Users/sac/cgap/crates).
- NOT a ctrt surface (checked per task): /Users/sac/fmam/crates/fmam-core/src/fin_kernel/
  ledger.rs and clearing.rs contain ZERO occurrences of ctrt/tariff/covenant/concession
  (grep -c = 0 each). No landed tariff ledger/clearing logic exists anywhere.

### D. fmam-verify coldroom CTRT chain — separate v1-geometry chain format (352-byte records)
- /Users/sac/fmam/crates/fmam-verify/src/coldroom.rs :47-55: `CTRT_MAGIC = b"CTRT"`
  (4 B), `CTRT_VERSION: u16 = 1`, `CTRT_RECORD_LEN = 352` (16 B header + 304 B body +
  16 B trailer; CTRT_V1_LEN=320 name cap). Body field map :57-70: subject 32 B@8,
  `parent_receipt_hash` 32 B@40, timestamp@72, run_id@80, total_ticks@88, wall_ms@96,
  thermal@104, outcome@105, budget@106, pad@107, positive_control 32 B@108,
  metadata_digest 32 B@140, `prev_self_hash` 32 B@172, name@204 (<= 84 B); flags :72-74
  (positive-control / fail-closed).
- /Users/sac/fmam/crates/fmam-verify/src/coldroom.rs:1204-1252 `verify_ctrt_chain_native`
  (exported src/lib.rs:16; CLI `fmam-verify coldroom` dispatch on leading `b"CTRT"` at
  src/main.rs:361-362): genesis `parent_receipt_hash == [0;32]`, every record's
  `parent_receipt_hash` must equal the prior record's chain_hash (constant-time compare),
  outcome classes roll up to standing, total_ticks accumulate.
- /Users/sac/fmam/crates/fmam-verify/src/lib.rs:42/:125/:154-155 `FossilKind::CtrtShadow`
  classifies any bare 352-byte witness (shaped forgeries refuse 0xE503 — tests/court.rs
  :291-301).
- NOTE: shares (magic=b"CTRT", version=1) with affidavit's RETIRED v1 version number but
  a completely different record geometry (fmam-verify's own cold-room chain, still
  gate-tested).

### E. fmam-vectors fossil stand-in CTRT (`.ctrt` fossils; NOT the AodShadow map)
- /Users/sac/fmam/crates/fmam-vectors/src/fossils.rs:90-108 `fill_ctrt` writes a
  DIFFERENT byte map than family B: 32 B BLAKE3 digest@0..32, epoch@32..40, 32 B
  nullifier@40..72, 32 B folded@72..104, 32 B BLAKE3 seal@104..136, rest zero; and a
  64 B header (fossils.rs:22 AOD_HEADER_LEN=64, AOD_FILE_LEN=416) matching fmam-abi, not
  affidavit-core (128 B). Doc comment fossils.rs:9 claims "affidavit-core layout (payload
  digest, epoch, nullifier, folded, 248 B pqc_seal slot)" while the code writes
  32/8/32/32/32 at 0/32/40/72/104 — doc/code mismatch; fossils.rs:11-12 admit fossils
  are self-consistent but "not claimed to pass `fmam_verify` end to end".

## 2. cgap equivalents: NONE in code
- /Users/sac/cgap/crates: zero occurrences of ctrt/CTRT in any .rs (grep -l empty, run
  twice, and across all file types); no tariff/covenant/concession tokens in any cgap
  source or manifest.
- cgap-aoq frame flag namespace has NO ctrt bit (/Users/sac/cgap/crates/cgap-aoq/src/
  aoq4_header.rs:39-44): FLAG_SHA512_ANCHOR=0x0001, FLAG_PCCF_V2_768=0x0002,
  FLAG_ARROW_SLAB=0x0004, FLAG_BLIND_ROUTE=0x0008, FLAG_REKEY_BOUNDARY=0x0010,
  FLAG_REFUSAL_FRAME=0x0020, RESERVED_MASK=0xFFC0. No CTRT flag, no 352B trailer, no
  tariff surface (consistent with KD-10's documented namespace separation: fmam response
  FLAG bit 0 = CTRT_352, AOQ4 bit 0 = SHA512_ANCHOR).
- cgap prose only: /Users/sac/cgap/docs/REVENUE_GENERATION_COMPENDIUM.md:44/:175/:178
  ("Tariff_commercial", "Covenant Not to Sue") — legal prose, no wire layout.
- cgap-aoq/docs/ already carries the lane-note precedent
  /Users/sac/cgap/crates/cgap-aoq/docs/PCCF_PARITY_NOTE.md.

## 3. Field-by-field map: RFC inline ctrt block vs existing layouts

Conventions: RFC offsets are Page-Zero absolute (block base 0x0400; "+n" is offset within
the 352B block). "exists" = a landed surface carries the same semantics at the same
width; "partial" = same semantics, different width/geometry/namespace; "new" = no landed
counterpart; "conflict" = a landed surface already uses the same name/bytes differently.

| # | RFC field (Clause 4-B / 6-C) | RFC offset | ctrt_v2 384B | AodShadow 352B | fmam-abi trailer 352B | coldroom rec 352B | verdict |
|---|---|---|---|---|---|---|---|
| 1 | magic "CTRT\0\0\0\0" | 0x0400 (+0x000) | "CTRT" 4B @0x000 + version u16=2 @0x004 | none | none | "CTRT" 4B @rec0 + version u16=1 | CONFLICT-width: 8B magic incl. 4 zero octets, NO version field, vs landed 4B magic + explicit version |
| 2 | delta tariff_basis_cents | +0x008 (0x0408) | absent | absent | absent | absent | NEW |
| 3 | cumulative tariff_basis_cents | +0x010 (0x0410) | EXISTS: OFF_TARIFF u64 @0x0F0 (single value, not split) | absent | absent | total_ticks u64 @+88 (cycles, not cents) | PARTIAL: only ctrt_v2 has cents; delta/cumulative split + cum==prior+delta overflow-checked law is new (fin_kernel/ledger.rs and clearing.rs hold zero tariff content) |
| 4 | concession floor horizon tick | +0x018 (0x0418) | absent | absent | absent | absent | NEW (word "concession" appears in no fmam/cgap/affidavit source) |
| 5 | charter authority root 64B | +0x020 (0x0420) | ontology hash 64B @0x0A0 | absent | ontology_hash 32B@16 (quarantine receipt) | absent | PARTIAL/NEW: nearest semantic is ctrt_v2 ontology hash (contract provenance); fmam-abi carries 32B not 64B; "charter authority root" naming is new |
| 6 | parent ctrt receipt hash 64B | +0x040 (0x0460) | EXISTS: parent receipt digest 64B @0x020 | absent | absent | parent_receipt_hash 32B@40 + prev_self_hash 32B@172 | EXISTS in ctrt_v2 (64B); PARTIAL in coldroom (32B widths); fmam-abi trailer has none |
| 7 | subject Merkle root 64B | +0x080 (0x04A0) | EXISTS: merkle_commitment 64B @0x120 | EXISTS: payload_digest 64B@0 (SHA-512 root over 1 KiB leaves) | receipt_blake3 32B@112 (different role) | subject 32B@8 | EXISTS (ctrt_v2 @0x120; AodShadow payload_digest), widths match |
| 8 | hardware-witness audit digest 64B | +0x0C0 (0x04E0) | absent | absent | absent | absent | NEW (nearest: affidavit hc2_webauthn AFFI-HC2 witness; landed fmam-abi RefusalCode ends at 0xE50A — RFC 0xE50B/0xE50C incl. ERR_KEM_WITNESS_OR_CTRT_COVENANT are new codes) |
| 9 | seven 64-bit conservation counters (56B) | +0x120 (0x0520) | absent | absent | absent | absent | NEW (no counter bank anywhere; nearest: FMUM usage_meter, coldroom total_ticks accumulation) |
| 10 | entanglement check-word 8B = keyed SHA-512 fold over 0x0400..0x0557 and U* | +0x158 (0x0558) | GMAC tag 16B @0x170 (sealed, not the RFC fold) | pqc_seal 64B head = SHA-512 domain fold @200..264 | sig slot 208B @144..352 | chain_hash at record end | NEW as specified; nearest landed analogues are the AodShadow seal commitment and ctrt_v2 GMAC tag; the RFC fold binds U*, which is KD-22 BLOCKED-absent in v26.12.8 |
| 11 | ctrt Zero-Slack Seal 32B of 0x00 | 0x0560..0x057F | reserved 16B-must-be-zero @0x110 | pqc_seal [64..152) canonical zero | zero-buffer/zero-slack law (aod_codec) | pad@107 + 16B trailer | NEW as named; zero-slack/zero-ASCII pattern precedent is landed (fmam-core has_ascii_run_4, quarantine reserved-zero laws) |
| 12 | tail mirror of SHA-512(0x0400..0x055F) at +0xF80..+0xFBF | tail page k-1 | absent | absent | absent | absent | NEW (kin KD-44: tail-canary surface absent in v26.12.8) |

Row-3 footnote: the RFC conservation law (cumulative == prior cumulative + delta with no
unsigned overflow, parent-chain continuity, concession-horizon ceiling) has NO landed
implementation anywhere in fmam/cgap/affidavit — every landed ctrt layout is single-shot
seal/chain verification with no running balance. The nearest landed chain law is
coldroom `verify_ctrt_chain_native` parent-hash chaining (coldroom.rs:1223-1234).

## 4. Conflicts summary (higher stakes than plain "new")
- C1. Four different wire geometries already claim the `CTRT` name: affidavit ctrt_v2
  384B (version=2, ALIVE), affidavit RETIRED v1 352B (version=1, E50E-refused at the
  affidavit boundary), fmam-verify coldroom chain 352B records (version=1, ALIVE and
  gate-tested), fmam-abi FLAG_HAS_CTRT_352 (flag-only, two namespaces: u16 container
  0x01 + u32 response 1<<0). The RFC's 8-byte magic "CTRT\0\0\0\0" carries no version
  field: a landed 4-byte-magic reader sees bytes[4..8] as the version word — ctrt_v2
  reads version=0 (refused: expects 2, so a v1-header check refuses before length;
  decode refused), coldroom reads version=0 (its decode refuses non-1 versions). Net
  effect: the RFC magic choice makes the block unparseable by both landed CTRT parsers —
  deliberate-parser-breaking geometry, same class as WIRE_BREAK_REGISTER_26_12_9.md
  row 15 ("ADDITIVE-BUT-PARSER-BREAKING"; the register itself names "Inline ctrt 352B
  (KD-42)" at /Users/sac/fmam/docs/aoq4/WIRE_BREAK_REGISTER_26_12_9.md:23).
- C2. `FLAG_HAS_CTRT_352` name collision across namespaces (u16 container 0x01 REQUIRED
  on all frames, aod_codec.rs:35; u32 response 1<<0, fmam-abi lib.rs:34; KD-10). The RFC
  inline meter is a third meaning ("inline meter present"), deepening KD-10's
  namespace-separation law surface.
- C3. fmam-vectors fossils.rs fill_ctrt doc comment (:9) claims the affidavit-core map
  while writing a different one (:90-108); any lane using fossils.rs as the ctrt layout
  authority inherits the wrong map.
- C4. The RFC refusal vocabulary extends past the landed 0xE501..0xE50A (fmam-abi
  RefusalCode = 10 refusals + Ok today): 0xE50B, 0xE50C (ERR_KEM_WITNESS_OR_CTRT_COVENANT,
  RFC line 330) are new codes requiring fmam-abi enum + pinout changes.

## 5. Gate for the coordinator (UNVERIFIED this session)
This lane ran no build/test (subagent read-only guard). Relevant existing gates for any
future ctrt work, all via `scripts/cargo_serial.sh`: `cargo +1.98.0 test -p fmam-abi
--all-targets` (aod_codec + quarantine trailer courts), `-p fmam-core` (lib.rs Path 4
ctrt_352 courts :703-744), and fmam-verify `standalone_coldroom_court` (CTRT chain 1-bit
tamper court).

## 6. Bottom line
- Only landed tariff field anywhere: ctrt_v2 `OFF_TARIFF` u64 BE @0x0F0
  (/Users/sac/affidavit/affidavit-core/src/ctrt_v2.rs:62) — single value, no
  delta/cumulative split, no conservation law, not linked by fmam or cgap.
- The RFC inline block is additive-but-parser-breaking relative to all five landed
  families (KD-42, KD-43, WIRE_BREAK_REGISTER row 15). Fields 2 (delta tariff),
  4 (concession horizon), 8 (hardware-witness digest), 9 (seven conservation counters),
  10 (entanglement check-word), 11 (zero-slack seal), 12 (tail mirror) have NO landed
  counterpart at any width; fields 1 (magic), 3 (cumulative tariff), 5 (charter root),
  6 (parent hash), 7 (subject Merkle root) are exists/partial with named conflicts
  (C1-C4). No existing module (fmam-abi, fmam-core, fmam-verify, cgap-aoq) implements
  Clause 6-C conservation or the Clause 1-C congruence; both are net-new at the 26.12.9
  cutover.
