# cgap

cgap is a sovereign columnar and deductive compute substrate written in Rust: fixed-width
columnar frames (the 128-byte `CgapFrameHeader` codec in `cgap-core`), binary ontology slots
(`cgap-bont`, `cgap-bosym`), string-free deduction (the binary N3 kernel in `cgap-bn3`), and
spoliation-enforced P28-SIL licensing (`cgap-p28`, 80-byte attestations). cgap-arrow,
cgap-blake3, cgap-parquet, cgap-git and cgap-branchless are `#![no_std]` with no dependencies
at all; cgap-p28 is `#![no_std]` depending only on workspace crates (`cgap-blake3`,
`cgap-crypto`); cgap-bn3 and cgap-core are `#![cfg_attr(not(test), no_std)]` (each
`src/lib.rs` header); cgap-bont, cgap-bosym and cgap-storage declare no `#![no_std]`. Each
format is implemented from the byte layout up (branch-free inner loops, 64-byte-aligned
buffers, LSB-first validity bitmaps) and exposed through a C-ABI membrane (`cgap-ffi`:
admit / eval / commit / verify) and the `cgap` umbrella facade, whose manifest describes it
as "one dependency for the published cgap kernel crates" (`crates/cgap/Cargo.toml`). The
project was renamed from `avec` on 2026-10-31 (commit 2c136a31; `CHANGELOG.md` under
[Unreleased]: "Rename: avec→cgap"). Licensing is P28-SIL v2.1.0, identified by URN rather
than an SPDX expression (`LICENSE.md`, `LICENSE-P28-SIL.md`).

## Workspace layout

The root `Cargo.toml` at HEAD declares 25 workspace members (re-derive with
`git show HEAD:Cargo.toml | sed -n '/^members = \[/,/^\]/p' | grep -E '^\s*"' | wc -l`):
21 carry `publish = true` and 4 carry `publish = false` (bench, cgap-beam, cgap-court,
cbmqs-cli; re-derive by reading the `publish =` line of each member's `Cargo.toml`).
Workspace version is 26.12.5 and the declared MSRV is 1.85 (`[workspace.package]`).

| crate | role (from its `Cargo.toml` description) |
|---|---|
| cgap | umbrella facade re-exporting the kernel crates; adds the `pipeline` module |
| cgap-arrow | freestanding Apache Arrow columnar substrate (no_std, zero dependencies) |
| cgap-blake3 | zero-dependency no_std BLAKE3 tree hash (4-way NEON parent reduction) |
| cgap-parquet | Parquet persistence kernels: bit-unpacking, SWAR RLE, page-to-buffer decode |
| cgap-git | Git Packfile v2 writer with in-crate SHA-1 and CRC32 |
| cgap-core | 128-byte CgapFrameHeader codec and triumvirate isomorphism kernels |
| cgap-storage | WAL-framed transactional storage engine (flash model, Txn commit path) |
| cgap-bont | binary ontology (B-ONT) primitives, SHACL bitmask compiler, O-ABI reader |
| cgap-bosym | binary ontology symbol slab (B-OSYM) for interned identifiers |
| cgap-bn3 | binary N3 reasoning kernel: slab arena, sigil codec, unifier, projection |
| cgap-gate | campaign boundary gate kernels (fail-closed guard evaluation) |
| cgap-crypto | keyed BLAKE3 cryptography kernel: keyed digest, sealed transcripts, Merkle helpers |
| cgap-p28 | P28-SIL v2.1.0 compliance: license attestation, ASC-450 control kernels |
| cgap-branchless | centralized branchless ALU/SWAR/bit-plane mechanics |
| cgap-aoq | AOQ1 wire-law header kernel: 64-byte envelope, alloc-free codec |
| cgap-ffi | C Data Interface cdylib membrane (Gate 3 wire-parity exports) |
| cgap-beam | BEAM/AtomVM NIF membrane (publish = false) |
| cgap-gpu | GPU execution membrane: Metal Unified Memory zero-copy buffer bridging |
| cbmqs-cli | CBMQS std host tool: RFC-0089 certificate emit/verify (publish = false) |
| audit | CC=1 branch-audit cdylib forcing every kernel into the artifact |
| bench | Divan benchmark harness (publish = false) |
| cgap-court | court_verdict gate-rail tests (publish = false) |
| integration | cross-crate integration tests: C-ABI roundtrip, alignment law, format codes |
| ontology-packs/fibo | FIBO O-ABI build-time-emitted binary ontology pack (no_std const/types facade) |
| ontology-packs/cloud | Cloud ontology O-ABI build-time-emitted binary ontology pack |

`git ls-tree -r --name-only HEAD | grep -E '^crates/[^/]+/Cargo.toml$'` lists 34 crate manifests,
so 11 directories under `crates/` are on disk but not root workspace members: cgap-fleet-ops,
cgap-mcp, cgap-ocel2, cgap-receipt, cgap-verification, journal-export, pccf-verifier-wasm,
wasm-footprint, csct, the standalone generated CLI `crates/cli` (`cgap-cli`), and wire-shm
(`publish = false`). All but wire-shm carry their own `[workspace]` table; wire-shm has none
and the root manifest lists no `exclude`. `cgap-core` and `cgap-storage` are gated behind the
umbrella's `host` feature (`crates/cgap/Cargo.toml`, whose comment still calls both not
no_std-clean); `cgap-core` now declares `#![cfg_attr(not(test), no_std)]` while
`cgap-storage` has no `#![no_std]`.

