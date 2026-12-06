# 20-wave-ledger

Standing: UNVERIFIED

Backlog ledger for v26.12.5, as explored. No row has been executed or
gated by this lane; each row stays UNVERIFIED until a lane receipt lands.

## Facts read from disk

- Workspace version at `Cargo.toml:51` is 26.11.17 (target 26.12.5).
- Charter siblings: `docs/jira/v26.12.5/charter/` (01-scope, 05-blockers-register).
- Blocker ledger: `ops/BLOCKED.md`.

## Ledger

| ID | Item | Files | Standing |
|---|---|---|---|
| B1/B2 | cgap-arrow clippy: ipc.rs, generated_arrow_primitives.rs | crates/cgap-arrow/src/ | UNVERIFIED |
| B3 | chacha20 0.9.1 offline cache miss (cgap-crypto) | ops/BLOCKED.md | UNVERIFIED |
| B4/R3/V1 | Workspace bump 26.11.17 -> 26.12.5 (Cargo.toml line 51) | Cargo.toml, Cargo.lock, CHANGELOG.md, RELEASE_NOTES.md | UNVERIFIED |
| OI-4 | e2e admission ratio band assert/doc (LOW) | scripts/courts/court_e2e_arcus_cgap_smalt.sh | UNVERIFIED |
| KD-3/4/7 | Known-divergence closures | docs/jira/v26.11.4/KNOWN_DIVERGENCES.md | UNVERIFIED |
| ARROW-CLIPPY-1 | Verify landed, close B-CLIPPY-CGAP-ARROW | ops/BLOCKED.md | UNVERIFIED |
| R1/R2 | Top-level receipts lack sha header; lint coverage | receipts/, scripts/receipt_lint.py | UNVERIFIED |
| R4/J1 | v26.12.5 open-items, closing receipt, release notes | docs/jira/v26.12.5/ | UNVERIFIED |
| R5 | Verifier stuck at v26.10.31 | scripts/verify_v26.12.5.sh | UNVERIFIED |
| crypto/zero-string | zeroize --deps E=1; zero_string_gate zero artifacts | crates/cgap-crypto, scripts/ | UNVERIFIED |
| arrow transpose | Remove uninit set_len | crates/cgap-arrow/src/transpose.rs | UNVERIFIED |
| blake3 docs | README/Cargo description stale | crates/cgap-blake3/ | UNVERIFIED |
| court | repo_root walks one parent too many | crates/cgap-court/tests/shared_fixtures_court.rs | UNVERIFIED |
| ontology/ggen | av:version stale, gate0 replay, cli regen | ontology/cgap.ttl, crates/cli | UNVERIFIED |
| bench | cgap_e2e_consumer build, chains-seal clippy | crates/bench | UNVERIFIED |
| ex/ci | Elixir version drift, CI coverage | ex/, .github/workflows/ | UNVERIFIED |
| wasm/riscv | aoq-gate leg, no_std sweep, footprint, pccf-verifier-wasm | justfile, Makefile, scripts/footprint.sh | UNVERIFIED |
| ffi | Header banner and arrow pin | include/cgap.h | UNVERIFIED |

## Wave rules

- Version bump is single-owner (release lane); other lanes verify, not edit.
- Gates: boundary_gate, zero_string_gate, `just doctor`, `make gate0`.
- Closure needs per-row receipt with sha, command, un-piped exit.

## See Also

- `docs/jira/v26.12.5/charter/05-blockers-register.md`
- `docs/jira/v26.12.5/charter/03-version-bump-plan.md`
- `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
