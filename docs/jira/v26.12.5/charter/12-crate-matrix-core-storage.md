# 12-crate-matrix-core-storage

Standing: PARTIAL

Charter section for v26.12.5 covering the arrow, crypto, core, ffi and
storage crate surface. Facts below were read from disk on 2026-12-05;
no gate was run for this section, so every fix item is UNVERIFIED.

## Baseline facts (read from disk)

- Workspace version is `26.11.17` at `/Users/sac/cgap/Cargo.toml:51`.
  Target is `26.12.5`.
- `ATTESTATION_LEN: usize = 80` exists in
  `/Users/sac/cgap/crates/cgap-core/src/frame.rs:42` (KD-3 twin).
- KD-3 and KD-7 rows live in
  `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
  (KD-3 at line 61, KD-7 at line 112). KD-4 is in the same register.
- No charter dir existed before this file.

## Backlog matrix

| Id | Crate | Item | Standing |
|---|---|---|---|
| B1 | cgap-arrow | ipc.rs empty-line-after-doc clippy | UNVERIFIED |
| B2 | cgap-arrow | generated_arrow_primitives.rs doc lints | UNVERIFIED |
| ARROW-CLIPPY-1 | cgap-arrow | confirm landed, close ledger row | UNVERIFIED |
| B3 | cgap-crypto | chacha20 0.9.1 offline cache miss | UNVERIFIED |
| B1c | cgap-crypto | zeroize runtime dep fails --deps | UNVERIFIED |
| B1t | cgap-arrow | transpose.rs uninit set_len removal | UNVERIFIED |
| KD3 | cgap-core | ATTESTATION_LEN hand twin | UNVERIFIED |
| KD4 | cgap-ffi | oabi_lookup blocked on A19 | UNVERIFIED |
| KD7 | cgap-ffi | gate _cgap_p28_invariant_check internal | UNVERIFIED |
| OI-4 | scripts | e2e admission ratio band | UNVERIFIED |
| B4 | workspace | bump 26.11.17 to 26.12.5 | UNVERIFIED |

## Files per item

- cgap-arrow: `/Users/sac/cgap/crates/cgap-arrow/src/ipc.rs`,
  `generated_arrow_primitives.rs`, `transpose.rs`, `Cargo.toml`.
  B2 file is generated: fix via the graph, never by hand-edit.
- cgap-crypto: `/Users/sac/cgap/crates/cgap-crypto/Cargo.toml`;
  ledger `/Users/sac/cgap/ops/BLOCKED.md`.
- cgap-ffi: `/Users/sac/cgap/crates/cgap-ffi/src/sovereign.rs`,
  `oabi_lookup.rs`.
- OI-4: `/Users/sac/cgap/scripts/courts/court_e2e_arcus_cgap_smalt.sh`.

## Acceptance (per crate, exit codes to be captured)

- `cargo clippy -p cgap-arrow -- -D warnings` exits 0.
- `cargo test -p cgap-core -p cgap-storage -p cgap-arrow` exits 0.
- `cargo test -p cgap-crypto` exits 0 or B3 stays BLOCKED (offline
  registry cache; needs network, an operator-only item).
- Each KD row closes only via its close condition; a documenting
  court is not a fix. Fix sites carry `// KD-COVERS: KD-n`.
- Version bump touches the root manifest only; crates inherit.

## Anti-vacuity

Each court names a mutation that must flip it, run on a /tmp sandbox
copy with sha256-exact restore plus mtime bump before rebuild.

## See Also

- `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/docs/jira/v26.11.2/_LANES-TEMPLATE.md`