## Getting started

Requirements: Rust (the workspace MSRV is 1.85; `rust-toolchain.toml` pins the nightly
channel for local court runs), `just`, `make`, `uv` for the Gate 3 harness (the Makefile runs
`$(UV) run --with pyarrow python3 scripts/gate3_cdata.py`), and Erlang/OTP only for
`make test-beam` (it runs `escript test/beam_test.escript`). Clone
`https://github.com/seanchatmangpt/cgap.git`, then use the Make targets and just recipes
below; `just` with no argument runs the justfile's `default` recipe, which is `just --list`.

### Make targets (`Makefile`)

Each gate runs the real command under `sh -eu`; a nonzero exit fails the target.

| target | what it does |
|---|---|
| `make test` (default goal) | workspace-wide cargo test |
| `make gate0` | two `ggen sync run` passes must be byte-identical, then freestanding C header compile |
| `make gate1` | build the audit profile, then `scripts/branch_audit.py` (CC=1 machine-code branch audit) |
| `make gate2` | release-mode run of the bench crate |
| `make gate3` | build `cgap-ffi`, then `scripts/gate3_cdata.py` (C Data Interface parity via pyarrow) |
| `make gates` | gate0 gate1 gate2 gate3 in order |
| `make lint` | workspace clippy (warnings tolerated, errors fail) |
| `make publish-check` | cargo publish dry-runs for cgap-arrow, cgap-blake3, cgap-parquet |
| `make release-check` | every release gate in sequence, naming the first failing step |

### Just recipes (`justfile`)

The justfile declares 20 recipes (re-derive with
`git show HEAD:justfile | rg -c '^[a-z][a-z0-9_-]*( .*)?:'`). The recipe names are doctor,
verify, bench, courts, branchless, receipts, receipt-standing-lint, dod, status, leases,
doctor-agents, census, wire-shm, doctor-info, aoq-check, aoq-gate, sleep-gate,
sleep-gate-court and default. `just doctor` is a toolchain probe plus the zero_datafusion_gate,
receipt_lint and registry_sweep scripts; `just verify` runs `scripts/verify_v26.10.31.sh`,
the same ladder CI runs; `just courts` runs the ontology SHACL, branchless ABI selftest and
CFG-homology mutant suites.

### Using the crate

Add `cgap` (workspace version 26.12.5) as a dependency. The umbrella re-exports the kernel
crates (`crates/cgap/src/lib.rs`: `cgap_arrow`, `cgap_blake3`, `cgap_git`, `cgap_parquet`,
and `cgap_core::frame` / `cgap_storage::dred` under the `host` feature). The
registry-sourced consumer receipt exercised the earlier 26.10.29 surface end to end
(`docs/jira/v26.11.1/waves/f3-14-consumer.md`); for the current crates.io state run
`just doctor` or read `docs/jira/v26.11.2/01-release-gates.md` rather than this README.

### Python bindings

`bindings/python/` is a ctypes binding to the `cgap-ffi` C Data Interface cdylib with no
runtime dependencies (`bindings/python/pyproject.toml`); pyarrow is a test-only extra. The
`cgap-ffi` cdylib must be built first; the binding resolves it from `$CGAP_LIB` or
`target/debug` (`bindings/python/cgap/__init__.py`).

## Verification and CI

CI (`.github/workflows/ci.yml`) runs on push and pull request: `verify` (the
`scripts/verify_v26.10.31.sh` ladder), `courts` (ontology SHACL, branchless ABI selftest,
CFG-homology mutant), `fmt-clippy` (fmt non-blocking), `clippy` (blocking), and `deny`
(`deny.toml`, advisories and licenses).

### Morning DoD gates (receipts dated 2026-11-01)

Aggregate verdict from `docs/jira/v26.11.1/waves/dod-five-gates.md`; per-gate receipts in the
same directory. These are historical receipts, not a live status.

