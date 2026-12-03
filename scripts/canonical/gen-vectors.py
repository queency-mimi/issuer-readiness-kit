#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Writes fixtures/canonical/vectors.json. Expected texts come from an implementation independent
# of both the Rust crate and the TypeScript package: this function, written from RFC 8785.
import json, hashlib

def jcs(v):
    if v is True: return "true"
    if v is False: return "false"
    if type(v) is int: return str(v)
    if isinstance(v, str):
        short = {8: "\\b", 9: "\\t", 10: "\\n", 12: "\\f", 13: "\\r", 34: '\\"', 92: "\\\\"}
        return '"' + "".join(short.get(ord(c)) or ("\\u%04x" % ord(c) if ord(c) < 32 else c) for c in v) + '"'
    if isinstance(v, list): return "[" + ",".join(map(jcs, v)) + "]"
    keys = sorted(v, key=lambda k: k.encode("utf-16-be"))
    return "{" + ",".join(jcs(k) + ":" + jcs(v[k]) for k in keys) + "}"

valid = [
    ("empty object", {}), ("empty array", []), ("true", True), ("false", False), ("zero", 0), ("negative", -1),
    ("largest safe integer", 2**53 - 1), ("smallest safe integer", -(2**53 - 1)), ("empty string", ""),
    ("keys sorted", {"b": 1, "a": 2}), ("nested", {"a": {"d": 1, "c": 2}, "b": [3, {"f": 1, "e": 2}]}),
    ("array order kept", [3, 1, 2]), ("upper case before lower", {"a": 2, "B": 1}), ("prefix first", {"aa": 1, "a": 2, "b": 3}),
    ("rfc8785 3.2.3 key order", {"€": "Euro Sign", "\r": "Carriage Return", "דּ": "Hebrew", "1": "One",
                                  "\U0001f600": "Emoji", "\u0080": "Control", "ö": "Latin"}),
    ("surrogate pair sorts before U+E000", {"": 1, "\U00010000": 2}),
    ("c0 controls", "\x00\x01\x1f\x0b\x1e"), ("short escapes", "\b\f\n\r\t"), ("quote and backslash", '"\\'),
    ("solidus, del and line separators literal", "/\x7f  "), ("non-ascii literal", "é\U0001d11e"),
    ("i128 amount as string", {"amount": "170141183460469231731687303715884105727"}),
    ("empty key", {"": 1}), ("control in key", {"\x00k": 1}), ("deep empties", [[[[]]], [{}, {}]]),
]
invalid = [("null", "null"), ("null member", '{"a":null}'), ("null element", "[1,null]"), ("non-integer", "1.5"),
           ("nested non-integer", '{"a":[0.1]}'), ("above 2^53-1", "9007199254740992"), ("below -(2^53-1)", "-9007199254740992")]

out = {"about": "Shared vectors for packages/canonical (TypeScript) and crates/canonical (Rust). RFC 8785 subset: no null, integers within +-(2^53-1) only. 'input' and 'json' are JSON texts. Regenerate: python3 -I scripts/canonical/gen-vectors.py",
       "valid": [], "invalid": [{"name": n, "json": t} for n, t in invalid]}
for name, v in valid:
    c = jcs(v)
    out["valid"].append({"name": name, "input": json.dumps(v, ensure_ascii=True), "canonical": c,
                         "sha256": "sha256:" + hashlib.sha256(c.encode("utf-8")).hexdigest()})
import pathlib
p = pathlib.Path(__file__).resolve().parents[2] / "fixtures/canonical/vectors.json"
p.write_text(json.dumps(out, indent=2, ensure_ascii=True) + "\n")
print(len(out["valid"]), "valid,", len(invalid), "invalid ->", p.name)
