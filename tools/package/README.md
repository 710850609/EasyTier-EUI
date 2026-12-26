# EasyTier-EUI 统一打包脚本

本地与 GitHub Actions 共用同一套脚本，所有目标由 `tools/package/package-*.py` 实现核心逻辑，
`.sh` / `.cmd` 只是薄入口。

## 统一版本配置

仓库根目录 [`version.env`](../../version.env) 是发布版本的唯一配置入口：

```dotenv
EUI_BUILD_VERSION=2.7.020701-957009   # 应用版本号（Rust build_version、APK versionName、fnOS manifest、各包版本）
EUI_ET_VERSION=2.7.1                 # EasyTier 内核版本（core 下载、FFI 构建校验、BUILD_INFO）
EUI_ET_REF=v2.7.1                    # EasyTier FFI 源码 git ref（默认 v<EUI_ET_VERSION>）
EUI_VERSION_CODE=1                   # Android versionCode
# EUI_FFI_VERSION=                   # 可选；留空时 Android 从 libeasytier_ffi.so 自动识别
```

优先级：**命令行参数 > 环境变量 > `version.env` > Rust `settings_service.rs` 内置默认值**。

- 修改 `version.env` 后，本地脚本与 `rust-build.yml` / `rust-fnos.yml` / `rust-mips.yml` /
  `rust-android.yml` / `build-ffi.yml` 全部使用同一组应用版本与 ET 版本；
- 也可临时覆盖：`EUI_BUILD_VERSION=... EUI_ET_VERSION=...` 或脚本参数 `--version` / `--et-version`；
- `python3 tools/package/version_info.py` / `tools\package\package.cmd info` 可查看解析结果；
- `--github-output` 供 Actions 读取输出，`--get et_ref` 可读取单个字段。

## 脚本与产物

| 目标 | 核心脚本 | 入口 | 主要产物 | 对应 workflow |
|---|---|---|---|---|
| Android | `package-android.py` | `package-android.sh` / `.cmd` | APK（arm64-v8a/x86_64）+ 兼容别名 | `rust-android.yml` |
| Windows | `package-windows.py` | `package-windows.sh` / `.cmd` | `eui-windows-x64.zip`（可选 `eui-desktop-windows-x64.zip`）；`--variant win7` 产出 `eui-win7-x64.zip` | `rust-build.yml` |
| Tauri 桌面壳 | `package-desktop.py` | `package-desktop.sh` / `.cmd` | Windows NSIS `eui-desktop-<ver>-x64-setup.exe` + MSI + 绿化版 `EasyTier-EUI-windows-x86_64-<ver>.zip`（内含 `EasyTier-EUI/eui-desktop.exe`）；macOS `eui-desktop-<ver>-<x64\|aarch64>.dmg` | `rust-build.yml` |
| Linux | `package-linux.py` | `package-linux.sh` / `.cmd` | `eui-linux-<arch>-<libc>.tar.gz` | `rust-build.yml` |
| macOS | `package-macos.py` | `package-macos.sh` / `.cmd` | `eui-macos-<x64\|arm64>.tar.gz` | `rust-build.yml` |
| 飞牛 fnOS | `package-fnos.py` | `package-fnos.sh` / `.cmd` | 标准版 + 用户版 `.fpk`（用户版使用独立 `dist-user` 前端） | `rust-fnos.yml` |
| OpenWrt | `package-openwrt.py` | `package-openwrt.sh` / `.cmd` | `eui_<ver>_<arch>.ipk`（内嵌前端）+ `luci-app-easytier-eui_*.ipk`（JS view）+ 可选 `app-meta-easytier-eui_*.ipk` | `rust-mips.yml` / `rust-openwrt.yml` / `rust-ci.yml` |

共用模块：

- `package_common.py`：版本解析、前端构建/同步、cargo 构建、ET core release 下载解压、tar/zip/BUILD_INFO 工具；
- `version_info.py`：统一版本解析 CLI；
- `package.sh` / `package.cmd`：统一分发器，例如 `bash tools/package/package.sh linux --arch x86_64`。

所有包都会写入 `BUILD_INFO.txt`（version / et_version / target / 架构等）、`checksums.txt`（SHA256）
与 `artifact-sizes.json`（产物体积与阈值告警）；APK 还会写入 `ffi_version`。
阈值配置位于 `tools/ci/size-baseline.json`，汇总报告可用
`python3 tools/ci/artifact_size_report.py --root artifacts --out artifacts/SIZE_REPORT.md` 生成。

## 本地用法

### Android

```bat
tools\package\package-android.cmd --offline --build-type both
tools\package\package-android.cmd --version 2.7.020701-957009 --et-version 2.7.1 --ffi-dir path\to\ffi-libs
```

```bash
bash tools/package/package-android.sh --offline --build-type release
bash tools/package/package-android.sh --build-type both --ffi-dir /path/to/ffi-libs
```

### Windows

