# Open items — cgap v26.12.5

Standing: PARTIAL

Open-items register for the v26.12.5 milestone (`HEAD` `bdd7de59b28a14f188f35632941ba54dcd00c7c3` + working tree, updated 2026-12-05 by lane W03-L18).
Scope: `docs/jira/v26.12.5/charter/01-scope.md`; blockers:
`docs/jira/v26.12.5/charter/05-blockers-register.md` and `ops/BLOCKED.md`.
Items remain UNVERIFIED, PARTIAL, OPEN, or BLOCKED unless explicitly recorded with a gate command and exit code observed on the exact subject.

## OI-1 — Blocker R1: clippy / build / cache debt per `ops/BLOCKED.md` (PARTIAL)

- `B-CLIPPY-CGAP-ARROW` (`RESOLVED` in working tree):
  - `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo clippy --offline --locked -p cgap-arrow -p cgap-p28 --all-targets -- -D warnings` -> `exit 0` (`W03-L18`, matching `W02-L02`).
  - Residual generator drift noted in `ops/BLOCKED.md`: `crates/cgap-arrow/src/generated_arrow_primitives.rs` carries a working-tree doc-comment fix while `ggen sync run --dry-run --skip-ea-admission` exits `1` (`[FM-PACK-008]` on `aoq-pack` per `W02-L02`), leaving upstream `../ggen-marketplace/packs/cgap-pack/templates/arrow_primitives.rs.tmpl` + `ggen.lock` unregenerated.
- `B-CARGO-CHACHA20-0.9.1` (`RESOLVED`):
  - `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo check --offline --locked -p cgap-crypto` -> `exit 0`.
  - `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo test --offline --locked -p cgap-crypto` -> `exit 0` (23 suites, 131 passed, 0 failed, 0 ignored).
- `B-CARGO-ZEROIZE-1.9.1` and `B-26125-02` (`RESOLVED`):
  - `zeroize v1.9.1` compiles offline under `cgap-crypto` (`exit 0`); `crates/cgap-crypto/src/mldsa.rs` has `0` `unsafe` blocks (checked via `grep -n unsafe`) and uses safe in-tree `mod wipe`.
- `B-CGAP-CLI-PATCH-DRIFT` (`BUILD_BROKEN` / `BLOCKED`):
  - `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo clippy --offline --locked --manifest-path crates/cli/Cargo.toml --all-targets -- -D warnings` -> `exit 101` (`clap-noun-verb v26.9.1` path patch unused against generated `=26.8.22` pins; `crates/cli/Cargo.lock` cannot update under `--locked` due to `26.11.3` vs `26.12.5` drift; `ops/BLOCKED.md` also notes 3/161 missing `.crate` cache entries).

## OI-2 — Blocker R2: version bump 26.11.17 -> 26.12.5 (PARTIAL)

- Workspace bump landed in working tree (uncommitted on `bdd7de59`):
  - `Cargo.toml:51` reads `version = "26.12.5"`.
  - `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo metadata --offline --no-deps --format-version 1` -> `exit 0` (`26` workspace members, `0` non-`26.12.5` packages).
  - `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo check --offline --locked --workspace --all-targets` -> `exit 0`.
- Remaining gaps preventing closure:
  - Manifest and lockfile edits remain uncommitted in the working tree.
  - Standalone `crates/cli/Cargo.toml:6` remains `26.11.17` (`B-CGAP-CLI-PATCH-DRIFT`, `exit 101`).
  - Standalone `crates/wasm-footprint/Cargo.toml` and 9 standalone `Cargo.lock` files fail `--offline --locked` (`OI-6`).

## OI-3 — Blocker R3: KD-3, KD-4, KD-7 open divergences (PARTIAL)

Register: `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`.

