# `cgap-aoq`

AOQ1 wire-law header kernel: 64-byte envelope, ontology-pinned layout, and alloc-free codec (`no_std`, no `alloc` on the default library surface), along with feature-gated AOQ4 framing, certificate, composite-seal, and durable nullifier modules.

## Dependency Order

The runtime library dependency graph is strictly acyclic and layered:

```text
cgap-aoq -> cgap-crypto
```

- **Default (`no_std`, no `alloc`)**: `cgap-aoq` depends on a single runtime crate, `cgap-crypto` (`path = "../cgap-crypto"`), which supplies the underlying AEAD, KDF, and post-quantum seal kernels. Facade modules such as `src/aead.rs` delegate directly to `cgap-crypto`.
- **Optional runtime dependency**: enabling `aoq4-frame` pulls in `aes-gcm = "=0.11.1"` (`default-features = false`, `features = ["aes", "alloc", "zeroize"]`) for AES-256-GMAC header tags.
- **Test / development dependencies**: `dev-dependencies` (used only by integration tests and courts, never by the embedded library surface) include `cgap-arrow`, `wire-shm`, `cgap-audit`, and legacy digest test fixtures.

## Feature Flags

| Feature | Purpose | Extra Dependencies |
| --- | --- | --- |
| *(default)* | Embedded AOQ1 header kernel (`no_std`, no `alloc`). | `cgap-crypto` |
| `cert` | Enables the `alloc`-using RFC-0089 §8.4 certificate module (`src/rfc0089_certificate.rs`) with caller-injected digest substrate. | None |
| `pqc` | Enables the `alloc`-using PQC composite-seal facade (`src/pqc_seal.rs`), delegating to `cgap-crypto`. | None |
| `nullifier-fs` | Enables the `std`-using durable `phi_lease` nullifier store (`O_CREAT\|O_EXCL` + `fsync`) and the `aoq4_cgap_spend` binary. | None |
| `aoq4-frame` | Enables the AOQ4 frame, GMAC, key-schedule, session, and refusal modules (`aoq4_frame`, `aoq4_gmac`, `aoq4_keyschedule`, `aoq4_session`, `aoq4_refusal`). | `aes-gcm = "=0.11.1"` |

## `v26.12.21` Consolidation Roadmap

1. **Maintain single-edge core layering**: keep `cgap-aoq -> cgap-crypto` as the sole default runtime edge so embedded consumers retain a `no_std`, zero-allocation build.
2. **Digest substrate alignment**: standardize digest-bearing interfaces and test harnesses on SHA-512 (`sha512:` full 128-hex lowercase ABI v2) and retire remaining legacy digest dev-dependencies from integration test targets as courts migrate.
3. **AOQ4 surface stabilization**: keep `aoq4-frame`, `nullifier-fs`, `pqc`, and `cert` strictly behind explicit feature gates until cross-repo differential courts are consolidated.
4. **Profile boundary hygiene**: enforce explicit algorithm-profile selection across TLS/KEX and PQC paths so higher-level callers cannot inadvertently mix incompatible parameter sets.
