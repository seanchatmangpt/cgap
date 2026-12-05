# code-alignment — cgap v26.11.17

Standing: PASS

## Identity
- Path: `/Users/sac/cgap`
- Branch at generation: main
- HEAD: c6e6cf1e727e1e5672eeba24a6789bb1d6aaed2a
- Tracked files: 2386
- Tracked docs markdown: 1455

## Build manifests (tracked at the commit above)
- `Cargo.toml`
- `Makefile`
- `justfile`
- `ggen.toml`
- `CLAUDE.md`
- `README.md`

## Top-level layout (tracked file counts)
- `.`: 17
- `.claude`: 22
- `.ggen`: 8
- `.github`: 2
- `bindings`: 7
- `courts`: 38
- `crates`: 636
- `docs`: 1483
- `ex`: 6
- `examples`: 5
- `gen-templates`: 2
- `include`: 4
- `ontology`: 1
- `ontology-packs`: 19
- `packs`: 9
- `reports`: 13
- `scripts`: 101
- `test`: 7
- `tests`: 6

## Prior doc waves
- `docs/jira/v26.11.5`
- `docs/jira/v26.11.6`
- `docs/jira/v26.11.16`

## Falsifiers
- Any tracked path above absent at HEAD, or a count differing from `git ls-files`.
- HEAD sha not equal to or an ancestor of the live HEAD.

## Acceptance
```bash
python3 ~/zcode-cli/scripts/docs_v261117.py validate /Users/sac/cgap
```
Expected: exit 0 and `PASS`.

## See Also
- `~/zcode-cli/scripts/docs_v261117.py`
