#!/usr/bin/env bash
# Run build-linux-glibc228.sh in the prebuilt Debian 10 (glibc 2.28) image,
# mounting the runner's workspace and Rust toolchain (RUSTUP_HOME/CARGO_HOME).
#
# Usage: run-linux-glibc228.sh <rust-target> [features]
# Image: GLIBC228_IMAGE (default: rust-glibc228:local)
# Optional env forwarded into the container:
#   EUI_BUILD_VERSION, EUI_ET_VERSION,
#   EUI_FRONTEND_DIST (use /workspace/... paths), EUI_REQUIRE_FRONTEND_EMBED
set -euo pipefail

target="${1:?usage: run-linux-glibc228.sh <rust-target> [features]}"
features="${2:-serve,embed-frontend}"
image="${GLIBC228_IMAGE:-rust-glibc228:local}"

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
    echo "[glibc228] ERROR: 目录不存在: $dir" >&2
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

echo "[glibc228] image=$image workspace=$workspace rustup_home=$rustup_home cargo_home=$cargo_home"
exec docker "${docker_args[@]}" "$image" \
  bash tools/ci/build-linux-glibc228.sh "$target" "$features"
