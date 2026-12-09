#!/usr/bin/env bash
# Lane L03 (AOQ4 v26.12.8): offline CycloneDX 1.6 validation of the AOQ4 CBOM plus mutation check.
# Validates both copies, asserts byte-identity, and proves a required-field deletion is refused.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CGAP_BOM="$ROOT/compliance/cbom-aoq4-v26.12.8.cdx.json"
AFFI_BOM="${AFFIDAVIT_ROOT:-$HOME/affidavit}/docs/cbom/cbom-aoq4-v26.12.8.cdx.json"
RES="${CDX_SCHEMA_DIR:-/Library/Frameworks/Python.framework/Versions/3.11/lib/python3.11/site-packages/cyclonedx/schema/_res}"
PY="${PYTHON:-python3}"
cmp "$CGAP_BOM" "$AFFI_BOM" || { echo "FAIL: copies differ"; exit 1; }
"$PY" - "$RES" "$CGAP_BOM" "$AFFI_BOM" <<'PYEOF'
import json, sys, copy
from jsonschema import Draft7Validator
from referencing import Registry, Resource
from referencing.jsonschema import DRAFT7
res, *boms = sys.argv[1:]
load = lambda n: json.load(open(f"{res}/{n}"))
bom_s, spdx, jsf = (load(n) for n in ("bom-1.6.SNAPSHOT.schema.json","spdx.SNAPSHOT.schema.json","jsf-0.82.SNAPSHOT.schema.json"))
reg = Registry()
for uri, doc in (("spdx.SNAPSHOT.schema.json", spdx), ("spdx.schema.json", spdx),
                 ("jsf-0.82.schema.json", jsf), ("jsf-0.82.SNAPSHOT.schema.json", jsf),
                 ("http://cyclonedx.org/schema/bom-1.6.schema.json", bom_s)):
    reg = reg.with_resource(uri, Resource.from_contents(doc, default_specification=DRAFT7))
v = Draft7Validator(bom_s, registry=reg)
rc = 0
for p in boms:
    doc = json.load(open(p))
    errs = list(v.iter_errors(doc))
    print(f"{p}: {'VALID' if not errs else 'INVALID'}")
    for e in errs[:5]: print("  ", list(e.path), e.message[:160])
    rc |= bool(errs)
doc = json.load(open(boms[0]))
for label, mut in (("delete bomFormat", lambda d: d.pop("bomFormat")),
                   ("delete component.type", lambda d: d["components"][0].pop("type")),
                   ("bad assetType", lambda d: d["components"][0]["cryptoProperties"].__setitem__("assetType","bogus"))):
    m = copy.deepcopy(doc); mut(m)
    bad = list(v.iter_errors(m))
    print(f"mutation [{label}]: {'REFUSED' if bad else 'ACCEPTED (VACUOUS)'}")
    if not bad: rc = 1
sys.exit(rc)
PYEOF
