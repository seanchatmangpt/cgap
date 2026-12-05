# Blocked Ledger (`/Users/sac/cgap`)

Active operational blockers preventing offline verification or clean admission.

---

## `B-CARGO-ZEROIZE-1.9.1` — RESOLVED (`zeroize v1.9.1` cached)

- **Previous status:** `BLOCKED` (`V17` audit on `HEAD` `1429ab68`)
- **Current status:** `RESOLVED` (local offline registry cache `~/.cargo/registry/cache/index.crates.io-1949cf8c6b5b557f/` now contains `zeroize-1.9.1.crate`; `Checking zeroize v1.9.1` succeeds offline).
- **Re-verification result:** Re-running
  ```sh
  cargo +nightly-2026-08-12 clippy --offline --locked -p cgap-p28 -p cgap-fibo -p cgap-bont -p cgap --all-targets -- -W clippy::all -D warnings
  ```
  and
  ```sh
  cargo clippy --offline --locked -p cgap-p28 -p cgap-fibo -p cgap-bont -p cgap --all-targets -- -W clippy::all -D warnings
  ```
  no longer fails to download `zeroize v1.9.1`; both now exit `101` on `B-CLIPPY-CGAP-ARROW` below.

---

## `B-CLIPPY-CGAP-ARROW` — `cgap-arrow` doc-comment clippy errors under `-D warnings`

- **Status:** `BLOCKED`
- **Observed error:**
  ```sh
  cargo +nightly-2026-08-12 clippy --offline --locked -p cgap-p28 -p cgap-fibo -p cgap-bont -p cgap --all-targets -- -W clippy::all -D warnings
  ```
  (and the default-toolchain equivalent) exits `101` (`could not compile cgap-arrow (lib) due to 5 previous errors`):
  - `crates/cgap-arrow/src/ipc.rs:918`: `clippy::empty-line-after-doc-comments`
  - `crates/cgap-arrow/src/generated_arrow_primitives.rs:96`: `clippy::empty-line-after-doc-comments`
  - `crates/cgap-arrow/src/generated_arrow_primitives.rs:102-104`: 3x `clippy::doc-lazy-continuation`

---

## `B-CARGO-CHACHA20-0.9.1` — Offline Cargo cache miss on `chacha20 v0.9.1` for `cgap-crypto --all-targets`

- **Status:** `BLOCKED`
- **Broken term:** `R_missing_replay` / offline build surface (`--offline --locked` non-reproducible against local Cargo registry cache)
- **Observed error:**
  ```sh
  cargo +nightly-2026-08-12 clippy --offline --locked -p cgap-crypto --all-targets -- -W clippy::all -D warnings
  ```
  Exits `101`: `failed to download chacha20 v0.9.1`.
- **Root cause:**
  - `Cargo.lock` pins `chacha20 0.9.1` (pulled by `[dev-dependencies]` `chacha20poly1305` in `crates/cgap-crypto/Cargo.toml:53`).
  - Local offline registry cache `~/.cargo/registry/cache/index.crates.io-1949cf8c6b5b557f/` contains `chacha20-0.10.0.crate` and `chacha20-0.10.2.crate`, not `chacha20-0.9.1.crate`.
- **Operator fix:**
  ```sh
  cd /Users/sac/cgap && cargo fetch
  ```
