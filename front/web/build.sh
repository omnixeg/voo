#!/usr/bin/env bash
# Usage: ./build.sh [component.wasm]   (default: ../wasm-component/target/wasm32-wasip2/release/voo_engine_component.wasm;
# build it first with `cargo build --release --target wasm32-wasip2` inside ../wasm-component)
set -eu
cd "$(dirname "$0")"
C=${1:-../wasm-component/target/wasm32-wasip2/release/voo_engine_component.wasm}
[ -f "$C" ] || { echo "component not found: $C" >&2; exit 1; }
npm install --no-audit --no-fund >/dev/null
rm -rf dist
npx --no-install jco transpile "$C" -o dist --name voo >/dev/null
echo "built dist/: $(du -sb dist | cut -f1) bytes"
