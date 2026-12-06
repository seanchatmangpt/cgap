# 09-risk-register

Standing: PARTIAL

Risk register for v26.12.5. Workspace version on disk is 26.11.17
(`/Users/sac/cgap/Cargo.toml:51`); no bump has been run. Every row is
UNVERIFIED until a gate is run against the exact subject this release.

## Register

| id | risk | source | likelihood | impact | mitigation |
|---|---|---|---|---|---|
| R-01 | cgap-arrow clippy errors under -D warnings block `-p cgap-*` clippy | `ops/BLOCKED.md` (B-CLIPPY-CGAP-ARROW, BLOCKED); `crates/cgap-arrow/src/ipc.rs`, `generated_arrow_primitives.rs` | UNVERIFIED | high | verify fix landed, re-run clippy, close ledger row |
| R-02 | generated_arrow_primitives.rs is generated; hand-edit is forbidden | `CLAUDE.md` (Generated artifacts) | UNVERIFIED | med | fix via template/graph, byte-identical replay |
| R-03 | offline cargo cache miss (chacha20 0.9.1) for cgap-crypto | backlog B3; `ops/BLOCKED.md` | UNVERIFIED | high | prime cache online once; record in BLOCKED.md |
| R-04 | version bump misses literals (per-crate pins, ontology, ex, pyproject, include/cgap.h, Cargo.lock) | `Cargo.toml`, `ontology/cgap.ttl`, `ex/mix.exs` | UNVERIFIED | high | single release-owner lane; grep sweep for 26.11.x |
| R-05 | bump collides with frozen byte-pins (license URN, SHACL IRIs) | `CLAUDE.md` (Conventions) | UNVERIFIED | high | sweep excludes frozen pins; diff-check |
| R-06 | registry collisions or slides at publish | `CLAUDE.md` (Publish law); `docs/jira/v26.11.3/receipts/zd-119-cgap-preflight.md` | UNVERIFIED | med | re-census; one attempt per crate; 1h backoff |
| R-07 | zero_string_gate / boundary_gate refuse (zero scanned artifacts) | `scripts/zero_string_gate.py`, `scripts/boundary_gate.py` | UNVERIFIED | high | build profile artifacts first; gate exit 0 |
| R-08 | cgap-crypto external dep zeroize fails --deps check | `crates/cgap-crypto/Cargo.toml` | UNVERIFIED | med | decide allowlist or in-tree replacement |
| R-09 | gate0 replay not byte-stable after bump | `Makefile` (gate0), `ggen.lock` | UNVERIFIED | high | rm ggen.lock && sync run twice, cmp |
| R-10 | crates/cli regen drift (hand patch vs generated) | `crates/cli/manifest_patch.py` | UNVERIFIED | med | regen per CLAUDE.md, diff |
| R-11 | court harness path bug (shared_fixtures_court repo_root) | `crates/cgap-court/tests/shared_fixtures_court.rs` | UNVERIFIED | med | fix, run full cgap-court suite |
| R-12 | ignored tests hide regressions (aoq, git) | `crates/cgap-aoq/tests/`, `crates/cgap-git/tests/pack_demux_court.rs` | UNVERIFIED | low | triage; loud skips only |
| R-13 | KD-3/KD-4/KD-7 open; closing without close condition | `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md` (has uncommitted edits) | UNVERIFIED | med | close only via close condition + KD-COVERS token |
| R-14 | stale/header-less receipts; no lint on top-level `receipts/` | `scripts/receipt_lint.py`, `receipts/*.md` | UNVERIFIED | low | extend lint; errata, never rewrite |
| R-15 | verifier script stuck at v26.10.31 | `scripts/verify_v26.12.5.sh` | UNVERIFIED | med | regenerate verifier for 26.12.5 |
| R-16 | no_std riscv/wasm32 legs never run (grep/target mismatch) | `justfile` (aoq-gate) | UNVERIFIED | med | fix grep; add per-crate legs |
| R-17 | footprint truth depends on toolchain preconditions | `scripts/footprint.sh`; llvm path note in `CLAUDE.md` | UNVERIFIED | low | precondition checks, loud skip |
| R-18 | wasm-footprint pins registry 26.11.5 | `crates/wasm-footprint/Cargo.toml` | UNVERIFIED | med | repin or document |
| R-19 | concurrent lane edits to shared Cargo.toml freeze compile | lane law, compile-freeze SLA | UNVERIFIED | high | one owner for Cargo.toml; 10-min revert |
| R-20 | build-root leases leave debris | `scripts/lease_janitor.py` | UNVERIFIED | low | delete /tmp targets; janitor |
| R-21 | OI-4 e2e admission ratio band undocumented | `scripts/courts/court_e2e_arcus_cgap_smalt.sh` | UNVERIFIED | low | assert or document band |
| R-22 | Elixir surface pins 26.11.5 while mix.exs is 26.11.17; CI lacks ex | `ex/mix.exs`, `.github/workflows/ci.yml` | UNVERIFIED | med | sync pins; add ex job |

## Residual

No risk above is retired. Retirement requires command + exit this session.

## See Also

- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
- `/Users/sac/cgap/docs/jira/v26.11.2/_LANES-TEMPLATE.md`
