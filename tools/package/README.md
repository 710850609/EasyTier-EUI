# EasyTier-EUI 统一打包脚本

本地与 GitHub Actions 共用同一套脚本，所有目标由 `tools/package/package-*.py` 实现核心逻辑，
`.sh` / `.cmd` 只是薄入口。

## 各宿主平台构建范围

| 构建宿主 | 可构建产物 | 说明 |
|---|---|---|
| **Linux / WSL** | Linux 无头 `tar.gz`：`musl` 静态 × `x86_64` / `aarch64` / `armv7` / `riscv64`（共 4 个） | 单一 musl 静态通用包，不区分 glibc/musl，不依赖构建机 glibc；需对应 musl 交叉工具链 |
| **Linux / WSL** | Linux 桌面 `tar.gz`：`x86_64`、`aarch64`、`riscv64`（共 3 个） | 固定 `ubuntu:22.04`（glibc 2.35）基线构建（aarch64 需 arm64 构建机/runner；riscv64 用固定 riscv64 sysroot 在 x86_64 交叉编译），需 GTK3 / WebKitGTK 4.1 / libsoup3；不生成 deb/rpm/AppImage |
| Linux / WSL | 飞牛 fnOS `.fpk`：`x86_64`、`aarch64` 标准版 + 用户版（共 4 个） | 需 Linux + `fnpack`（签名）；Windows 原生当前不支持 |
| Linux / WSL | OpenWrt：`x86_64` / `aarch64_generic` 的 24.10 `.ipk`、25.12 `.apk`；MIPS `mips_24kc` / `mipsel_24kc` `.ipk` | SDK 矩阵与 MIPS `build-std` 在 Linux 构建；本地 `package-openwrt.py` 还支持 armv7/riscv64/loongarch64 等已有二进制架构 |
| Linux / WSL | Android APK：默认 `arm64-v8a`、`x86_64`；Android FFI `.so` | 需 JDK 17、Android SDK/NDK、`cargo-ndk` 与 FFI `.so`；可按工具链扩展 ABI |
| **Windows** | Windows 桌面 `.zip`：`x86_64`（`EasyTier-EUI-windows-x86_64-<ver>.zip`） | 仅桌面壳，不生成 headless / NSIS / MSI；需 MSVC + Tauri CLI；内含 `eui-boot-agent.exe` |
| Windows | Android APK：默认 `arm64-v8a`、`x86_64` | 通过 Android NDK/Gradle 交叉编译，需 JDK 17、SDK/NDK、`cargo-ndk` 与已有 FFI `.so`/`--ffi-dir` |
| **不可直接构建** | Linux 无头/桌面、fnOS `.fpk`、OpenWrt `.ipk/.apk` 的 Windows 原生交叉编译 | 当前脚本未接入 Windows 原生 Linux 交叉工具链，请使用 WSL/Linux；fnOS 需 Linux `fnpack` 签名 |
| 不可直接构建 | macOS 桌面 `.app` / `.zip` | 必须在 macOS 主机构建；Linux/Windows 的 `package-desktop.py` 会拒绝 macOS target |

## 环境要求

以下为本地打包所需的最低/推荐环境；GitHub Actions 各 workflow 的固定版本以
`.github/workflows/*.yml` 为准。

### 通用

| 项目 | 要求 |
|---|---|
| Python | Python 3.7+（本机与 CI 实测 3.12；WSL Ubuntu 26.04 为 3.14）；脚本只用标准库，无需 `pip install` |
| Node.js / npm | Node.js 20+（CI 使用 24；WSL 实测 22.22.1 可用）与 npm；用于构建 `frontend`（`frontend/dist/index.html` 已存在时可用 `--skip-frontend` 跳过） |
| Git / 网络 | 需要 Git；首次解析 Cargo/npm 依赖或下载 EasyTier core/FFI 需要网络，可配置 `GITHUB_PROXY`；Cargo 已缓存时可加 `--offline` |
| Rust | `rust/rust-toolchain.toml` 固定工具链 `1.100.1`（进入 `rust/` 时由 rustup 自动切换，也可 `rustup toolchain install 1.100.1`）；开发/门禁建议安装 `rustfmt`、`clippy` |

### Windows

- Windows 10/11 x64。
- Rust `1.100.1` + `x86_64-pc-windows-msvc` target。
- Visual Studio 2022 Build Tools（MSVC 14.44：`cl.exe`/`link.exe`）与 Windows 10/11 SDK（10.0.26100 头文件/库）；
  需把 MSVC/SDK 的 `bin`、`INCLUDE`、`LIB` 放入环境，或从 **x64 Native Tools Command Prompt for VS 2022** 运行。
