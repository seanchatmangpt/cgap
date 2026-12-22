# `cgap-aoq` Wire Decoupling Plan: Severing the Legacy Digest Edge

> **Archival Status (`v26.12.21`):** Decoupling milestones recorded for this release tag:
> - `cgap`: tagged `v26.12.21` (`49dc9402`, `no_std_profile_boundary` `4/4`)
> - `smalt`: tagged `v26.12.21` (`22547b9c`, `crates/aoq-wire` `--release` `138/138`)
> - **Standing:** `PARTIAL_ALIVE` · `ga_eligible = false` · `OWNED_LOCAL_UNPLUGGABLE_ONLY`

**Goal:** Sever the transitive dependency chain `cgap-aoq -> cgap-crypto -> <legacy digest crate>` while preserving full 64-byte FIPS 180-4 `SHA-512` (`aoq4_kdf.rs`), `HMAC-SHA-512`, `HKDF-SHA-512`, and `zeroize` secret wiping on the `#![no_std]` library surface.

**Status:** Plan only (edit-only lane; no build/test execution).

---

## 1. Current Dependency Edges (Verified on Disk)

### `crates/cgap-aoq/Cargo.toml`
- **Runtime `[dependencies]`:**
  - `cgap-crypto = { path = "../cgap-crypto", version = "26.12.5" }` (unconditional)
  - `aes-gcm = { version = "=0.11.1", optional = true, default-features = false, features = ["aes", "alloc", "zeroize"] }` (gated by `aoq4-frame`)
- **Runtime `[dev-dependencies]`:**
  - `cgap-crypto = { path = "../cgap-crypto" }` (duplicate of normal dep; used by corridor/scorecard/PQC courts)
  - Legacy digest crate (`features = ["std"]`) used in benchmark/court tests (`cbmqs_runner.rs`, `rfc0089_scorecard.rs`, `pin_table_court.rs`, `macro_transit_bench.rs`, `receipt_link_bench.rs`)
  - `cgap-arrow`, `wire-shm`, `cgap-audit`
- **Actual `src/` imports of `cgap_crypto` in `cgap-aoq`:**
  | Module | Imported symbols | Needed for wire-only / SHA-512? |
  | --- | --- | --- |
  | `src/aoq4_kdf.rs` | `cgap_crypto::zeroize::{Zeroize, Zeroizing}` | Only `zeroize` — SHA-512/HMAC/HKDF are already local (`no_std`, no `sha2` dep) |
  | `src/session.rs` | `cgap_crypto::zeroize::{Zeroize, Zeroizing}` | Only `zeroize` |
  | `src/aead.rs` | `cgap_crypto::aead::{self as kernel, EpochExhausted, Mismatch, Nonce96, TAG_LEN}` | Yes if AEAD facade stays enabled |
  | `src/kem.rs` | `cgap_crypto::kem`, `cgap_crypto::zeroize::Zeroizing` | Yes if KEM facade stays enabled |
  | `src/pqc_seal.rs` | `cgap_crypto::{aead::Nonce96, mldsa::{PK_BYTES, SK_BYTES}, pqc_seal::*}` | Already gated behind `feature = "pqc"` |

### `crates/cgap-crypto/Cargo.toml`
- **Runtime `[dependencies]`:**
  - Legacy digest crate (`version = "26.12.5"`) — **unconditional**
  - `zeroize = { version = "1", default-features = false }`
- **Actual `src/` references to the legacy digest crate:**
  - `src/chatman.rs:26` — sole runtime importer (`compress_scalar`, `hash`, `CHUNK_END`, `CHUNK_START`, `ROOT`)
  - `src/lease.rs:419, 451, 478` — AE8 test/court helper scanning for the `.rlib` artifact

---

## 2. Exact `[dependencies]` and `[features]` Changes

### Step A — `crates/cgap-crypto/Cargo.toml`: Isolate the Legacy Digest Substrate

Make the legacy digest crate optional (off by default) so `cgap-crypto` retains `aead`, `kem`, `mldsa`, `fips202`, `poly1305`, and `pqc_seal` with `zeroize` as its sole default runtime dependency.

```toml
[features]
default = []
# decaps-only: soft gate (keygen/encaps dead_code-allowed) for the
# rekey-verifier compile surface.
decaps-only = []
# Quarantine gate for legacy 32-byte keyed digest (`src/chatman.rs`).
legacy-chatman = ["dep:<legacy-digest-crate>"]

[dependencies]
<legacy-digest-crate> = { path = "../<legacy-digest-crate>", version = "26.12.5", optional = true }
zeroize = { version = "1", default-features = false }
```

**Source follow-ups in `cgap-crypto`:**
1. Gate `pub mod chatman;` behind `#[cfg(feature = "legacy-chatman")]` in `src/lib.rs`.
2. Update or `#[cfg(feature = "legacy-chatman")]`-gate the AE8 `.rlib` check in `src/lease.rs:419,451,478` (and any `chatman` unit/integration tests or benches).
3. Remove or feature-gate the duplicate legacy digest entry under `[dev-dependencies]` when migrating `cgap-crypto` courts to full 64-byte `SHA-512`.

