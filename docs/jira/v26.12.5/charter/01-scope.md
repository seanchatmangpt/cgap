# 01-scope

Standing: PARTIAL

Charter scope for v26.12.5. Facts re-read from disk 2026-12-05: workspace
`Cargo.toml` still reads `version = "26.11.17"` (line 51). The
`docs/jira/v26.12.5/` dir did not exist before this lane; `scripts/verify_v26.12.5.sh`
is absent. No gate was run by this lane, so nothing here is ALIVE.

## In scope (backlog items, all UNVERIFIED until a lane runs its gate)

- Version bump 26.11.17 -> 26.12.5: `Cargo.toml`, `Cargo.lock`, per-crate pins,
  `ontology/cgap.ttl`, `ontology-packs/{cloud,fibo}/Cargo.toml`, `ex/` (mix.exs, lib,
  tests), `bindings/python/pyproject.toml`, `.github/workflows/{ci,publish}.yml`,
  `include/cgap.h`, `CHANGELOG.md`, `RELEASE_NOTES.md`, `CLAUDE.md`.
- Clippy and doc lints: `crates/cgap-arrow/src/ipc.rs`,
  `crates/cgap-arrow/src/generated_arrow_primitives.rs` (generated: fix via graph),
  `crates/cgap-arrow/src/transpose.rs` uninit `set_len`.
- Blockers ledger `ops/BLOCKED.md`: chacha20 0.9.1 offline cache miss, cgap-arrow
  clippy closure, ledger update.
- Gates: `cgap-crypto` zeroize `--deps` failure, `scripts/zero_string_gate.py` and
  `scripts/boundary_gate.py --strings` cascade, `make gate0` replay,
  `crates/cli` ggen regen consistency.
- Courts: `crates/cgap-court/tests/shared_fixtures_court.rs` repo_root(), full
  cgap-court suite, ignored tests in cgap-aoq and cgap-git.
- Known divergences in `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`: KD-3
  (`crates/cgap-core/src/frame.rs`), KD-4 (`crates/cgap-ffi/src/oabi_lookup.rs`),
  KD-7 (`crates/cgap-ffi/src/sovereign.rs`).
- Receipts: four top-level `receipts/` files lacking git-sha headers;
  `scripts/receipt_lint.py` coverage of `receipts/`.
- Release artifacts: `docs/jira/v26.12.5/{open-items,wave-closing-receipt}.md`,
  `docs/releases/v26.12.5-release-notes.md`, `scripts/verify_v26.12.5.sh`.
- Footprint/no_std: `justfile` aoq-gate riscv leg, no_std riscv/wasm32 sweep,
  `crates/wasm-footprint`, `scripts/footprint.sh`, `crates/pccf-verifier-wasm`.
- Docs: `crates/cgap-blake3/README.md` and Cargo description drift;
  `docs/jira/v26.11.6/open-items.md` stale PARTIAL rows; bench OI-1 residual and
  `crates/bench/benches/chains-seal.rs`; OI-4 e2e ratio band in
  `scripts/courts/court_e2e_arcus_cgap_smalt.sh`.

## Out of scope

- Publishing to crates.io (publish law: one attempt per crate, post-window).
- Re-scaffolding cgap-datafusion (removed).
- Changing frozen seeds or byte-pins (license URN, SHACL IRIs).
- Hand-editing generated artifacts.

## See Also

- `/Users/sac/cgap/CLAUDE.md`
- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
