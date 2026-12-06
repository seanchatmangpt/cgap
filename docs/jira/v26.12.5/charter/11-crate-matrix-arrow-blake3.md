# 11-crate-matrix-arrow-blake3

Standing: PARTIAL

Charter section for the v26.12.5 crate matrix rows `cgap-arrow` and `cgap-blake3`.
Facts below were read from disk on 2026-12-05; no gate was run for this charter, so
nothing here is ALIVE.

## Subject

- `/Users/sac/cgap/crates/cgap-arrow` and `/Users/sac/cgap/crates/cgap-blake3`.
- Both declare `version.workspace = true` (their `Cargo.toml` line 4).
- Workspace version is `26.11.17` at `/Users/sac/cgap/Cargo.toml:51`; the target is
  `26.12.5`. The bump is owned by the release-owner lane, not this crate row.

## Backlog (explored, not executed; all UNVERIFIED)

| Id | Item | Owned path |
|---|---|---|
| B1 | clippy empty-line-after-doc-comments | `crates/cgap-arrow/src/ipc.rs` |
| B2 | doc lints at lines 96, 102-104 | `cgap-arrow/src/generated_arrow_primitives.rs` |
| ARROW-CLIPPY-1 | verify fix landed, close B-CLIPPY-CGAP-ARROW | `ops/BLOCKED.md` |
| B1' | remove uninit `set_len` in `col<T>` / `untranspose` | `cgap-arrow/src/transpose.rs` |
| B2' | `status_dictionary.rs`: no unsafe/uninit found | `cgap-arrow/src/status_dictionary.rs` |
| B3-1 | README claims XOF/keyed/derive_key the API lacks | `crates/cgap-blake3/README.md` |
| B3-2 | README status/install/receipt stale at 26.11.2 | `crates/cgap-blake3/README.md` |
| B3-3 | description cites "26.11.3 re-witness owed" | `crates/cgap-blake3/Cargo.toml` |
| B3-5 | census and receipt | `docs/jira/v26.12.5/waves/crate-reality/cgap-blake3.md` |

## Facts read from disk

- `crates/cgap-arrow/src/transpose.rs:56` contains `unsafe { v.set_len(len) };`, so B1'
  is present as of this read.
- `ops/BLOCKED.md:23` records `B-CLIPPY-CGAP-ARROW` as an open blocker; whether the
  fix landed is not established here.
- `ops/BLOCKED.md:37-48` records `B-CARGO-CHACHA20-0.9.1`, which affects
  `cgap-crypto`, not these two crates.

## Acceptance (to run by the implementing lane)

- `cargo clippy -p cgap-arrow --all-targets -- -D warnings`, exit 0.
- `cargo test -p cgap-arrow -p cgap-blake3`, exit 0.
- `grep -n set_len crates/cgap-arrow/src/transpose.rs` returns no uninit use.
- README claims for `cgap-blake3` match its public API (grep of `pub fn`).
- Courts name an anti-vacuity mutation, restore sha256-exact, and bump mtime.

## Fences

Zero-dependency kernel law for both crates, `scripts/boundary_gate.py`,
`scripts/zero_string_gate.py`, and the frozen seeds in
`crates/cgap-parquet/src/bitslice.rs` stay unchanged.

## See Also

- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/CLAUDE.md`
- `/Users/sac/cgap/docs/jira/v26.11.2/_LANES-TEMPLATE.md`