> **ABI v2 check:** Keep full 64-byte (`[u8; 64]`, 128 lowercase hex) `SHA-512` everywhere on live paths. Do not reintroduce truncated 32-byte labels or legacy digest prefixes.

### Step B — `crates/cgap-aoq/Cargo.toml`: Depend Directly on `zeroize` and Gate `cgap-crypto`

Because `src/aoq4_kdf.rs` already implements FIPS 180-4 `SHA-512`, `HMAC-SHA-512`, and `HKDF-SHA-512` locally and only borrowed `zeroize` via `cgap-crypto`, `cgap-aoq` can drop its unconditional dependency on `cgap-crypto`.

```toml
[features]
default = []
cert = []
# Gate all facades that delegate into cgap-crypto.
crypto = ["dep:cgap-crypto"]
pqc = ["dep:cgap-crypto"]
nullifier-fs = []
aoq4-frame = ["dep:aes-gcm"]

[dependencies]
zeroize = { version = "1", default-features = false }
cgap-crypto = { path = "../cgap-crypto", version = "26.12.5", optional = true, default-features = false }
aes-gcm = { version = "=0.11.1", optional = true, default-features = false, features = ["aes", "alloc", "zeroize"] }
```

*(Note: `default-features = false` on `cgap-crypto` ensures that even when `crypto` or `pqc` is enabled, the transitive legacy digest edge remains severed unless explicitly opted in via `legacy-chatman`.)*

**Source follow-ups in `cgap-aoq`:**
1. In `src/aoq4_kdf.rs:6` and `src/session.rs:34`: replace `use cgap_crypto::zeroize::{Zeroize, Zeroizing};` with `use zeroize::{Zeroize, Zeroizing};`.
2. In `src/kem.rs:13`: replace `use cgap_crypto::zeroize::Zeroizing;` with `use zeroize::Zeroizing;`.
3. In `src/lib.rs`: gate `pub mod aead;` and `pub mod kem;` behind `#[cfg(feature = "crypto")]` (matching `pqc_seal`'s existing `#[cfg(feature = "pqc")]` gate).
4. In `Cargo.toml`: declare `required-features = ["crypto"]` on tests that exercise `aead`/`kem` without enabling `pqc`, and remove the duplicate `cgap-crypto` line under `[dev-dependencies]` once all courts use the optional feature or remain dev-only with `default-features = false`.
5. Keep `src/aoq4_kdf.rs` and `src/aoq4_frame.rs` untouched for digest math: `sha512(&[u8]) -> [u8; 64]` stays full 64-byte FIPS 180-4 `SHA-512`.

### Step C — Remove Legacy Digest from `cgap-aoq` `[dev-dependencies]` (Follow-up Lane)

To clear `cgap-aoq` dev/test graphs as well, replace the legacy digest calls in:
- `tests/cbmqs_runner.rs` (lines 199, 227)
- `tests/rfc0089_scorecard.rs` (lines 803, 944, 970)
- `tests/pin_table_court.rs` (line 53)
- `tests/macro_transit_bench.rs` (lines 86, 351)
- `tests/receipt_link_bench.rs` (line 151)

with `cgap_aoq::aoq4_kdf::sha512` (full 64-byte output), then delete the legacy digest entry from `crates/cgap-aoq/Cargo.toml` `[dev-dependencies]`.

---

## 3. Resulting Dependency Graph

| Build Profile | Runtime Transitive Edges | Legacy Digest Reachable? | Full 64 B `SHA-512` Available? |
| --- | --- | --- | --- |
| `cgap-aoq` (default) | `zeroize` | **No** | **Yes** (`aoq4_kdf::sha512`) |
| `cgap-aoq --features aoq4-frame,nullifier-fs` | `zeroize`, `aes-gcm` | **No** | **Yes** (`aoq4_kdf::sha512`) |
| `cgap-aoq --features crypto,pqc` | `zeroize`, `cgap-crypto` (`default-features = false`) | **No** | **Yes** (`aoq4_kdf::sha512`) |
| `cgap-crypto` (default) | `zeroize` | **No** | N/A |
| `cgap-crypto --features legacy-chatman` | `zeroize`, `<legacy-digest-crate>` | Yes (explicit opt-in only) | N/A |

---

## 4. Verification Gates (Builder Lane Only — `build_ceiling = 1`)

Run sequentially in foreground after applying Steps A–B (and optionally Step C):
1. Dependency tree proof: `cargo tree -p cgap-aoq --no-default-features --edges normal` must not contain `cgap-crypto` or `<legacy-digest-crate>`.
2. Feature-enabled proof: `cargo tree -p cgap-aoq --features crypto,pqc,aoq4-frame,nullifier-fs --edges normal` must not contain `<legacy-digest-crate>`.
3. Full 64 B SHA-512 parity courts: `aoq4_differential_court` and `spend_sha512_parity` (requires `nullifier-fs`) plus a paired negative (red-witness) check verifying modified payload bytes fail `aoq4_frame` SHA-512 verification.
4. `anti-cheat scan crates/cgap-aoq crates/cgap-crypto` (compact text output only).
