# EasyTier-EUI 统一打包脚本

本地与 GitHub Actions 共用同一套脚本，所有目标由 `tools/package/package-*.py` 实现核心逻辑，
`.sh` / `.cmd` 只是薄入口。

## 各宿主平台构建范围

| 构建宿主 | 可构建产物 | 说明 |
|---|---|---|
| **Linux / WSL** | Linux headless `tar.gz`：`glibc` / `musl` × `x86_64` / `aarch64` / `armv7` / `riscv64`（共 8 个） | glibc 2.28 基线须在固定 Debian 10.13 容器/rootfs 中构建；musl 为静态链接，需对应交叉工具链 |
| Linux / WSL | 飞牛 fnOS `.fpk`：`x86_64`、`aarch64` 标准版 + 用户版（共 4 个） | 需 Linux + `fnpack`（签名）；Windows 原生当前不支持 |
| Linux / WSL | OpenWrt：`x86_64` / `aarch64_generic` 的 24.10 `.ipk`、25.12 `.apk`；MIPS `mips_24kc` / `mipsel_24kc` `.ipk` | SDK 矩阵与 MIPS `build-std` 在 Linux 构建；本地 `package-openwrt.py` 还支持 armv7/riscv64/loongarch64 等已有二进制架构 |
| Linux / WSL | Android APK：默认 `arm64-v8a`、`x86_64`；Android FFI `.so` | 需 JDK 17、Android SDK/NDK、`cargo-ndk` 与 FFI `.so`；可按工具链扩展 ABI |
| **Windows** | Windows 桌面 `.zip`：`x86_64`（`EasyTier-EUI-windows-x86_64-<ver>.zip`） | 仅桌面壳，不生成 headless / NSIS / MSI；需 MSVC + Tauri CLI |
| Windows | Android APK：默认 `arm64-v8a`、`x86_64` | 通过 Android NDK/Gradle 交叉编译，需 JDK 17、SDK/NDK、`cargo-ndk` 与已有 FFI `.so`/`--ffi-dir` |
| **不可直接构建** | Linux glibc/musl、fnOS `.fpk`、OpenWrt `.ipk/.apk` 的 Windows 原生交叉编译 | 当前脚本未接入 Windows 原生 Linux 交叉工具链，请使用 WSL/Linux；fnOS 需 Linux `fnpack` 签名 |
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
- `package-desktop.py` 额外需要 Tauri 2 CLI（`tauri`、`cargo tauri` 或 `npx @tauri-apps/cli@^2`，也可用
  `--tauri-bin` 指定）；正式签名可选 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` + `signtool`（可用 `EUI_SIGNTOOL` 指定）。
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

- Linux x64 或 WSL2；`bash`、Python 3、Node.js/npm、`build-essential`、`pkg-config`、`file`、`readelf`（binutils）。
- Rust `1.100.1` + 对应 Linux target：
  `x86_64-unknown-linux-{gnu,musl}`、`aarch64-unknown-linux-{gnu,musl}`、
  `armv7-unknown-linux-{gnueabihf,musleabihf}`、`riscv64gc-unknown-linux-{gnu,musl}`。
- x86_64 musl 需 `musl-tools`/`musl-gcc`；其余 musl 交叉架构需对应 musl C 编译器（例如 Zig 0.15
  `zig cc -target <triple>` 并通过 Cargo target linker + `CC_<target>`/`AR_<target>` 配置，或交叉 gcc）；
  glibc 交叉架构可用 `gcc-aarch64-linux-gnu`、`gcc-arm-linux-gnueabihf`、`gcc-riscv64-linux-gnu`。
- **glibc 2.28 发布基线**：CI 使用固定标签的 Debian 10.13 容器（glibc 2.28）构建，需要 Docker +
  `.github/docker/rust-glibc228.Dockerfile` + `tools/ci/run-linux-glibc228.sh`；容器内会校验
  `getconf GNU_LIBC_VERSION` 必须为 2.28。本地可用独立 Debian 10 WSL/rootfs 直接运行
  `tools/ci/build-linux-glibc228.sh` 加速，但正式发布仍以 CI 容器门禁为准；在 Ubuntu 26.04 等
  本机 glibc 上直接构建仅供验证，需显式 `--skip-binary-check`（或 `--max-glibc`），不能标为
  glibc 2.28 发布产物。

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
| Windows / macOS 桌面壳（唯一正式产物） | `package-desktop.py` | `package-desktop.sh` / `.cmd` | Windows `EasyTier-EUI-windows-x86_64-<ver>.zip`（内含 `EasyTier-EUI/eui-desktop.exe`）；macOS `EasyTier-EUI-macos-<arm64\|x64>-<ver>.zip`（顶层 `EasyTier-EUI.app`） | `rust-build.yml` |
| Linux | `package-linux.py` | `package-linux.sh` / `.cmd` | 每架构 glibc/musl 各一包：`EasyTier-EUI-linux-<glibc\|musl>-<x86_64\|aarch64\|armv7\|riscv64>-<ver>.tar.gz` | `rust-build.yml` |
| 飞牛 fnOS | `package-fnos.py` | `package-fnos.sh` / `.cmd` | `EasyTier-EUI-fnos-<arch>-<ver>.fpk` / `EasyTier-EUI.User-fnos-<arch>-<ver>.fpk`（用户版使用独立 `dist-user` 前端） | `rust-fnos.yml` |
| OpenWrt | `package-openwrt.py` | `package-openwrt.sh` / `.cmd` | `EasyTier-EUI_<ver>_<arch>.ipk`（内嵌前端）+ `EasyTier-EUI-luci-app-easytier-eui_*.ipk`（JS view）+ 可选 `EasyTier-EUI-app-meta-easytier-eui_*.ipk` | `rust-mips.yml` / `rust-openwrt.yml` / `rust-ci.yml` |

> 说明：Windows/macOS 已移除本地 headless 开发包脚本，仅保留 `package-desktop.py` 桌面产物；`package.sh` / `package.cmd` 的 `windows` / `macos` 目标会提示改用 `desktop`。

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

### Tauri 桌面壳（Windows / macOS，唯一产物）

```bash
bash tools/package/package-desktop.sh --target x86_64-pc-windows-msvc
bash tools/package/package-desktop.sh --target x86_64-apple-darwin
bash tools/package/package-desktop.sh --target aarch64-apple-darwin
python3 tools/package/package-desktop.py --skip-build --bundle-dir path/to/bundle --out-dir artifacts/desktop
```

- 依赖 Tauri CLI（`tauri`、`cargo tauri` 或 `npx @tauri-apps/cli@^2`，也可用 `--tauri-bin` 指定）；
- 自动把统一版本号规范为合法 semver（`3.0.020701-123456` → `3.0.20701-123456`）传给 Tauri config，
  产物文件名与 `BUILD_INFO.txt` 仍保留统一应用版本；
- 前端通过 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1` 内嵌进 `eui`，编译时启用
  `serve,core-host,embed-frontend,desktop` features（内嵌 `product_variant=desktop`）；
  产物统一命名并写入 `BUILD_INFO.txt` / `checksums.txt` / `artifact-sizes.json`；
