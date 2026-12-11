#!/usr/bin/env python3
"""Structural CycloneDX 1.7 CBOM checker for cgap. Stdlib only.

Standing: UNVERIFIED (written by a lane that could not run it).

BLOCKED (B57): the CycloneDX 1.7 JSON schema is not vendored in this repo or in spar, so a
document cannot be proven schema-valid 1.7 here. compliance/cbom-aoq4-v26.12.8.cdx.json was
therefore NOT re-versioned: it stays 1.6 and this checker exits 1 on it, by design. Close
condition: vendor bom-1.7.schema.json (plus its spdx/jsf/cryptography-defs siblings), validate
with a real JSON-Schema engine, then bump specVersion and $schema in the CBOM.

What this checks (a SUBSET, not the schema)
  - specVersion == "1.7" and $schema ends "/bom-1.7.schema.json"  (the B57 red witness)
  - bomFormat, serialNumber (urn:uuid), version (int >= 1)
  - every cryptographic-asset has cryptoProperties.assetType; algorithm assets carry
    algorithmProperties.primitive and cryptoFunctions; protocol assets carry protocolProperties.type
  - bom-ref uniqueness; dependency refs and cipherSuite algorithm refs resolve
  Enum vocabularies below are the CycloneDX 1.6 values; 1.7 is believed to extend, not remove, them
  (UNVERIFIED), so a 1.7-only value would be a false refusal, never a false pass.

Usage: validate_cbom_17.py [path]   exit 0 valid subset, 1 invalid, 2 unreadable
       validate_cbom_17.py --self-test   exit 0 only when ALL of these hold:
                                          1. the valid control passes;
                                          2. every planted fault is refused, and the duplicate
                                             bom-ref plant is refused by the duplicate check
                                             ALONE (no other error rides along);
                                          3. when the real CBOM exists at DEFAULT: it is refused
                                             as 1.6, and the same document with only
                                             specVersion/$schema bumped to 1.7 passes the
                                             structural subset (a skipped probe is loud).
"""

from __future__ import annotations

import copy
import json
import re
import sys
from pathlib import Path

DEFAULT = Path(__file__).resolve().parent.parent / "compliance" / "cbom-aoq4-v26.12.8.cdx.json"
ASSET_TYPES = {"algorithm", "certificate", "protocol", "related-crypto-material"}
PRIMITIVES = {"drbg", "mac", "block-cipher", "stream-cipher", "signature", "hash", "pke", "xof",
              "kdf", "key-agree", "kem", "ae", "combiner", "other", "unknown"}
FUNCTIONS = {"generate", "keygen", "encrypt", "decrypt", "digest", "tag", "keyderive", "sign",
             "verify", "encapsulate", "decapsulate", "other", "unknown"}
PROTOCOL_TYPES = {"tls", "ssh", "ipsec", "ike", "sstp", "wpa", "other"}
UUID_RE = re.compile(r"^urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")


