# Debian 10 buster is the glibc 2.28 build environment for Rust GNU/Linux
# artifacts. All four targets (x86_64/aarch64/armv7/riscv64) are built inside
# this amd64 image, using the buster cross toolchains for non-native targets.
ARG BASE_IMAGE=debian:buster
FROM ${BASE_IMAGE}

# buster is EOL: switch apt to archive.debian.org and skip Valid-Until checks.
RUN sed -i 's|http://deb.debian.org/debian|http://archive.debian.org/debian|g' /etc/apt/sources.list && \
    sed -i 's|http://security.debian.org/debian-security|http://archive.debian.org/debian-security|g' /etc/apt/sources.list && \
    sed -i '/buster-updates/d' /etc/apt/sources.list && \
    printf 'Acquire::Check-Valid-Until "false";\n' > /etc/apt/apt.conf.d/99archive && \
    apt-get update && \
    apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        curl \
        file \
        git \
        pkg-config \
        python3 \
        binutils-aarch64-linux-gnu \
        gcc-aarch64-linux-gnu \
        libc6-dev-arm64-cross \
        binutils-arm-linux-gnueabihf \
        gcc-arm-linux-gnueabihf \
        libc6-dev-armhf-cross \
        binutils-riscv64-linux-gnu \
        gcc-riscv64-linux-gnu \
        libc6-dev-riscv64-cross \
    && rm -rf /var/lib/apt/lists/*
