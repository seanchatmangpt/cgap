#!/usr/bin/env bash
# Lane L03 (AOQ4 v26.12.8): offline CycloneDX 1.6 validation of the AOQ4 CBOM plus mutation checks.
# S9.1 CBOM hardening (lane L-CGAP-CBOM): adds the prohibited-primitive absence court over the
# CBOM JSON — components must NOT include blake3 / sha1 / chacha20 / ml-kem-768 / ml-dsa-65 /
# x25519 / ed25519 / hqc; each presence exits 1 naming the offending component — plus an
# anti-vacuity mutation that injects a BLAKE3 component into a COPY of the CBOM written inside
# the script tempdir (the gate must refuse; a schema-valid prohibited component still refuses,
# so the refusal is attributable to the absence court, not to the schema validator).
# Validates both copies, asserts byte-identity, and proves required-field deletions and the
# blake3 injection are refused.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CGAP_BOM="$ROOT/compliance/cbom-aoq4-v26.12.8.cdx.json"
AFFI_BOM="${AFFIDAVIT_ROOT:-$HOME/affidavit}/docs/cbom/cbom-aoq4-v26.12.8.cdx.json"
RES="${CDX_SCHEMA_DIR:-/Library/Frameworks/Python.framework/Versions/3.11/lib/python3.11/site-packages/cyclonedx/schema/_res}"
PY="${PYTHON:-python3}"
cmp "$CGAP_BOM" "$AFFI_BOM" || { echo "FAIL: copies differ"; exit 1; }
"$PY" - "$RES" "$CGAP_BOM" "$AFFI_BOM" <<'PYEOF'
import json, sys, copy, os, re, shutil, tempfile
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
mut_total = 0
mut_refused = 0

# ---- S9.1 prohibited-primitive absence court ----
# Law pinned: AOQ4 runs CNSA 2.0 Category-5 only (crates/fmam-aoq4 carries zero BLAKE3; landed
# AOQ4 v26.12.8 CBOM lists ML-KEM-1024 / ML-DSA-87 / SHA-512 family alone). A schema-valid CBOM
# containing any prohibited primitive must still exit 1 naming the offending component. Matching
# scans each component's FULL JSON (name, bom-ref, parameterSetIdentifier, oid, properties — no
# field is a blind spot), case-insensitive with '-', '_', and whitespace stripped, so
# ML-KEM-768 / mlkem768 / "ml kem 768" all match while SHA-512 (sha512) and SHA-256 (sha256)
# never match sha1, and "8x255 single-block" never matches x25519.
PROHIBITED = (
    ("blake3",     "blake3"),
    ("sha1",       "sha1"),
    ("chacha20",   "chacha20"),
    ("ml-kem-768", "mlkem768"),
    ("ml-dsa-65",  "mldsa65"),
    ("x25519",     "x25519"),
    ("ed25519",    "ed25519"),
    ("hqc",        "hqc"),
)

def _norm_blob(obj):
    return re.sub(r"[-_\s]+", "", json.dumps(obj, sort_keys=True).lower())

def absence_hits(doc):
    out = []
    comps = list(doc.get("components") or [])
    subject = (doc.get("metadata") or {}).get("component")
    if subject:
        comps.append(subject)
    for c in comps:
        blob = _norm_blob(c)
        for label, token in PROHIBITED:
            if token in blob:
                out.append((c.get("name") or "<unnamed>", label))
    return out

for p in boms:
    doc = json.load(open(p))
    hits = absence_hits(doc)
    if hits:
        for name, prim in hits:
            print(f"PROHIBITED primitive {prim} in component {name} ({p})")
        rc = 1
    else:
        print(f"{p}: prohibited-primitive absence CLEAN")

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
    mut_total += 1
    print(f"mutation [{label}]: {'REFUSED' if bad else 'ACCEPTED (VACUOUS)'}")
    if not bad: rc = 1
    else: mut_refused += 1

# ---- S9.1 anti-vacuity mutation: inject BLAKE3 into a COPY in the script tempdir ----
# Law pinned: the absence court must refuse a schema-valid prohibited component — a gate that
# accepts an injected BLAKE3 is VACUOUS and exits 1. The mutant is a clone of the schema-valid
# SHA-512 component with only name / bom-ref / parameterSetIdentifier changed and the SHA-512
# oid removed; the court reads the on-disk COPY back (not the in-memory mutant), and the mutant
# is first proven schema-clean so the REFUSED verdict is attributable to the absence court.
TMP = tempfile.mkdtemp(prefix="aoq4cbom-mutation.")
try:
    sha = next((c for c in doc["components"] if c.get("bom-ref") == "crypto/alg/sha-512"), None)
    if sha is None:
        print("mutation [inject blake3]: BLOCKED template component crypto/alg/sha-512 absent")
        if rc == 0: rc = 2
    else:
        m = copy.deepcopy(doc)
        mut = copy.deepcopy(sha)
        mut["name"] = "BLAKE3"
        mut["bom-ref"] = "crypto/alg/blake3"
        mut["cryptoProperties"].pop("oid", None)
        mut["cryptoProperties"]["algorithmProperties"]["parameterSetIdentifier"] = "256"
        m["components"].append(mut)
        mpath = os.path.join(TMP, "blake3-injected.cdx.json")
        with open(mpath, "w") as fh:
            json.dump(m, fh, indent=2)
        relo = json.load(open(mpath))
        schema_dirty = list(v.iter_errors(relo))
        hits = absence_hits(relo)
        if schema_dirty:
            print("mutation [inject blake3]: INVALID injected mutant is not schema-clean; refusal would not be attributable to the absence court")
            rc = 1
        mut_total += 1
        print(f"mutation [inject blake3 @ {mpath}]: {'REFUSED' if hits else 'ACCEPTED (VACUOUS)'}")
        for name, prim in hits:
            print(f"  PROHIBITED {prim} in component {name}")
        if not hits:
            rc = 1
        elif not schema_dirty:
            mut_refused += 1
finally:
    shutil.rmtree(TMP, ignore_errors=True)

if rc == 0:
    print(f"PASS aoq4-cbom: {len(boms)} copies byte-identical, schema-VALID, prohibited-primitive CLEAN; {mut_refused}/{mut_total} mutations REFUSED")
else:
    print(f"FAIL aoq4-cbom: exit {rc} (1 refusal / 2 subject-missing)")
sys.exit(rc)
PYEOF
