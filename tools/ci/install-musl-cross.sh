#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Install a prebuilt musl cross toolchain from cross-tools/musl-cross (GitHub
# Releases) and export Rust/cc-rs cross build variables to $GITHUB_ENV.
#
# Usage: install-musl-cross.sh <rust-target>
# Supported: mips/mipsel/armv7/riscv64gc/aarch64 + unknown-linux-musl(eabihf).
#
# musl.cc itself rejects GitHub Actions runner IPs (connect timeout), so the
# mirrored GitHub Releases build is used instead.
set -euo pipefail

target="${1:?usage: install-musl-cross.sh <rust-target>}"
release="${MUSL_CROSS_RELEASE:-20261001}"

case "$target" in
  mips-unknown-linux-musl) asset="mips-unknown-linux-musl" ;;
  mipsel-unknown-linux-musl) asset="mipsel-unknown-linux-musl" ;;
  armv7-unknown-linux-musleabihf) asset="armv7-unknown-linux-musleabihf" ;;
  riscv64gc-unknown-linux-musl) asset="riscv64-unknown-linux-musl" ;;
  aarch64-unknown-linux-musl) asset="aarch64-unknown-linux-musl" ;;
  x86_64-unknown-linux-musl) asset="x86_64-unknown-linux-musl" ;;
  *)
    echo "unsupported musl cross target: $target" >&2
    exit 1
    ;;
esac

root="${RUNNER_TEMP:-/tmp}/musl-cross-${asset}"
archive="${RUNNER_TEMP:-/tmp}/${asset}.tar.xz"
sha_file="${archive}.sha256"
base="https://github.com/cross-tools/musl-cross/releases/download/${release}"

if [ ! -x "$root/bin/$asset-gcc" ]; then
  rm -rf "$root" "$archive" "$sha_file"
  mkdir -p "$root"
  curl -fsSL --retry 3 --retry-delay 5 "${base}/${asset}.tar.xz" -o "$archive"
  curl -fsSL --retry 3 --retry-delay 5 "${base}/${asset}.tar.xz.sha256" -o "$sha_file"
  expected="$(tr -d '[:space:]' < "$sha_file")"
  actual="$(sha256sum "$archive" | awk '{print $1}')"
  if [ "$expected" != "$actual" ]; then
    echo "sha256 mismatch for ${asset}.tar.xz: expected=$expected actual=$actual" >&2
    exit 1
  fi
  tar -xJf "$archive" -C "$root" --strip-components=1
  rm -f "$archive" "$sha_file"
fi

gcc="$root/bin/$asset-gcc"
ar="$root/bin/$asset-ar"
if [ ! -x "$gcc" ]; then
  echo "toolchain gcc not found after extraction: $gcc" >&2
  find "$root" -maxdepth 3 -type f -o -type l >&2
  exit 1
fi

tri_env="${target//-/_}"
upper="$(printf '%s' "$tri_env" | tr '[:lower:]' '[:upper:]')"
env_file="${GITHUB_ENV:-/dev/null}"
path_file="${GITHUB_PATH:-/dev/null}"
{
  echo "CARGO_TARGET_${upper}_LINKER=$gcc"
  echo "CARGO_TARGET_${upper}_CC=$gcc"
  echo "CC_${tri_env}=$gcc"
  echo "AR_${tri_env}=$ar"
} >> "$env_file"
echo "$root/bin" >> "$path_file"
echo "musl cross toolchain (${release}/${asset}) installed at $root"
