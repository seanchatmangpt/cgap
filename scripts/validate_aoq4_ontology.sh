#!/usr/bin/env bash
# scripts/validate_aoq4_ontology.sh — AOQ4 SHACL gate (lane L02; S3.4/S5.4 extended by lane L-CGAP-ONT).
# Positive fixture must conform against aoq_v4.ttl + shapes; every mutant must FAIL on its named shape.
# Mutant floor: 38 = 36 in aoq_v4.negative.ttl (L02) + 2 inline S3.4 mutants (s34a/s34b, this script).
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
<urn:aoq4:pos/f3> a aoq:WireFrame ; aoq:hasHot <urn:aoq4:pos/h2> ; aoq:prefixByteLen 64 ;
  aoq:securityLabelOrdinal 4660 ; aoq:geometryWord aoq:GeomGenesisHandshake .
""" % ("ab"*64, "cd"*32, "cd"*32)

# Law pinned (mutant block s34a): draft S3.4 label-ordinal 64-bit value space — an ordinal at
# 2^64 (beyond the xsd:unsignedLong value space) MUST be rejected by aoq:LabelOrdinalShape
# (sh:maxInclusive 2^64-1), the 64-bit analogue of corpus mutant 04's 2^32 sequence rejection.
# Law pinned (mutant block s34b): draft S3.4 geometry-word enum closure — a geometry word outside
# {genesis-handshake, state-delta, refusal-receipt, rekey-checkpoint} MUST be rejected by
# aoq:GeometryWordShape (sh:in over the four named individuals).
EXTRA = """
@prefix aoq: <https://fmam.dev/ns/aoq/v4#> .

<urn:aoq4:mut/s34a/meta> a aoq:Mutant ; aoq:expectShape aoq:LabelOrdinalShape ; aoq:mutates "label ordinal 2^64 out of range" .
<urn:aoq4:mut/s34a/frame> a aoq:WireFrame ; aoq:hasHot <urn:aoq4:mut/s34a/hot> ; aoq:prefixByteLen 64 ; aoq:securityLabelOrdinal 18446744073709551616 .
<urn:aoq4:mut/s34a/hot> a aoq:HotHeader ; aoq:magic "AOQ4" ; aoq:wireVersion 4 ; aoq:frameFlags 0 ; aoq:profileId 49824 ; aoq:payloadByteLen 128 ; aoq:sequenceNo 7 ; aoq:headerGmacTag "00112233445566778899aabbccddeeff" .

<urn:aoq4:mut/s34b/meta> a aoq:Mutant ; aoq:expectShape aoq:GeometryWordShape ; aoq:mutates "unknown geometry word" .
<urn:aoq4:mut/s34b/frame> a aoq:WireFrame ; aoq:hasHot <urn:aoq4:mut/s34b/hot> ; aoq:prefixByteLen 64 ; aoq:geometryWord <urn:aoq4:mut/s34b/unknown-word> .
<urn:aoq4:mut/s34b/hot> a aoq:HotHeader ; aoq:magic "AOQ4" ; aoq:wireVersion 4 ; aoq:frameFlags 0 ; aoq:profileId 49824 ; aoq:payloadByteLen 128 ; aoq:sequenceNo 7 ; aoq:headerGmacTag "00112233445566778899aabbccddeeff" .
"""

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
# Lane L-CGAP-ONT S3.4/S5.4 mutants ride inline here (aoq_v4.negative.ttl is lane L02-owned);
# ids are lane-tagged s34a/s34b so a concurrent L02 corpus extension cannot collide.
neg += load(data=EXTRA)
ids = sorted({str(s).split("/")[1] for s in neg.subjects() if str(s).startswith("urn:aoq4:mut/")})
if len(ids) < 38:
    print(f"FAIL: only {len(ids)} mutants (<38: 36 corpus + 2 registered S3.4 inline)"); ok = False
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
