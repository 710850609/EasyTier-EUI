#!/usr/bin/env bash
# Run Linux desktop packaging inside the fixed Ubuntu 22.04 (glibc 2.35) image.
# Mounts the workspace and the runner's Rust toolchain (RUSTUP_HOME/CARGO_HOME).
#
# Usage:
#   run-linux-desktop-2204.sh [package-desktop.sh args...]
#   run-linux-desktop-2204.sh --run <command> [args...]
# Image: LINUX_DESKTOP_IMAGE (default: rust-linux-desktop-2204:local;
#        riscv64 target defaults to rust-linux-desktop-riscv64:local)
set -euo pipefail

cross_riscv64=0
for arg in "$@"; do
  case "$arg" in
    riscv64gc-unknown-linux-gnu|riscv64-unknown-linux-gnu|*riscv64gc-unknown-linux-gnu|*riscv64-unknown-linux-gnu)
      cross_riscv64=1
      ;;
  esac
done

if [ "$cross_riscv64" = "1" ]; then
  image="${LINUX_DESKTOP_IMAGE:-rust-linux-desktop-riscv64:local}"
else
  image="${LINUX_DESKTOP_IMAGE:-rust-linux-desktop-2204:local}"
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/../.." && pwd)"
workspace="${GITHUB_WORKSPACE:-$repo_root}"

rustup_home="${RUSTUP_HOME:-$HOME/.rustup}"
if [ ! -d "$rustup_home" ] && command -v rustup >/dev/null 2>&1; then
  rustup_home="$(rustup show home | tail -n1)"
fi
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
if [ ! -d "$cargo_home/bin" ]; then
  cargo_bin="$(command -v cargo || true)"
  if [ -n "$cargo_bin" ]; then
    cargo_home="$(cd "$(dirname "$cargo_bin")/.." && pwd)"
  fi
fi

for dir in "$workspace" "$rustup_home" "$cargo_home"; do
  if [ ! -d "$dir" ]; then
    echo "[linux-desktop-2204] ERROR: 目录不存在: $dir" >&2
    exit 1
  fi
done

docker_args=(
  run --rm
  --user "$(id -u):$(id -g)"
  -v "$workspace:/workspace"
  -v "$rustup_home:/opt/rustup"
  -v "$cargo_home:/opt/cargo"
  -w /workspace
  -e HOME=/tmp
  -e RUSTUP_HOME=/opt/rustup
  -e CARGO_HOME=/opt/cargo
  -e CARGO_TERM_COLOR=always
  -e PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
)
for var in EUI_BUILD_VERSION EUI_ET_VERSION EUI_FRONTEND_DIST EUI_REQUIRE_FRONTEND_EMBED; do
  if [ -n "${!var:-}" ]; then
    docker_args+=(-e "$var")
  fi
done

if [ "$cross_riscv64" = "1" ]; then
  docker_args+=(
    -e PKG_CONFIG_ALLOW_CROSS=1
    -e PKG_CONFIG_SYSROOT_DIR=/opt/riscv64-sysroot
    -e PKG_CONFIG_LIBDIR=/opt/riscv64-sysroot/usr/lib/riscv64-linux-gnu/pkgconfig:/opt/riscv64-sysroot/usr/lib/pkgconfig:/opt/riscv64-sysroot/usr/share/pkgconfig
    -e CC_riscv64gc_unknown_linux_gnu=/usr/local/bin/eui-riscv64-gcc
    -e CXX_riscv64gc_unknown_linux_gnu=/usr/local/bin/eui-riscv64-g++
    -e AR_riscv64gc_unknown_linux_gnu=/usr/local/bin/eui-riscv64-ar
    -e RANLIB_riscv64gc_unknown_linux_gnu=/usr/local/bin/eui-riscv64-ranlib
    -e CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_GNU_LINKER=/usr/local/bin/eui-riscv64-gcc
  )
fi

if [ "${1:-}" = "--run" ]; then
  shift
  if [ "$#" -lt 1 ]; then
    echo "usage: $0 --run <command> [args...]" >&2
    exit 2
  fi
  echo "[linux-desktop-2204] image=$image workspace=$workspace run=$*"
  exec docker "${docker_args[@]}" "$image" "$@"
fi

echo "[linux-desktop-2204] image=$image workspace=$workspace rustup_home=$rustup_home cargo_home=$cargo_home"
exec docker "${docker_args[@]}" "$image" \
  bash tools/package/package-desktop.sh "$@"
