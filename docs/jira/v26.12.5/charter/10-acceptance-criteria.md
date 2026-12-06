# 10-acceptance-criteria

Standing: UNVERIFIED

Charter section for v26.12.5. No criterion below was run in this lane; each is a
target gate to be witnessed (command + un-piped exit) by the owning lane.
Workspace version on disk at authoring: 26.11.17 (`/Users/sac/cgap/Cargo.toml:51`).

## Release identity

- AC-1: `Cargo.toml` workspace version is 26.12.5; `cargo metadata` shows 26
  members at 26.12.5 and `Cargo.lock` agrees.
- AC-2: no stale 26.11.17 / 26.11.5 literals in
  `/Users/sac/cgap/crates/*/Cargo.toml`, `/Users/sac/cgap/ontology/cgap.ttl`,
  `/Users/sac/cgap/ex/mix.exs`, `/Users/sac/cgap/bindings/python/pyproject.toml`,
  `/Users/sac/cgap/include/cgap.h`; frozen byte-pins (license URN, SHACL IRIs)
  untouched.
- AC-3: CHANGELOG, RELEASE_NOTES, `/Users/sac/cgap/CLAUDE.md` restate 26.12.5.

## Blocker closure

- AC-4: `cargo clippy --offline --locked -p cgap-arrow -- -D warnings` exits 0
  (ipc.rs doc comments, generated_arrow_primitives.rs lines 96, 102-104); then
  `B-CLIPPY-CGAP-ARROW` closes in `/Users/sac/cgap/ops/BLOCKED.md`.
- AC-5: `B-CARGO-CHACHA20-0.9.1` is resolved (cache present) or remains BLOCKED
  with a pre-validated command; never closed without a re-run.
- AC-6: `python3 scripts/zero_string_gate.py` and `python3 scripts/boundary_gate.py
  --strings` exit 0 (cgap, cgap-gpu, cgap-integration scanned artifacts nonzero).
- AC-7: cgap-court `shared_fixtures_court` repo_root fixed; `cargo test -p
  cgap-court` exits 0.

## Gates and courts

- AC-8: `make gate0` exits 0 (ggen sync x2 byte-identical, C header compile).
- AC-9: `just doctor` exits 0 (all GREEN).
- AC-10: aoq/crypto/p28 test gates and `crates/integration` tests pass at 26.12.5.
- AC-11: no-std riscv32imc/wasm32 check covers all no_std crates (justfile,
  Makefile).
- AC-12: every court names an anti-vacuity mutation and flips in a /tmp sandbox
  with sha256-exact restore plus mtime bump.

## Known divergences and receipts

- AC-13: KD-3, KD-4, KD-7 each close only via their close condition in
  `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`, or stay open.
- AC-14: `scripts/receipt_lint.py` covers top-level `receipts/`; the four
  headerless receipts gain git-sha headers or stay UNVERIFIED.
- AC-15: `docs/jira/v26.12.5/open-items.md`, `wave-closing-receipt.md`, and
  `docs/releases/v26.12.5-release-notes.md` exist; `scripts/verify_v26.12.5.sh`
  replaces the v26.10.31-pinned verifier.
- AC-16: closing receipt carries sha == HEAD, gate command, un-piped exit.

## See Also

- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
- `/Users/sac/cgap/docs/jira/v26.11.2/_LANES-TEMPLATE.md`
