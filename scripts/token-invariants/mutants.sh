#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Planted-bug matrix (INV-006 for the minimal subject; INV-016..021 for the OZ
# subjects). Builds the subject once per `bug-*` feature and runs its
# tests/mutants.rs, whose single test asserts the NAMED invariant below fires.
# A mutant that is not caught (or caught under another invariant) fails the run.
# Each feature rebuilds only the subject crate; expect ~1 min per feature once
# soroban-env-host is cached.
#
# MUTANTS_JSON=<file> also writes the results (with the harness's violation
# message per mutant) for the demo data (scripts/token-invariants/demo-data.sh).
set -euo pipefail
cd "$(dirname "$0")/../.."
JOBS="${CARGO_BUILD_JOBS:-2}"

# package       feature                              invariant(s) that must fire
MATRIX=(
  "min  bug-transfer-burns-one              IV-S41-01"
  "min  bug-approve-adds                    IV-EVT-02|IV-S41-07"
  "min  bug-transfer-from-keeps-allowance   IV-S41-09"
  "min  bug-burn-from-keeps-allowance       IV-S41-14"
  "min  bug-burn-keeps-supply               IV-S41-20"
  "min  bug-mint-no-event                   IV-EVT-03"
  "min  bug-transfer-event-wrong-amount     IV-EVT-01"
  "min  bug-allows-overdraft                IV-S41-04"
  "min  bug-negative-amount-accepted        IV-S41-05"
  "min  bug-transfer-no-auth                IV-S41-17"
  "min  bug-transfer-from-auths-owner       IV-S41-17"
  "min  bug-approve-reserves                IV-S41-08"
  "min  bug-metadata-mutates                IV-S41-19"
  "min  bug-balance-emits                   IV-S41-22"
  "min  bug-clawback-emits-burn             IV-EVT-05"
  "min  bug-allowance-ignores-expiry        IV-S41-11"
  "min  bug-muxed-drops-id                  IV-S41-21"
  "min  bug-self-transfer-stale-read        IV-S41-02"
  "min  bug-zero-spend-clears-allowance     IV-S41-06"
  "min  bug-approve-past-expiry             IV-S41-12"
  "min  bug-mint-inexact                    IV-S41-15"
  "min  bug-burn-inexact                    IV-S41-13"
  "min  bug-clawback-inexact                IV-S41-16"
  "min  bug-transfer-from-overdraft         IV-S41-10"
  "min  bug-transfer-from-no-event          IV-EVT-09"
  "min  bug-burn-event-wrong-amount         IV-EVT-04"
  "min  bug-balance-negative-unknown        IV-S41-03"
  "oz   bug-oz-allow-skips-to               IV-OZA-01"
  "oz   bug-oz-allow-approve-ungated        IV-OZA-02"
  "oz   bug-oz-allow-list-mints             IV-OZA-03"
  "oz   bug-oz-allow-repeat-event           IV-OZA-04"
  "oz   bug-oz-allow-default-allowed        IV-OZA-05"
  "oz   bug-oz-allow-no-operator            IV-OZA-06"
  "oz   bug-oz-allow-mint-gated             IV-OZA-07"
  "oz   bug-oz-allow-wrong-code             IV-OZA-08"
  "oz   bug-oz-block-ignores-to             IV-OZB-01"
  "oz   bug-oz-block-burn-ungated           IV-OZB-02"
  "oz   bug-oz-block-list-burns             IV-OZB-03"
  "oz   bug-oz-block-unblock-silent         IV-OZB-04"
  "oz   bug-oz-block-default-blocked        IV-OZB-05"
  "oz   bug-oz-block-no-operator            IV-OZB-06"
  "oz   bug-oz-block-wrong-code             IV-OZB-07"
  "oz   bug-oz-rwa-supply-off               IV-T57-01"
  "oz   bug-oz-rwa-mint-unverified          IV-T57-02"
  "oz   bug-oz-rwa-burn-silent              IV-T57-03"
  "oz   bug-oz-rwa-forced-mints             IV-T57-04"
  "oz   bug-oz-rwa-forced-keeps-frozen      IV-T57-05"
  "oz   bug-oz-rwa-frozen-can-receive       IV-T57-06"
  "oz   bug-oz-rwa-freeze-unbounded         IV-T57-07"
  "oz   bug-oz-rwa-recover-silent           IV-T57-08"
  "oz   bug-oz-rwa-pause-ignored            IV-T57-09"
  "oz   bug-oz-rwa-ignores-compliance       IV-T57-10"
  "oz   bug-oz-rwa-skips-identity           IV-T57-11"
  "oz   bug-oz-rwa-no-operator              IV-T57-12"
  "oz   bug-oz-rwa-setter-silent            IV-T57-13"
  "oz   bug-oz-rwa-transfer-from-keeps-allowance IV-S41-09"
)

ONLY="${1:-}"   # optional: run only rows whose package is `min` or `oz`
results=()
fail=0
n=0
for row in "${MATRIX[@]}"; do
  read -r pkg feature inv <<<"$row"
  [ -n "$ONLY" ] && [ "$ONLY" != "$pkg" ] && continue
  n=$((n + 1))
  crate=sik-token-invariants-subject-min
  [ "$pkg" = oz ] && crate=sik-token-invariants-subject-oz
  out=$(CARGO_INCREMENTAL=0 nice -n 10 cargo test -q -j "$JOBS" -p "$crate" --features "$feature" --test mutants -- --nocapture 2>&1) || true
  msg=$(grep -m1 '^caught: ' <<<"$out" | sed 's/^caught: //' || true)
  if grep -q "test result: ok. 1 passed" <<<"$out"; then
    printf 'caught  %-4s %-36s %s\n' "$pkg" "$feature" "$inv"
    results+=("caught	$pkg	$feature	$inv	$msg")
  else
    printf 'MISSED  %-4s %-36s %s\n' "$pkg" "$feature" "$inv"
    grep -E "panicked|expected|error" <<<"$out" | head -5
    results+=("missed	$pkg	$feature	$inv	")
    fail=1
  fi
done

if [ -n "${MUTANTS_JSON:-}" ]; then
  printf '%s\n' "${results[@]}" | python3 -I -c '
import json, sys, datetime, subprocess
rows = []
for line in sys.stdin.read().splitlines():
    status, pkg, feature, inv, msg = (line.split("\t") + [""] * 5)[:5]
    rows.append({"result": status, "subject": {"min": "subject-min", "oz": "subject-oz"}[pkg],
                 "feature": feature, "expected": inv.split("|"), "violation": msg})
rustc = subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout.strip()
doc = {"format": "sik.mutant-run", "formatVersion": "0.1.0",
       "recordedAt": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
       "command": "bash scripts/token-invariants/mutants.sh", "rustc": rustc,
       "caught": sum(r["result"] == "caught" for r in rows), "total": len(rows), "mutants": rows}
json.dump(doc, open(sys.argv[1], "w"), indent=2)
open(sys.argv[1], "a").write("\n")
' "$MUTANTS_JSON"
fi
[ "$fail" = 0 ] && echo "mutants: all $n caught" || { echo "mutants: some mutants were not caught"; exit 1; }
