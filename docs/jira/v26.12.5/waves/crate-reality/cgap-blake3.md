# cgap-blake3 crate-reality receipt (v26.12.5, lane B3-5)

Standing: UNVERIFIED

## Subject

- Crate: `/Users/sac/cgap/crates/cgap-blake3`
- Lane: B3-5 (W3 Construct), owned file is this receipt only.

## Gate

- Command: `CARGO_TARGET_DIR=/tmp/target-b3 cargo test -p cgap-blake3`
- Exit: NOT RUN. The PreToolUse hook `nocompile_guard.py` refused the
  invocation (`REFUSED[nocompile]: subagents write code only; the
  coordinator runs build/test/gates`).
- Output: none; no test output is pasted because none was produced.

## Coordinator action required

1. Run the gate above in the foreground and paste output and un-piped exit
   code here.
2. Run `test -f docs/jira/v26.12.5/waves/crate-reality/cgap-blake3.md`.
3. Delete `/tmp/target-b3` afterwards.
4. README link and B3-1/B3-2 dependency ordering were not verified by this
   lane (README not owned).

## Divergences

- The lane doc requires a pasted passing run; the sandbox forbids compiling
  for this lane, so the receipt stays UNVERIFIED until the coordinator runs it.
