# FINISH lane 12/20 — cgap-bosym / cgap-ocel2 no_std metadata honesty

Date: 2026-11-21. Conflict ownership: `crates/cgap-bosym/Cargo.toml` +
`crates/cgap-ocel2/Cargo.toml` metadata only. No commits. No crate rewrites
to `#![no_std]`.

## Edits

| Crate | Before | After | Evidence |
|---|---|---|---|
| `cgap-bosym` | `categories = ['no-std', 'data-structures']`, `keywords` included `no_std` | `categories = ['data-structures']`, keywords `['interning', 'symbol', 'slab']` | `src/lib.rs` has **no** `#![no_std]`; `src/slab.rs` uses `std::fmt`, `std::fs`, `std::path`, `std::collections::HashSet`, `std::error::Error` |
| `cgap-ocel2` | No `no-std` category / `no_std` keyword | Unchanged (already honest) | Standalone std membrane (`cgap-ffi` / Arrow / Parquet `features = ["std"]`); no `#![no_std]` |

## True `#![no_std]` in the C4 Plane2 trio

Owned neighborhood from the C4 validation slice
(`cgap-bosym`, `cgap-ocel2`, `cgap-branchless`):

| Crate | `#![no_std]` | `#![forbid(unsafe_code)]` | Verdict |
|---|---|---|---|
| **cgap-branchless** | yes (`src/lib.rs:19`) | yes | **TRUE no_std** (only survivor in this trio) |
| cgap-bosym | no | n/a | std host slab; metadata claim removed |
| cgap-ocel2 | no | n/a | std projection membrane; metadata was already clean |

## Broader workspace note (out of ownership; census only)

Crates that still declare `#![no_std]` (or `cfg_attr(not(test), no_std)`)
on disk include at least: `cgap-branchless`, `cgap-blake3`, `cgap-crypto`,
`cgap-gate`, `cgap-p28`, `cgap-arrow`, `cgap-parquet`, `cgap-aoq`,
`cgap-git`, `cgap` (umbrella), `cgap-bn3` (`cfg_attr`), `wasm-footprint`.
Several of those re-link `std` under `#[cfg(test)]` or optional features;
lane 12 did **not** retouch their Cargo.toml categories (other finish
lanes / publish audits own that surface).

Within the conflict flag, the only crate that remains **truly** no_std is
**cgap-branchless**.