- `package-desktop.py` 额外需要 Tauri 2 CLI，安装方式任选（推荐项目本地依赖，版本随项目锁定）：
  - 项目本地：`cd frontend && npm install -D @tauri-apps/cli@^2`，脚本会自动识别
    `frontend/node_modules/.bin/tauri.cmd`；
  - 全局：`npm install -g @tauri-apps/cli@^2`；
  - `npx` 临时调用：`npx --yes @tauri-apps/cli@^2`；
  - Cargo：`cargo install tauri-cli --locked`；
  - 或通过 `--tauri-bin` 显式指定。
  正式签名可选 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` + `signtool`（可用 `EUI_SIGNTOOL` 指定）。
- 所有 `.cmd` 入口已内置 `chcp 65001 >nul`，避免中文日志在 cmd 默认代码页（936 等）下乱码；
  若直接运行 `.py` 脚本，请先在终端执行 `chcp 65001` 或使用默认 UTF-8 的 Windows Terminal。

### Android

- JDK 17（`JAVA_HOME`）。
- Android SDK：`platforms;android-35`、`build-tools;35.0.0`，设置 `ANDROID_HOME`/`ANDROID_SDK_ROOT`
  （或由 `android-rust/local.properties` 的 `sdk.dir` 指定）。
- Android NDK `26.1.10909125`（`ANDROID_NDK_HOME`，或位于 `<sdk>/ndk/26.1.10909125`）。
- `cargo-ndk 4.1.2`；Rust `1.100.1` 的 Android targets：`aarch64-linux-android`、`x86_64-linux-android`
  （默认 ABI 为 `arm64-v8a`、`x86_64`）。
- `android-rust/app/src/main/jniLibs/<abi>/libeasytier_ffi.so` 已存在，或通过 `--ffi-dir` / CI FFI artifact 提供。
- `android-rust/release.keystore` 或环境变量 `APK_KEYSTORE_BASE64`（debug/release 打包均会校验 keystore）。
- 在 WSL/Git Bash 中打包需要 Linux 版 Android SDK/NDK 预编译工具链（`linux-x86_64`），并让
  `ANDROID_HOME`/`ANDROID_NDK_HOME` 指向 Linux 可用路径；只有 Windows 版 `local.properties` 路径时
  Gradle 会警告并回退到 `ANDROID_HOME`。

### Linux / WSL

- **Linux 无头版（musl 静态）**：Linux x64 或 WSL2；`bash`、Python 3、Node.js/npm、`build-essential`、
  `pkg-config`、`file`、`readelf`（binutils）。
  Rust `1.100.1` + musl target：`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`、
  `armv7-unknown-linux-musleabihf`、`riscv64gc-unknown-linux-musl`。
  x86_64 musl 需 `musl-tools`/`musl-gcc`；其余 musl 交叉架构需对应 musl C 编译器（例如 Zig 0.15
  `zig cc -target <triple>` 并通过 Cargo target linker + `CC_<target>`/`AR_<target>` 配置，或交叉 gcc）。
  无头包为静态通用包，不受构建机 glibc 影响，可在较新的 Ubuntu runner 上构建。
- **Linux 桌面版（Tauri 2，glibc 2.35 基线）**：支持 `x86_64-unknown-linux-gnu`、
  `aarch64-unknown-linux-gnu`（原生架构构建；aarch64 需 arm64 主机/runner）与
  `riscv64gc-unknown-linux-gnu`（x86_64 交叉编译；固定 Ubuntu 22.04 riscv64 sysroot，QEMU 仅用于
  构建阶段安装 sysroot 开发包，Rust/C 编译与链接均在 x86_64 执行），需在固定 `ubuntu:22.04` 基线
  镜像中构建（Docker + `.github/docker/rust-linux-desktop-2204.Dockerfile` /
  `.github/docker/rust-linux-desktop-riscv64.Dockerfile` + `tools/ci/run-linux-desktop-2204.sh`）。镜像内提供：
  - `glibc 2.35`（`getconf GNU_LIBC_VERSION` 与 riscv64 sysroot 均必须为 `2.35`，`package-desktop.py` 构建前强制校验）；
  - `GTK3`（`libgtk-3-dev`）、`WebKitGTK 4.1`（`libwebkit2gtk-4.1-dev`，Ubuntu 22.04 仓库版本 >= 2.40）、
    `libsoup3`（`libsoup-3.0-dev`）、`libayatana-appindicator3-dev`、`librsvg2-dev`、`libssl-dev`、
    `libxdo-dev`、`patchelf` 等 Tauri 2 Linux 依赖（riscv64 版本安装在固定 sysroot 内）；
  - Node.js 24 + `@tauri-apps/cli@^2` + Python 3 + binutils；riscv64 交叉镜像额外提供
    `gcc-riscv64-linux-gnu` / `g++-riscv64-linux-gnu` 与 sysroot 包装脚本。
  - 打包脚本对桌面二进制强制校验动态符号最高 `GLIBC_2.35`（`check_linux_binary.py --libc glibc`），
    `--skip-build` 复用已有产物时同样执行；该基线固化在脚本中，不提供 `--max-glibc` 等覆盖参数。
  - **最低支持范围**：Ubuntu 22.04+、Debian 12+ 等 `glibc >= 2.35` 且已安装 GTK3 / WebKitGTK 4.1
    （>= 2.40）/ libsoup3 的桌面发行版。Debian 10（glibc 2.28）没有 WebKitGTK 4.1，Tauri 2 桌面版
    无法运行，请使用 Linux 无头 musl 静态包 + 浏览器。

### 飞牛 fnOS

- Linux/WSL：`bash`、Python 3；签名需要 `fnpack` 与 `developer.key`/`developer.crt`（或
  `FN_DEVELOPER_KEY_BASE64`/`FN_DEVELOPER_CRT_BASE64`），否则输出无签名中间容器；Windows 不能执行 `fnpack` 签名。
- 构建时自动下载或复用 `easytier-linux-<arch>-<ver>.zip`，可用 `--et-core-dir`/`--et-zip` 指定本地缓存。

### OpenWrt

- Linux/WSL：`bash`、Python 3、Rust 对应 target 与交叉工具链（或 `--eui-bin` 复用已有 `eui` 二进制），
  无需安装 OpenWrt SDK 即可由 `package-openwrt.py` 直接打 `.ipk`；完整 24.10 ipk / 25.12 apk SDK 矩阵见
  `rust-openwrt.yml`。
- MIPS 目标（`mips_24kc`/`mipsel_24kc`）按 `rust-mips.yml` 使用独立 Rust `-Z build-std` 环境；本地另可用
  `--eui-bin` 传入已编译二进制。
- 源码静态校验/结构冒烟使用 Python 3 与 `bash`（`tools/ci/check-openwrt-sources.py`、`smoke-openwrt-ipk.sh`）。

## 统一版本配置

仓库根目录 [`version.env`](../../version.env) 是 Rust/新版打包脚本与新版 GitHub Actions 的发布版本唯一配置入口：

```dotenv
EUI_APP_VERSION=3.0        # 应用主版本号（前两段，格式 X.Y）
EUI_ET_VERSION=2.7.1       # EasyTier 内核版本（自动编码为第 3 段）
EUI_PRERELEASE=true        # 是否预发布（true 时所有平台产物都追加第 4 段时间戳；false 为正式版）
EUI_ANDROID_VERSION_CODE=2 # Android versionCode（兼容旧别名 EUI_VERSION_CODE / ANDROID_VERSION_CODE）
```

最终应用版本号由脚本自动生成，保持旧版四段格式以兼容旧新版本识别：

```text
<EUI_APP_VERSION>.<base36_6(EUI_ET_VERSION)>[-<分钟时间戳>]
```

- 第 3 段：EasyTier `x.y.z` 每段十进制转两位 base36（与 `version-util.sh -x` 一致），
  例如 `2.7.1` → `020701`；
- 第 4 段：`EUI_PRERELEASE=true` 时**所有平台产物**（Linux/Windows/macOS/Android/fnOS/OpenWrt/MIPS 等）
  统一追加分钟级 Unix 时间戳后 6 位（`$(date +%s) / 60 % 1000000`，沿用旧 `build-info.sh` 公式，
  兼容飞牛等系统版本号规范）；`false` 时不追加，所有产物输出正式版；
- `EUI_BUILD_VERSION` 不再是 `version.env` 配置项或用户覆盖项；仅由打包脚本内部注入 Rust/Gradle
  作为构建期环境变量。

说明：EasyTier 相关只需配置 `EUI_ET_VERSION` 一个值，其余自动派生：

- FFI 源码 git ref 固定使用 `v<EUI_ET_VERSION>`；
- FFI 实际版本在 Android 打包时自动从 `libeasytier_ffi.so`（或同目录 `BUILD_INFO.txt`）识别，用于与
  `EUI_ET_VERSION` 做兼容校验、通过 `EUI_FFI_VERSION` 编译期注入 `eui-et-ffi` 并写入 `BUILD_INFO.txt`。

优先级：**命令行参数 > 环境变量 > `version.env`**（生成最终版本号时无需再回退源码常量）。

- 修改 `version.env` 后，本地脚本与 `rust-build.yml` / `rust-fnos.yml` / `rust-mips.yml` /
  `rust-android.yml` / `build-ffi.yml` 全部使用同一组应用版本、ET 版本与预发布状态；
- 也可临时覆盖：`EUI_APP_VERSION=... EUI_ET_VERSION=... EUI_PRERELEASE=...`，或使用
  `version_info.py` 参数 `--app-version` / `--et-version` / `--prerelease` / `--version`；
  各打包脚本同样接受 `--version`（完整版本号覆盖）与 `--et-version`；
- 旧 Python 版本构建（`build-info.sh` / `build.yml` / `build-android.yml`）仍按原 `CHANGELOG.md` +
  远端 tag 逻辑决定灰度/预发布，不受本配置影响；
- `python3 tools/package/version_info.py` / `tools\package\package.cmd info` 可查看解析结果；
- `--github-output` 供 Actions 读取输出，`--get et_version` 可读取单个字段。

### 版本字段说明（`version_info.py` 输出）

`version_info.py` / `package.cmd info` 输出以下字段，语义不同、不应强行取相同值：

| 字段 | 含义 / 格式 | 取值规则与用途 |
|---|---|---|
| `version` | 自动生成的最终应用版本号（如 `3.0.020701-123456` 或正式版 `3.0.020701`） | 命令行 `--version` 完整覆盖 > 由 `app_version`、`et_version`、`prerelease` 生成；用于产物文件名、Rust `build_version`、APK `versionName`、fnOS manifest、`BUILD_INFO.txt` |
| `app_version` | 应用主版本号（如 `3.0`） | 命令行 `--app-version` > `EUI_APP_VERSION` > `version.env`；参与最终 `version` 生成 |
| `et_version` | EasyTier 内核版本（如 `2.7.1`） | 命令行 `--et-version` > `EUI_ET_VERSION`/`ET_VER` > `version.env`；用于第 3 段编码、core 下载、FFI 源码 ref `v<et_version>`、FFI 版本兼容校验与 `BUILD_INFO.txt` |
| `prerelease` | 是否预发布（`true`/`false`） | 命令行 `--prerelease` > `EUI_PRERELEASE` > `version.env`；`true` 时所有平台产物版本带第 4 段时间戳并在 GitHub Release 标记 prerelease，`false` 为正式版 |
| `android_version_code` | Android 整数 `versionCode`（如 `2`） | 命令行 `--version-code` / `--android-version-code` > `EUI_ANDROID_VERSION_CODE`（兼容旧别名 `EUI_VERSION_CODE` / `ANDROID_VERSION_CODE`）> `version.env`；必须是正整数且随发布递增，与字符串 `version` 语义独立，不能取相同值 |

> `ffi_version` 不是用户配置项：Android 打包脚本从内置 `libeasytier_ffi.so` 自动识别（通常形如
> `<et_version>-<commit8>-<YYYYMMDD>`），并校验其与 `et_version` 前缀兼容，再注入 Rust 构建与 `BUILD_INFO.txt`。

## 脚本与产物

| 目标 | 核心脚本 | 入口 | 主要产物 | 对应 workflow |
|---|---|---|---|---|
| Android | `package-android.py` | `package-android.sh` / `.cmd` | APK（arm64-v8a/x86_64）+ 兼容别名 | `rust-android.yml` |
| Windows / macOS / Linux 桌面壳（唯一正式产物） | `package-desktop.py` | `package-desktop.sh` / `.cmd` | Windows `EasyTier-EUI-windows-x86_64-<ver>.zip`（`EasyTier-EUI/eui-desktop.exe` + `eui-boot-agent.exe` + `core/`）；macOS `EasyTier-EUI-macos-<arm64\|x64>-<ver>.zip`（顶层 `EasyTier-EUI.app`，含 `Contents/MacOS/eui-boot-agent` 与 `Contents/Resources/core/`）；Linux `EasyTier-EUI-linux-<x86_64\|aarch64\|riscv64>-<ver>.tar.gz`（顶层 `EasyTier-EUI/`，含 `eui-desktop` + `eui-boot-agent` + `core/`，固定 Ubuntu 22.04 / glibc 2.35 基线） | `rust-build.yml` |
| Linux 无头 | `package-linux.py` | `package-linux.sh` / `.cmd` | 单一 musl 静态通用包：`EasyTier-EUI-linux-headless-<x86_64\|aarch64\|armv7\|riscv64>-<ver>.tar.gz`（含 `eui` + 内置 `core/`） | `rust-build.yml` |
| 飞牛 fnOS | `package-fnos.py` | `package-fnos.sh` / `.cmd` | `EasyTier-EUI-fnos-<arch>-<ver>.fpk` / `EasyTier-EUI.User-fnos-<arch>-<ver>.fpk`（共享同一份相对路径前端） | `rust-fnos.yml` |
| OpenWrt | `package-openwrt.py` | `package-openwrt.sh` / `.cmd` | `EasyTier-EUI_<ver>_<arch>.ipk`（内嵌前端）+ `EasyTier-EUI-luci-app-easytier-eui_*.ipk`（JS view）+ 可选 `EasyTier-EUI-app-meta-easytier-eui_*.ipk` | `rust-mips.yml` / `rust-openwrt.yml` / `rust-ci.yml` |

> 说明：Windows/macOS 已移除本地 headless 开发包脚本，仅保留 `package-desktop.py` 桌面产物；Linux 桌面同样由 `package-desktop.py` 产出，无头版由 `package-linux.py` 产出；`package.sh` / `package.cmd` 的 `windows` / `macos` 目标会提示改用 `desktop`。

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
tools\package\package-android.cmd --version 3.0.020701-123456 --et-version 2.7.1 --ffi-dir path\to\ffi-libs
```

