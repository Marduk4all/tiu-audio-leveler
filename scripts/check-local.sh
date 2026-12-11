#!/usr/bin/env bash
# Dieselben Prüfungen wie die CI, lokal ausführbar (z. B. auf einem Apple-Silicon-Mac,
# den die CI nicht abdeckt). Mit --locked, damit Cargo.lock wie in der CI gilt.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== rustfmt";  cargo fmt --all --check
echo "== clippy";   cargo clippy --workspace --all-targets --locked -- -D warnings
echo "== tests";    cargo test --workspace --locked
if command -v cargo-deny >/dev/null; then
    echo "== deny";  cargo deny check
else
    echo "== deny übersprungen (cargo install cargo-deny)"
fi
echo "Alles in Ordnung ($(uname -m))."
