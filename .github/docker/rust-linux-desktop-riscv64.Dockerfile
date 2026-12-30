# syntax=docker/dockerfile:1
# Fixed Linux desktop cross-build environment for RISC-V 64-bit portable tar.gz.
# - Builds a riscv64 Ubuntu 22.04 system root (glibc 2.35) under QEMU only for
#   `apt-get install` of GTK3 / WebKitGTK 4.1 / libsoup3 development packages.
# - Final image is native amd64 Ubuntu 22.04 + riscv64 cross toolchain; Rust,
#   C/C++ dependencies and Tauri are cross-compiled without QEMU emulation.
# - Keep the glibc 2.35 assertion stable so CI and local builds stay reproducible.
FROM --platform=linux/riscv64 riscv64/ubuntu:22.04 AS riscv64-sysroot

ENV DEBIAN_FRONTEND=noninteractive

RUN set -eux; \
    test "$(getconf GNU_LIBC_VERSION | awk '{print $2}')" = "2.35"; \
    if [ -f /etc/apt/sources.list ] && ! grep -q 'universe' /etc/apt/sources.list; then \
        sed -i '/^deb /s/$/ universe/' /etc/apt/sources.list; \
    fi; \
    apt-get update; \
    apt-get install -y --no-install-recommends \
        ca-certificates \
        libc6-dev \
        libwebkit2gtk-4.1-dev \
        libgtk-3-dev \
        libsoup-3.0-dev \
        libayatana-appindicator3-dev \
        librsvg2-dev \
        libssl-dev \
        libxdo-dev; \
    apt-get clean; \
    rm -rf /var/lib/apt/lists/*

FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive

RUN set -eux; \
    test "$(getconf GNU_LIBC_VERSION | awk '{print $2}')" = "2.35"; \
    apt-get update; \
    apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        curl \
        wget \
        file \
        git \
        gnupg \
        pkg-config \
        python3 \
        binutils \
        binutils-riscv64-linux-gnu \
        gcc-riscv64-linux-gnu \
        g++-riscv64-linux-gnu \
        patchelf; \
    curl -fsSL https://deb.nodesource.com/setup_24.x | bash -; \
    apt-get install -y --no-install-recommends nodejs; \
    npm install -g @tauri-apps/cli@^2; \
    apt-get clean; \
    rm -rf /var/lib/apt/lists/*; \
    test "$(getconf GNU_LIBC_VERSION | awk '{print $2}')" = "2.35"; \
    node --version; \
    npm --version; \
    tauri --version

COPY --from=riscv64-sysroot / /opt/riscv64-sysroot

# Normalize absolute symlinks inside the sysroot (e.g. libdbus-1.so ->
# /lib/riscv64-linux-gnu/libdbus-1.so.3.19.13) to relative links, otherwise the
# cross linker resolves them against the amd64 host root and falls back to .a.
RUN python3 - <<'PY'
import os

root = "/opt/riscv64-sysroot"
rewritten = 0
for dirpath, dirnames, filenames in os.walk(root):
    for name in dirnames + filenames:
        path = os.path.join(dirpath, name)
        if not os.path.islink(path):
            continue
        target = os.readlink(path)
        if not target.startswith("/") or target.startswith(root + "/"):
            continue
        sysroot_target = os.path.join(root, target.lstrip("/"))
        if not os.path.exists(sysroot_target):
            continue
        relative = os.path.relpath(sysroot_target, dirpath)
        os.unlink(path)
        os.symlink(relative, path)
        rewritten += 1
print(f"[riscv64-sysroot] normalized {rewritten} absolute symlinks")
PY

RUN set -eux; \
    printf '%s\n' \
        '#!/bin/sh' \
        'exec /usr/bin/riscv64-linux-gnu-gcc --sysroot=/opt/riscv64-sysroot "$@"' \
        > /usr/local/bin/eui-riscv64-gcc; \
    printf '%s\n' \
        '#!/bin/sh' \
        'exec /usr/bin/riscv64-linux-gnu-g++ --sysroot=/opt/riscv64-sysroot "$@"' \
        > /usr/local/bin/eui-riscv64-g++; \
    printf '%s\n' \
        '#!/bin/sh' \
        'exec /usr/bin/riscv64-linux-gnu-ar "$@"' \
        > /usr/local/bin/eui-riscv64-ar; \
    printf '%s\n' \
        '#!/bin/sh' \
        'exec /usr/bin/riscv64-linux-gnu-ranlib "$@"' \
        > /usr/local/bin/eui-riscv64-ranlib; \
    chmod 0755 \
        /usr/local/bin/eui-riscv64-gcc \
        /usr/local/bin/eui-riscv64-g++ \
        /usr/local/bin/eui-riscv64-ar \
        /usr/local/bin/eui-riscv64-ranlib