```bash
bash tools/package/package-android.sh --offline --build-type release
bash tools/package/package-android.sh --build-type both --ffi-dir /path/to/ffi-libs
```

### Tauri 桌面壳（Windows / macOS / Linux，唯一产物）

```bash
bash tools/package/package-desktop.sh --target x86_64-pc-windows-msvc
bash tools/package/package-desktop.sh --target x86_64-apple-darwin
bash tools/package/package-desktop.sh --target aarch64-apple-darwin
# Linux 桌面必须在固定 Ubuntu 22.04（glibc 2.35）镜像内构建：
bash tools/ci/run-linux-desktop-2204.sh --target x86_64-unknown-linux-gnu --out-dir artifacts/desktop-linux
# aarch64 需在 arm64 主机/runner（或对应架构 Docker）执行：
bash tools/ci/run-linux-desktop-2204.sh --target aarch64-unknown-linux-gnu --out-dir artifacts/desktop-linux-arm64
# riscv64 在 x86_64 上用固定 riscv64 sysroot 交叉编译（自动切换交叉镜像）：
bash tools/ci/run-linux-desktop-2204.sh --target riscv64gc-unknown-linux-gnu --out-dir artifacts/desktop-linux-riscv64
python3 tools/package/package-desktop.py --skip-build --bundle-dir path/to/bundle --out-dir artifacts/desktop
```

