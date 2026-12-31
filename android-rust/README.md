# android-rust（Rust 版 Android 工程）

> 过渡期与 `android/`（Python/Chaquopy）**并行构建、灰度发布**。Rust 化后 Kotlin 壳复用，
> 后端胶水从 Chaquopy 换成 JNI。

## 结构

```text
android-rust/
  app/src/main/java/com/easytier/eui/NativeBridge.kt   # JNI 契约 + 薄封装
  app/src/main/java/com/github/u710850609/easytiereui/ # Kotlin 壳（Activity/VPN/通知/磁贴）
  app/src/main/assets/frontend/                        # 打包脚本同步自 frontend/dist
  app/src/main/jniLibs/<abi>/                          # libeui_android.so + libeasytier_ffi.so
tools/package/package-android.py                       # 统一打包核心（本地 / CI 共用）
tools/package/package-android.sh                       # Linux/macOS/WSL/Git Bash 入口
tools/package/package-android.cmd                      # Windows cmd 入口
```

## 统一打包（本地 & GitHub Actions 复用）

全仓库发布版本统一在根目录 `version.env` 指定（`EUI_APP_VERSION` 应用主版本、
`EUI_ET_VERSION` EasyTier 版本、`EUI_PRERELEASE` 是否预发布、`EUI_ANDROID_VERSION_CODE`
Android versionCode；最终版本号由脚本生成；FFI 源码 ref 自动使用 `v<EUI_ET_VERSION>`，
FFI 实际版本自动从 `libeasytier_ffi.so`/`BUILD_INFO.txt` 识别），Android 脚本也会自动读取；
Android 打包脚本入口仍为：

```text
tools/package/package-android.py                       # 统一打包核心（本地 / CI 共用）
tools/package/package-android.sh                       # Linux/macOS/WSL/Git Bash 入口
tools/package/package-android.cmd                      # Windows cmd 入口
```

一份脚本 `tools/package/package-android.py` 负责：

1. 用 `cargo ndk` 交叉编译 `libeui_android.so`（默认 ABI：`arm64-v8a,x86_64`）。
2. 校验/集成内置 `libeasytier_ffi.so`（`jniLibs/<abi>/` 或 `--ffi-dir`）。
3. **写入内置 FFI 版本号**：自动从 `libeasytier_ffi.so` 识别（如 `2.7.1-0d9c52b1-20261115`），
   通过 `EUI_FFI_VERSION` 编译期注入 `eui-et-ffi`（替代 Python `_FFI_LIB_VERSION`）；
   安装同版本内核时可直接选择内置 FFI 无需下载。
4. **写入 APK 版本号**：由 `version.env` 自动生成最终版本号，并通过构建期环境变量同步
   Gradle `versionName`/`versionCode` 与 Rust `build_version`（`settings.sys_info.build_version`）。
5. 同步/构建前端（`frontend/dist` → `app/src/main/assets/frontend`）。
6. 支持 `APK_KEYSTORE_BASE64` 注入签名 keystore（本地缺省使用 `android-rust/release.keystore`）。
7. Gradle 打包 `release`/`debug`/`both`，输出带版本号 APK 到 `artifacts/android/<type>/`。

### 本地用法

Windows cmd：

```bat
tools\package\package-android.cmd --offline --build-type both
tools\package\package-android.cmd --version 3.0.020701-123456 --build-type both --offline
```

Linux / macOS / WSL / Git Bash（`sh`）：

```bash
bash tools/package/package-android.sh --offline --build-type release
bash tools/package/package-android.sh --build-type both --ffi-dir /path/to/ffi-libs
```

常用参数：

| 参数 / 环境变量 | 说明 |
|---|---|
| `--version` | 完整版本号覆盖（常规构建留空，由 `EUI_APP_VERSION`/`EUI_ET_VERSION`/`EUI_PRERELEASE` 自动生成） |
| `--et-version` / `EUI_ET_VERSION` | EasyTier 内核版本，用于生成第 3 段 base36 编码并校验内置 FFI 与统一发布版本一致（默认读 `version.env`） |
| `--version-code` / `EUI_ANDROID_VERSION_CODE` | Android `versionCode`（默认 1；兼容旧别名 `EUI_VERSION_CODE` / `ANDROID_VERSION_CODE`） |
| `--abis` / `EUI_ABIS` | 目标 ABI，逗号分隔（默认 `arm64-v8a,x86_64`） |
| `--build-type` | `release` / `debug` / `both`（默认 `release`） |
| `--ffi-dir` | 预编译 FFI 目录（`<dir>/<abi>/libeasytier_ffi.so` 或单 ABI 平铺） |
| `--frontend-dist` / `--build-frontend` / `--skip-frontend` | 前端 dist 输入；缺失时自动 `npm install && npm run build` |
| `--offline` / `--skip-lint` | 本地离线构建（自动跳过 release `lintVital*`） |
| `--out-dir` | APK 输出目录（默认 `artifacts/android`） |

输出示例：

- `artifacts/android/release/EasyTier-EUI-android-aarch64-<version>.apk`
- `artifacts/android/release/EasyTier-EUI-android-x86_64-<version>.apk`
- 兼容别名：`artifacts/android/release/EasyTier-EUI-<abi>-release.apk`
- `artifacts/android/release/BUILD_INFO.txt`（`version` / `version_code` / `ffi_version` / `abis`）

### GitHub Actions 复用

`.github/workflows/rust-android.yml` 直接调用 `tools/package/package-android.sh`：

- `build-ffi` job 复用 `./.github/workflows/build-ffi.yml` 构建 `arm64-v8a` + `x86_64` FFI；
- `build-apk` job 解压 FFI 到 `ffi-libs/<abi>/`，执行
  `bash tools/package/package-android.sh --ffi-dir ffi-libs --out-dir artifacts/android`；
- 传入 `version`/`et_version`/`android_version_code`/`build_type` 即可控制版本与构建类型；FFI 源码 ref 自动使用
  `v<et_version>`，FFI 实际版本从内置库自动识别；
- 与旧 `build-android.yml` 行为对照：旧流程的 `versionName`/`_FFI_LIB_VERSION`/前端 assets/keystore/ABI 过滤/APK 重命名均已纳入统一脚本，不再通过 `sed` 修改受控源码文件。

## JNI 契约

- Rust 侧：`rust/apps/eui-android`（cdylib，产物 `libeui_android.so`），导出 `Java_com_easytier_eui_NativeBridge_<method>`。
- Kotlin 侧：`object NativeBridge`（包 `com.easytier.eui`）`external fun` 一一对应（见 `NativeBridge.kt`）。
- 职责边界（`docs/plans/rust/06-android.md`）：Rust 负责「网络实例 + FFI host + 控制面」；VpnService/通知/磁贴/`AndroidBridge` JS 桥归 Kotlin；Rust → Kotlin 通过 `AndroidHooks` 回调。
