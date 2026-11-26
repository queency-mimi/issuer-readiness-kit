#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# holders-at-ledger only: format, lint, test, independent Python verifier. Exit non-zero on the
# first failure. Offline: needs only the pinned toolchain and the crates already in the cargo cache
# (first run downloads crates). The whole repo: bash scripts/check.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
pkgs=()
for c in crates/holders-at-ledger-*/; do pkgs+=(-p "sik-$(basename "$c")"); done
cargo fmt "${pkgs[@]}" -- --check
cargo clippy -j 4 "${pkgs[@]}" --all-targets -- -D warnings
cargo test -j 4 "${pkgs[@]}"
python3 -I scripts/holders-at-ledger/verify-snapshot.py fixtures/holders-at-ledger/examples/holders-snapshot.example.json
echo "check: ok"
