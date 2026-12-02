#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Build the minimal subject for wasm32v1-none and print its interface with the pinned Stellar CLI.
# Local only: no deployment, no network after the crates are cached.
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build -p sik-token-invariants-subject-min --target wasm32v1-none --profile release-wasm
W=target/wasm32v1-none/release-wasm/sik_token_invariants_subject_min.wasm
ls -l "$W"
stellar contract info interface --wasm "$W" --output rust | grep -E "^\s+fn " | sed 's/(.*//' | sort