- 依赖 Tauri CLI，按以下优先级查找：
  1. `--tauri-bin` 或环境变量 `EUI_TAURI_BIN`；
  2. 项目本地依赖 `frontend/node_modules/.bin/tauri`（推荐）：
     ```bash
     cd frontend
     npm install -D @tauri-apps/cli@^2
     ```
  3. PATH 中的 `tauri` / `cargo tauri` / `npx --yes @tauri-apps/cli@^2`；
  4. 也可全局安装：`npm install -g @tauri-apps/cli@^2` 或 `cargo install tauri-cli --locked`。
- 自动把统一版本号规范为合法 semver（`3.0.020701-123456` → `3.0.20701-123456`）传给 Tauri config，
  产物文件名与 `BUILD_INFO.txt` 仍保留统一应用版本；
- 前端通过 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1` 内嵌进 `eui`，编译时启用
  `serve,core-host,embed-frontend,desktop` features（内嵌 `product_variant=desktop`）；
  产物统一命名并写入 `BUILD_INFO.txt` / `checksums.txt` / `artifact-sizes.json`；
- 桌面版随主程序一起构建并打包 `eui-boot-agent`（`cargo build -p eui-boot-agent --release --no-default-features`），
  也可用 `--agent-bin` 复用已有二进制；`--skip-build` 时从 target 目录查找或要求显式传入 `--agent-bin`。
  产物结构：Windows zip 为 `EasyTier-EUI/eui-boot-agent.exe`，Linux tar.gz 为 `EasyTier-EUI/eui-boot-agent`，
  macOS app 为 `EasyTier-EUI.app/Contents/MacOS/eui-boot-agent`；打包后校验文件存在、非空与可执行位；
  绿色版移动目录后需在 STUN 页重新开启开机自启；
- 默认按 `et_version` 下载对应平台的 EasyTier release zip，并一起打包 `easytier-core` / `easytier-cli`
  （Windows 另含 `Packet.dll`、`wintun.dll`、`WinDivert64.sys`，排除体积较大的 `easytier-web*`）；
  可用 `--et-core-dir` / `--et-zip`（或 `ET_CORE_DIR` / `ET_ZIP`）复用本地缓存，`--skip-et-core` 可显式关闭内置；
  产物 `BUILD_INFO.txt` 写入 `eui_core=bundled|external`；
- Windows 不生成 NSIS/MSI 或 headless 包；仅输出绿化 zip
  `EasyTier-EUI-windows-x86_64-<ver>.zip`（`EasyTier-EUI/eui-desktop.exe` + `EasyTier-EUI/core/` + README + BUILD_INFO，
  不附带 `eui.exe`/`data/frontend`）。自更新下载该 zip，由生成的 `upgrade.bat` 等待旧进程退出后替换当前
  可执行文件与 `eui-boot-agent.exe`、同步 `_update/core/` 下的内置 core 并重启；`TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` 非空时用
  `signtool` 对 exe 与 agent 做 Authenticode 签名（可用 `EUI_SIGNTOOL` 指定 signtool 路径），否则 `signing=unsigned-preview`；
- macOS 不生成 DMG 或 headless 包；仅输出 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`，
  顶层为 `EasyTier-EUI.app`，内置 core 通过 Tauri `bundle.resources` 放入 `Contents/Resources/core/`
  （在签名前拷贝，ad-hoc 预览签名与正式 Apple 签名均覆盖该目录）；使用
  `ditto -c -k --keepParent --sequesterRsrc` 打包以保留可执行位、符号链接与签名，
  打包后立即 `ditto -x -k` 回环解压并校验可执行位、内置 core 与 `codesign --verify --deep --strict`。
  未配置 Apple 签名身份时自动执行 `codesign --force --deep --sign -`（ad-hoc）后再校验/打包，
  `BUILD_INFO` 标注 `signing=unsigned-preview`；配置 `APPLE_*` 时由 Tauri 使用正式签名/公证凭据；
  打包脚本把 `eui-boot-agent` 放入 `EasyTier-EUI.app/Contents/MacOS/`，正式签名构建会重新 `codesign --deep`；
  桌面端优先读取 `<base>/core` 中用户安装/切换的 core，缺失时回退读取 `.app/Contents/Resources/core`；
