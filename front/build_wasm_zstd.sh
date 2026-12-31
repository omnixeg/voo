#!/usr/bin/env bash
# Builds a wasm32-wasip1 `voo` with Parquet and zstd support. zstd-sys needs a C compiler that targets wasm, so the `ziglang`
# pip package (a bundled zig cc) is installed into a venv and used as the C compiler. Requires cargo, uv and the
# wasm32-wasip1 rust target. Output: $1 (default target/zstd-wasm)/wasm32-wasip1/release/voo.wasm
set -euo pipefail
cd "$(dirname "$0")"
OUT=${1:-$PWD/target/zstd-wasm}
V=${VOO_ZIG_VENV:-$HOME/.cache/voo-zig-venv}
[ -x "$V/bin/python" ] || uv venv -q "$V"
"$V/bin/python" -c 'import ziglang' 2>/dev/null || uv pip install -q --python "$V/bin/python" ziglang
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
cat > "$W/zcc" <<EOT
#!/usr/bin/env bash
args=()
for a in "\$@"; do case "\$a" in --target=*) ;; *) args+=("\$a");; esac; done
exec "$V/bin/python" -m ziglang cc -target wasm32-wasi "\${args[@]}"
EOT
cat > "$W/zar" <<EOT
#!/usr/bin/env bash
exec "$V/bin/python" -m ziglang ar "\$@"
EOT
chmod +x "$W/zcc" "$W/zar"
CC_wasm32_wasip1="$W/zcc" AR_wasm32_wasip1="$W/zar" CFLAGS_wasm32_wasip1="-O2" CARGO_TARGET_DIR="$OUT" \
  cargo build --release --features parquet-zstd --target wasm32-wasip1 --bin voo -q
ls -l "$OUT/wasm32-wasip1/release/voo.wasm"
