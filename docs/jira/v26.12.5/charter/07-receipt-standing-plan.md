# 07-receipt-standing-plan

Standing: UNVERIFIED

Charter section for v26.12.5 receipt standing. Facts below were read from disk on 2026-12-05;
no gate was run for this section, so nothing here is ALIVE.

## Observed state

- Four top-level receipts exist: `receipts/lane-f-morsel-abi.md`, `receipts/w2-10.md`,
  `receipts/wave-a-aoq-decode.md`, `receipts/wave-a-no-unwrap.md`. Each carries
  `Standing: UNVERIFIED` on line 3 and no git-sha header (backlog R1).
- `scripts/receipt_lint.py` scope text names `docs/jira/v26.11.*/waves/*.md` plus landing docs
  under `docs/jira/v26.11.*/`; the top-level `receipts/` dir is not a scan root (backlog R2).
  It only references `receipts/` as a cite target for resolved receipt refs.
- `docs/jira/receipt-standing-map.json` (keys: entries, generated_by, standing_map_hash) is
  modified in the working tree and must be regenerated, not hand-edited.
- `docs/jira/v26.12.5/` holds only `charter/` at time of writing; open-items, closing receipt
  and release notes are absent (backlog R4).
- `w2-10.md` restates version 26.11.17, which goes stale at the bump (backlog R3).

## Plan

1. Re-run each of the four receipts' original subject gates; add a header with sha, command and
   un-piped exit; promote standing only from that run, else keep UNVERIFIED.
2. Extend `scripts/receipt_lint.py` to scan `receipts/*.md`; require Standing line and sha
   header. Anti-vacuity: a sandbox copy with the header stripped must exit 1.
3. Regenerate `docs/jira/receipt-standing-map.json` via its generator after steps 1-2.
4. Create `docs/jira/v26.12.5/open-items.md` and `wave-closing-receipt.md`
   (backlog R4); closing receipt carries sha == HEAD, gate command, exit.
5. Update version restatements (R3) only after the release-owner lane bumps `Cargo.toml`.

## Fences

- Lint change must not regress the v26.11.* scan (run `python3 scripts/receipt_lint.py
  --self-check`), `just doctor` receipt_lint leg.
- Standing vocabulary stays ALIVE/PARTIAL/BLOCKED/UNVERIFIED; no minted values.

## Falsifiers

- A receipt under `receipts/` without a sha header passes lint after step 2.
- A promoted standing lacks a same-session command and exit.

## See Also

- `/Users/sac/cgap/scripts/receipt_lint.py`
- `/Users/sac/cgap/docs/jira/receipt-standing-map.json`
- `/Users/sac/cgap/docs/jira/v26.11.2/_LANES-TEMPLATE.md`
