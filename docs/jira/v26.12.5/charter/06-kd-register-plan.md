# 06-kd-register-plan

Standing: PARTIAL

Plan for the KD rows touched by the v26.12.5 backlog. Register of truth:
`docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`. A row closes only via its close
condition; fix sites carry `// KD-COVERS: KD-n`. Status below is as read from
the register this session; no gate was run to author this plan (UNVERIFIED).

## Rows in scope

| Row | Register status | Subject | Plan |
|---|---|---|---|
| KD-7 | PARTIAL | `_cgap_p28_invariant_check` header question | Add a gate |
| KD-3 | OPEN | `ATTESTATION_LEN` hand twin | Keep OPEN, re-read |
| KD-4 | OPEN (BLOCKED-on-A19) | oabi-lookup | Keep OPEN, re-read |

## KD-7 (candidate to close)

- On disk: `crates/cgap-ffi/src/sovereign.rs` carries
  `P28_INVARIANT_CHECK_UNSUPPORTED` (UNSUPPORTED(scope), symbol stays
  undeclared in `include/cgap.h`; cites A19:47, A19:57-60, trap.rs:8-9).
- Gap to close condition ("declare it internal with a gate"): no gate asserts
  it. Plan: one Chicago court asserting `include/cgap.h` has no occurrence of
  the symbol and the constant is non-empty. Anti-vacuity mutation: insert the
  symbol into a /tmp sandbox copy of the header; the court must flip to fail.
- Owned edits: `sovereign.rs` (carry `// KD-COVERS: KD-7`), register row.
- Flip to CLOSED only after the court run (command + exit) is receipted.

## KD-3 (stays OPEN)

- `crates/cgap-core/src/frame.rs:42` is `pub const ATTESTATION_LEN: usize = 80`
  (A17 P28LicenseAttestation, 80B). Close condition is surface-gate
  regeneration removing the hand twin; that is a generator change, not a
  version-bump task. Plan: re-read line and record; no hand-edit.

## KD-4 (stays OPEN)

- `crates/cgap-ffi/src/oabi_lookup.rs` is a typed UNSUPPORTED(scope) record.
  Close needs A19 slot resolution (A06 SlotId); not reachable in this
  release. Plan: re-read header and record BLOCKED-on-A19 unchanged.

## Non-KD backlog (not register rows)

- B-CLIPPY-CGAP-ARROW (`ops/BLOCKED.md`): verify landed before closing; the
  register carries no row for it.
- KD-5 and KD-6 are CLOSED in the register; the bump must not reopen them.

## Falsifiers

- A KD row flipped to CLOSED without a receipted court run.
- Any row status changed by this plan without a re-read of the register.

## See Also

- `docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
- `crates/cgap-ffi/src/sovereign.rs`
- `crates/cgap-ffi/src/oabi_lookup.rs`
- `crates/cgap-core/src/frame.rs`
