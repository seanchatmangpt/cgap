#!/usr/bin/env bash
# scripts/validate_aoq4_ontology.sh — AOQ4 SHACL gate (lane L02).
# Positive fixture must conform against aoq_v4.ttl + shapes; every mutant must FAIL on its named shape.
# Fail-closed. Exit: 0 PASS, 1 FAIL/VACUOUS, 2 prereq/engine, 3 BLOCKED(IN-FLIGHT aoq_v4.ttl absent).
# AOQ4_WAIT_SECS (default 0): bounded poll deadline for aoq_v4.ttl to appear.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ONTO="$ROOT/ontology/aoq_v4.ttl"
SHAPES="$ROOT/ontology/aoq_v4.shacl.ttl"
NEG="$ROOT/ontology/aoq_v4.negative.ttl"
PY="${PYTHON:-python3}"
DEADLINE=$(( $(date +%s) + ${AOQ4_WAIT_SECS:-0} ))
while [ ! -s "$ONTO" ]; do
  [ "$(date +%s)" -lt "$DEADLINE" ] || { echo "BLOCKED(IN-FLIGHT): $ONTO absent"; exit 3; }
  sleep 5  # POLL-STEP: deadline-bounded wait on file appearance
done
"$PY" -c "import pyshacl, rdflib" 2>/dev/null || { echo "PREREQ MISSING: pyshacl/rdflib"; exit 2; }
export ONTO SHAPES NEG
exec "$PY" - <<'PYEOF'
import os, sys
from rdflib import Graph, Namespace, URIRef, RDF
from pyshacl import validate
SH = Namespace("http://www.w3.org/ns/shacl#")
AOQ = Namespace("https://fmam.dev/ns/aoq/v4#")
AOQS = "https://fmam.dev/ns/aoq/v4/shapes#"
POS = """
@prefix aoq: <https://fmam.dev/ns/aoq/v4#> .
<urn:aoq4:pos/f1> a aoq:WireFrame ; aoq:hasHot <urn:aoq4:pos/h1> ; aoq:hasAnchor <urn:aoq4:pos/a1> ; aoq:prefixByteLen 192 .
<urn:aoq4:pos/h1> a aoq:HotHeader ; aoq:magic "AOQ4" ; aoq:wireVersion 4 ; aoq:frameFlags 1 ; aoq:profileId 49824 ;
  aoq:payloadByteLen 128 ; aoq:sequenceNo 7 ; aoq:headerGmacTag "00112233445566778899aabbccddeeff" .
<urn:aoq4:pos/a1> a aoq:AnchorHeader ; aoq:slabSha512 "%s" ; aoq:ontologyAnchor256 "%s" ; aoq:leaseNullifier256 "%s" .
<urn:aoq4:pos/f2> a aoq:WireFrame ; aoq:hasHot <urn:aoq4:pos/h2> ; aoq:prefixByteLen 64 .
<urn:aoq4:pos/h2> a aoq:HotHeader ; aoq:magic "AOQ4" ; aoq:wireVersion 4 ; aoq:frameFlags 6 ; aoq:profileId 49825 ;
  aoq:payloadByteLen 0 ; aoq:sequenceNo 4294967295 ; aoq:headerGmacTag "ffeeddccbbaa99887766554433221100" .
<urn:aoq4:pos/p1> a aoq:PccfV2Envelope ; aoq:envelopeByteLen 768 ; aoq:ladderByteLen 704 ; aoq:boundLower 10 ;
  aoq:boundUpper 110 ; aoq:stepsLower 60 ; aoq:stepsUpper 40 .
""" % ("ab"*64, "cd"*32, "cd"*32)

def load(path=None, data=None):
    g = Graph()
    if path: g.parse(path, format="turtle")
    if data: g.parse(data=data, format="turtle")
    return g

shapes = load(os.environ["SHAPES"])
onto = load(os.environ["ONTO"])
def run(data):
    d = Graph(); d += onto; d += data
    return validate(d, shacl_graph=shapes, inference="none", advanced=True)

ok = True
c, rg, txt = run(load(data=POS))
print("positive fixture:", "CONFORMS" if c else "VIOLATES")
if not c:
    print(txt); ok = False

neg = load(os.environ["NEG"])
ids = sorted({str(s).split("/")[1] for s in neg.subjects() if str(s).startswith("urn:aoq4:mut/")})
if len(ids) < 10:
    print(f"FAIL: only {len(ids)} mutants (<10)"); ok = False
for n in ids:
    pre = f"urn:aoq4:mut/{n}/"
    sub = Graph()
    for s, p, o in neg:
        if str(s).startswith(pre): sub.add((s, p, o))
    meta = URIRef(pre + "meta")
    expect = sub.value(meta, AOQ.expectShape)
    for t in list(sub.triples((meta, None, None))): sub.remove(t)
    c, rg, txt = run(sub)
    fired = set()
    for r in rg.subjects(RDF.type, SH.ValidationResult):
        for pr in (SH.sourceShape, SH.sourceConstraint):
            fired.update(rg.objects(r, pr))
    if c:
        print(f"mutant {n}: ACCEPTED -> VACUOUS"); ok = False
    elif expect not in fired:
        print(f"mutant {n}: rejected but expected {expect} not among {sorted(map(str,fired))}"); ok = False
    else:
        print(f"mutant {n}: rejected by {str(expect).replace(AOQS,'aoqs:')}")
print("VERDICT:", "PASS" if ok else "FAIL")
sys.exit(0 if ok else 1)
PYEOF
