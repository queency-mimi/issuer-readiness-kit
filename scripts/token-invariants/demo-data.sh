#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Produce the web app's data (web/src/data/*.json) from this project's real
# artefacts. No network, no hand-typed numbers:
#   packs     <- `token-invariants export --pack <id>` (the catalogue in code)
#   tests     <- fixtures/token-invariants/runs/tests.json   (scripts/token-invariants/record-tests.sh, recorded run)
#   mutants   <- fixtures/token-invariants/runs/mutants.json (MUTANTS_JSON=... scripts/token-invariants/mutants.sh, recorded run)
#   census    <- fixtures/token-invariants/report/census.json (scripts/token-invariants/census.sh, recorded mainnet capture)
#   versions  <- Cargo.lock
# The web build (pnpm build) reads only the committed output of this script.
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT=web/src/data
mkdir -p "$OUT/packs"
if [ ! -x target/debug/token-invariants ]; then
  CARGO_INCREMENTAL=0 nice -n 10 cargo build -q -j "${CARGO_BUILD_JOBS:-2}" -p sik-token-invariants-cli
fi
for p in sep41-core sep57-trex oz-allowlist oz-blocklist; do
  ./target/debug/token-invariants export --pack "$p" > "$OUT/packs/$p.json"
  ./target/debug/token-invariants validate "$OUT/packs/$p.json" >/dev/null
done
python3 -I - "$OUT" <<'PY'
import json, sys, re, datetime, hashlib
out = sys.argv[1]

def sha(path):
    return "sha256:" + hashlib.sha256(open(path, "rb").read()).hexdigest()

# Recorded runs: copied as they are, with their file hash.
for name in ("tests", "mutants"):
    src = f"fixtures/token-invariants/runs/{name}.json"
    doc = json.load(open(src))
    doc["sourceFile"] = src
    doc["sourceSha256"] = sha(src)
    json.dump(doc, open(f"{out}/{name}.json", "w"), indent=1)

# Census: the per-token fields the app shows, verbatim from census/census.json.
c = json.load(open("fixtures/token-invariants/report/census.json"))
keep = ["code", "contract", "executable", "holdersReported", "replayVerdict", "eventShapeVerdict", "origin", "notes", "sdkVersion"]
tokens = []
for t in c["tokens"]:
    row = {k: t.get(k) for k in keep}
    r = t.get("reconciliation") or {}
    row["reconciliation"] = {k: r.get(k) for k in ("txsInSample", "txsWithSep41Events", "txsCompared", "matches", "mismatchCount", "holderChecks", "silentStorageChanges")}
    i = t.get("interface")
    row["interface"] = None if i is None else {k: i.get(k) for k in ("transferToType", "sep41Missing", "sep41TypeDeviations", "sep57Claimed", "hasMint", "hasClawback", "hasTotalSupply")}
    row["metadataIssues"] = (t.get("metadata") or {}).get("issues", [])
    row["tip"] = t.get("tip")
    tokens.append(row)
census = {"format": c["format"], "formatVersion": c["formatVersion"], "capture": c["capture"], "population": c["population"],
          "summary": {k: v for k, v in c["summary"].items() if not isinstance(v, list)} | {k: len(v) for k, v in c["summary"].items() if isinstance(v, list)},
          "limits": c["limits"], "tokens": tokens, "sourceFile": "fixtures/token-invariants/report/census.json", "sourceSha256": sha("fixtures/token-invariants/report/census.json"),
          "provenanceFile": "fixtures/token-invariants/census/census.provenance.json", "provenance": json.load(open("fixtures/token-invariants/census/census.provenance.json"))}
json.dump(census, open(f"{out}/census.json", "w"), indent=1)

# Versions from Cargo.lock.
lock = open("Cargo.lock").read()
def ver(name):
    vs = re.findall(r'name = "' + re.escape(name) + r'"\nversion = "([^"]+)"', lock)
    return sorted(set(vs))
versions = {n: ver(n) for n in ("soroban-sdk", "stellar-tokens", "stellar-contract-utils", "stellar-xdr", "proptest")}
meta = {"generatedAt": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "versions": versions,
        "command": "bash scripts/token-invariants/demo-data.sh"}
json.dump(meta, open(f"{out}/meta.json", "w"), indent=1)
print("demo-data: wrote", out)
PY
