# Wave A AoQ1 decode mode and reserved checks

Standing: UNVERIFIED

```
# header minted lane R1; verification NOT re-run (build/test gates refused for subagents; coordinator runs them). Standing stays UNVERIFIED.
plane: lane-r1-header-only
git-sha: efa9126cbb9a59f5f885861af7985bea55c2973d
target-binary: cgap-aoq
build-profile: release
cores: 16
load-avg: 41.20 56.98 55.63
utc: 2026-12-05T19:09:14Z
```

## Subject

`/Users/sac/cgap/crates/cgap-aoq/src/codec.rs` `decode`, plus the error enum.

## Diff

- `codec.rs`: after the digest check, reject mode byte (offset 24) outside
  `{0x00,0x01,0x02,0x03,0x80}` with `AoqError::UnknownMode(u8)`. Then reject any
  non-zero byte in `[25..60)` with `AoqError::ReservedNonZero`. Order is digest, mode,
  reserved. Six unit tests were added in `#[cfg(test)] mod tests`.
- `error.rs` (the enum is defined there, not in codec.rs): added `UnknownMode(u8)`
  (class_code 0x000F) and `ReservedNonZero` (class_code 0x0010), with Display arms.
  The older `ReservedNotZero` variant (0x0007) was left untouched.

## Verified by reading

- The decode check order matches the instruction.
- `encode` writes zeros in `[24..60)`, so mode 0x00 round-trips.

## UNVERIFIED

- Nothing compiled and no tests were run.
- Existing tests that re-seal the digest over a tampered `[24..60)` now get
  `UnknownMode` or `ReservedNonZero` instead of success. Not audited, e.g.
  `tests/aoq1_codec_court.rs`, `macro_federation_stress.rs`,
  `rfc0089_conformance.rs` and `macro_p99_torture.rs`.
- Any exhaustive `match` on `AoqError` outside `error.rs` would break on the new
  variants. Not grepped.
- `tests/cbmqs_runner.rs` and `macro_federation_stress.rs` census by class_code and
  may need the new codes.
- The test helper picks the first valid `Epoch` by scanning 0..=64.
- The `reserved[0]` assertion assumes `AoqHeader.reserved` is `[u8; 36]` over `[24..60)`.
  It is, per the decode body.
- Not verified: the fmam bank_06 order was taken from the instruction, not read.

NEEDS ash.codegen: no.
