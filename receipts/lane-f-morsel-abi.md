# Lane F: morsel ABI

Standing: UNVERIFIED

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