- Windows 不生成 NSIS/MSI 或 headless 包；仅输出绿化 zip
  `EasyTier-EUI-windows-x86_64-<ver>.zip`（`EasyTier-EUI/eui-desktop.exe` + README + BUILD_INFO，
  不附带 `eui.exe`/`data/frontend`）。自更新下载该 zip，由生成的 `upgrade.bat` 等待旧进程退出后替换当前
  可执行文件并重启；`TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` 非空时用 `signtool` 对 exe 做 Authenticode 签名
  （可用 `EUI_SIGNTOOL` 指定 signtool 路径），否则 `signing=unsigned-preview`；
- macOS 不生成 DMG 或 headless 包；仅输出 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`，
  顶层为 `EasyTier-EUI.app`，使用 `ditto -c -k --keepParent --sequesterRsrc` 打包以保留可执行位、符号链接与签名，
  打包后立即 `ditto -x -k` 回环解压并校验可执行位与 `codesign --verify --deep --strict`。
  未配置 Apple 签名身份时自动执行 `codesign --force --deep --sign -`（ad-hoc）后再校验/打包，
  `BUILD_INFO` 标注 `signing=unsigned-preview`；配置 `APPLE_*` 时由 Tauri 使用正式签名/公证凭据；
- macOS 自更新按桌面 variant 选择 `macos-<aarch64|x86_64>` 资产，下载 zip 后以 `ditto -x -k` 解压到应用同目录
  临时目录，校验可执行位与 `codesign --verify --deep --strict`，再由外部辅助脚本退出后整包替换
  `EasyTier-EUI.app`、验签失败回滚并重启；日志写入 `<base>/logs/app.log`；
- Release 资产键映射：`EasyTier-EUI-windows-x86_64-<ver>.zip` → `windows-x86_64`；
  `EasyTier-EUI-macos-arm64-<ver>.zip` → `macos-aarch64`（并保留通用键 `macos-arm64`）；
  `EasyTier-EUI-macos-x64-<ver>.zip` → `macos-x86_64`（并保留通用键 `macos-x64`）；
  Linux `EasyTier-EUI-linux-<glibc|musl>-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz` → `linux-<x86_64|aarch64|armv7|riscv64>` /
  `linux-musl-<x86_64|aarch64|armv7|riscv64>`；fnOS/Android 保持 `fnos-<arch>`/`android-<arch>`。
  下载页：Windows/macOS 直接交付桌面 zip，Linux 直接交付 tar.gz（选内置配置时合并后重打 tar.gz）；
  自更新按编译期 `product_variant=desktop|headless` 选资产（Windows/macOS 仅桌面版，Linux 仅无头版），
  Linux 无头版使用 tar.gz + 生成的 `upgrade.sh`；OpenWrt 由 opkg/apk 管理，应用内更新提示使用包管理器。

### Linux（正式发布，仅无头版）

```bash
bash tools/package/package-linux.sh --arch x86_64 --libc musl
bash tools/package/package-linux.sh --arch aarch64 --libc glibc --target aarch64-unknown-linux-gnu
bash tools/package/package-linux.sh --arch armv7 --libc musl
bash tools/package/package-linux.sh --arch riscv64 --libc glibc
```

Linux 不提供 Tauri 桌面壳；四个架构（x64/arm64/armv7/riscv64）各保留 glibc 与 musl 两种 tar.gz（共 8 个发布包）。

- `package-linux.py` 默认调用 `tools/ci/check_linux_binary.py`：musl 产物必须静态链接且无动态 `NEEDED`；
  glibc 产物默认按 `--max-glibc 2.28` 校验最高 `GLIBC_*` 符号版本，不满足直接失败（可用
  `--max-glibc` 显式覆盖或 `--skip-binary-check` 跳过，不建议）。非 Linux 环境缺少 `file`/`readelf`
  时需显式加 `--skip-binary-check`。
- **glibc 2.28 基线（x86_64/aarch64/armv7/riscv64）**：CI 通过
  `.github/docker/rust-glibc228.Dockerfile`（固定 `debian:10.13`，glibc 2.28 + buster 交叉工具链）
  构建镜像，再由 `tools/ci/run-linux-glibc228.sh` 挂载工作区与 Rust 工具链，在容器内调用
  `tools/ci/build-linux-glibc228.sh <target> <features>` 编译；该脚本拒绝在非 glibc 2.28 环境运行，
  避免 Ubuntu 22.04（glibc 2.35）产物被误标为 2.28 基线。CI 在打包前后都会执行
  `check_linux_binary.py --libc glibc --max-glibc 2.28`，并在 `rust-ci.yml` 的
  `linux-glibc228-gate` 对四个 glibc 架构做门禁；`rust-build.yml` 与门禁都会缓存
  `rust/target/<target>`，且对 x86_64 产物在 glibc 2.28 容器内执行 `smoke-linux-eui.sh` 运行冒烟。
- `EasyTier-EUI-linux-musl-riscv64-<ver>` 由 `package-linux.py` 在 `RUSTFLAGS` 中追加
  `-C target-feature=+crt-static`（并保留 CI 的 `-D warnings`），同时 `rust/.cargo/config.toml`
  为直接 `cargo` 构建提供相同 target rustflags（该 target 默认不启用 `crt-static`，否则会动态依赖
  `/lib/ld-musl-riscv64.so.1`）；其余 musl 目标默认静态链接。

### 飞牛 fnOS

```bash
# 统一入口：构建 eui cgi + 下载/复用 ET core + 同步前端 + 版本注入 + 打包（自动检测签名）
bash tools/package/package-fnos.sh --appname EasyTier-EUI --arch x86_64
bash tools/package/package-fnos.sh --appname both --arch aarch64 --sign-mode unsigned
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
`easytier-core` 源码包、`istore/app-meta-easytier-eui` 元包）。默认产出 `EasyTier-EUI_<ver>_<arch>.ipk` + `EasyTier-EUI-luci-app-easytier-eui_*.ipk`
两个 ipk；`--include-meta` 额外产出 `EasyTier-EUI-app-meta-easytier-eui_*.ipk`；`--include-et-core` / `--et-core-dir` /
`--et-zip` 可内置 `easytier-core` / `easytier-cli`，版本由统一配置 `EUI_ET_VERSION` 决定。
本地结构/API 冒烟：`bash tools/ci/smoke-openwrt-ipk.sh <eui-ipk> [luci-ipk] [meta-ipk]`；
源码静态校验：`python3 tools/ci/check-openwrt-sources.py`。

