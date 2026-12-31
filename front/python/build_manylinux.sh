#!/usr/bin/env bash
# Builds a manylinux_2_28 wheel: the library is compiled in the pypa container (glibc 2.28) with the host's Rust toolchain
# mounted read-only, the wheel is built with uv, then installed and smoke-tested in a fresh venv inside the container.
# Requires docker, rustc and uv. Output: python/dist-manylinux/voo-*.whl
set -euo pipefail
IMG=quay.io/pypa/manylinux_2_28_x86_64
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=${1:-$ROOT/front/python/dist-manylinux}
TC=$(rustc --print sysroot)
W=$(mktemp -d "$HOME/.cache/voo-mlx-XXXX")
trap 'rm -rf "$W"' EXIT
mkdir -p "$W/src" "$OUT"
# Rootless docker maps the container root to the host user, so --user must only be set for a rootful daemon.
UF=()
docker info --format '{{.SecurityOptions}}' | grep -q rootless || UF=(--user "$(id -u):$(id -g)")
rm -f "$OUT"/voo-*.whl
(cd "$ROOT" && git ls-files -z front | tar --null -T - -c) | tar -x -C "$W/src"
docker run --rm "${UF[@]}" -e HOME=/tmp -e CARGO_HOME=/tmp/cargo -e CARGO_TARGET_DIR=/w/tgt \
  -v "$TC:/rust:ro" -v "$W:/w" -w /w/src/front "$IMG" bash -c 'PATH=/rust/bin:$PATH cargo build --release -q'
LIB="$W/tgt/release/libvoo_front.so"
MAXG=$(docker run --rm -v "$W:/w:ro" "$IMG" bash -c "objdump -T /w/tgt/release/libvoo_front.so | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1")
echo "highest glibc symbol version needed: $MAXG"
[ "$(printf '%s\nGLIBC_2.28\n' "$MAXG" | sort -V | tail -1)" = "GLIBC_2.28" ] || { echo "library needs newer than glibc 2.28"; exit 1; }
cp "$LIB" "$W/src/front/python/voo/libvoo_front.so"
(cd "$W/src/front/python" && VOO_PLAT=manylinux_2_28_x86_64 uv build --wheel -o "$OUT")
ls "$OUT"/voo-*.whl
SMOKE=$(cd "$(dirname "$0")" && pwd)/manylinux_smoke.py
docker run --rm -v "$OUT:/out:ro" -v "$SMOKE:/smoke.py:ro" "$IMG" bash -c '
set -e
PYB=$(ls -d /opt/python/cp312-cp312 /opt/python/cp311-cp311 2>/dev/null | head -1)
auditwheel show /out/voo-*.whl 2>&1 | head -4
$PYB/bin/python -m venv /tmp/v
/tmp/v/bin/pip install -q pyarrow /out/voo-*.whl
/tmp/v/bin/python /smoke.py
echo "glibc in the container: $(ldd --version | head -1)"
'
