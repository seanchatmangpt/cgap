# wave-a-no-unwrap

Standing: UNVERIFIED

```
# header minted lane R1; verification NOT re-run (build/test gates refused for subagents; coordinator runs them). Standing stays UNVERIFIED.
plane: lane-r1-header-only
git-sha: efa9126cbb9a59f5f885861af7985bea55c2973d
target-binary: cgap-crypto
build-profile: release
cores: 16
load-avg: 41.20 56.98 55.63
utc: 2026-12-05T19:09:14Z
```

No compile or test run (coordinator owns gates).

## Changes

- `crates/cgap-crypto/src/fips203.rs`: `sample_poly_cbd_prf` no longer calls
  `poly_cbd(..).expect(..)`; it calls new private infallible `cbd_eta2`
  (same arithmetic as the `poly_cbd` eta=2 arm, which is left untouched).
- `crates/cgap-crypto/src/kem.rs`: 7 `try_into().unwrap()` sites (keygen rho/sigma;
  decaps h_ek, k_bar, r, ek, z) replaced by fixed-size array plus `copy_from_slice`.
  Slice bounds are constants, so the length invariant is unchanged from before.

## Signatures

No public signature changed; no callers to update.

## UNVERIFIED

- Compiles (e.g. `cbd_eta2` unused-warning risk none: it has one caller; `poly_cbd`
  eta=2 arm still duplicates the kernel).
- Outputs byte-identical (by reading: logic copied verbatim, copies are the same bytes).
- `copy_from_slice` can still panic on length mismatch, as the prior slicing could;
  lengths here are compile-time constants.
