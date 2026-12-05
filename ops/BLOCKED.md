# Blocked Ledger (`/Users/sac/cgap`)

Active operational blockers preventing offline verification or clean admission.

---

## `B-CARGO-ZEROIZE-1.9.1` — Offline Cargo cache / workspace `Cargo.lock` drift on `zeroize`

- **Status:** `BLOCKED`
- **Standing basis:** `V17` verified audit on `HEAD` `1429ab68` (Lane E75)
- **Broken term:** `R_missing_replay` / offline build surface (`--offline --locked` non-reproducible against local Cargo registry cache)
- **Observed error:**
  ```sh
  cargo clippy --offline --locked -p cgap-p28 -p cgap-fibo -p cgap-bont -p cgap --all-targets -- -W clippy::all -D warnings
  ```
  Exits `101` (`failed to download zeroize v1.9.1`).
- **Root cause:**
  - Workspace `/Users/sac/cgap/Cargo.lock` pins `zeroize 1.9.1` (referenced in `crates/cgap-crypto/Cargo.toml:25-27`: `zeroize = { version = "1", default-features = false }`, with line 26 noting `# features); Cargo.lock already resolves zeroize 1.9.1.`).
  - Local offline registry cache `~/.cargo/registry/cache/index.crates.io-1949cf8c6b5b557f/` contains `zeroize-1.8.2` and `zeroize-1.9.2` (matching `crates/cgap-ocel2/Cargo.lock` updated in `1429ab68`), not `zeroize-1.9.1`.
- **Operator fix options (choose one):**
  1. **Networked fetch (preserve `Cargo.lock` pin `1.9.1`):**
     ```sh
     cd /Users/sac/cgap && cargo fetch
     ```
  2. **Offline lockfile alignment (operator decision, align to cached `1.9.2`):**
     ```sh
     cd /Users/sac/cgap && cargo update --offline -p zeroize --precise 1.9.2
     ```
     *(Optionally update the comment at `crates/cgap-crypto/Cargo.toml:26` if aligned to `1.9.2`.)*
- **Verification command:**
  ```sh
  cd /Users/sac/cgap && cargo clippy --offline --locked -p cgap-p28 -p cgap-fibo -p cgap-bont -p cgap --all-targets -- -W clippy::all -D warnings
  ```
  Expected exit code: `0`.
- **Rollback (for option 2):**
  ```sh
  git -C /Users/sac/cgap checkout -- Cargo.lock
  ```
