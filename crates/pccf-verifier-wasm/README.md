# pccf-verifier-wasm

Client/edge verifier for the **736-byte PCCf hot envelope**.

## Decision path (server ≠ client)

| Plane | Home | Role | Size law |
|---|---|---|---|
| **Server / enclave admit** | `/Users/sac/graphlaw/src/pccf.rs` | Admission is **not implemented** in graphlaw; only the 736-byte layout/length check (`parse_pccf`) exists (`admit_pccf` removed). Leaf module only — **do not** extend `law::Step`; **do not** add a `duckdb` cargo feature (`frozen-duckdb` is already unconditional). | Ships inside ~63 MB `priv/graphlaw.wasm` (DuckDB-linked by repo law). |
| **Client / browser / edge** | **this crate** (`crates/pccf-verifier-wasm`) | Zero logic-deps; `wasm-bindgen` boundary only; structural (then Bulletproof) check of the 736 B frame. | Target **`<250 KB`** wasm artifact. |

**Rejected alternative:** nest the verifier inside `cgap-ocel2`. That crate path-depends on ffi/arrow/parquet/p28 and cannot meet the size fence. Marking SoT stays in `cgap-ocel2` / `cgap-bosym` / `cgap-branchless`; this crate only interprets the wire `u64` marking field.

## Wire layout (SoT)

See cindy receipt
`/Users/sac/cindy/docs/sjira/v26.11.19/receipts/L-pccf-736-envelope.md`:

`8 + 16 + 32 + 8 = 64` header + `672` Bulletproof = **736** exact.
ML-DSA-65 (3309 B) signs Epoch Lease **out-of-band**.

## Build (stub)

```sh
cd /Users/sac/cgap/crates/pccf-verifier-wasm
cargo test
# later: wasm-pack build --release --target web
# then: ls -la pkg/*.wasm  # must be < 250000 bytes
```

Standalone `[workspace]` — not listed in the root cgap `Cargo.toml` members
(same pattern as `cgap-ocel2` / `wasm-footprint`).

## Non-goals

- Do not vendor or re-export `graphlaw`.
- Do not link `frozen-duckdb`.
- Do not invent `fnox-mark`.
- Do not put ML-DSA-65 bytes inside the 736 frame.
