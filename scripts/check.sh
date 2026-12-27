#!/usr/bin/env bash
# Runs every check in the repo. Each half is skipped while it has nothing in it.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== Markdown links"
python3 -I scripts/check-links.py

if ls packages/*/package.json >/dev/null 2>&1 || [ -f web/package.json ]; then
  echo "== TypeScript"
  pnpm check
else
  echo "== TypeScript: no packages yet, skipped"
fi

if grep -qE '^members = \[\s*\]' Cargo.toml; then
  echo "== Rust: no crates yet, skipped"
else
  echo "== Rust"
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  echo "== holders-at-ledger: independent Python verifier"
  python3 -I scripts/holders-at-ledger/verify-snapshot.py fixtures/holders-at-ledger/examples/holders-snapshot.example.json
  echo "== token-invariants: wasm build, census staleness, planted bugs (SKIP_MUTANTS=1 to skip)"
  EXTRAS_ONLY=1 bash scripts/token-invariants/check.sh
fi

for ws in fork-test contracts/rwa-demo contracts/readiness-certificate contracts/rail; do
  if [ -f "$ws/Cargo.toml" ]; then
    echo "== Rust ($ws, separate workspace)"
    (cd "$ws" && cargo test --workspace)
  fi
done

echo "== Solidity (contracts/rail-evm)"
if command -v forge >/dev/null; then
  (cd contracts/rail-evm && forge test)
elif [ -n "${CI:-}" ]; then
  echo "forge is missing" >&2
  exit 1
else
  echo "forge is not installed, skipped (https://getfoundry.sh)"
fi

echo "== all checks passed"
