# Fixed Linux desktop build environment for Tauri 2 portable tar.gz.
# Ubuntu 22.04 is the minimum viable Tauri 2 baseline:
# - glibc 2.35 (do not upgrade: binary must keep GLIBC <= 2.35)
# - GTK3 + WebKitGTK 4.1 (>= 2.40) + libsoup3 from Ubuntu repositories
# - Node.js 24 + Tauri 2 CLI for package-desktop.py
# Keep this tag/glibc assertion stable so CI and local builds stay reproducible.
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
        libwebkit2gtk-4.1-dev \
        libgtk-3-dev \
        libsoup-3.0-dev \
        libayatana-appindicator3-dev \
        librsvg2-dev \
        libssl-dev \
        libxdo-dev \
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
