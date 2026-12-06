# 15 Test Court Plan

Standing: PARTIAL

Charter section for v26.12.5. Facts below were read from disk on 2026-12-05;
no gate was run by this lane, so every court standing is UNVERIFIED until
its owning lane records command + exit.

## Court inventory (read from disk)

- `crates/cgap-court/tests/shared_fixtures_court.rs` - `repo_root()` walks
  three `.parent()` calls from `CARGO_MANIFEST_DIR` (crates/cgap-court),
  which is one too many (B1 of the court lane).
- `tests/court_verdict.rs` - verdict harness (`cargo test -p cgap-court`).
- `scripts/courts/court_e2e_arcus_cgap_smalt.sh` - e2e court (OI-4).
- `scripts/courts/court_cross_platform_qualification.sh`.
- Ignored release-only stress: `crates/cgap-aoq/tests/
  macro_federation_stress.rs:470`, `macro_clearing_stress.rs:455`.

## Court plan per backlog item

| Item | Court | Anti-vacuity mutation |
|---|---|---|
| Court B1 | Fix `repo_root()` (drop one parent); run full cgap-court | restore extra parent in /tmp copy: fixture scan must fail |
| Arrow clippy B1/B2 | `cargo clippy -p cgap-arrow -- -D warnings` | re-add blank line after doc comment in sandbox: clippy must exit nonzero |
| Arrow transpose | cgap-arrow tests after removing uninit `set_len` | sandbox reintroduce `set_len`: miri or unsafe scan must flag |
| Version bump | `cargo metadata` all members == 26.12.5; `make gate0` | leave one literal at 26.11.17: sweep must fail |
| KD-3/4/7 | register row flips only via close condition | sandbox revert gating: court must flip |
| Receipts R1/R2 | `python3 scripts/receipt_lint.py` incl. `receipts/` | strip git-sha header in sandbox: lint exit 1 |
| zero_string / boundary | `scripts/zero_string_gate.py --self-check` | built-in self-check |
| OI-4 | assert admission ratio band in e2e script | shift band bound: script must exit 1 |
| WR-1 | `just aoq-gate` riscv leg actually executes | rename target in grep: leg must LOUD_SKIP |
| Ignored tests | triage: run with `--ignored` in release or record reason | n/a, record only |

## Rules

- Mutations run on /tmp sandbox copies; restore sha256-exact then `touch`.
- Build roots `/tmp/target-<lane>` deleted at lane end.
- Skips print `[SKIP] <reason>`; no sleeps; poll with Instant deadlines.
- Exit codes: 0 pass / 1 fail / 2 subject missing / 3 loud skip.
- Seeds frozen: `0xBF58_476D_1CE4_E5B9`, `0xA20C_0FFE_E5A7_E000`.

## Fences (must not regress)

`cargo build --workspace`, `cargo test -p cgap-court`, `just doctor`,
`python3 scripts/boundary_gate.py`, `python3 scripts/zero_string_gate.py`,
`make gate0`.

## See Also

- `docs/jira/v26.12.5/charter/05-blockers-register.md`
- `docs/jira/v26.12.5/charter/01-scope.md`
- `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