## GitHub Actions

- `.github/workflows/rust-build.yml`：先解析统一版本、构建一次前端，再按平台矩阵构建 Linux 8 个无头包
  （`package-linux.sh`）与 Tauri 桌面 3 个包（Windows x64 与 macOS x64/arm64，`package-desktop.py`）；
  Linux glibc 四个目标通过 `.github/docker/rust-glibc228.Dockerfile` + `tools/ci/run-linux-glibc228.sh`
  在固定 Debian 10.13（glibc 2.28）容器内构建，并执行
  `check_linux_binary.py --libc glibc --max-glibc 2.28`，x86_64 产物还会在容器内运行
  `smoke-linux-eui.sh`；Windows/macOS 仅构建桌面 zip，不提供 headless 包或 Win7 包；
  另含 tag/手动触发的 `release` 汇总发布作业；并调用 `rust-mips.yml`、`rust-fnos.yml`、`rust-android.yml`；
- `.github/workflows/rust-fnos.yml`：显式构建标准版与用户版前端（`dist` / `dist-user`），裁剪
  `eui cgi` 后调用 `package-fnos.sh --appname both`，解码 `FN_DEVELOPER_KEY_BASE64` /
  `FN_DEVELOPER_CRT_BASE64` 并自动签名；
- `.github/workflows/rust-mips.yml`：保留 `-Z build-std` 的 MIPS 编译步骤（先构建前端并启用
  `serve,embed-frontend`），打包统一调用 `package-openwrt.sh`；