- macOS 自更新按桌面 variant 选择 `macos-<aarch64|x86_64>` 资产，下载 zip 后以 `ditto -x -k` 解压到应用同目录
  临时目录，校验可执行位与 `codesign --verify --deep --strict`，再由外部辅助脚本退出后整包替换
  `EasyTier-EUI.app`、验签失败回滚并重启；日志写入 `<base>/logs/app.log`；
- Linux（`x86_64` / `aarch64` / `riscv64`）：固定 `ubuntu:22.04`（glibc 2.35）基线，不生成 deb/rpm/AppImage；
  x86_64/aarch64 在对应架构镜像内原生构建，riscv64 在 x86_64 镜像内使用固定 Ubuntu 22.04 riscv64
  sysroot 交叉编译（QEMU 仅用于构建 sysroot 阶段）；输出 `EasyTier-EUI-linux-<arch>-<ver>.tar.gz`，
  顶层 `EasyTier-EUI/`（`eui-desktop` + `eui-boot-agent` + `core/` + `README.txt` + `BUILD_INFO.txt`），并对归档做回环解压校验。
  打包脚本在构建前校验构建环境 `glibc == 2.35`，在打包前后强制校验 `eui-desktop` 动态符号最高
  `GLIBC_2.35`（`check_linux_binary.py --libc glibc`，基线固化不可覆盖，`--skip-build` 复用产物时同样执行）；
