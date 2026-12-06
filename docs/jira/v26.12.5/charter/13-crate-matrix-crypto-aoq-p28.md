# 13-crate-matrix-crypto-aoq-p28

Standing: PARTIAL

Charter section for v26.12.5, crates cgap-aoq, cgap-crypto, cgap-p28.
Facts below were read from disk on 2026-12-05; no gate was run by this
lane, so nothing here is ALIVE.

## Observed baseline

- Workspace version: `/Users/sac/cgap/Cargo.toml:51` reads 26.11.17.
  Target is 26.12.5. aoq/crypto/p28 inherit the workspace version.
- cgap-crypto declares `zeroize` (`crates/cgap-crypto/Cargo.toml:27`)
  and `chacha20poly1305` (line 53). Whether `--deps` E=1 is caused by
  zeroize is UNVERIFIED here.
- Crate-matrix charter dir did not exist before this file.

## Backlog (UNVERIFIED unless noted)

| id | item | owned path |
|---|---|---|
| V1 | Bump workspace 26.11.17 to 26.12.5 | `Cargo.toml` |
| V2 | Re-run aoq purity_gate and p28 tests at new version | aoq `tests/purity_gate.rs`, p28 `tests/` |
| B3 | chacha20 0.9.1 offline cache miss | `ops/BLOCKED.md` |
| B1c | zeroize external runtime dep fails `--deps` | `crates/cgap-crypto/Cargo.toml` |
| KD-3 | ATTESTATION_LEN hand twin (80, `frame.rs:42`) | `crates/cgap-core/src/frame.rs` |
| KD-4 | oabi-lookup BLOCKED-on-A19 | `crates/cgap-ffi/src/oabi_lookup.rs` |
| KD-7 | gate `_cgap_p28_invariant_check` as internal | `crates/cgap-ffi/src/sovereign.rs` |
| INT-2 | Triage ignored aoq tests | `crates/cgap-aoq/tests/` |

## Acceptance (to be run, not yet run)

- `cargo test -p cgap-aoq -p cgap-crypto -p cgap-p28` exit 0 at 26.12.5.
- `python3 scripts/boundary_gate.py` and `zero_string_gate.py` exit 0.
- KD rows close only via their close condition in
  `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`, with `// KD-COVERS: KD-n`.
- Each court names its anti-vacuity mutation, run in a /tmp sandbox.

## Frozen pins

A04 header 128B, A17 attestation 80B, seeds `0xBF58_476D_1CE4_E5B9` and
`0xA20C_0FFE_E5A7_E000`, license URN p28-sil:v2.1.0-sovereign: no change.

## See Also

- `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/docs/jira/v26.11.2/_LANES-TEMPLATE.md`
