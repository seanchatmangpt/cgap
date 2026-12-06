# 18-out-of-scope

Standing: PARTIAL

Charter section for v26.12.5. Items below are excluded from this
release; each is a registered divergence or a frozen datum, not a
silent drop. Facts re-read from disk 2026-12-05 (workspace version
`Cargo.toml:51` = 26.11.17 at read time); nothing here is ALIVE.

## Excluded work

- KD-3 `ATTESTATION_LEN` hand twin in cgap-core
  (`crates/cgap-core/src/frame.rs`): registered divergence, closes
  only via its close condition in
  `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md` (KD-3 at line 61).
- KD-4 oabi-lookup UNSUPPORTED(scope)
  (`crates/cgap-ffi/src/oabi_lookup.rs`; register line 74):
  BLOCKED-on-A19, not built this release.
- KD-7 `_cgap_p28_invariant_check` header question
  (`crates/cgap-ffi/src/sovereign.rs`; register line 112): stays
  open unless the 06-kd-register-plan charter selects it.
- OI-4 e2e admission ratio band documentation (LOW,
  `scripts/courts/court_e2e_arcus_cgap_smalt.sh`).
- `crates/wire-shm`: ORPHANED-DATUM-FROZEN, no change (CLAUDE.md).
- crates.io publishing: sequenced post-window, one attempt per
  crate, no retry storms (CLAUDE.md Publish law); see
  `04-publish-order.md`.
- Re-scaffolding cgap-datafusion: removed, not revived.

## Frozen, never swept

- Seeds `0xBF58_476D_1CE4_E5B9` and `0xA20C_0FFE_E5A7_E000`.
- License URN `urn:avec:license:p28-sil:v2.1.0-sovereign`.
- v26.10.31 SHACL IRIs (`avec:` -> `https://avec.chatman.dev/`).
- Generated artifacts are regenerated, never hand-edited.

## Not a release gate

- Perf numbers stay TARGET until measured with a stated method.
- Non-root-member crates (cgap-mcp, cgap-ocel2, cgap-fleet-ops,
  cgap-verification, csct, cli) are version-aligned only if a
  sibling lane owns them.

## See Also

- `05-blockers-register.md`, `06-kd-register-plan.md`
- `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
