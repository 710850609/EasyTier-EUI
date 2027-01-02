<p align="center">
  <img src="backend/assets/icon.png" width="80" alt="EasyTier-EUI" />
</p>

<h1 align="center">EasyTier-EUI</h1>

![Downloads](https://img.shields.io/github/downloads/710850609/EasyTier-EUI/total?color=blue)
![Version](https://img.shields.io/github/v/release/710850609/EasyTier-EUI?color=blue)
![Stars](https://img.shields.io/github/stars/710850609/EasyTier-EUI?style=social)
![License](https://img.shields.io/github/license/710850609/EasyTier-EUI)

<p align="center">
  <strong>English</strong> | <a href="README.md">简体中文</a>
</p>

## Table of Contents

- [Introduction](#introduction)
- [Quick Start](#quick-start)
- [Features](#features)
- [UI Overview](#ui-overview)
- [Android Notes](#android-notes)
- [Tech Stack](#tech-stack)
- [Development](#development)
- [Links](#links)
- [Contributing](#contributing)
- [Support the Project](#support-the-project)
- [License](#license)

## Introduction

EasyTier-EUI is a Web UI management tool that simplifies using [EasyTier](https://github.com/EasyTier/EasyTier). It lets you set up a virtual network quickly, and closing the UI does not stop the running network.

The current 4.x version rewrites the backend and desktop shell in **Rust**, while keeping the Vue 3 + Varlet UI frontend. It supports Windows, macOS, Linux, Android, fnOS, OpenWrt / iStoreOS, and Docker.

> Note: Rust 4.x is a major release and is incompatible with 3.0 and earlier versions. Older versions cannot be upgraded to 4.x through in-app updates; please download and install the new version manually.

## Quick Start

### Run Directly

1. Go to the [Releases](https://github.com/710850609/EasyTier-EUI/releases) page and download the package for your platform:
   - Windows: `EasyTier-EUI-windows-x86_64-*.zip`
   - macOS: `EasyTier-EUI-macos-<arm64|x64>-*.zip`
   - Linux desktop: `EasyTier-EUI-linux-<x86_64|aarch64|riscv64>-*.tar.gz`
   - Linux headless: `EasyTier-EUI-linux-headless-<arch>-*.tar.gz`
   - fnOS: `EasyTier-EUI-fnos-<arch>-*.fpk`
   - OpenWrt / iStoreOS: `*.ipk` / `*.apk`
   - Android: `EasyTier-EUI-android-*.apk`
2. Extract the package and run it:
   - Windows: run `EasyTier-EUI/eui-desktop.exe` (requires WebView2; if WebView2 is missing, it keeps the system tray and falls back to the default browser)
   - macOS: unzip and open `EasyTier-EUI.app`; this preview build is ad-hoc signed and not notarized. If Gatekeeper blocks the first launch, right-click `EasyTier-EUI.app` and choose Open, allow it in System Settings → Privacy & Security, or see `README.txt` in the archive
   - Linux desktop: run `EasyTier-EUI/eui-desktop`
   - Linux headless: run `EasyTier-EUI/eui serve` and access it with a browser
3. On the "Config" page, add a network configuration. For beginners, Quick Mode is recommended: just enter the network name and secret
4. Join other devices to the virtual network: open the "Apps" menu, choose the package matching the device OS and architecture, and follow the on-screen instructions
5. Check the network status on the "Nodes" page — done

> The Linux headless version listens on `127.0.0.1:5666` by default and prints the access URL and QR code in the logs. To allow other devices on the LAN to access it, set `EUI_HOST=0.0.0.0` and configure an access password and firewall rules. Start it with `eui serve`; stop it with `eui stop` (this only stops the HTTP service process and does not stop running network instances).

If the WebView2 Runtime is unavailable on the Windows desktop version, it automatically switches to "system tray + default browser" mode. Set `EUI_DESKTOP_BROWSER_FALLBACK=1` to force this mode.

### Docker Deployment

Start everything with `docker-compose.yml`:

```bash
# Download the config and start in one command
wget https://raw.githubusercontent.com/710850609/EasyTier-EUI/main/docker-compose.yml && mkdir -p ./config ./logs && docker compose up -d --pull always
```

- The image runs the Linux musl headless `eui serve` build; inside the container `EUI_HOST=0.0.0.0` by default
- The legacy `PORT` environment variable is supported and mapped to Rust's `EUI_PORT`
- Configuration and data are stored in `./config` and `./logs` under the current directory
- Mounts `/dev/net/tun` and grants `NET_ADMIN` / `NET_RAW` capabilities

Docker images are multi-architecture:

| Architecture | Image Tag |
|:---|:---|
| amd64 / arm64 / riscv64 | `latest` (stable) |
| amd64 / arm64 / riscv64 | `edge` (pre-release) |
| amd64 / arm64 / riscv64 | `dev` (development / draft build) |

Default access URL with `docker-compose.yml`: `http://<host-ip>:15666`.

## Features

- Multi-platform support

| Platform | Architecture | Notes |
|---|---|---|
| Windows | x86_64 | Windows 10/11, Tauri 2 desktop (WebView2); falls back to tray + default browser when WebView2 is unavailable |
| macOS | arm64, x64 | Tauri 2 desktop (WKWebView), `.app.zip`; official signing/notarization pending |
| Linux desktop | x86_64, aarch64, riscv64 | Tauri 2 desktop (WebKitGTK); glibc >= 2.35, requires GTK3 / WebKitGTK 4.1 (>= 2.40) / libsoup3, e.g. Ubuntu 22.04+, Debian 12+ |
| Linux headless | x86_64, aarch64, armv7, riscv64 | Single static musl package, `eui serve` + browser, no system glibc / GTK dependency |
| FnOS / FygoOS | x86_64, aarch64 | Rust CGI / lifecycle service; standard build (runs as root) + user build (non-root) |
| OpenWrt / iStoreOS | x86_64, aarch64_generic, mips_24kc, mipsel_24kc | Supports 24.10 `.ipk` / 25.12 `.apk`; UDS-only listening, LuCI fullscreen iframe, uhttpd Basic Auth |
| Android | arm64-v8a, x86_64 | Android 8.0+ (API 26+); Kotlin WebView + Rust JNI + FFI; creates TUN via Android VPN Service |
| Docker | amd64, arm64, riscv64 | Rust headless runtime images with `latest` / `edge` / `dev` tags |

> Windows 7 is no longer supported and no Win7 package is provided. Windows/macOS do not provide headless packages. Windows no longer publishes NSIS/MSI installers, and macOS no longer publishes DMG installers.

### Highlights

- **One-click networking**: Enter only the network name and secret to start in seconds; closing the UI does not stop networking
- **Cross-platform**: One unified interface for Windows / macOS / Linux / Android / OpenWrt / fnOS / Docker
- **Rust backend and low memory**: Control plane and data plane are decoupled; the headless build is a single static musl package
- **All networking resources in one place**: Built-in downloads for EasyTier apps on other platforms, quick-start guides, and Docker instructions
- **Visual configuration**: Edit common EasyTier options in the GUI; edit the config file directly for advanced options
- **Multilingual UI**: 简体中文 / 繁體中文 / English / Deutsch / Français
- **Convenient Android controls**: Quick Settings tile, foreground service notifications, and multiple simultaneous configs; No-TUN mode does not start the system VPN and can coexist with other VPNs
- **Resident system tray**: Windows / macOS / Linux desktop builds support system tray; the STUN page provides an independent system-level "Boot Autostart" switch (administrator authorization required; `eui-boot-agent` runs at boot without login to restore enabled STUN profiles)
- **OpenWrt / iStoreOS integration**: UDS-only service, LuCI fullscreen management page, and uhttpd Basic Auth

See [UI Overview](#ui-overview) below for core functionality.

## UI Overview

### Nodes

- View each node's networking status: latency, NAT traversal method, NAT type, connection protocol, etc.
- View node relay paths
- View node subnet routes and proxy protocols (KCP/QUIC, etc.; not supported on Android)
- Hover over the hostname column to see the URI of the corresponding service node
- Customize displayed columns and toggle regular nodes, service nodes, and proxy protocols
- Adjust the data refresh rate
- View EasyTier runtime logs

### Config

- Multiple ways to add a configuration: Quick Mode (network name and secret only), Custom Mode, QR code scan, or clipboard import
- Visually edit common EasyTier options; for advanced options, edit the config file directly in the UI
- Support multiple configurations with rename and delete
- Auto-start on boot (on Android this is "Reconnect on launch": automatically restore the network when the app opens or the selected config starts; enabled by default and configurable per config on the Config page)
- Share a network: generate a QR code or copy it to the clipboard to share the current config with other devices
- Service node checks: availability, latency, and relay capability
- Subnet proxy (including subnet mapping), UDP broadcast relay, connection proxy, custom routes, port forwarding, exit node, SOCKS5 proxy
- Custom Magic DNS top-level domain
- Check connectivity to the initial peer from the local machine
- Built-in EasyTier documentation and DeepWiki AI Q&A entry for quick reference

### Apps

- Download EasyTier apps for other platforms and architectures, including Windows, Linux, macOS, FnOS, Android, iOS, and HarmonyOS — everything needed to prepare for quick networking
- Downloads for 易组网 and easytier-manager-pro embed the current device's network config for quick onboarding
- The Docker page provides usage instructions

### STUN

- STUN listen address configuration to assist NAT traversal
- Port forwarding to resolve application port conflicts
- Restores autostart networks and enabled STUN when the app/service starts
- Stops STUN together with all networks or when OpenWrt / fnOS service stops; STUN is not supported on Android

### Logs

- View EasyTier runtime logs for troubleshooting

### Settings

- Theme settings: dark mode, light mode, and glass effect toggle
- Language switching (简体中文 / 繁體中文 / English / Deutsch / Français)
- Windows / macOS / Linux desktop builds support the system tray toggle (can be disabled on the Settings page)
- View EasyTier version changelogs, GitHub download counts, and install a specific kernel version without visiting GitHub
- View EasyTier-EUI stable and pre-release changelogs and perform in-app updates
- Configure custom optional initial peers (data from the community)
- Built-in GitHub download helper with multiple proxy nodes and automatic speed testing for faster downloads
- Custom server IP and port
- Clear logs and cache
- Developer options

## Screenshots

### Desktop

| Quick Setup | Nodes | STUN |
|----------|----------|-----------|
| ![Quick Setup](assets/pc/01-quick-setup.png) | ![Nodes](assets/pc/02-nodes.png) | ![STUN](assets/pc/03-stun.png) |

### Mobile

| Nodes | Config | Network Check | Settings |
|----------|----------|----------|------|
| ![Nodes](assets/mobile/01-nodes.png) | ![Config](assets/mobile/02-config.png) | ![Network Check](assets/mobile/03-network-check.png) | ![Settings](assets/mobile/04-settings.png) |

## Android Notes

### Architecture

The Android version uses a thin Kotlin shell + Rust JNI native library + Android WebView, sharing the Vue frontend and Rust control-plane logic with the desktop version. Python / Chaquopy is no longer used.

| Layer | Desktop | Android |
|------|--------|------------|
| UI framework | Tauri 2 WebView | Android WebView |
| Native shell | Rust + Tauri 2 | Kotlin 2.0.0 + Android VPN Service |
| Backend / control plane | Rust `eui` / `eui-desktop` | Rust `libeui_android.so` (JNI) |
| EasyTier core | Standalone `easytier-core` process / FFI | Calls `libeasytier_ffi.so` directly through FFI |
| Virtual NIC | System TUN / Wintun | Android VPN Service |
| Frontend | Vue 3 + Varlet UI | Shared with desktop |

### Permissions

- **VPN permission**: In normal mode, the first time a network starts, Android prompts for VPN authorization; tap Allow to create the virtual NIC
- **Notification permission** (Android 13+): Used for the network status notification
- **Storage permission**: Used to save configuration files, logs, and other data

### Notes

1. **VPN exclusivity**: Android allows only one VPN service at a time. Starting another VPN app (such as Clash, a proxy, or an ad blocker) can disconnect the normal-mode VPN and show a notification
2. **No-TUN mode**: Enabling "No TUN Mode" does not create a system VPN and only keeps an ordinary foreground service alive; it does not disconnect other VPNs and allows access to the virtual network through port forwarding etc.
3. **Foreground service**: A persistent "EasyTier-EUI" notification is shown while networking is running; this is required by Android for background keep-alive
4. **Background running**: Add EasyTier-EUI to the battery optimization allowlist to prevent the system from restricting it in the background
5. **Network switching**: The VPN automatically reconnects when switching between Wi-Fi and mobile data
6. **Device architectures**: Supports `arm64-v8a` and `x86_64` by default
7. **Restore on launch**: Automatically restores networks that were not manually stopped the last time the app was opened (enabled by default and configurable per config on the Config page)
8. **IPv6 and Magic DNS**: VPN supports IPv6 and Magic DNS; default MTU is 1300 (following the official Android default)
9. **Kernel version selection**: Select or install an EasyTier kernel version on the Settings page
10. **Multiple configs**: Multiple configs can run simultaneously (requires EasyTier 2.7.1+); when mixed, only instances without No-TUN enabled are added to the shared VPN
11. **Quick Settings tile**: Add EasyTier-EUI to the Android Quick Settings panel to start/stop the VPN without opening the app
12. **Silent launch**: Starting the VPN from the Quick Settings tile does not open the WebView UI by default; it runs in the background with a system notification

### Installation

Go to the [Releases](https://github.com/710850609/EasyTier-EUI/releases) page and download `EasyTier-EUI-android-*.apk`.

## Tech Stack

| Layer | Desktop | Android |
|------|------------|----------------|
| Desktop / mobile shell | Tauri 2 (WebView2 / WKWebView / WebKitGTK) | Kotlin 2.0.0 + Android WebView |
| Frontend | Vue 3 + Varlet UI | Shared with desktop |
| Backend | Rust (`eui` / `eui-desktop`) | Rust JNI (`libeui_android.so`) |
| Networking core | EasyTier (standalone process / FFI) | EasyTier FFI (`libeasytier_ffi.so`) |
| Native capabilities | System tray / system-level STUN boot autostart / WebView2 fallback | Android VPN Service / foreground service / Quick Settings tile |

## Development

> The current 4.x release and runtime path is implemented in Rust. The `backend/` directory contains legacy Python code and is not used by the current runtime or default CI builds.

### Package Build Matrix

Rust packaging scripts under `tools/package/` can produce the following artifacts on each host platform:

| Host | Artifacts | Notes |
|---|---|---|
| **Linux / WSL** | Linux headless `tar.gz`: static `musl` × `x86_64` / `aarch64` / `armv7` / `riscv64` (4) | Single static musl package; desktop builds are built in a fixed Ubuntu 22.04 (glibc 2.35) image |
| Linux / WSL | Linux desktop `tar.gz`: `x86_64` / `aarch64` / `riscv64` (3) | Requires GTK3 / WebKitGTK 4.1 / libsoup3; riscv64 uses a fixed sysroot for cross-compilation |
| Linux / WSL | FnOS `.fpk`: `x86_64` / `aarch64` standard and user builds (4) | Requires Linux + `fnpack` signing |
| Linux / WSL | OpenWrt: `x86_64` / `aarch64_generic` for 24.10 `.ipk` / 25.12 `.apk`; MIPS `mips_24kc` / `mipsel_24kc` `.ipk` | Generic `package-openwrt.py` also supports local ipk packaging from an existing binary |
| Linux / WSL | Android APK (default `arm64-v8a` / `x86_64`); Android FFI `.so` | Requires JDK 17, Android SDK/NDK, `cargo-ndk`, and FFI `.so` |
| **Windows** | Windows desktop `.zip` (`x86_64`) | Desktop shell only; no headless / NSIS / MSI; requires MSVC + Tauri CLI |
| Windows | Android APK (default `arm64-v8a` / `x86_64`) | Cross-compiled through Android NDK/Gradle; requires JDK 17, SDK/NDK, `cargo-ndk`, and FFI `.so` |
| **Not directly supported** | Native Windows cross-builds for Linux / fnOS / OpenWrt packages; macOS desktop packages | Use WSL/Linux for Linux packages; macOS packages must be built on macOS |

See [`tools/package/README.md`](tools/package/README.md) for detailed scripts, environment setup, and CI information.

### Requirements

| Component | Version | Purpose |
|------|------|------|
| Rust | `1.100.1` (see `rust/rust-toolchain.toml`) | Rust backend / desktop shell / Android native library |
| Node.js | 20+ (CI builds with 24) | Frontend build |
| Python 3 | 3.7+ | Packaging scripts only (runtime does not depend on Python) |
| JDK | 17 | Android build |
| Android SDK + NDK | API 35 / NDK 26 | Android build |
| MSVC / Tauri CLI | VS 2022 Build Tools + Tauri 2 CLI | Windows desktop build |
| GTK3 / WebKitGTK 4.1 / libsoup3 | See `tools/package/README.md` | Linux desktop build / runtime |

### Preparing the EasyTier Core

Release packages bundle the EasyTier core for the target platform (under `core/`, including `easytier-core` and `easytier-cli`). For source runs or manual deployments, you can also install and switch kernels from the Settings page, or manually place the platform's `easytier-core` / `easytier-cli` under `core/` inside the data directory (`EUI_HOME` / `EUI_BASE_DIR` or the executable directory).

### Frontend (Vue 3 + Varlet UI)

```bash
cd frontend

# Install dependencies
npm install

# Development server (Vite HMR, port 5173)
npm run dev

# Production build (outputs to frontend/dist)
npm run build
```

### Rust Headless (Development)

```bash
# After building the frontend, point eui serve to frontend/dist
cd rust
EUI_FRONTEND_DIR=../frontend/dist cargo run -p eui --features serve,embed-frontend -- serve
```

After startup, access `http://127.0.0.1:5666` (the default base URI is `/cgi/ThirdParty/EasyTier-EUI/index.cgi`). Set `EUI_HOST=0.0.0.0`, `EUI_PORT`, or edit `eui.toml` to change the listening address.

Stop the service:

```bash
./target/debug/eui stop
```

### Rust Desktop (Windows / macOS / Linux)

The desktop shell lives in `rust/apps/eui-desktop/src-tauri` and uses Tauri 2. It links the `eui` library and starts the local HTTP service in-process. Building through the unified packaging scripts is recommended:

```bash
# Windows (requires MSVC + Tauri CLI)
python tools/package/package-desktop.py --target x86_64-pc-windows-msvc

# macOS (build on a macOS host)
python tools/package/package-desktop.py --target aarch64-apple-darwin

# Linux desktop (build inside the fixed Ubuntu 22.04 image)
bash tools/ci/run-linux-desktop-2204.sh --target x86_64-unknown-linux-gnu --out-dir artifacts/desktop-linux
```

The Windows desktop build requires the WebView2 Runtime; when WebView2 is missing or window creation fails, it automatically falls back to the system tray + default browser mode. The Linux desktop build requires GTK3 / WebKitGTK 4.1 (>= 2.40) / libsoup3 on the target system; use the headless build on older systems such as Debian 10.

### Android

The Android build uses the `android-rust/` project: Kotlin shell + `libeui_android.so` (Rust JNI) + `libeasytier_ffi.so` (EasyTier FFI). Using the unified packaging scripts is recommended:

```bash
# Linux / macOS / WSL
bash tools/package/package-android.sh --build-type both

# Windows
tools\package\package-android.cmd --build-type both
```

Before building, prepare JDK 17, Android SDK/NDK, `cargo-ndk`, and the FFI `.so` for each ABI (`arm64-v8a` / `x86_64`). These are normally built automatically by `.github/workflows/rust-android.yml` from `libeasytier_ffi.so` sources. See [`tools/package/README.md`](tools/package/README.md) for detailed options and local build instructions.

### Version Configuration

Versions are controlled by `version.env` in the repository root (`EUI_APP_VERSION` / `EUI_ET_VERSION` / `EUI_PRERELEASE` / `EUI_ANDROID_VERSION_CODE`). See [`docs/rules/changelog.md`](docs/rules/changelog.md) and [`tools/package/README.md`](tools/package/README.md) for details.

## Links

- <a href="https://github.com/EasyTier/EasyTier" target="_blank" rel="noopener noreferrer">EasyTier Source</a>
- <a href="https://easytier.cn" target="_blank" rel="noopener noreferrer">EasyTier Documentation</a>
- <a href="https://www.varletjs.com/#/zh-CN" target="_blank" rel="noopener noreferrer">Varlet Documentation</a>

## Contributing

Issues and Pull Requests are welcome!

- 🐛 [Submit a Bug Report](https://github.com/710850609/EasyTier-EUI/issues/new?template=bug_report.yml)
- ✨ [Request a Feature](https://github.com/710850609/EasyTier-EUI/issues/new?template=feature_request.yml)

## Support the Project

If this project helps you, please **Star ⭐** it or consider a donation!

- Afdian: <https://ifdian.net/a/easytier-eui>

<p align="center">
  <img src="frontend/public/images/reward_code.jpg" width="200" />
</p>

## License

This project is licensed under [GPL-3.0 License](LICENSE).
