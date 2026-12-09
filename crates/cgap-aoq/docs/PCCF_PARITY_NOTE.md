# PCCF Parity Note — cgap-aoq vs fmam-aoq4 (fmam KD-07 receipt residue)

Lane L-PCCF-CGAP, 2026-12-09. READ-ONLY investigation; this note is the only
file written. No src changes anywhere.
Question: cgap-aoq's new frame layer does not mirror fmam's verify_frame_pccf
(E58C PCCF-verify on FLAG_PCCF_V2_768 frames) because cgap-aoq has no pccf_v2
module. What is the MINIMAL faithful parity surface?

Status vocabulary note (no-overclaiming law): the gate command named in the
lane assignment was REFUSED by the environment's nocompile guard (subagents
do not run build/test/gates; the coordinator runs them). The existing frame
court is therefore UNVERIFIED this session; the coordinator gate to run is in
section 6. All other findings below are file-read receipts with paths and
line numbers.

## 1. Parity target (fmam side)

- /Users/sac/fmam/crates/fmam-aoq4/src/pccf_v2.rs (333 lines, "PccfV2
  Sha512HashLadderRangeV2"): 768-byte SHA-512 hash-ladder range envelope.
  Exports verify_pccf_v2 (branchless verifier), prove_pccf_v2 (fixture
  prover), finalize_envelope (test re-seal helper), claim_domain.
  Sole crypto dependency: sha2::Sha512 — PLAIN ITERATED SHA-512, multi-part
  hashing (sha512_parts(&[&[u8]])). Verifier structure:
  1. structural checks (magic "PCC2", ver=2, profile in {0xC2A0,0xC2A1} and
     equal to the frame profile_id, U >= L, claim_domain ==
     SHA-512(CLAIM_URI)[0..32], bound validity, comp_steps == sum(B_j),
     ctrl_hi == (TOTAL_STEPS - sum(B_j)) & 0xFFF);
  2. bound B derived branchlessly from (L, U, ctrl): lanes above pivot k
     keep M_j = U_j-L_j, lane k is M_k-1, lanes below k are 255, k==8 is the
     tight case B = M;
  3. the ladder: for every lane, evaluate ALL 255 coordinates p=1..=255,
     accepting a step only when p > B_j (bitwise-mask select) — 8 x 255 =
     TOTAL_STEPS = 2040 step hashes per envelope, each step_hash = SHA-512
     over DOM_STEP || lane || p || profile_le2 || claim_domain[0..16] ||
     state (96-byte input -> 2 compressions; ~4080 compressions per verify);
  4. root_rv = SHA-512(DOM_ROOT || profile_le2 || claim_domain || L_le8 ||
     terminals || salt), compared against buf[0x40..0x80];
  5. envelope_seal = SHA-512(DOM_SEAL || header64 || root_rv ||
     authority_pk_sha512), compared against buf[0x2C0..0x300].
- /Users/sac/fmam/crates/fmam-aoq4/src/frame.rs:270-280 verify_frame_pccf
  (11 lines): refuses E58C unless frame_flags & FLAG_PCCF_V2_768 != 0 AND
  payload.len() >= PCCF_V2_LEN (768); then delegates to verify_pccf_v2 with
  frame.hot.profile_id. Caller-opt-in after open(); open() itself never
  verifies PCCF in either implementation.

## 2. cgap side (what exists today)

- /Users/sac/cgap/crates/cgap-aoq/src/aoq4_kdf.rs: local FIPS 180-4 SHA-512
  (incremental Sha512::new/update/finalize, lines 71-128) + sha512 one-shot
  + HMAC/HKDF; header comment lines 1-2: "No sha2 in cgap Cargo.lock:
  implemented locally". The incremental hasher is exactly the primitive
  fmam's sha512_parts needs — plain iterated SHA-512 is fully expressible.
- aoq4_header.rs:40 FLAG_PCCF_V2_768 = 0x0002 — identical to fmam flags.rs;
  the check_flags reserved mask admits the bit.
- aoq4_refusal.rs:23 E58C PccfLadderProofInvalid — full wire encode/decode
  (code(), from_u16, ALL[11]); wire vocabulary unchanged.
- aoq4_header.rs:47-48 PROFILE_CNSA2_PURE_L5 = 0xC2A0,
  PROFILE_NATO_EU_HYBRID_L5 = 0xC2A1 — already mirrored.
- aoq4_frame.rs:1-9 discloses the non-mirror in its header comment ("NOT
  mirrored (disclosed): fmam frame.rs:270-280 verify_frame_pccf").
- Consequence (capability surface, not wire bytes): a cgap caller CANNOT
  perform PCCF admission at all — there is no function to call. fmam
  callers can. Frames open identically in both repos (open() never verifies
  PCCF in either); the divergence is the missing post-open admission hook,
  not divergent open() acceptance.

## 3. (a) Ladder expressibility and module estimate

Expressibility: YES. Every fmam pccf_v2.rs operation maps onto cgap-owned
primitives with no new dependency:
- sha512_parts(&[&[u8]]) -> Sha512::new(); for p in parts { h.update(p); }
  h.finalize()  (aoq4_kdf.rs incremental hasher)
- Sha512::digest(x) -> crate::aoq4_kdf::sha512(x)
- ct_eq / eq_u64 / lt_u64 / u16le / u32le / u64le -> plain fn copies
  (no_std-safe)
- refusal -> existing Aoq4Refusal::PccfLadderProofInvalid (E58C)
- profiles -> existing aoq4_header constants (0xC2A0 / 0xC2A1)

Constants that MUST mirror fmam pccf_v2.rs:20-44 (drift breaks byte
convergence with the oracle corpus):
- PCCF_V2_LEN 768; magic [u8;4] = *b"PCC2"; PCCF_V2_VERSION 2
- LANES 8, STEPS_PER_LANE 255, TOTAL_STEPS 2040 (u32)
- DOM_STEP [u8;12] = *b"AOQ4-HL2-V2\x00"; DOM_ROOT [u8;16] =
  *b"AOQ4-HL2-ROOT-V2"; DOM_SEAL [u8;16] = *b"AOQ4-HL2-SEAL-V2"
- CLAIM_URI = b"https://fmam.dev/ns/aoq/v4#NteBudgetTicks"
- OFF_ROOT 0x40, OFF_WITNESS 0x80, OFF_SALT 0x280, OFF_SEAL 0x2C0;
  header fields OFF_VER 0x04, OFF_PROFILE 0x06, OFF_LOWER 0x08,
  OFF_UPPER 0x10, OFF_CTRL 0x18, OFF_COMP 0x1C, OFF_CLAIM 0x20

Estimate for src/aoq4_pccf.rs (verify-only): ~200-230 lines — constants
(~30), helpers sha512_parts/ct_eq/eq_u64/lt_u64/le readers (~40),
bound_from_ctrl (~20), terminals_of (~20), root_of (~15), seal_of (~8),
claim_domain (~6), verify_pccf_v2 (~50), docs header (~15-30). Adding the
fixture prover prove_pccf_v2 (fmam's is 77 lines; the court needs it only
to synthesize extra positive rows — the corpus CASE rows already carry
envelope_sha512 digests, so a verify-only port courts purely against the 40
recorded CASE digests + 18 MUT rows + the 768-byte carry fixture) =>
~300-330 lines total, parity with fmam's 333-line pccf_v2.rs. Plus the
frame hook: verify_frame_pccf ~12 lines in aoq4_frame.rs (flag + len gate,
then delegate), mirroring fmam frame.rs:270-280. A court (~150 lines) can
reuse fmam's COMMITTED cross-corpus via the existing cross-repo fail-closed
read pattern (aoq4_frame_differential_court.rs:36-39):
- tests/vectors/pccf_v2_cases.txt — 40 CASE rows (v/L/U/profile/pivot_k/
  envelope_sha512; both profiles; u64 boundary cases incl. case-max-vU,
  case-degenerate-zero) + 18 MUT rows (offset+xor -> expected 0xE58C),
  generated by the Python oracle gen_pccf_v2_vectors.py
- tests/vectors/pccf_v2_carry_255_256.bin (768B valid envelope) +
  .sha512.frag — the every-byte-flip falsifier surface (fmam
  pccf_v2_court.rs fixture_every_byte_flip_refused proves 768/768
  single-bit flips -> E58C)
Perf: 2040 step hashes (~4080 compressions) per envelope verify —
deterministic, fine for host tests; linked-footprint/runtime cost is a
TARGET until measured with a stated method.

## 4. (b) Golden gap finding

GOLDEN GAP CONFIRMED. fmam's committed frame goldens
(/Users/sac/fmam/crates/fmam-aoq4/tests/vectors/frame_sealed_golden.hex)
carry exactly three frames with FLAGS: 0x0001 (anchored_data_epoch1_seq0,
line 14), 0x0021 (refusal_band_epoch1_seq1, line 30), 0x0000
(unanchored_plain_epoch1_seq2, line 46). NO committed golden frame carries
FLAG_PCCF_V2_768 (0x0002). E58C is therefore NOT reachable through the
frame goldens today, in either repo: fmam's frame_golden_court.rs contains
no PCCF/E58C reference at all (grep over that file returns nothing for
PCCF|pccf|E58C|verify_frame).
The only committed artifact exercising the flag bit is cgap's header golden
(tests/vectors/aoq4_header_golden.hex HEADER row, flags 0x0003 =
FLAG_SHA512_ANCHOR | FLAG_PCCF_V2_768) — header-DECODE level only. No
committed golden frame carries a 768B PCCF payload, so verify_frame_pccf
would have no golden frame to verify even if present. The real differential
surface for PCCF is the pccf_v2_cases.txt corpus + carry fixture (section
3), consumable cross-repo fail-closed exactly like the frame goldens.
Differential-only (no-module) honesty check: with no aoq4_pccf module, a
cgap court could assert only vocabulary parity (E58C decode/encode,
FLAG 0x0002 flag-legality) — proving nothing about actual PCCF
verification, with no cgap code to mutation-test. Honest, but nearly empty
for PCCF.

## 5. (c) Recommendation: FULL MODULE MIRROR (verify path) + frame hook, differential-court-verified

The minimal FAITHFUL surface is a verify-path module mirror + the 12-line
frame hook + a cross-corpus court. The prover (prove_pccf_v2) is optional
court sugar, not required for parity (40 committed CASE digests + 18 MUT
rows + carry fixture suffice).

Three-line tradeoff:
1. Mirror (~230 lines verify-only, ~330 with prover, +12-line frame hook):
   E58C becomes a real, mutation-testable refusal reachable on cgap's own
   surface; FLAG_PCCF_V2_768 stops being a dead bit; both implementations
   converge on one committed oracle corpus; cost is real code that must
   stay byte-faithful to the oracle.
2. Differential-only (0 src lines): wire vocabulary unchanged, disclosed
   gap stays honest — but FLAG_PCCF_V2_768 remains a dead bit on cgap wire
   frames and cgap callers permanently lack the PCCF admission capability
   fmam callers have; the gap can never be closed by goldens alone (none
   carries the flag — section 4).
3. Recommendation: mirror the verify path + frame hook, court against
   pccf_v2_cases.txt cross-repo; close the KD row only after that court is
   green.

## 6. Coordinator gate to run (court UNVERIFIED this session)

cd /Users/sac/cgap && cargo test --offline -p cgap-aoq --features aoq4-frame,nullifier-fs --test aoq4_frame_differential_court
(expected green as of the L-KD7C close; this lane did not compile or run it
— nocompile guard refused. A future aoq4_pccf.rs should additionally be
courted with a new pccf differential court over the corpus in section 3.)