- `KD-3` (`OPEN`): `crates/cgap-core/src/frame.rs:42` still defines `pub const ATTESTATION_LEN: usize = 80;`.
- `KD-4` (`OPEN`, `BLOCKED-on-A19`): `crates/cgap-ffi/src/oabi_lookup.rs:1-49` remains a typed `UNSUPPORTED(scope)` decision record.
- `KD-7` (close gate verified; `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md:141` still reads `CLOSED-PENDING-GATE` in working tree):
  - `! grep -q _cgap_p28_invariant_check /Users/sac/cgap/include/cgap.h` -> `exit 0`.
  - Within `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo test --offline --locked -p cgap-ffi sovereign`, both `sovereign::kd7_internal_symbol_court::header_never_declares_invariant_check` and `sovereign::kd7_internal_symbol_court::detector_flips_on_injected_symbol` passed (`ok`), while the full `sovereign` filter exited `101` due to `OI-7`.

## OI-4 — `receipt_lint --strict` is RED on pre-existing v26.11.2 docs (LOW, OPEN)

- `python3 scripts/receipt_lint.py --strict` -> `exit 1` at `HEAD` `bdd7de59` (`RECEIPT-LINT: FAIL 500 claim + 1641 struct (191 docs scanned)` on pre-existing `docs/jira/v26.11.2/` docs; none in `v26.12.5`).
- Scoped gate `python3 scripts/receipt_lint.py --strict --dir docs/jira/v26.12.5` -> `exit 0` (`STRICT-PASS`).

## OI-5 — Assert/document e2e admission ratio band (LOW, PARTIAL)

- `scripts/courts/court_e2e_arcus_cgap_smalt.sh:106-110` now asserts `0.05 <= ratio <= 0.95` and documents the `[0.05, 0.95]` band.
- Runtime e2e court remains `UNVERIFIED` / skipped: `bash scripts/courts/court_e2e_arcus_cgap_smalt.sh` -> `exit 3` (`COURT-SKIP[E2E-BINARIES-ABSENT]: cgap consumer /Users/sac/cgap/target/debug/cgap_e2e_consumer`).

## OI-6 — Standalone offline cache & lockfile drift (BLOCKED)

- `B-WASM-FOOTPRINT-OFFLINE-CACHE`: `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo check --offline --locked --manifest-path crates/wasm-footprint/Cargo.toml --all-targets` -> `exit 101` (`failed to select a version for the requirement cgap-arrow = "^26.12.5"`).
- `B-STANDALONE-LOCKFILE-DRIFT` (per `ops/BLOCKED.md`, `W03-L19`; not individually re-run in `W03-L18`): 9 standalone crate `Cargo.lock` files (`cgap-fleet-ops`, `cgap-mcp`, `cgap-ocel2`, `cgap-receipt`, `cgap-verification`, `csct`, `journal-export`, `pccf-verifier-wasm`, `examples/sovereign-e2e`) exit `101` under `cargo check --offline --locked --all-targets` after the working-tree `26.12.5` manifest bump.

## OI-7 — `cgap-ffi` zero-string gate court fails on unbuilt debug artifacts (OPEN)

- `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo test --offline --locked -p cgap-ffi sovereign` -> `exit 101` (`35 passed; 1 failed`):
  - Failing test: `sovereign::wave9_courts::wave9_a07_zero_string_gate_over_all_built_crates` (`exit 2`: `GATE-REFUSED: execution-crate-no-artifacts cgap,cgap-beam,cgap-gpu,cgap-integration` at `profile=debug` in `/Users/sac/cgap/target/debug`).

## OI-8 — Remaining workspace courts, release verifier, and dirty tree (PARTIAL / UNVERIFIED)

- Verified in `W03-L18`: `CARGO_TARGET_DIR=/private/tmp/v26125-w03-l18 cargo test --offline --locked -p cgap-court` -> `exit 0` (`14 passed` in `court_verdict`, `3 passed` in `shared_fixtures_court`).
- Remaining `UNVERIFIED` / unrun in this wave: `scripts/verify_v26.12.5.sh`, `make gate0`, `just doctor`, `scripts/zero_string_gate.py` / `scripts/boundary_gate.py --strings`, `no_std` riscv32imc/wasm32 sweep, `cgap-aoq`/`cgap-git` ignored test triage, `cgap-blake3` runtime court (`docs/jira/v26.12.5/waves/crate-reality/cgap-blake3.md` stays `UNVERIFIED`), and committing the working-tree release changes cleanly.
