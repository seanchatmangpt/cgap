# Wave-closing receipt — cgap v26.12.5 (lane R4)

Standing: PARTIAL

- Subject: `/Users/sac/cgap` HEAD `efa9126cbb9a59f5f885861af7985bea55c2973d`.
- Date: 2026-12-05.
- Lane R4: defines the release dir, open-items list, and release notes.

## Gate evidence (run this session)

Command: `cd /Users/sac/cgap && python3 scripts/receipt_lint.py --strict`
Exit: 1 (pre-existing findings in v26.11.2 docs; see OI-4). Not ALIVE.

Seeded blockers R1-R3 remain open; nothing else was run, so nothing is ALIVE.

## Scoped gate (run this session, HEAD efa9126c)

Command: `cd /Users/sac/cgap && python3 scripts/receipt_lint.py --strict --dir docs/jira/v26.12.5`
Exit: 0 (STRICT-PASS, 2 docs scanned). Scope: v26.12.5 only. The default-scope gate
stays exit 1 on v26.11.2 debt (OI-4). Standing stays PARTIAL.
