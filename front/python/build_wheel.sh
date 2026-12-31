#!/usr/bin/env bash
# Builds python/dist/voo-*.whl with the release libvoo_front.so bundled. Requires cargo and uv.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -q
cp target/release/libvoo_front.so python/voo/libvoo_front.so
trap 'rm -f python/voo/libvoo_front.so' EXIT
(cd python && rm -rf build dist && uv build --wheel -o dist)
ls python/dist/*.whl