- Release 资产键映射：`EasyTier-EUI-windows-x86_64-<ver>.zip` → `windows-x86_64`；
  `EasyTier-EUI-macos-arm64-<ver>.zip` → `macos-aarch64`（并保留通用键 `macos-arm64`）；
  `EasyTier-EUI-macos-x64-<ver>.zip` → `macos-x86_64`（并保留通用键 `macos-x64`）；
  `EasyTier-EUI-linux-<x86_64|aarch64|riscv64>-<ver>.tar.gz` → `linux-<x86_64|aarch64|riscv64>`；
  `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz` → `linux-headless-<arch>`（并保留兼容别名
  `linux-musl-<arch>`）；历史 `EasyTier-EUI-linux-glibc-<arch>-<ver>.tar.gz` 仍映射到 `linux-<arch>`；
  fnOS/Android 保持 `fnos-<arch>`/`android-<arch>`。
  下载页：Windows/macOS 交付桌面 zip；Linux 桌面交付 `EasyTier-EUI-linux-<arch>-*.tar.gz`，
  无头交付 `EasyTier-EUI-linux-headless-<arch>-*.tar.gz`；旧前端请求 `platform=linux` 仍对应桌面包、
  `platform=linux-musl` 兼容映射到无头包（选内置配置时合并后重打 tar.gz）。
  自更新按编译期 `product_variant=desktop|headless` 选资产：Linux 桌面只选 `linux-<arch>`，Linux 无头只选
  `linux-headless-<arch>`/`linux-musl-<arch>`，避免桌面与无头互相下载；Linux 桌面/无头都使用 tar.gz +
  生成的 `upgrade.sh`（桌面替换 `eui-desktop` 与 `eui-boot-agent` 并同步 `core/`，无头替换 `eui` 并同步 `core/`）；
  OpenWrt 由 opkg/apk 管理，应用内更新提示使用包管理器。

### Linux 无头（musl 静态，四架构）与 Linux 桌面（x86_64 / aarch64 / riscv64 glibc 2.35）

```bash
# Linux 无头：单一 musl 静态通用包
bash tools/package/package-linux.sh --arch x86_64
bash tools/package/package-linux.sh --arch aarch64 --target aarch64-unknown-linux-musl
bash tools/package/package-linux.sh --arch armv7
bash tools/package/package-linux.sh --arch riscv64
# Linux 桌面：固定 Ubuntu 22.04 镜像内构建（本机需 Docker；aarch64 需 arm64 主机/runner）
bash tools/ci/run-linux-desktop-2204.sh --target x86_64-unknown-linux-gnu --out-dir artifacts/desktop-linux
bash tools/ci/run-linux-desktop-2204.sh --target aarch64-unknown-linux-gnu --out-dir artifacts/desktop-linux-arm64
bash tools/ci/run-linux-desktop-2204.sh --target riscv64gc-unknown-linux-gnu --out-dir artifacts/desktop-linux-riscv64
```

- Linux 无头版不再区分 glibc/musl，也不再接受 `--libc` / `--max-glibc` 参数；四个架构
  （x86_64/aarch64/armv7/riscv64）各产出一个 `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`，
  `BUILD_INFO` 标注 `variant=headless`、`product_variant=headless`、`libc=musl`。
- Linux 桌面版支持 `x86_64` / `aarch64` / `riscv64`，产物 `EasyTier-EUI-linux-<arch>-<ver>.tar.gz`（默认不带 `headless`），
  `BUILD_INFO` 标注 `product_variant=desktop`、`linux_glibc_baseline=2.35`；riscv64 使用固定 riscv64 sysroot
  交叉编译，仍通过相同的 glibc 2.35 符号上限与回环解压校验。
- **最低 glibc 基线是项目固定值，不是构建参数**：桌面版固定 `ubuntu:22.04`（glibc 2.35），
  构建前由 `package-desktop.py` 校验 `getconf GNU_LIBC_VERSION == 2.35`，否则直接失败并提示使用
  `tools/ci/run-linux-desktop-2204.sh`；无论是否 `--skip-build`，打包前都强制执行
  `check_linux_binary.py <eui-desktop> --libc glibc`，发现最高符号版本 > `GLIBC_2.35` 即失败。
  脚本不提供 `--max-glibc` 等覆盖开关；`check_linux_binary.py --libc glibc` 的上限同样固定在脚本内。
  原因：Tauri 2 桌面版需要 GTK3、WebKitGTK 4.1（>= 2.40）和 libsoup3，Ubuntu 22.04+ / Debian 12+
  满足；Debian 10 只有 glibc 2.28 且没有 WebKitGTK 4.1，只能使用无头 musl 静态包 + 浏览器。
