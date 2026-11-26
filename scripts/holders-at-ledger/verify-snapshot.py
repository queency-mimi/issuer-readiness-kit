#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Independent verifier for a HoldersSnapshot: JSON Schema 2020-12 validation plus
recomputation of holdersHash and snapshotHash per SPEC section 4, using only the
Python standard library (and `jsonschema` if installed). Deliberately shares no
code with the Rust implementation, so agreement between the two is evidence.

usage: verify-snapshot.py <snapshot.json> [schema.json]
"""
import hashlib, json, sys, os

UNHASHED = ("provenance", "holdersHash", "snapshotHash")


def canon(v):
    # JCS subset (SPEC 4.1): sorted keys, no whitespace, ints only, no null.
    def walk(x):
        if x is None or isinstance(x, float):
            raise ValueError("null/float not allowed in canonical form")
        if isinstance(x, dict):
            for k, val in x.items():
                walk(val)
        elif isinstance(x, list):
            for val in x:
                walk(val)
    walk(v)
    return json.dumps(v, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def sha(b):
    return "sha256:" + hashlib.sha256(b).hexdigest()


def main():
    path = sys.argv[1]
    here = os.path.dirname(os.path.abspath(__file__))
    schema_path = sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, "..", "..", "schemas", "holders-at-ledger", "holders-snapshot.schema.json")
    doc = json.load(open(path))
    try:
        import jsonschema
        jsonschema.Draft202012Validator(json.load(open(schema_path))).validate(doc)
        print("schema: ok")
    except ImportError:
        print("schema: SKIPPED (python jsonschema not installed)")
    holders = sha(canon(doc["holders"]))
    body = {k: v for k, v in doc.items() if k not in UNHASHED}
    snapshot = sha(canon(body))
    ok = True
    for name, want in (("holdersHash", holders), ("snapshotHash", snapshot)):
        got = doc.get(name)
        status = "ok" if got == want else "MISMATCH"
        ok &= got == want
        print(f"{name}: {status} {want if got != want else ''}")
    total = sum(int(h["balance"]) for h in doc["holders"])
    rec = int(doc["reconciliation"]["holdersSum"])
    print("holdersSum:", "ok" if total == rec else f"MISMATCH {total} != {rec}")
    addrs = [h["address"] for h in doc["holders"]]
    print("sorted+unique:", "ok" if addrs == sorted(set(addrs)) else "VIOLATION")
    sys.exit(0 if ok and total == rec and addrs == sorted(set(addrs)) else 1)


main()