```bat
tools\package\package-windows.cmd --offline
tools\package\package-windows.cmd --version 2.7.020701-957009 --et-version 2.7.1 --skip-desktop
tools\package\package-windows.cmd --variant win7 --skip-build --eui-exe rust\target\x86_64-win7-windows-msvc\release\eui.exe
```

### Tauri 桌面壳（Windows / macOS）

```bash
bash tools/package/package-desktop.sh --target x86_64-pc-windows-msvc
bash tools/package/package-desktop.sh --target aarch64-apple-darwin
python3 tools/package/package-desktop.py --skip-build --bundle-dir path/to/bundle --out-dir artifacts/desktop
```

- 依赖 Tauri CLI（`tauri`、`cargo tauri` 或 `npx @tauri-apps/cli@^2`，也可用 `--tauri-bin` 指定）；
- 自动把统一版本号规范为合法 semver（`2.7.020701-957009` → `2.7.20701-957009`）传给 Tauri config；
  Windows MSI 仅接受 ≤ 65535 的纯数字预发布字段，超出时折算到 `1..65535`（写入 `tauri_version`），
  安装包文件名与 `BUILD_INFO.txt` 仍保留统一应用版本；
- 前端通过 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1` 内嵌进 `eui`，产物统一命名并写入
  `BUILD_INFO.txt` / `checksums.txt` / `artifact-sizes.json`；
- Windows NSIS 默认 `installMode=currentUser`（安装目录可写，支持应用内自更新）；同时生成绿化版
  `EasyTier-EUI-windows-x86_64-<ver>.zip`（`EasyTier-EUI/eui-desktop.exe`，与下载页/`et_eui.update` 约定的
  release asset 名称一致）；自更新会下载该 zip、解压到 `_update/`，由生成的 `upgrade.bat` 等待旧进程退出后
  替换当前可执行文件并重启（headless `eui.exe` 走 `eui-windows-x64.zip`，重启参数 `serve`）。
- 未提供签名/公证凭据时输出 `signing=unsigned-preview` 的未签名预览包；macOS 的 `APPLE_*`
  与 Windows 的 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` 环境变量会透传给 Tauri bundler。
- Release 资产键映射：`EasyTier-EUI-windows-x86_64-<ver>.zip` → `windows-x86_64`（桌面绿化版）；
  `eui-windows-x64.zip` → `windows-headless-x86_64`/`eui-windows-x64`；Linux `eui-linux-<arch>-<glibc|musl>.tar.gz`
  → `linux-<arch>`/`linux-musl-<arch>`；`eui-macos-<x64|arm64>.tar.gz` → `macos-headless-*`；
  `eui-desktop-<ver>-<x64|aarch64>.dmg` → `macos-x86_64`/`macos-aarch64`（下载页直接交付 DMG）；
  fnOS/Android 保持 `fnos-<arch>`/`android-<arch>`。Linux/macOS headless 自更新使用 tar.gz + 生成的 `upgrade.sh`；
  OpenWrt 由 opkg/apk 管理，应用内更新会提示使用包管理器；macOS 桌面 `.app` 更新提示下载新 DMG。

### Linux / macOS

```bash
bash tools/package/package-linux.sh --arch x86_64 --libc musl
bash tools/package/package-linux.sh --arch aarch64 --libc glibc --target aarch64-unknown-linux-gnu
bash tools/package/package-macos.sh --arch arm64
```

- `package-linux.py` 默认调用 `tools/ci/check_linux_binary.py`：musl 产物必须静态链接且无动态 `NEEDED`；
  glibc 产物默认按 `--max-glibc 2.28` 校验最高 `GLIBC_*` 符号版本，不满足直接失败（可用
  `--max-glibc` 显式覆盖或 `--skip-binary-check` 跳过，不建议）。非 Linux 环境缺少 `file`/`readelf`
  时需显式加 `--skip-binary-check`。
- **glibc 2.28 基线（x86_64/aarch64/armv7/riscv64）**：CI 通过
  `.github/docker/rust-glibc228.Dockerfile`（Debian 10 buster，glibc 2.28 + buster 交叉工具链）
  构建镜像，再由 `tools/ci/run-linux-glibc228.sh` 挂载工作区与 Rust 工具链，在容器内调用
  `tools/ci/build-linux-glibc228.sh <target> <features>` 编译；该脚本拒绝在非 glibc 2.28 环境运行，
  避免 Ubuntu 22.04（glibc 2.35）产物被误标为 2.28 基线。CI 在打包前后都会执行
  `check_linux_binary.py --libc glibc --max-glibc 2.28`，并在 `rust-ci.yml` 的
  `linux-glibc228-gate` 对四个 glibc 架构做门禁。
- `eui-linux-riscv64-musl` 由 `package-linux.py` 在 `RUSTFLAGS` 中追加
  `-C target-feature=+crt-static`（并保留 CI 的 `-D warnings`），同时 `rust/.cargo/config.toml`
  为直接 `cargo` 构建提供相同 target rustflags（该 target 默认不启用 `crt-static`，否则会动态依赖
  `/lib/ld-musl-riscv64.so.1`）；其余 musl 目标默认静态链接。