def _check_inner(doc: object) -> list[str]:
    errs: list[str] = []
    if not isinstance(doc, dict):
        return ["document is not an object"]
    if doc.get("specVersion") != "1.7":
        errs.append(f"specVersion is {doc.get('specVersion')!r}, want '1.7'")
    schema = doc.get("$schema")
    if not isinstance(schema, str) or not schema.endswith("/bom-1.7.schema.json"):
        errs.append(f"$schema is {schema!r}, want a URL ending /bom-1.7.schema.json")
    if doc.get("bomFormat") != "CycloneDX":
        errs.append("bomFormat must be 'CycloneDX'")
    if not isinstance(doc.get("serialNumber"), str) or not UUID_RE.match(doc["serialNumber"]):
        errs.append("serialNumber must be urn:uuid:<uuid>")
    ver = doc.get("version")
    if isinstance(ver, bool) or not isinstance(ver, int) or ver < 1:
        errs.append("version must be an integer >= 1")
    comps = doc.get("components")
    if not isinstance(comps, list) or not comps:
        errs.append("components must be a non-empty list")
        comps = []
    refs: list[str] = []
    meta = doc.get("metadata")
    if isinstance(meta, dict) and isinstance(meta.get("component"), dict):
        r = meta["component"].get("bom-ref")
        if isinstance(r, str):
            refs.append(r)
    for i, c in enumerate(comps):
        who = f"components[{i}]"
        if not isinstance(c, dict):
            errs.append(f"{who} is not an object")
            continue
        ref = c.get("bom-ref")
        if isinstance(ref, str):
            refs.append(ref)
            who = f"{who}({ref})"
        if not isinstance(c.get("name"), str) or not c.get("name"):
            errs.append(f"{who}: name missing")
        if c.get("type") != "cryptographic-asset":
            continue
        cp = c.get("cryptoProperties")
        if not isinstance(cp, dict):
            errs.append(f"{who}: cryptographic-asset lacks cryptoProperties")
            continue
        at = cp.get("assetType")
        if at not in ASSET_TYPES:
            errs.append(f"{who}: assetType {at!r} invalid or missing")
        if at == "algorithm":
            ap = cp.get("algorithmProperties")
            if not isinstance(ap, dict):
                errs.append(f"{who}: algorithm lacks algorithmProperties")
            else:
                if ap.get("primitive") not in PRIMITIVES:
                    errs.append(f"{who}: primitive {ap.get('primitive')!r} invalid or missing")
                fns = ap.get("cryptoFunctions")
                if not isinstance(fns, list) or not fns or any(f not in FUNCTIONS for f in fns):
                    errs.append(f"{who}: cryptoFunctions missing or has an unknown value")
        if at == "protocol":
            pp = cp.get("protocolProperties")
            if not isinstance(pp, dict) or pp.get("type") not in PROTOCOL_TYPES:
                errs.append(f"{who}: protocolProperties.type invalid or missing")
    if len(refs) != len(set(refs)):
        errs.append("duplicate bom-ref")
    known = set(refs)
    for c in comps:
        pp = (c.get("cryptoProperties") or {}).get("protocolProperties") if isinstance(c, dict) else None
        for suite in (pp or {}).get("cipherSuites", []) if isinstance(pp, dict) else []:
            for a in suite.get("algorithms", []):
                if a not in known:
                    errs.append(f"cipherSuite algorithm ref {a!r} does not resolve")
    for d in doc.get("dependencies", []) or []:
        for r in [d.get("ref")] + list(d.get("dependsOn", []) or []) + list(d.get("provides", []) or []):
            if r not in known:
                errs.append(f"dependency ref {r!r} does not resolve")
    return errs


def check(doc: object) -> list[str]:
    """Typed refusal on malformed structure: a traceback would exit 1, the same code as 'invalid'."""
    try:
        return _check_inner(doc)
    except (AttributeError, TypeError, KeyError, IndexError, ValueError) as exc:
        return [f"CBOM17-REFUSED: malformed structure ({type(exc).__name__}: {exc})"]


def _control() -> dict:
    return {
        "$schema": "http://cyclonedx.org/schema/bom-1.7.schema.json",
        "bomFormat": "CycloneDX",
        "specVersion": "1.7",
        "serialNumber": "urn:uuid:4a0c8e1d-2b6f-4d57-9c31-a04012080001",
        "version": 1,
        "metadata": {"component": {"type": "library", "bom-ref": "lib", "name": "x"}},
        "components": [
            {"type": "cryptographic-asset", "bom-ref": "a", "name": "SHA-512",
             "cryptoProperties": {"assetType": "algorithm", "algorithmProperties": {
                 "primitive": "hash", "cryptoFunctions": ["digest"]}}},
            {"type": "cryptographic-asset", "bom-ref": "p", "name": "P",
             "cryptoProperties": {"assetType": "protocol", "protocolProperties": {
                 "type": "other", "cipherSuites": [{"name": "s", "algorithms": ["a"]}]}}},
        ],
        "dependencies": [{"ref": "lib", "dependsOn": ["p"]}, {"ref": "p", "dependsOn": ["a"]}],
    }