- `.github/workflows/rust-openwrt.yml`：24.10 ipk / 25.12 apk × x86_64 / aarch64_generic SDK 矩阵构建；
- `.github/workflows/rust-ci.yml`：`openwrt-static` 静态校验 + `openwrt-package-smoke` 本地 ipk 结构/嵌入前端 API 冒烟；
  `linux-glibc228-gate` 在固定 Debian 10.13 容器中构建并校验 x86_64/aarch64/armv7/riscv64 四个 glibc 2.28 产物，
  且对 x86_64 产物执行容器内 API 冒烟；musl 冒烟校验静态链接；
- `.github/workflows/rust-android.yml`：`version-info` 解析版本 → `build-ffi.yml` 按
  `et_version` 推导 `v<et_version>` 构建双 ABI FFI 并校验源码版本 → `package-android.sh` 自动识别 FFI 实际版本后打包 APK。

各 workflow 可通过 `workflow_dispatch` / `workflow_call` 输入覆盖 `version.env` 对应值：
`rust-build.yml` 支持 `app_version`、`et_version`、`prerelease`（完整版本号由脚本自动生成，不提供外部覆盖输入）；
其余复用 workflow 支持 `version` / `et_version`（`rust-android.yml` 还支持 `android_version_code` 与 `build_type`；
`build-ffi.yml` 仅接收 `et_version` 并自动推导源码 ref）；未传时自动读取 `version.env`。

已知限制：

- glibc 产物只在固定 Debian 10.13（glibc 2.28）容器中构建并通过符号上限 + 运行冒烟门禁；在 Ubuntu 22.04 等
  glibc 2.35 环境直接构建会被 `package-linux.py` 的二进制校验拦截，不得标为“glibc 2.28 兼容产物”；
- Docker 镜像/多架构 manifest 构建按当前范围暂不接入 Rust workflow（仅使用容器作为 glibc 2.28 构建环境）；
- 桌面壳缺少签名/公证凭据时只产出 `unsigned-preview` 预览包。