- 默认按 `et_version` 下载对应平台 EasyTier core（Linux 为 musl 静态 `easytier-core` / `easytier-cli`），
  放入包内 `core/`（`--et-core-dir` / `--et-zip` 复用本地缓存，`--skip-et-core` 或 `EUI_BUNDLE_CORE=0` 关闭内置）。
  桌面与无头自更新均由生成的 `upgrade.sh` 同时替换主程序（`eui-desktop` / `eui`）并同步 `_update/core/`；
  桌面版同时替换 `eui-boot-agent`；
  桌面版 `eui-desktop` 无参数重启，无头版 `eui` 以 `serve` 参数重启。
- 无头 `eui serve` 启动后会在日志输出访问地址与终端二维码；默认监听 `127.0.0.1:5666`（端口被占用直接失败退出，需随机端口时显式设置 `EUI_PORT=0`），需要手机等局域网设备扫码访问时配置
  `EUI_HOST=0.0.0.0`（或 `eui.toml [server].host`）并注意访问密码与防火墙。桌面版默认监听 `127.0.0.1:5666`，
  固定端口被占用自动回退随机端口，并可用 `EUI_DESKTOP_HTTP_PORT` / `EUI_DESKTOP_HTTP_HOST` 覆盖。
- 停止：无头 `./eui stop`（仅停止 HTTP 服务进程，不停止已运行组网实例；未运行幂等返回成功）；
  桌面 `./eui-desktop stop`（仅退出桌面 UI，不停止组网）；也可使用 `Ctrl+C` / 系统进程管理或 `kill -TERM`。
- `package-linux.py` 默认调用 `tools/ci/check_linux_binary.py <eui>`（musl 模式）：必须静态链接且无动态
  `NEEDED`、禁止 GTK/WebKit/glibc 等依赖；非 Linux 环境缺少 `file`/`readelf` 时需显式
  `--skip-binary-check`（不建议）。
- `EasyTier-EUI-linux-headless-riscv64-<ver>` 由 `package-linux.py` 在 `RUSTFLAGS` 中追加
  `-C target-feature=+crt-static`（并保留 CI 的 `-D warnings`），同时 `rust/.cargo/config.toml`
  为直接 `cargo` 构建提供相同 target rustflags（该 target 默认不启用 `crt-static`，否则会动态依赖
  `/lib/ld-musl-riscv64.so.1`）；其余 musl 目标默认静态链接。

### 飞牛 fnOS

```bash
# 统一入口：构建内嵌前端的 eui cgi（标准/用户版共享同一份前端）+ 下载/复用 ET core + 版本注入 + 打包
bash tools/package/package-fnos.sh --appname EasyTier-EUI --arch x86_64
bash tools/package/package-fnos.sh --appname both --arch aarch64 --sign-mode unsigned
# 标准版与用户版共享同一份相对路径前端目录（默认 frontend/dist）
bash tools/package/package-fnos.sh --appname both --arch x86_64 \
  --frontend-dist frontend/dist
```

默认使用 `--features cgi,embed-frontend`，`--appname both` 时标准版/用户版共享同一份内嵌前端二进制，包内不再包含
`app/frontend` 外置目录；`--eui-bin` / `--user-eui-bin` 可复用已有内嵌二进制（须对应启用了 `embed-frontend`）。

`--sign-mode auto`：Linux 下存在 `developer.key`/`developer.crt`（或 `FN_DEVELOPER_KEY_BASE64`/
`FN_DEVELOPER_CRT_BASE64`）时调用 `fnpack` 签名，否则输出无签名中间容器；Windows 下可直接输出
无签名容器用于本地验证。

### OpenWrt

```bash
bash tools/package/package-openwrt.sh --arch x86_64 --include-meta
bash tools/package/package-openwrt.sh --arch x86_64 --skip-et-core --include-meta
bash tools/package/package-openwrt.sh --eui-bin path/to/eui --arch mips_24kc --skip-build --skip-frontend
```

