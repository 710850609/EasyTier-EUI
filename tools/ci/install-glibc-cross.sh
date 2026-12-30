#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# DEPRECATED for release artifacts: Ubuntu 22.04 apt cross toolchains link
# against glibc 2.35, not the required glibc 2.28 baseline. CI release builds
# now use tools/ci/run-linux-glibc228.sh with .github/docker/rust-glibc228.Dockerfile
# (pinned Debian 10.13, glibc 2.28). This script is kept only for non-release
# local experiments on Ubuntu 22.04.
# Install GNU glibc cross toolchains from Ubuntu apt and export Rust/cc-rs
# cross build variables to $GITHUB_ENV.
#
# Usage: install-glibc-cross.sh <rust-target>
# Supported: armv7-unknown-linux-gnueabihf / riscv64gc-unknown-linux-gnu
set -euo pipefail
echo "[warn] install-glibc-cross.sh 使用 Ubuntu apt 交叉工具链（glibc 2.35），不满足 glibc 2.28 发布基线" >&2

target="${1:?usage: install-glibc-cross.sh <rust-target>}"

case "$target" in
  armv7-unknown-linux-gnueabihf)
    packages=(gcc-arm-linux-gnueabihf)
    gcc="/usr/bin/arm-linux-gnueabihf-gcc"
    ar="/usr/bin/arm-linux-gnueabihf-ar"
    ;;
  riscv64gc-unknown-linux-gnu)
    packages=(gcc-riscv64-linux-gnu)
    gcc="/usr/bin/riscv64-linux-gnu-gcc"
    ar="/usr/bin/riscv64-linux-gnu-ar"
    ;;
  *)
    echo "unsupported glibc cross target: $target" >&2
    exit 1
    ;;
esac

sudo apt-get update
sudo apt-get install -y "${packages[@]}"

if [ ! -x "$gcc" ]; then
  echo "glibc cross gcc not found after install: $gcc" >&2
  exit 1
fi
if [ ! -x "$ar" ]; then
  echo "glibc cross ar not found after install: $ar" >&2
  exit 1
fi

tri_env="${target//-/_}"
upper="$(printf '%s' "$tri_env" | tr '[:lower:]' '[:upper:]')"
env_file="${GITHUB_ENV:-/dev/null}"
{
  echo "CARGO_TARGET_${upper}_LINKER=$gcc"
  echo "CARGO_TARGET_${upper}_AR=$ar"
  echo "CC_${tri_env}=$gcc"
  echo "AR_${tri_env}=$ar"
} >> "$env_file"
echo "glibc cross toolchain ($target) installed: $gcc"
