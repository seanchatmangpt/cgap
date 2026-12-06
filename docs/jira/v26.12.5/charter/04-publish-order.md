# 04-publish-order

Standing: UNVERIFIED

Charter section for v26.12.5. No publish was attempted this session; every
claim below is read from disk, none is a registry observation.

## Law (cite, do not redefine)

- ONE publish attempt per crate; sequenced post-window; registry slide means
  back off 1 hour (`/Users/sac/cgap/CLAUDE.md` Publish law).
- Actuation stays human: `/Users/sac/cgap/.github/workflows/publish.yml` gates
  each tier behind environment protection (publish-tier0/1/2), tag-push `v**`.

## Preconditions (blockers before any tier)

1. Workspace version bump 26.11.17 to 26.12.5 at
   `/Users/sac/cgap/Cargo.toml:51`; inter-crate pins and Cargo.lock follow.
   Standing: UNVERIFIED (not yet applied).
2. `B-CLIPPY-CGAP-ARROW` in `/Users/sac/cgap/ops/BLOCKED.md`: cgap-arrow
   doc-lint errors (ipc.rs, generated_arrow_primitives.rs); verify landed
   state before closing. Standing: PARTIAL.
3. cgap-crypto runtime dep `zeroize` fails the `--deps` gate; chacha20 0.9.1
   offline cache miss (`/Users/sac/cgap/crates/cgap-crypto/Cargo.toml`).
4. Registry census must be re-run: prior census (zd-119) is dated 2026-11-04
   and is hearsay now (`docs/jira/v26.11.3/receipts/zd-119-cgap-preflight.md`).
   cgap-aoq was NAME-FREE and wasm-footprint skipped 26.11.2 at that date.
5. Ontology `av:version` (`/Users/sac/cgap/ontology/cgap.ttl`) and
   `crates/wasm-footprint` registry pin (26.11.5) align to 26.12.5.

## Tier order (from publish.yml DAG and manifests)

| Tier | Crates | Basis |
|---|---|---|
| 0 | cgap-arrow, cgap-blake3, cgap-git, cgap-parquet | empty `[dependencies]` |
| 1 | crates depending only on tier 0 (e.g. cgap-storage) | publish.yml jobs |
| 2 | cgap umbrella, cgap-integration, others per DAG | umbrella needs cgap-storage |

Exact tier membership is read from publish.yml at execution time, not here.

## Excluded (`publish = false`)

bench, cgap-beam, cgap-court, cbmqs-cli, wire-shm, cgap-mcp, cgap-ocel2,
cgap-fleet-ops, cgap-verification, journal-export
(`crates/*/Cargo.toml`, grep this session).

## Open decisions

- Publish-list gap: cgap-bosym, cgap-integration, cgap-fibo, cgap-cloud carry
  `publish = true` but have no publish.yml job (publish.yml header, V82).
- First-publish candidates (cgap-aoq, cgap-branchless) need an explicit
  operator decision; no job is added by this charter.

## Falsifiers

- A `cargo publish --dry-run --locked` on a tier-0 crate at 26.12.5 fails.
- A publish.yml job needs-edge disagrees with a crate's `[dependencies]`.

## See Also

- `/Users/sac/cgap/.github/workflows/publish.yml`
- `/Users/sac/cgap/ops/BLOCKED.md`
- `/Users/sac/cgap/docs/jira/v26.11.3/receipts/zd-119-cgap-preflight.md`
