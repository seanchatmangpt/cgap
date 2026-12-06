# 19-open-items-index

Standing: PARTIAL

Grounding: on-disk facts read this session: Cargo.toml:51 is 26.11.17;
charter/ holds files 01,03-07,09,11-13 before this one; the four R1
receipts, scripts/receipt_lint.py, v26.11.6/open-items.md and ops/BLOCKED.md
exist; scripts/verify_v26.12.5.sh does not. Every row is a backlog claim,
UNVERIFIED until a lane runs its gate. No gate was run for this file.

As of 2026-12-05: this charter text predates the version bump; its 26.11.17 mentions are
historical "on disk at authoring" statements, and Cargo.toml:51 now reads 26.12.5.
Numbering of OI-N is canonical in ../open-items.md (OI-1..OI-5).

## Index

- B-VER (UNVERIFIED): Workspace 26.11.17 -> 26.12.5 (+ pins, ontology, ex, bindings, pccf,
    CHANGELOG)
  Source: Cargo.toml:51; charter/03-version-bump-plan.md
- B-CLIPPY (UNVERIFIED): cgap-arrow ipc.rs / generated_arrow_primitives.rs doc lints; verify
    landed first
  Source: crates/cgap-arrow/src/ipc.rs; ops/BLOCKED.md
- B-CHACHA (UNVERIFIED): chacha20 0.9.1 offline cache miss (cgap-crypto)
  Source: ops/BLOCKED.md
- B-ZEROIZE (UNVERIFIED): cgap-crypto external dep zeroize fails --deps
  Source: crates/cgap-crypto/Cargo.toml
- B-ZSTR (UNVERIFIED): zero_string_gate: cgap, cgap-gpu, cgap-integration zero artifacts;
    boundary_gate --strings cascade
  Source: scripts/zero_string_gate.py; scripts/boundary_gate.py
- B-TRANSPOSE (UNVERIFIED): Remove uninit set_len in transpose.rs
  Source: crates/cgap-arrow/src/transpose.rs
- B-BLAKE3 (UNVERIFIED): README/Cargo description stale (XOF claims, 26.11.2/26.11.3)
  Source: crates/cgap-blake3/README.md
- B-COURT (UNVERIFIED): repo_root() in shared_fixtures_court walks one parent too many
  Source: crates/cgap-court/tests/shared_fixtures_court.rs
- B-IGNORED (UNVERIFIED): Triage ignored tests in cgap-aoq, cgap-git
  Source: crates/cgap-aoq/tests; crates/cgap-git/tests/pack_demux_court.rs
- B-GATE0 (UNVERIFIED): gate0 replay, crates/cli regen, ggen.lock after bump
  Source: Makefile; crates/cli/ggen.lock; ggen.lock
- B-BENCH (UNVERIFIED): cgap_e2e_consumer build; chains-seal clippy; OI-1 closure
  Source: crates/bench; docs/jira/v26.11.6/open-items.md
- B-EX (UNVERIFIED): Elixir surface pins 26.11.5 vs mix.exs 26.11.17; CI coverage of ex
  Source: ex/mix.exs; .github/workflows/ci.yml
- B-FFI (UNVERIFIED): include/cgap.h banner, cgap-ffi cgap-arrow pin
  Source: include/cgap.h; crates/cgap-ffi/Cargo.toml
- B-WR (UNVERIFIED): justfile aoq-gate riscv grep mismatch; no_std riscv/wasm32 sweep; wasm-
    footprint pin; footprint.sh; pccf-verifier-wasm
  Source: justfile; scripts/footprint.sh; crates/wasm-footprint/Cargo.toml
- OI-5 (UNVERIFIED): Assert/document e2e admission ratio band (LOW); renamed from this
    index's former OI-4, which collided with open-items.md OI-4 (receipt_lint --strict RED)
  Source: scripts/courts/court_e2e_arcus_cgap_smalt.sh
- KD-3 (UNVERIFIED): ATTESTATION_LEN hand twin in cgap-core
  Source: docs/jira/v26.11.4/KNOWN_DIVERGENCES.md:61; crates/cgap-core/src/frame.rs
- KD-4 (UNVERIFIED): oabi-lookup BLOCKED-on-A19
  Source: KNOWN_DIVERGENCES.md:74; crates/cgap-ffi/src/oabi_lookup.rs
- KD-7 (UNVERIFIED): Gate _cgap_p28_invariant_check as internal
  Source: KNOWN_DIVERGENCES.md:112; crates/cgap-ffi/src/sovereign.rs
- R1 (UNVERIFIED): Four top-level receipts lack git-sha header
  Source: receipts/{lane-f-morsel-abi,w2-10,wave-a-aoq-decode,wave-a-no-unwrap}.md
- R2 (UNVERIFIED): No receipt-lint coverage of top-level receipts/
  Source: scripts/receipt_lint.py
- R4 (UNVERIFIED): No open-items.md, wave-closing-receipt.md, release notes for v26.12.5
  Source: docs/jira/v26.12.5/ (charter/ only; open-items.md absent)
- R5 (UNVERIFIED): Release verifier absent: scripts/verify_v26.12.5.sh (not on disk)
  Source: scripts/
- J2 (UNVERIFIED): Stale PARTIAL items in v26.11.6 open-items
  Source: docs/jira/v26.11.6/open-items.md

## Closure rule

A row closes only via its close condition and a receipt carrying sha, gate
command and un-piped exit. KD rows follow the register law in CLAUDE.md.

## See Also

- 05-blockers-register.md
- 06-kd-register-plan.md
- 03-version-bump-plan.md
- 07-receipt-standing-plan.md

