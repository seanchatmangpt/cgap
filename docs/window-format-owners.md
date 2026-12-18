# window-format-owners

Standing: ALIVE

Registration of the owners of record for the sealed window-format families in cgap.
This doc is an index. The owner files and their binding courts are the law.

## Owners of record

| family | owner of record | constant | value |
|---|---|---|---|
| IPC window family | `crates/cgap-arrow/src/ipc.rs` | `MAGIC` | `0x4950_4331` (`"IPC1"`) |
| AOQ4 header flags | `crates/cgap-aoq/src/aoq4_header.rs` | `FLAG_ARROW_SLAB` | `0x0004` |
| AOQ1 envelope family | `crates/cgap-ffi/src/aoq/frame.rs` | `AOQ1_MAGIC` | `0x414F_5131` (`"AOQ1"`) |

```rust
pub const MAGIC: u32 = 0x4950_4331;      // crates/cgap-arrow/src/ipc.rs:94
pub const FLAG_ARROW_SLAB: u16 = 0x0004; // crates/cgap-aoq/src/aoq4_header.rs:46
pub const AOQ1_MAGIC: u32 = 0x414F_5131; // crates/cgap-ffi/src/aoq/frame.rs:12 (owner of record)
```

IPC family shape: sealed IPC1 envelope, 64B `MetaHeader`, FNV-1a32 header digest over
bytes `[0x00, 0x38)`, KD-195 frameFlag byte. New flag bits and layout changes land in
`crates/cgap-arrow/src/ipc.rs` first.

AOQ4 family shape: 64B hot header, flag word at `OFF_FRAME_FLAGS = 0x06`. New flag bits
land in `crates/cgap-aoq/src/aoq4_header.rs` first.

AOQ1 envelope family: the owner of record is `crates/cgap-ffi/src/aoq/frame.rs`
(R-1 ruling: 64B envelope, IPC1 prefix-compatible, FNV-1a32 digest); the `AOQ1_MAGIC`
definition in `crates/cgap-arrow/src/ipc.rs` (:105) is a parse-fork convenience
constant, not an owner claim.

## Consumers and binding courts

- `fmam.wasm` 0x02xx bank consumes this window family.
- `fmam-aoq4` court `tests/abi_parity_court.rs:40` asserts `FLAG_ARROW_SLAB` equality.
  The fmam tree is N09-quarantined read-only. In the 1b-r2 lane the court did NOT
  re-run: `cargo test -p fmam-aoq4 --test abi_parity_court --locked` refuses on the
  stale fmam workspace locks (exit 101, BLOCKED-on-quarantine; zero fmam writes,
  witnessed before/after — receipt: `receipts/2026-12-18-wo-bb-1b.md`).
- arcus Go re-implementation is bound by the arcus parity court (WO-BB-1c, 2026-12-18).

## The 0x0004 namespace ruling requirement

```text
0x0004 = FLAG_ARROW_SLAB  (AOQ4 header flag namespace, cgap-aoq)
0x0004 = "transpiled"     (ash_graphlaw P28S .oabi flag registry, separate namespace)
```

The ash_graphlaw P28S `.oabi` flag registry reuses bit `0x0004` for "transpiled" in a
separate namespace. Cross-family bit reuse requires an explicit ruling. Never reuse the
bit silently. New AOQ4 flag bits land in `crates/cgap-aoq/src/aoq4_header.rs` first.

## Scope note: planlaw-arrow l1bb is a different family

RFC-L1BB-0003 / planlaw-arrow `l1bb` is the slab-calculus family. It is NOT part of the
IPC1 / AOQ4 window families above. Do not cross-register it in this doc or in either
owner file.
