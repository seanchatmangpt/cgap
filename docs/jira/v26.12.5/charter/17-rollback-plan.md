# 17-rollback-plan

Standing: UNVERIFIED

Charter section: rollback plan for the v26.12.5 release (workspace bump from 26.11.17,
`/Users/sac/cgap/Cargo.toml:51`). No rollback step below has been executed this session.

## Principle

Fix forward only; commits are immutable (`git revert` is the sole exception). The
coordinator owns all git transitions. Lanes never run git write commands.

## Rollback units

- Version bump (B1/R3/B4): `Cargo.toml`, `Cargo.lock`, per-crate manifests
  - rollback: revert the bump commit
- Ontology version (ONT-1): `ontology/cgap.ttl`
  - rollback: revert with the bump; replay ggen sync
- Clippy fixes (B1/B2 arrow): `crates/cgap-arrow/src/ipc.rs`, `generated_arrow_primitives.rs`
  - rollback: revert; generated file is regenerated, never hand-edited
- KD closures (KD3/KD4/KD7): `crates/cgap-ffi/src/sovereign.rs`,
  `crates/cgap-core/src/frame.rs`, `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
  - rollback: revert; re-open the KD row
- Gate scripts (R2/R5/WR-1): `scripts/receipt_lint.py`, `scripts/verify_v26.12.5.sh`, `justfile`
  - rollback: revert commit
- Blocker ledger (B3/ARROW-CLIPPY-1): `ops/BLOCKED.md`
  - rollback: revert; ledger text yields to re-run

## Triggers

- Any of `make gate0`, `python3 scripts/boundary_gate.py`,
  `python3 scripts/zero_string_gate.py`, `cargo build --workspace` exits nonzero
  after the bump and no fix-forward lands within the compile-freeze SLA (~10 min).
- ggen sync replay x2 not byte-identical (`ggen.lock`, `include/*.h`).
- Registry slide on publish: back off 1 hour, one attempt per crate
  (`CLAUDE.md` publish law); no retry storm.

## Procedure

1. Coordinator identifies the offending commit (read-only `git log`/`git diff`).
2. `git revert <sha>` with message via `-F <file>`; never reset, rebase or force-push.
3. Bump mtimes or `cargo clean -p <crate>` before rebuild (mtime-bump restore law).
4. Re-run the failed gate, un-piped, and record its exit code in the receipt.
5. Regenerate generated artifacts via the graph, never by hand.

## Published crates

A crates.io publish cannot be rolled back; only `cargo yank` limits exposure. Yank is
an operator action and is not performed by lanes. Publish is gated post-window
(`docs/jira/v26.11.2/OVERNIGHT-LOOP.md:146-149`).

## Falsifiers

- Revert of the bump commit leaves any `26.12.5` literal in a manifest (grep).
- Post-revert `cargo build --workspace` is nonzero.

## See Also

- `/Users/sac/cgap/docs/jira/v26.12.5/charter/05-blockers-register.md`
- `/Users/sac/cgap/docs/jira/v26.12.5/charter/01-scope.md`
- `/Users/sac/cgap/CLAUDE.md`
