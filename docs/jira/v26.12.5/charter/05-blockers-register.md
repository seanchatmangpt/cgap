# 05-blockers-register

Standing: PARTIAL

Grounding: only Cargo.toml:51 version, ops/BLOCKED.md headings and
KD row locations were read this session; all other rows are backlog
claims, UNVERIFIED until a lane runs its gate.

## Register

| Blocker | Source | Standing |
|---|---|---|
| B-CLIPPY-CGAP-ARROW | ops/BLOCKED.md:23; crates/cgap-arrow/src/ipc.rs; generated_arrow_primitives.rs | open per ledger; fix-landed check owed |
| B-CARGO-CHACHA20-0.9.1 | ops/BLOCKED.md:37 | offline cache miss, open |
| B-CGAP-CLI-PATCH-DRIFT | ops/BLOCKED.md:56 | open per ledger |
| B-CARGO-ZEROIZE-1.9.1 | ops/BLOCKED.md:7 | RESOLVED per ledger; --deps E=1 claim on cgap-crypto unverified |
| Version bump 26.11.17 -> 26.12.5 | Cargo.toml:51 (workspace); ontology/cgap.ttl; ex/; bindings/python; pins | open; many lanes claim it, one owner needed |
| KD-3 ATTESTATION_LEN twin | docs/jira/v26.11.4/KNOWN_DIVERGENCES.md:61 | open |
| KD-4 oabi-lookup UNSUPPORTED(scope) | KNOWN_DIVERGENCES.md:74 | open |
| KD-7 _cgap_p28_invariant_check | KNOWN_DIVERGENCES.md:112 | open |
| zero_string_gate / boundary_gate | scripts/zero_string_gate.py; scripts/boundary_gate.py | backlog claim, unrun |
| Court health shared_fixtures_court repo_root | crates/cgap-court/tests/shared_fixtures_court.rs | backlog claim, unrun |
| Receipts R1/R2 lint coverage | receipts/*.md; scripts/receipt_lint.py | backlog claim, unrun |
| Release dir R4/R5 | docs/jira/v26.12.5/; scripts/verify_v26.12.5.sh | dir created by this charter only |

## Rules

- One release-owner lane owns Cargo.toml version; others inherit.
- A row closes only on command + exit run against the exact subject.
- Frozen byte-pins (license URN, SHACL IRIs, seeds) are never swept.

## See Also

- /Users/sac/cgap/ops/BLOCKED.md
- /Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md