默认使用 `--features serve,embed-frontend` 把前端编译进 `eui`，包内不复制 `data/frontend`；
包源码直接复用仓库 `openwrt/`（`eui` init/config、`luci-app-easytier-eui` 客户端 JS view、
`easytier-core` 源码包、`istore/app-meta-easytier-eui` 元包）。默认产出 `EasyTier-EUI_<ver>_<arch>.ipk` + `EasyTier-EUI-luci-app-easytier-eui_*.ipk`
两个 ipk；`--include-meta` 额外产出 `EasyTier-EUI-app-meta-easytier-eui_*.ipk`。默认按 `EUI_ET_VERSION`
下载并内置 `easytier-core` / `easytier-cli` 到 `/opt/easytier-eui/core/`；`--et-core-dir` / `--et-zip` 可复用本地缓存，
`--skip-et-core` 可生成依赖外部 `easytier-core` 包的精简包（`Depends: libc, easytier-core`，init 保留 `/usr/bin` 软链接回退）。
SDK 构建等效通过 `EUI_BUNDLE_CORE=1`（默认，配合 `EUI_ET_CORE_DIR`）或 `EUI_BUNDLE_CORE=0` 控制。
本地结构/API 冒烟：`bash tools/ci/smoke-openwrt-ipk.sh <eui-ipk> [luci-ipk] [meta-ipk]`（可设 `EUI_EXPECT_BUNDLED_CORE=1` 强制校验内置核心）；
源码静态校验：`python3 tools/ci/check-openwrt-sources.py`。

## GitHub Actions

- `.github/workflows/rust-build.yml`：先解析统一版本、构建一次前端，再按平台矩阵构建 Linux 4 个无头 musl 包
  （`package-linux.sh`，Ubuntu 24.04 / Ubuntu 24.04 arm，x86_64 运行 `smoke-linux-eui.sh` 冒烟）与 Tauri 桌面
  6 个包（Windows x64、macOS x64/arm64、Linux x86_64/aarch64/riscv64，`package-desktop.py`）；Linux 桌面通过
  `.github/docker/rust-linux-desktop-2204.Dockerfile` / `.github/docker/rust-linux-desktop-riscv64.Dockerfile`
  + `tools/ci/run-linux-desktop-2204.sh` 在固定 Ubuntu 22.04（glibc 2.35）容器内构建（riscv64 使用固定
  riscv64 sysroot 交叉编译），安装 GTK3 / WebKitGTK 4.1 / libsoup3 等依赖，并强制执行
  `check_linux_binary.py --libc glibc` 校验；无头 musl 包不受构建机 glibc 影响；Windows/macOS 仅构建
  桌面 zip，不提供 headless 包或 Win7 包；另含 tag/手动触发的 `release` 汇总发布作业；并调用
  `rust-mips.yml`、`rust-fnos.yml`、`rust-android.yml`；
- `.github/workflows/rust-fnos.yml`：构建统一前端（`dist`），标准版与用户版共享；以
  `cgi,embed-frontend` 构建内嵌前端的 `eui` 后调用 `package-fnos.sh --appname both`，解码
  `FN_DEVELOPER_KEY_BASE64` / `FN_DEVELOPER_CRT_BASE64` 并自动签名；
- `.github/workflows/rust-mips.yml`：保留 `-Z build-std` 的 MIPS 编译步骤（先构建前端并启用
  `serve,embed-frontend`），打包统一调用 `package-openwrt.sh`；
- `.github/workflows/rust-openwrt.yml`：24.10 ipk / 25.12 apk × x86_64 / aarch64_generic SDK 矩阵构建；
- `.github/workflows/rust-ci.yml`：`openwrt-static` 静态校验 + `openwrt-package-smoke` 本地 ipk 结构/嵌入前端 API 冒烟；
  `linux-build-smoke` 对 x86_64/aarch64 musl 构建并校验静态链接（glibc 2.28 门禁已移除）；
- `.github/workflows/rust-android.yml`：`version-info` 解析版本 → `build-ffi.yml` 按
  `et_version` 推导 `v<et_version>` 构建双 ABI FFI 并校验源码版本 → `package-android.sh` 自动识别 FFI 实际版本后打包 APK。

各 workflow 可通过 `workflow_dispatch` / `workflow_call` 输入覆盖 `version.env` 对应值：
`rust-build.yml` 支持 `app_version`、`et_version`、`prerelease`（完整版本号由脚本自动生成，不提供外部覆盖输入）；
其余复用 workflow 支持 `version` / `et_version`（`rust-android.yml` 还支持 `android_version_code` 与 `build_type`；
`build-ffi.yml` 仅接收 `et_version` 并自动推导源码 ref）；未传时自动读取 `version.env`。

已知限制：

- Linux 桌面支持 `x86_64` / `aarch64` / `riscv64`，固定在 Ubuntu 22.04（glibc 2.35）基线构建并通过符号上限校验；
  aarch64 需 arm64 构建机/runner，riscv64 需 Docker + QEMU 构建固定 riscv64 sysroot（或手动提供等价交叉 sysroot）；在更高 glibc 构建机直接构建会被 `package-desktop.py` 拒绝。
  Debian 10（glibc 2.28）请使用无头 musl 静态包；
- Linux 无头版为 musl 静态通用包，不再提供 glibc 无头包；无头/桌面资产键分别为
  `linux-headless-<arch>` 与 `linux-<arch>`，旧 `linux-musl-<arch>` 请求仅作兼容映射；
- 桌面壳缺少签名/公证凭据时只产出 `unsigned-preview` 预览包；
- `.github/docker/rust-glibc228.Dockerfile`、`tools/ci/run-linux-glibc228.sh`、`tools/ci/build-linux-glibc228.sh`、
  `tools/ci/install-glibc-cross.sh` 为历史遗留文件，当前 workflow 已不再引用。