def _mut(fn):
    d = _control()
    fn(d)
    return d


def _plant_duplicate_ref(d: dict) -> None:
    """Append a well-formed algorithm asset reusing bom-ref "a": every dependency and cipherSuite
    ref still resolves, so only the duplicate-bom-ref check can refuse this document."""
    d["components"].append({
        "type": "cryptographic-asset", "bom-ref": "a", "name": "dup",
        "cryptoProperties": {"assetType": "algorithm", "algorithmProperties": {
            "primitive": "hash", "cryptoFunctions": ["digest"]}}})


def self_test() -> int:
    fails = 0
    errs = check(_control())
    if errs:
        print(f"SELF-TEST FAIL: valid control refused: {errs}")
        fails += 1
    dup_errs = check(_mut(_plant_duplicate_ref))
    if dup_errs != ["duplicate bom-ref"]:
        print(f"SELF-TEST FAIL: duplicate plant not isolated to the duplicate check: {dup_errs}")
        fails += 1
    faults = {
        "specVersion 1.6": lambda d: d.update(specVersion="1.6"),
        "$schema 1.6": lambda d: d.update({"$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json"}),
        "no assetType": lambda d: d["components"][0]["cryptoProperties"].pop("assetType"),
        "no cryptoProperties": lambda d: d["components"][0].pop("cryptoProperties"),
        "no algorithmProperties": lambda d: d["components"][0]["cryptoProperties"].pop("algorithmProperties"),
        "bad primitive": lambda d: d["components"][0]["cryptoProperties"]["algorithmProperties"].update(primitive="nope"),
        "no cryptoFunctions": lambda d: d["components"][0]["cryptoProperties"]["algorithmProperties"].pop("cryptoFunctions"),
        "bad protocol type": lambda d: d["components"][1]["cryptoProperties"]["protocolProperties"].update(type="nope"),
        "dangling cipher ref": lambda d: d["components"][1]["cryptoProperties"]["protocolProperties"]["cipherSuites"][0]["algorithms"].append("ghost"),
        "dangling dependency": lambda d: d["dependencies"].append({"ref": "ghost"}),
        "duplicate bom-ref": _plant_duplicate_ref,
        "bad serialNumber": lambda d: d.update(serialNumber="not-a-uuid"),
        "non-dict dependency": lambda d: d.update(dependencies=[7]),
        "non-dict component": lambda d: d["components"].append(5),
        "non-dict cipherSuite": lambda d: d["components"][1]["cryptoProperties"]["protocolProperties"].update(cipherSuites=[3]),
    }
    for name, fn in faults.items():
        if not check(_mut(fn)):
            print(f"SELF-TEST FAIL: planted fault accepted: {name}")
            fails += 1
    if DEFAULT.is_file():
        real = json.loads(DEFAULT.read_text(encoding="utf-8"))
        if not check(real):
            print("SELF-TEST FAIL: the 1.6 CBOM passes the 1.7 checker")
            fails += 1
        up = copy.deepcopy(real)
        up["specVersion"] = "1.7"
        up["$schema"] = "http://cyclonedx.org/schema/bom-1.7.schema.json"
        rest = check(up)
        print(f"info: real CBOM with only version fields bumped, structural errors: {rest}")
        if rest:
            fails += 1
    else:
        print(f"[SKIP] real CBOM not found at {DEFAULT}; version-bump probe not run")
    print("SELF-TEST " + ("FAIL" if fails else f"PASS ({len(faults)} planted faults refused)"))
    return 1 if fails else 0


def main(argv: list[str]) -> int:
    if argv[1:] == ["--self-test"]:
        return self_test()
    path = Path(argv[1]) if len(argv) > 1 else DEFAULT
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        print(f"CBOM-UNREADABLE: {path}: {exc}", file=sys.stderr)
        return 2
    errs = check(doc)
    for e in errs:
        print(f"CBOM17-REFUSED: {e}", file=sys.stderr)
    if not errs:
        print(f"ok (structural subset only; full 1.7 schema validation BLOCKED): {path}")
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
