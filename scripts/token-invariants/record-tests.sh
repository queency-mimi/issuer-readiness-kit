#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Run the workspace tests and record the per-test results in
# fixtures/token-invariants/runs/tests.json (read by scripts/token-invariants/demo-data.sh for the web app).
# Nothing here touches the network. PROPTEST_CASES overrides the property-test
# case count of the OZ subject tests (default 24 per property).
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-fixtures/token-invariants/runs/tests.json}"
LOG="$(mktemp)"
pkgs=()
for c in crates/token-invariants-*/; do pkgs+=(-p "sik-$(basename "$c")"); done
start=$(date +%s)
CARGO_INCREMENTAL=0 nice -n 10 cargo test -j "${CARGO_BUILD_JOBS:-2}" "${pkgs[@]}" 2>&1 | tee "$LOG" >/dev/null || true
end=$(date +%s)
python3 -I - "$LOG" "$OUT" "$((end - start))" "${PROPTEST_CASES:-24}" <<'PY'
import json, re, sys, datetime, subprocess
log, out, secs, cases = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
suites, cur = [], None
for line in open(log, encoding="utf-8", errors="replace"):
    m = re.match(r"\s*Running (?:unittests )?(\S+) \(target/debug/deps/([A-Za-z0-9_]+)-[0-9a-f]+\)", line)
    if m:
        cur = {"source": m.group(1), "binary": m.group(2), "tests": []}
        suites.append(cur)
        continue
    m = re.match(r"test (\S+) \.\.\. (ok|FAILED|ignored)", line)
    if m and cur is not None:
        cur["tests"].append({"name": m.group(1), "result": {"ok": "pass", "FAILED": "fail", "ignored": "skipped"}[m.group(2)]})
suites = [s for s in suites if s["tests"]]
for s in suites:
    s["tests"].sort(key=lambda t: t["name"])
    s["passed"] = sum(t["result"] == "pass" for t in s["tests"])
    s["failed"] = sum(t["result"] == "fail" for t in s["tests"])
rustc = subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout.strip()
doc = {"format": "sik.test-run", "formatVersion": "0.1.0",
       "recordedAt": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
       "command": "bash scripts/token-invariants/record-tests.sh", "rustc": rustc, "wallSeconds": secs,
       "proptestCasesPerProperty": cases,
       "passed": sum(s["passed"] for s in suites), "failed": sum(s["failed"] for s in suites),
       "suites": suites}
json.dump(doc, open(out, "w"), indent=2)
open(out, "a").write("\n")
print(f"tests: {doc['passed']} passed, {doc['failed']} failed -> {out}")
sys.exit(1 if doc["failed"] else 0)
PY
