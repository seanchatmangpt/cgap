# cgap-blake3 — BLAKE3 hash kernel

Zero-external-dep, `#![no_std]` BLAKE3 hash kernel for the cgap sovereign
columnar substrate. Implements the unkeyed, default-mode 32-byte tree hash
(`hash`), batch and SIMD paths (`hash_many_simd`, `hash_many_independent`),
and the compress primitives. Keyed hashing, key derivation, and
extendable-output (XOF) modes are NOT implemented. Known-answer tests cover
default-mode vectors only (`official_vectors.rs`), plus small-batch and
multi-chunk vector suites, a thread differential, and a zero-alloc court.

## Status

WORKING-26.12.5 — kernel source at workspace version
26.12.5 (publish law: one attempt per crate, sequenced; prior
PUBLISHED-26.11.1 record archived under readme-archive/). Census: see
`docs/jira/v26.11.2/waves/crate-reality/cgap-blake3.md`: full suite
exit 0 this session at 26.11.2.

## Evidence (cited receipts)

- Suite exit 0 per the 26.11.2 census (count not re-run this lane): `cargo test -p cgap-blake3`
  (`docs/jira/v26.11.2/waves/crate-reality/cgap-blake3.md`).
- KAT corpus: `tests/official_vectors.rs` follows the canonical
  BLAKE3-team `test_vectors.json` recipe; `multi_chunk_vectors.rs`,
  `small_batch_vectors.rs`, `thread_differential.rs`, `zero_alloc.rs`.
- 12 test suites (`tests/*.rs`; plus `blake3_vectors.json` fixture and
  `independent_batch_mutation.sh` script); a 564 B print-only `bench_tmp.rs` was purged with a
  sha256-fail-closed receipt (`waves/r12-bench-tmp.md`).

## Install

```bash
cargo add cgap-blake3@26.12.5
```

## Lane receipt

`docs/jira/v26.11.2/waves/crate-reality/cgap-blake3.md` (26.11.2 census);
historical: `docs/jira/v26.11.1/waves/r12-bench-tmp.md`,
`waves/f3-09-pub-blake3.md`, `waves/p3-api-verify-all.md`.
