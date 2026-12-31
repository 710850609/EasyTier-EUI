#!/usr/bin/env bash
# Build the Rust `eui` binary for a GNU/Linux target inside a pinned glibc 2.28
# environment (Debian 10.13 container). Refuses to run on newer glibc so
# Ubuntu 22.04 (glibc 2.35) binaries cannot be mislabeled as 2.28 baseline.
#
# Usage: build-linux-glibc228.sh <rust-target> [features]
#   e.g. bash tools/ci/build-linux-glibc228.sh x86_64-unknown-linux-gnu serve,embed-frontend
#
# Environment variables consumed by the build (set by CI/package scripts):
#   EUI_BUILD_VERSION, EUI_ET_VERSION, EUI_FRONTEND_DIST,
#   EUI_REQUIRE_FRONTEND_EMBED, CARGO_HOME, RUSTUP_HOME
set -euo pipefail

target="${1:?usage: build-linux-glibc228.sh <rust-target> [features]}"
features="${2:-serve,embed-frontend}"

if command -v getconf >/dev/null 2>&1; then
  host_glibc="$(getconf GNU_LIBC_VERSION | awk '{print $2}')"
else
  host_glibc="$(ldd --version | head -n1 | grep -oE '[0-9]+\.[0-9]+$' || true)"
fi
case "$host_glibc" in
  2.28*) ;;
  *)
    echo "[glibc228] ERROR: 必须在 glibc 2.28 环境（如固定 Debian 10.13 容器）中构建，当前 glibc=${host_glibc:-unknown}" >&2
    exit 1
    ;;
esac

case "$target" in
  x86_64-unknown-linux-gnu)
    gcc="gcc"
    ar="ar"
    ;;
  aarch64-unknown-linux-gnu)
    gcc="aarch64-linux-gnu-gcc"
    ar="aarch64-linux-gnu-ar"
    ;;
  armv7-unknown-linux-gnueabihf)
    gcc="arm-linux-gnueabihf-gcc"
    ar="arm-linux-gnueabihf-ar"
    ;;
  riscv64gc-unknown-linux-gnu)
    gcc="riscv64-linux-gnu-gcc"
    ar="riscv64-linux-gnu-ar"
    ;;
  *)
    echo "[glibc228] ERROR: 不支持的 glibc target: $target" >&2
    exit 1
    ;;
esac

for tool in "$gcc" "$ar"; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "[glibc228] ERROR: 未找到工具链: $tool (target=$target)" >&2
    exit 1
  fi
done

target_env="${target//-/_}"
target_upper="$(printf '%s' "$target_env" | tr '[:lower:]' '[:upper:]')"
export "CARGO_TARGET_${target_upper}_LINKER=$gcc"
export "CARGO_TARGET_${target_upper}_AR=$ar"
export "CC_${target_env}=$gcc"
export "AR_${target_env}=$ar"

if ! command -v cargo >/dev/null 2>&1; then
  echo "[glibc228] ERROR: 未找到 cargo，请先安装/挂载 Rust 工具链" >&2
  exit 1
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/../.." && pwd)"
cd "$repo_root/rust"

echo "[glibc228] host_glibc=$host_glibc target=$target features=$features"
echo "[glibc228] linker=$gcc ar=$ar"
rustc --version
cargo --version
cargo build --release -p eui --no-default-features --features "$features" --target "$target"
echo "[glibc228] built: $repo_root/rust/target/$target/release/eui"
