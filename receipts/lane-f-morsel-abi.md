# Lane F: morsel ABI

Standing: UNVERIFIED

```
# header minted lane R1; verification NOT re-run (build/test gates refused for subagents; coordinator runs them). Standing stays UNVERIFIED.
plane: lane-r1-header-only
git-sha: efa9126cbb9a59f5f885861af7985bea55c2973d
target-binary: ggen/morsel-abi
build-profile: release
cores: 16
load-avg: 41.20 56.98 55.63
utc: 2026-12-05T19:09:14Z
```

Root: /Users/sac/cgap/ggen/morsel-abi/

Files: ontologies/morsel-abi.ttl; ontologies/manifest-fragments/lane06.toml;
templates/morsel-abi/{descriptor,turnstile,lib}.rs.tera.

Query vars: descriptor `fields` (fname, ftype, doc, order), `morsel` (name, rows, align);
turnstile `ts` (name, init, beam, arrow, src, line, head); lib `m` (name).

Signatures produced (SPEC-ONLY/ABSENT in code: grep finds both names only in the .ttl ontology and docs; no .rs exists, templates are not rendered): `MorselDescriptor` (repr(C, align(64)), narrow/live_rows);
`TurnstileEnvelope<T>::{new, state, release_beam, release_arrow}`. Consumed: none.

Validate: not run (no shell). Gaps: Cargo.toml and the ggen.toml manifest are not
written. 64B and 128B figures come from the dispatch, not the sources: buffer.rs was
at crates/cgap-arrow, and shm.rs had no align attribute.

## Superseded by wave 2

The Cargo.toml and ggen.toml gap is closed on disk: ggen/morsel-abi/templates/morsel-abi/Cargo.toml.tera
and ggen/morsel-abi/ggen.toml now exist (read-confirmed by skeptic; not validated by this lane).