### 飞牛 fnOS

```bash
# 本地一键构建 eui cgi + 下载/复用 ET core + 同步前端 + 版本注入 + 打包（自动检测签名）
bash build-rust.sh
app_name=both arch=aarch64 bash build-rust.sh
# 直接调用统一脚本
bash tools/package/package-fnos.sh --appname both --arch x86_64 --sign-mode unsigned
# 标准版与用户版使用各自 BASE_URI 的前端目录（默认 frontend/dist 与 frontend/dist-user）
bash tools/package/package-fnos.sh --appname both --arch x86_64 \
  --frontend-dist frontend/dist --user-frontend-dist frontend/dist-user
```

`--sign-mode auto`：Linux 下存在 `developer.key`/`developer.crt`（或 `FN_DEVELOPER_KEY_BASE64`/
`FN_DEVELOPER_CRT_BASE64`）时调用 `fnpack` 签名，否则输出无签名中间容器；Windows 下可直接输出
无签名容器用于本地验证。

### OpenWrt

```bash
bash tools/package/package-openwrt.sh --arch x86_64 --include-et-core --include-meta
bash tools/package/package-openwrt.sh --eui-bin path/to/eui --arch mips_24kc --skip-build --skip-frontend
```

默认使用 `--features serve,embed-frontend` 把前端编译进 `eui`，包内不复制 `data/frontend`；
包源码直接复用仓库 `openwrt/`（`eui` init/config、`luci-app-easytier-eui` 客户端 JS view、
`easytier-core` 源码包、`istore/app-meta-easytier-eui` 元包）。默认产出 `eui` + LuCI JS view
两个 ipk；`--include-meta` 额外产出 iStore 元包 ipk；`--include-et-core` / `--et-core-dir` /
`--et-zip` 可内置 `easytier-core` / `easytier-cli`，版本由统一配置 `EUI_ET_VERSION` 决定。
本地结构/API 冒烟：`bash tools/ci/smoke-openwrt-ipk.sh <eui-ipk> [luci-ipk] [meta-ipk]`；
源码静态校验：`python3 tools/ci/check-openwrt-sources.py`。

## GitHub Actions

- `.github/workflows/rust-build.yml`：先解析统一版本、构建一次前端，再按平台矩阵调用
  `package-windows.py` / `package-linux.sh` / `package-macos.sh`；Linux glibc 四个目标通过
  `.github/docker/rust-glibc228.Dockerfile` + `tools/ci/run-linux-glibc228.sh` 在 Debian 10
  buster（glibc 2.28）容器内构建，并执行 `check_linux_binary.py --libc glibc --max-glibc 2.28`；
  另含 `eui-win7-x64`（固定 `nightly-2025-11-01` + `-Z build-std`）、`eui-desktop-*`（Tauri bundler）
  和 tag/手动触发的 `release` 汇总发布作业；并调用 `rust-mips.yml`、`rust-fnos.yml`、`rust-android.yml`；
- `.github/workflows/rust-fnos.yml`：显式构建标准版与用户版前端（`dist` / `dist-user`），裁剪
  `eui cgi` 后调用 `package-fnos.sh --appname both`，解码 `FN_DEVELOPER_KEY_BASE64` /
  `FN_DEVELOPER_CRT_BASE64` 并自动签名；
- `.github/workflows/rust-mips.yml`：保留 `-Z build-std` 的 MIPS 编译步骤（先构建前端并启用
  `serve,embed-frontend`），打包统一调用 `package-openwrt.sh`；
- `.github/workflows/rust-openwrt.yml`：24.10 ipk / 25.12 apk × x86_64 / aarch64_generic SDK 矩阵构建；
- `.github/workflows/rust-ci.yml`：`openwrt-static` 静态校验 + `openwrt-package-smoke` 本地 ipk 结构/嵌入前端 API 冒烟；
  `linux-glibc228-gate` 在 Debian 10 容器中构建并校验 x86_64/aarch64/armv7/riscv64 四个 glibc 2.28 产物，
  musl 冒烟校验静态链接；
- `.github/workflows/rust-android.yml`：`version-info` 解析版本 → `build-ffi.yml` 按 `EUI_ET_REF`
  构建双 ABI FFI 并校验源码版本 → `package-android.sh` 打包 APK。

所有 workflow 均可通过 `version` / `et_version` 输入覆盖 `version.env`；未传时自动读取 `version.env`。

已知限制：

- glibc 产物只在 Debian 10 buster（glibc 2.28）容器中构建并通过符号上限门禁；在 Ubuntu 22.04 等
  glibc 2.35 环境直接构建会被 `package-linux.py` 的二进制校验拦截，不得标为“glibc 2.28 兼容产物”；
- Docker 镜像/多架构 manifest 构建按当前范围暂不接入 Rust workflow（仅使用容器作为 glibc 2.28 构建环境）；
- 桌面壳缺少签名/公证凭据时只产出 `unsigned-preview` 预览包。
