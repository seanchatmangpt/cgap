# 14-crate-matrix-ffi-cli

Standing: PARTIAL

Charter section for v26.12.5: crate matrix, FFI membrane, standalone CLI.
Facts were read from disk at 2026-12-05; no gate was run for this charter,
so nothing here is ALIVE. Workspace version on disk is 26.11.17
(`/Users/sac/cgap/Cargo.toml:51`).

## Scope

- Crate matrix: `/Users/sac/cgap/crates/*` plus two ontology packs.
- FFI: `/Users/sac/cgap/crates/cgap-ffi`, header
  `/Users/sac/cgap/include/cgap.h`.
- CLI: `/Users/sac/cgap/crates/cli` (standalone ggen crate, not a member).

## Backlog

| Id | Item | Files | Standing |
|---|---|---|---|
| B1 | cgap-arrow ipc.rs empty-line-after-doc clippy | crates/cgap-arrow/src/ipc.rs | UNVERIFIED |
| B2 | generated_arrow_primitives.rs doc lints (96, 102-104) | crates/cgap-arrow/src/generated_arrow_primitives.rs | UNVERIFIED |
| ARROW-CLIPPY-1 | verify fix landed, close B-CLIPPY-CGAP-ARROW | ops/BLOCKED.md | UNVERIFIED |
| B3 | chacha20 0.9.1 offline cache miss, cgap-crypto | ops/BLOCKED.md | UNVERIFIED |
| B4/V1/B3-4 | bump 26.11.17 to 26.12.5, inter-crate pins | Cargo.toml, crates/*/Cargo.toml | UNVERIFIED |
| KD7 | gate `_cgap_p28_invariant_check` as internal | crates/cgap-ffi/src/sovereign.rs | UNVERIFIED |
| KD3 | ATTESTATION_LEN hand twin in cgap-core | crates/cgap-core/src/frame.rs | UNVERIFIED |
| KD4 | oabi-lookup BLOCKED-on-A19 | crates/cgap-ffi/src/oabi_lookup.rs | UNVERIFIED |
| ffi-1 | stale header banner, cgap-arrow pin | include/cgap.h, crates/cgap-ffi/Cargo.toml | UNVERIFIED |
| transpose | uninit set_len removal | crates/cgap-arrow/src/transpose.rs | UNVERIFIED |
| cgap-blake3 | README XOF/keyed claims, stale 26.11.2 text | crates/cgap-blake3/README.md | UNVERIFIED |
| court | repo_root walks one parent too many | crates/cgap-court/tests/shared_fixtures_court.rs | UNVERIFIED |
| INT-2 | triage ignored tests in cgap-aoq, cgap-git | crates/cgap-aoq/tests, crates/cgap-git/tests | UNVERIFIED |
| CLI-B3/B4 | gate0 replay, crates/cli regen consistency | Makefile, crates/cli/ggen.lock | UNVERIFIED |
| WR-3 | wasm-footprint pins registry 26.11.5 | crates/wasm-footprint/Cargo.toml | UNVERIFIED |
| OI-4 | e2e admission ratio band undocumented (LOW) | scripts/courts/court_e2e_arcus_cgap_smalt.sh | UNVERIFIED |

## Fences

- CLI regeneration: `cd crates/cli && rm Cargo.toml && ggen sync run &&
  python3 manifest_patch.py`; never hand-edit generated files
  (see `/Users/sac/cgap/CLAUDE.md`).
- Frozen seeds and byte-pins are never swept.
- KD rows close only via their close condition in
  `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md` (KD-3 at
  line 61, KD-4 at 74, KD-7 at 112); fix sites carry `// KD-COVERS: KD-n`.
- CGAP status codes are never conflated (see CLAUDE.md Conventions).

## Acceptance (TARGET, unrun)

- `cargo build --workspace` exit 0 at 26.12.5.
- `cargo clippy -p cgap-arrow` clean after B1/B2.
- `cargo test -p cgap-court` exit 0 after the repo_root fix.
- `make gate0` exit 0, byte-identical double sync.
- Each fix names an anti-vacuity mutation; a court that cannot flip is FAIL.

The coordinator runs these gates; this lane ran none.

## See Also

- `/Users/sac/cgap/CLAUDE.md`
- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
