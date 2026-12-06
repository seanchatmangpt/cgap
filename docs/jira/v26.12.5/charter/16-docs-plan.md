# 16-docs-plan

Standing: PARTIAL

Docs plan for v26.12.5. Facts re-read from disk 2026-12-05: workspace
`Cargo.toml` line 51 reads `version = "26.11.17"`; `docs/jira/v26.12.5/`
holds only `charter/` (no open-items, closing receipt, or release notes);
`scripts/verify_v26.12.5.sh` is absent (only `scripts/verify_v26.10.31.sh`).
No gate was run by this lane; every item below is UNVERIFIED until its owner
lane runs the command and records the exit code.

## Documents to author

| Path | Purpose | Standing |
|---|---|---|
| `docs/jira/v26.12.5/open-items.md` | register of OI rows (OI-4 band) | UNVERIFIED |
| `docs/jira/v26.12.5/wave-closing-receipt.md` | sha-bound closing receipt | UNVERIFIED |
| `docs/jira/v26.12.5/code-alignment.md` | milestone index (J1) | UNVERIFIED |
| `docs/releases/v26.12.5-release-notes.md` | release notes (R4) | UNVERIFIED |
| `docs/jira/v26.12.5/waves/crate-reality/cgap-blake3.md` | census | UNVERIFIED |

## Existing docs to update after the version bump

- `CHANGELOG.md`, `RELEASE_NOTES.md`: new 26.12.5 entry (R3, WR-6).
- `CLAUDE.md`: version text "26.11.17" restated in the header (J1).
- `crates/cgap-blake3/README.md`: remove XOF/keyed/derive_key claims the API
  lacks; refresh 26.11.2 status/install text (B3-1, B3-2).
- `crates/cgap-blake3/Cargo.toml`: drop "26.11.3 re-witness owed" (B3-3).
- `include/cgap.h`: stale version banner (ffi-1).
- `docs/jira/v26.11.6/open-items.md`: close OI-1, resolve stale PARTIAL (J2).
- `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`: KD-3, KD-4, KD-7 rows close only
  via their close conditions; a documenting court is not a fix.
- `ops/BLOCKED.md`: B3 chacha20 cache miss, B-CLIPPY-CGAP-ARROW closure.

## Receipts hygiene

- Four top-level receipts (`receipts/lane-f-morsel-abi.md`, `w2-10.md`,
  `wave-a-aoq-decode.md`, `wave-a-no-unwrap.md`) lack a git-sha header; add
  via errata notes, never silent rewrite (R1).
- `scripts/receipt_lint.py` does not cover `receipts/`; extend and prove
  non-vacuity with a mutation that must flip (R2).
- Every new receipt carries `Standing:` after the H1 and the closed
  vocabulary; ALIVE needs command plus un-piped exit.

## Verifier

`scripts/verify_v26.12.5.sh` created from the v26.10.31 template (R5); exit
codes 0 pass / 1 fail / 2 subject missing / 3 loud skip.

## Falsifiers

- Any doc still citing 26.11.17 as current after the bump lands.
- A receipt without sha, gate command, and exit code.
- Lint run over `receipts/` that passes with an injected defect.

## See Also

- `/Users/sac/cgap/docs/jira/v26.12.5/charter/01-scope.md`
- `/Users/sac/cgap/docs/jira/v26.12.5/charter/05-blockers-register.md`
- `/Users/sac/cgap/docs/jira/v26.11.6/open-items.md`