| gate | standing | witness (from the receipt) |
|---|---|---|
| G1 workspace purity | GREEN | gate-1-workspace.md |
| G2 binary/symbol purity | GREEN | f3-04-courts-green.md + gate-5 nm |
| G3 1M-row ledger | ALIVE | gate-3-ledger-proof.md, 14/0 exit 0 |
| G4 640-bit spoliation | ALIVE | gate-4-spoliation.md, p28 42/0 exit 0 |
| G5 bare-metal silicon | ALIVE* | gate-5-silicon.md, ELF 150/65536 B flash, 0/32768 B SRAM |

G5 is ALIVE on the size law only: the linked ELF's production sections are court DEMO bytes
and XIP rule execution is BLOCKED-on-owner (`gate-5-silicon.md`).

### Chain PARETOs (bench receipts, 2026-11-01)

| chain | dominant stage | receipt (docs/jira/v26.11.1/waves/) |
|---|---|---|
| ingress | digest fold ~85% of segment / ~91% of chain (BLAKE3) | bench-chains-ingress.md |
| sovereign | commit (sealed-block Parquet) 87.6% | bench-chains-sovereign.md |
| bn3 deduction | unify join 81.2% at 65k rows, 99.9% at 1M | bench-chains-bn3.md |
| seal/governance | metering 45.4% / seal roundtrip 35.2% / validate 19.3% | bench-chains-seal.md |

## Where things live

- `docs/jira/` holds the campaign directories v26.10.29, v26.10.31, v26.11.1 through
  v26.11.6, v26.11.16, v26.11.17 and v26.12.5 (`git ls-tree --name-only HEAD docs/jira/`;
  v26.11.16 and v26.11.17 hold a single file each). The newest, `docs/jira/v26.12.5/`, holds
  `charter/`, `waves/`, `open-items.md` and `wave-closing-receipt.md`.
- `docs/jira/v26.11.2/` is the starDF campaign directory (`CLAUDE.md` still names it as the
  current campaign): release gates, lanes, waves, bench and publish receipts, and the
  `OVERNIGHT-LOOP.md` and `DEFECT-REGISTER.md` logs, which exist only under that directory.
- `docs/jira/v26.11.1/` holds the rename plan and receipt, `lanes/`, `waves/` and `tickets/`.
- `include/`: C headers (`cgap.h`, `cgap_c_data.h`, `cgap_aoq.h`, `cgap_format_codes.h`).
- `scripts/`: 76 entries at HEAD (`git ls-tree --name-only HEAD scripts/ | wc -l`): gate,
  court, census, receipt and lint scripts. The Makefile and justfile call a subset of them
  (the Makefile names `branch_audit.py`, `gate3_cdata.py`, `bench_gate.py`, `symbol_gate.py`
  and `footprint.sh`).
- `courts/`: out-of-tree court harnesses (`ax-testbed` container testbed, `interop-chicago`
  Go interop court).
- `ontology/`, `ontology-packs/`, `packs/`: Turtle sources and build-time-emitted O-ABI packs.
- `bindings/python/`: ctypes binding (see above).
- Policy: `SECURITY.md` (reporting and status vocabulary), `CONTRIBUTING.md` (court law,
  zero-alloc ingress gate law), `CLAUDE.md` (commands, publish law), `CHANGELOG.md`,
  `RELEASE_NOTES.md`.

## Repository status

| item | value |
|---|---|
| as-of commit | `aab1cec1` |
| branch | `main` (remote `https://github.com/seanchatmangpt/cgap.git`) |
| primary language | Rust: 232,412 `.rs` lines (`git ls-files '*.rs'` xargs wc -l) vs 20,740 `.py` |
| active source lines | 232,412 (`.rs`); `git ls-files '*.rs' \| xargs wc -l` |
| last commit | 2026-12-05 (`git log -1 --format=%cI`) |
| status | active |
| evidence | 67 commits in the 30 days before 2026-12-08 (`git log --since='30 days ago' --oneline \| wc -l`) |

Re-derive the member and publish counts cited above from `Cargo.toml` at the as-of commit,
not from this table; the registry lists that earlier READMEs carried were point-in-time API
reads and are superseded by the flag table in `docs/jira/v26.11.2/01-release-gates.md`.

## Release status (`v26.12.21`)

| item | value |
|---|---|
| annotated tag | `v26.12.21` (`49dc9402`, `origin/main` `ahead = 0`) |
| `no_std_profile_boundary` | `4/4` (unaligned payload RWs through `1919 B`) |
| standing | `PARTIAL_ALIVE` |
| `ga_eligible` | `false` |
| `crypto_mode` | `SHA-512-CHAIN-PHASE0` |
| `dcat_enabled` | `false` |
| environment scope | `OWNED_LOCAL_UNPLUGGABLE_ONLY` |
