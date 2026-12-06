# 03-version-bump-plan

Standing: PARTIAL

Plan only. No bump has been executed by this section. Facts re-read
from disk 2026-12-05; every other claim is UNVERIFIED until run.

## Observed baseline

- `/Users/sac/cgap/Cargo.toml:51` holds `version = "26.11.17"`.
- `/Users/sac/cgap/ontology/cgap.ttl:14` holds `av:version "26.11.5"`
  (already stale vs workspace; ONT-1).
- `/Users/sac/cgap/scripts/verify_v26.10.31.sh` is the only release
  verifier; `scripts/verify_v26.12.5.sh` does not exist (R5).
- `/Users/sac/cgap/docs/jira/v26.12.5/` did not exist before the charter.

## Bump surface (from backlog)

1. Workspace: `Cargo.toml`, `Cargo.lock`, per-crate inter-crate pins
   (B3-4, B2), `crates/cli`, `ontology-packs/{cloud,fibo}` (ONT-2).
2. Ontology: `ontology/cgap.ttl` av:version, then `ggen.lock` replay.
3. Bindings and Elixir: `bindings/python/pyproject.toml`,
   `ex/mix.exs`, `ex/lib/cgap_ex.ex`, ex tests pinning 26.11.5.
4. Headers and docs: `include/cgap.h` banner, `CLAUDE.md`,
   `CHANGELOG.md`, `RELEASE_NOTES.md`, blake3 README/description.
5. Footprint: `crates/wasm-footprint/Cargo.toml` registry pin (WR-3).
6. CI: `.github/workflows/ci.yml`, `publish.yml` (ex coverage).

## Ordering

1. Single release-owner lane edits `Cargo.toml` version (only writer).
2. Same lane sweeps per-crate pins, lock, ontology, bindings, ex.
3. Regenerate: `make gate0` (ggen sync x2 byte-identical, header
   compile); `crates/cli` regen per CLAUDE.md.
4. Gates (coordinator runs): `cargo build --workspace`, `just doctor`,
   `scripts/boundary_gate.py`, `scripts/zero_string_gate.py`.
5. Add `scripts/verify_v26.12.5.sh`, open-items, closing receipt.

## Falsifiers

- `grep -rn 26.11.17` over manifests returns any non-historical hit.
- `cargo metadata --no-deps` reports a member not at 26.12.5.
- `ggen sync` replay not byte-identical after the bump.

## Risks and exclusions

- Publish law: one attempt per crate, post-window; no bump implies
  publish. Registry state for 26.12.5 is UNVERIFIED.
- Frozen byte-pins are never swept: license URN
  `urn:avec:license:p28-sil:v2.1.0-sovereign`, v26.10.31 SHACL IRIs.
- Seeds `0xBF58_476D_1CE4_E5B9` and `0xA20C_0FFE_E5A7_E000` untouched.
- Historical receipts keep their old versions (errata, not rewrite).
- Pre-bump red gates (cgap-crypto zeroize, zero_string_gate) are
  baseline defects, not bump regressions, until re-run.

## See Also

- `/Users/sac/cgap/CLAUDE.md`
- `/Users/sac/cgap/docs/jira/v26.11.4/KNOWN_DIVERGENCES.md`
- `/Users/sac/cgap/ops/BLOCKED.md`
