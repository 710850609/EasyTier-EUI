# 09 — 测试、CI 与验收标准

## 1. 测试

### 1.1 单元测试

- 领域模型、`BackendResolver`/能力校验、TOML 保留、路径安全、profile/文件名校验、鉴权 token、限流、配置校验。
- `eui-et::mapping`：以脱敏的 CLI 原始 JSON 与 FFI `collect_network_infos` JSON 为夹具，验证两路径映射为同一 `PeerView`/`NetworkSnapshot`（消除重复映射后的一致性）。

### 1.2 ET 调用层与实现

- `eui-process` 通用进程测试（独立于 EasyTier）：假可执行文件桩、启动/退出/PID 过期/文件锁/stale pid/崩溃清理/端口分配竞态。
- Process：假 `easytier-core`/`easytier-cli` 桩；启动/停止/状态、`route list`/`peer`/`proxy` 解析、系统服务 `install/status/start/stop/uninstall`（含 2.7.0 `--core-args` 分支）、`change_log_level` 重建。
- **`check_peers` 双路径**：
  - Process：临时 core 进程的启动/RPC 就绪探测/轮询/超时/清理；中途退出的失败语义。
  - FFI：mock cdylib 提供 `parse_config/run_network_instance/collect_network_infos/retain_network_instance`；验证临时实例创建、命中判定、`retain_instances` 清理不影响运行实例。
  - 契约：同输入两条路径返回同结构 `PeerCheckResult`。
- FFI：符号缺失/可选符号能力位、`KeyValuePair` 解析、字符串 `free_string`、actor 并发、panic 捕获、`set_tun_fd_all/detach_tun_fd_all`、版本元数据、mock cdylib。

### 1.3 控制面

- HTTP/CGI/Unix-socket 三 transport 同请求集响应一致。
- CGI：stdin/环境变量/头/二进制响应/超时/无跨请求状态。
- 鉴权：登录限流 + `Retry-After`、CSRF、局域网视为本机、Secure Cookie 条件、一次性下载 token 落盘/清理。
- 静态：路径穿越、hash 资源长缓存、html no-cache、下载 RFC5987 文件名。

### 1.4 兼容性

- 旧数据夹具：配置/`setting.json`/`et_run.json`/任务/缓存读取，TOML 注释与未知字段保留，写回后 Python 版可读，带编号核心文件不被删。
- `et_mode` 旧值（`ffi2`）按约定告警/回退；固定平台忽略不切换；PC 请求 FFI 激活失败回滚；任务中断状态恢复。

### 1.5 前端契约与平台

- HTTP 响应形状与前端 `api.js` 对齐（契约测试）；base_uri 三段路由、静态回退。
- 桌面：托盘/单实例/自启动/下载桥（`window_open`）回归。
- Android：JNI 烟雾、VpnService fd 权限、授权/撤销/磁贴、通知线程、进程重启恢复、`AndroidBridge` 各方法；FFI 仅随 APK 内置、无运行时下载。
- 飞牛：CGI（默认）+ 可选 Unix Socket 网关同请求集响应一致；开机恢复。
- OpenWrt：全架构构建；mips/mipsel QEMU + 真机核心/TUN。
- Linux：glibc 2.28 符号上限；musl 静态产物无 glibc/GTK 依赖；浏览器冒烟。
- 桌面：Windows 10/11 x64 绿化 zip（`EasyTier-EUI/eui-desktop.exe`）与 macOS arm64/x64 `.app.zip`（顶层 `EasyTier-EUI.app`、`ditto` 打包、可执行位/符号链接/签名回环校验）；macOS 自更新整包替换与回滚。
- 子命令/feature：`serve`/`cgi`/`core-host`/`embed-frontend`/`desktop` 裁剪，确认 OpenWrt/飞牛不带 GUI/FFI host/多余传输依赖；`desktop` feature 由 `eui-desktop` 启用并在编译期内嵌 `product_variant=desktop`。

## 2. CI 矩阵

- 每个 PR：格式、clippy、单元测试、HTTP/CGI/socket 集成、旧数据夹具、`check_peers` 双路径、PC FFI 激活/回滚；MIPS 构建 + QEMU；Linux glibc/musl 构建冒烟。
- 发布矩阵（每平台单一清晰产物）：
  - `eui`（无头）：仅 Linux 四架构（x86_64/aarch64/armv7/riscv64）× glibc 2.28 / musl 1.2.6+ 共 8 个 `EasyTier-EUI-linux-<glibc|musl>-<arch>-<ver>.tar.gz`，以及 OpenWrt 全架构（含 mips/mipsel）、飞牛标准/用户版；Linux 不提供桌面壳，OpenWrt/飞牛不发布桌面包。
  - `eui-desktop`（桌面）：仅 Windows 10/11 x64（`EasyTier-EUI-windows-x86_64-<ver>.zip`）与 macOS arm64/x64（`EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`），不发布 NSIS/MSI/DMG、Win7、Windows/macOS headless 包。
  - Android APK：按 ABI 内置 `libeui_android.so` + `libeasytier_ffi.so`，无运行时下载。
  - `package-windows.py` / `package-macos.py` 仅保留为本地 headless 开发包脚本（`BUILD_INFO` 标注 `product_variant=headless`、`release=false`），不参与 Release。
- MIPS：专用镜像固定 nightly/musl-cross/build-std；编译、打包、QEMU 冒烟为发布阻塞；真机 TUN/核心为发布前检查。
- Windows 7：不再支持，不构建、不打包、不发布，也不保留 `win7` feature/工具链任务。
- 安全：`cargo audit`、`cargo deny`，限制依赖与许可证。

## 3. 内存 / 体积 / 性能验收

口径（已确认，基线已测）：
- **内存**：Python 版 `eui serve` 空闲 VmRSS 实测 **34.0 MB**（见 `tools/ci/memory-baseline.md`）；Rust 版目标 **≤ 17 MB（基线 50%）**，绝对上限 **20 MB（软门禁）**。
- **体积**：各 target 产物（Linux 8 个 tar.gz、Windows/macOS 桌面 zip、OpenWrt/fnOS 包、APK 每 ABI）逐 release 记录大小，超阈值**告警**而非硬失败；基线稳定后再收紧为硬门禁。打包脚本已写入 `checksums.txt` / `artifact-sizes.json`，阈值见 `tools/ci/size-baseline.json`，汇总见 `tools/ci/artifact_size_report.py` 生成的 `artifacts/SIZE_REPORT.md`。

基线测量（结果见 `tools/ci/memory-baseline.md`，脚本 `tools/ci/mem_baseline.py`）：
- Python `eui serve` 空闲 VmRSS = 34.0 MB（已含 `mallopt(M_ARENA_MAX=2)` 调优）；
- 已补：Rust `eui serve` 实测值 Linux glibc VmRSS 2.7 MB / Windows WorkingSet 5.41 MB（见 `tools/ci/memory-baseline.md`；CI 门禁脚本 `tools/ci/check_eui_memory.py` 限制 ≤17 MB）；`easytier-core` 单实例、FFI host、系统服务增量仍待真机/扩展档位测量；
- glibc 下若实测存在 malloc arena 膨胀，启动早期 `mallopt(M_ARENA_MAX=2)`（必要时 `malloc_trim`）或改用 mimalloc/jemalloc；非 glibc 跳过。

性能压测：
- 轮询并发、`get_peers`/`collect_network_infos` 缓存命中、日志 tail、下载流式，确认无锁竞争/内存泄漏。

## 4. 发布门禁汇总

- 功能门禁：全量 API 契约通过（三 transport）；`check_peers` 双路径；P2 模块（自升级/STUN/Windows 打包/App 下载）全部可用。
- 兼容门禁：旧数据夹具双向可读；未知字段/注释/profile 不变。
- 平台门禁：Windows 10/11 绿化 zip 与 macOS `.app.zip` 自更新整包替换、OpenWrt mips/mipsel QEMU + 真机、飞牛 CGI（+ 可选网关）、Android 授权/撤销/通知；Windows 7 不再纳入。
- 质量门禁：`cargo audit/deny` 无高危；内存/体积阈值不超。

## 5. GitHub Actions 工作流新增/改造计划

### 5.1 现状盘点（`.github/`）

| 现有 | 作用 | 过渡期去留 |
|---|---|---|
| `workflows/build.yml` | 主发布（Python 后端 + 各平台 + fnOS/Android），`workflow_dispatch` 多平台开关 | 保留（Python 灰度） |
| `workflows/build-android.yml` | Python(Chaquopy) Android APK，`workflow_call` + push 路径触发 | 保留（Python 灰度） |
| `workflows/build-ffi.yml` | 从 EasyTier 源构建各平台 FFI 库（已是 Rust，`RUST_TOOLCHAIN: 1.95`） | 保留，供 Rust 后端内置 FFI 复用 |
| `workflows/update-github-proxy.yml` / `update-peers.yml` | 数据更新 | 保留 |
| `docker/linux-buildenv*.Dockerfile` 等 | glibc/alpine/riscv64 构建镜像 | 复用；新增 mips 镜像 |
| `docker/rust-glibc228.Dockerfile` | Rust GNU/Linux glibc 2.28 构建环境（Debian 10 buster + buster 交叉工具链） | 新增，仅作 CI 构建容器，不产出 Docker 镜像产物 |

### 5.2 新增 Rust 工作流

| 工作流 | 触发 | 内容 |
|---|---|---|
| `rust-ci.yml` | `push`/`pull_request`，paths：`rust/**`、`frontend/**`、`tools/**`、`docs/plans/rust/**` | 快速门禁：`cargo fmt --check`、`clippy -D warnings`、`cargo test`（`setup-python 3.12` 跑 TOML 写回交叉验证）、`cargo audit`、`cargo deny`；`resource-gate` 用 `tools/ci/check_eui_memory.py` 校验 Rust `eui serve` ≤17MB；musl 构建冒烟与静态链接校验；`linux-glibc228-gate` 在 Debian 10 buster 容器中构建 x86_64/aarch64/armv7/riscv64 并用 `check_linux_binary.py --libc glibc --max-glibc 2.28` 校验符号基线 |
| `rust-build.yml` | `workflow_dispatch` + tag 触发（`push.tags: v*`） | 发布构建：`version-info` → 前端一次构建 → 矩阵构建 Linux 8 个无头包（glibc x64/arm64/armv7/riscv64 在 Debian 10 buster glibc 2.28 容器构建 + 符号校验；musl x64/arm64/armv7/riscv64）；Tauri 桌面 3 包（Windows x64 绿化 zip、macOS x64/arm64 `.app.zip`，经 `package-desktop.py`，Windows 不生成 NSIS/MSI、macOS 不生成 DMG）；并调用 MIPS/mipsel、OpenWrt 24.10.8 ipk / 25.12.7 apk × x86_64/aarch64_generic、fnOS 双版本、Android；上传 artifact 并写入体积清单；tag 推送或手动 `publish_release=true` 时 `release` job（`contents: write`）仅收集 zip/tar.gz/fpk/apk/ipk 并生成 `checksums.txt` 发布到 GitHub Release |
| `rust-android.yml` | `workflow_call` + push paths `android-rust/**`、`rust/apps/eui-android/**` | 先构建 `rust/apps/eui-android` cdylib（各 ABI），再构建 `android-rust/` APK 并内置 `libeui_android.so`；与 `build-android.yml`（Python 版）并行出包做灰度 |
| `rust-fnos.yml` | `workflow_dispatch` + `workflow_call`（由 `rust-build.yml` 调用） | 飞牛 CGI 包（`eui cgi` + `index.cgi` 包装入口）；显式构建标准版 `frontend/dist` 与用户版 `frontend/dist-user`（各自 `BASE_URI`），产出标准版 + 用户版 `.fpk`，自动解码签名 secrets |
| `rust-mips.yml` | `workflow_call`（被 `rust-build.yml` 调用） | 专用 mips 镜像：固定 nightly + `RUSTC_BOOTSTRAP=1` + `-Z build-std=std,panic_abort` + musl-cross；编译 + 打包 + QEMU 冒烟，失败阻塞发布 |

### 5.3 关键配置

- **工具链固定**：`rust/rust-toolchain.toml`（主线 `1.100.1`）；MIPS 独立 job 固定 `nightly-2025-11-01` + `RUSTUP_TOOLCHAIN` + `-Z build-std`，不污染主线。
- **缓存**：`Swatinem/rust-cache`（按 target/toolchain 分离）；glibc 使用 Debian 10 buster 容器（glibc 2.28）与 buster 交叉工具链，由 `tools/ci/build-linux-glibc228.sh` 拒绝非 2.28 环境，`package-linux.py` 与 CI 均执行 `--max-glibc 2.28` 符号校验；musl 用固定 musl-cross 工具链，`riscv64gc-unknown-linux-musl` 由 `package-linux.py` 在 `RUSTFLAGS` 强制 `-C target-feature=+crt-static`（CI 的 `-D warnings` 不覆盖），`rust/.cargo/config.toml` 为直接 cargo 构建兜底。
- **签名/公证 secret**：桌面发布读取 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT`（`package-desktop.py` 用 `signtool` 对绿化 exe 做 Authenticode 签名）与 `APPLE_CERTIFICATE`/`APPLE_CERTIFICATE_PASSWORD`/`APPLE_SIGNING_IDENTITY`/`APPLE_ID`/`APPLE_PASSWORD`/`APPLE_TEAM_ID`（macOS 签名/公证）；空 secret 会在 `package-desktop.py` 中剔除，按 `unsigned-preview` 处理。macOS 无 Apple 凭据时会自动 ad-hoc 签名以保证自更新 `codesign` 校验可通过。
- **内存/体积门禁**：`rust-ci.yml` 或 `rust-build.yml` 加一个 Linux job 跑 `tools/ci/mem_baseline.py`，对比 `tools/ci/memory-baseline.md` 基线（Rust `eui serve` ≤ 17 MB），超阈值告警；体积逐 release 记录到产物清单。
- **交付格式**：Windows 仅 `EasyTier-EUI-windows-x86_64-<ver>.zip`（内含 `EasyTier-EUI/eui-desktop.exe`）；macOS 仅 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`（顶层 `EasyTier-EUI.app`，`ditto -c -k --keepParent --sequesterRsrc` 打包并回环解压校验）；Linux 8 个 `EasyTier-EUI-linux-<glibc|musl>-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`。

### 5.4 过渡与收尾

- 过渡期：Python 的 `build.yml`/`build-android.yml` 与 Rust 的 `rust-*.yml` 并行运行，各自出包（Android 即 `android/` vs `android-rust/` 两 APK）。
- 收尾：Rust 全量灰度稳定后，归档/删除 Python 构建工作流，`rust-build.yml` 成为主发布入口；`build-ffi.yml` 保留（FFI 库来源不变）。

### 5.5 产出物清单（GitHub Actions 上传的包）

统一命名（所有发布/打包产物均以 `EasyTier-EUI` 开头且带对应版本号）：Linux 无头 `EasyTier-EUI-linux-<glibc|musl>-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`；Windows 桌面 `EasyTier-EUI-windows-x86_64-<ver>.zip`；macOS 桌面 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`；Android `EasyTier-EUI-android-<arch>-<ver>.apk`、fnOS `EasyTier-EUI-fnos-<arch>-<ver>.fpk`、OpenWrt `EasyTier-EUI_<ver>_<arch>.ipk` / `EasyTier-EUI-luci-app-easytier-eui_*.ipk` / `EasyTier-EUI-app-meta-easytier-eui_*.ipk`；全部附 `checksums.txt`。

| 工作流 | 目标 | 产出物 |
|---|---|---|
| `rust-build.yml` | Windows 10/11 x64 | `EasyTier-EUI-windows-x86_64-<ver>.zip`（唯一 Windows 发布产物；内含 `EasyTier-EUI/eui-desktop.exe` + README + BUILD_INFO；不再发布 Windows headless、NSIS/MSI 或 Win7 包） |
| | macOS arm64 / x64 | `EasyTier-EUI-macos-arm64-<ver>.zip` / `EasyTier-EUI-macos-x64-<ver>.zip`（唯一 macOS 发布产物；顶层 `EasyTier-EUI.app`，`ditto` 打包并回环校验；不再发布 DMG 或 headless tar.gz） |
| | Linux glibc x64 / arm64 / armv7 / riscv64 | `EasyTier-EUI-linux-glibc-x86_64-<ver>.tar.gz` / `EasyTier-EUI-linux-glibc-aarch64-<ver>.tar.gz` / `EasyTier-EUI-linux-glibc-armv7-<ver>.tar.gz` / `EasyTier-EUI-linux-glibc-riscv64-<ver>.tar.gz`（Debian 10 buster 容器构建，最高符号 `GLIBC_2.28`） |
| | Linux musl x64 / arm64 / armv7 / riscv64 | `EasyTier-EUI-linux-musl-x86_64-<ver>.tar.gz` / `EasyTier-EUI-linux-musl-aarch64-<ver>.tar.gz` / `EasyTier-EUI-linux-musl-armv7-<ver>.tar.gz` / `EasyTier-EUI-linux-musl-riscv64-<ver>.tar.gz` |
| | OpenWrt（当前矩阵） | 24.10.8 `EasyTier-EUI_<ver>_<arch>.ipk` / 25.12.7 `EasyTier-EUI-<ver>-r<rev>.apk`（x86_64 / aarch64_generic）+ `EasyTier-EUI-luci-app-easytier-eui_*` / `EasyTier-EUI-app-meta-easytier-eui_*`；MIPS `mips_24kc` / `mipsel_24kc` 由 `rust-mips.yml` 构建；`easytier-core` 以官方 release 为准，不内置 FFI；armv7/riscv64/loongarch64 等其余架构尚未接入矩阵 |
| | fnOS | `EasyTier-EUI-fnos-<arch>-<ver>.fpk` + `EasyTier-EUI.User-fnos-<arch>-<ver>.fpk`（x86_64/aarch64；`eui cgi` + `index.cgi` 包装入口；用户版使用 `dist-user` 前端与 `BASE_URI=/cgi/ThirdParty/EasyTier-EUI.User/index.cgi`） |
| `rust-android.yml` | `android-rust` | `EasyTier-EUI-<ver>-android.apk`（分 ABI：arm64-v8a / x86_64 必选，armeabi-v7a 可选），内置 `libeui_android.so` + `libeasytier_ffi.so` |
| `build-ffi.yml`（复用） | 各平台 | `libeasytier_ffi.so` / `easytier_ffi.dll` / `libeasytier_ffi.dylib`（作为 rust-build / APK 的内置输入） |
| `rust-ci.yml` | PR | 不产发布包；可上传测试报告（可选） |

- 签名/公证：无 secret 时产出 **unsigned-preview 预览包**并显式标注；有 secret 才出签名/公证正式包。macOS 预览包自动执行 ad-hoc 签名并回环验证 `codesign --verify --deep --strict`。
- 内存/体积报告：`rust-build.yml` 附内存基线对比与各 target 体积清单（对齐 §3、`tools/ci/memory-baseline.md`）。
- 本地 headless 开发脚本（`package-windows.py` / `package-macos.py`）产物不进入 `rust-build.yml` 上传与 `release` 收集规则。

### 5.6 非 Docker 构建补齐实跑记录（2026-12-26，旧矩阵历史记录）

> 以下为收敛前发布矩阵的实跑记录；当前唯一有效矩阵见 §5.5 与 §5.7。

- `Rust build (release)` run `51899083566`（commit `f88815a`）：**30 个 job 中 29 success、1 skipped**（`Publish GitHub Release` 仅在 tag 推送或手动 `publish_release=true` 时运行），上传 **27 个 artifacts**。
- 新增覆盖：Windows 桌面壳 NSIS+MSI（`eui-desktop-windows-x64`）、macOS x64/arm64 DMG（`eui-desktop-macos-{x64,arm64}`）、Win7 `eui-win7-x64`、Linux glibc armv7/riscv64（`eui-linux-{armv7,riscv64}-glibc`）、fnOS 标准版+用户版（`fnos-{x86_64,aarch64}`，显式 `dist`/`dist-user`）。
- 产物校验（下载 artifact 检查）：Windows 桌面壳同时含 `eui-desktop-2.7.020701-957009-x64-setup.exe` 与 `.msi`（`tauri_version=2.7.20701-39519`，MSI 16 位预发布字段折算）；macOS x64/arm64 各含对应 `.dmg`（`tauri_version=2.7.20701-957009`）；均为 `signing=unsigned-preview`。Win7 artifact 内含 `eui-win7-x64.zip`，`BUILD_INFO` 标注 `variant=win7`、`features=serve,win7,embed-frontend`。
- 仍未验证/未覆盖：桌面壳签名/公证与真机托盘/WebView、Win7 SP1 真机、Release job 实际 tag 发布（本轮为 skipped）、Docker 镜像/manifest（按范围不做）、OpenWrt 其余架构。
- glibc 2.28 基线（2026-12-26 补齐）：`.github/docker/rust-glibc228.Dockerfile`（Debian 10 buster，glibc 2.28）通过 `tools/ci/run-linux-glibc228.sh` + `tools/ci/build-linux-glibc228.sh` 在容器内交叉构建四架构；`rust-ci.yml` 新增 `linux-glibc228-gate` 4 架构门禁，`rust-build.yml` 四架构 glibc 产物打包前后均执行 `check_linux_binary.py --libc glibc --max-glibc 2.28`，实跑均为 `max_glibc=2.28`；`package-linux.py` 默认校验 musl 静态/glibc 2.28（`--skip-binary-check` 显式跳过），并修复 `riscv64gc-unknown-linux-musl` 默认非静态问题（`package-linux.py` 注入 `RUSTFLAGS` + `rust/.cargo/config.toml` 强制 `crt-static`）。
- 最终实跑（commit `37b1886`）：`rust-ci.yml` run `51913139880` **12/12 job success**；`rust-build.yml` run `51913153423` **30 job（29 success + release skipped）、27 个 artifacts**；四架构 glibc 日志 `max_glibc=2.28 allowed=2.28`，四架构 musl 日志 `needed=(none)`；`eui-linux-{x64,arm64,armv7,riscv64}-glibc` 尺寸 2,918,130 / 2,807,162 / 2,443,711 / 2,608,960 B，`eui-linux-riscv64-musl` 2,663,191 B。
- 2026-12-27 其他平台同类问题修复：`fetch_release_info` 增加 Linux/macOS/Windows headless/DMG 资产键别名；Linux/macOS headless 自更新支持 tar.gz 解包 + 生成 `upgrade.sh` 替换并重启 `eui serve`；Linux tar.gz 下载支持 profile 合并；macOS 下载页改交付桌面 DMG（桌面 `.app` 自更新提示使用新 DMG）；fnOS 自更新改按 Rust `.fpk` 布局复制 `bin/frontend/ui`；Android 资产键与自升级链路确认一致；OpenWrt 应用内更新改为提示使用 opkg/apk。详见 `14-progress-report.md` §21。

### 5.7 每平台单一产物收敛（2026-12-28）

- 发布矩阵收敛为：Windows x64 仅桌面绿化 zip、macOS arm64/x64 仅桌面 `.app.zip`、Linux 仅无头 tar.gz（四架构 × glibc/musl 共 8 包）、Android/fnOS/OpenWrt 保持现有包；不再发布 NSIS/MSI/DMG、Win7 构建、Windows/macOS headless 包。
- `eui-service` / `eui` / `eui-desktop` 新增并透传 `desktop` feature，编译期以 `product_variant()` 决定自更新资产键；`win7` feature 与 `Platform::Windows7` 已移除。
- 下载/自更新：`release_asset_keys` 映射桌面 zip 与 Linux 8 包；`et_eui.rs` 按 variant 选择资产，Linux 无头自更新走 tar.gz + `upgrade.sh`，macOS 桌面自更新走 `ditto -x -k` 解压、可执行位/`codesign --verify --deep --strict` 校验、外部 `upgrade-macos.sh` 等待退出后备份/整包替换/回滚/重启；macOS 下载页直出 `.app.zip`、不合并 profile，Linux 下载页启用 musl armv7 按钮。
- `package-desktop.py`：Windows `bundle.active=false`/`targets=[]` 仅整理 `eui-desktop.exe` 为 `EasyTier-EUI-windows-x86_64-<ver>.zip`（可选 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` + `signtool` 签名）；macOS `targets=["app"]`，`ditto -c -k --keepParent --sequesterRsrc` 打包并回环解压验证，unsigned-preview 自动 ad-hoc 签名；`package-windows.py` / `package-macos.py` 降级为本地 headless 开发包脚本（`product_variant=headless`、`release=false`）。
- 本地已通过：workspace `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline`；`eui-desktop` `cargo check --offline`；Python `py_compile`、Node `node --check`、workflow YAML 解析；Windows 假 bundle 打包生成 zip/BUILD_INFO/checksums/artifact-sizes。
- **CI 实跑（2026-12-28，commit `7f1a2e8`）**：`rust-ci.yml` run `52214290149` **12/12 success**；`rust-android.yml` run `52214290148` **4/4 success**；`rust-build.yml` run `52214310600` **26 job（25 success + `Publish GitHub Release` skipped，因本轮 `publish_release=false`）、23 artifacts**。
- 产物抽检（下载 artifact）：Windows `EasyTier-EUI-windows-x86_64-2.7.020701-957009.zip` 6,064,603 B，内含 `EasyTier-EUI/{eui-desktop.exe,README.txt,BUILD_INFO.txt}`，`BUILD_INFO` 标注 `product_variant=desktop`、`signing=unsigned-preview`；macOS arm64/x64 分别为 6,466,171 / 6,794,388 B，顶层唯一目录 `EasyTier-EUI.app`，`Contents/MacOS/eui-desktop`、`Contents/_CodeSignature/CodeResources` 均在包内，可执行位 `0755`（`ditto` 保留 Unix 元数据），`signing=unsigned-preview`。Linux 8 包 2,341,464–2,997,015 B；OpenWrt 四份 SDK artifact 各含 `eui`/`luci-app-easytier-eui`/`app-meta-easytier-eui`（24.10 ipk / 25.12 apk，x86_64 与 aarch64_generic）；Android 双 ABI APK 12,671,285 / 13,337,123 B；fnOS、MIPS 产物均上传成功；`artifact-sizes.json` 无超阈值告警。
- 仍待外部环境验证：真实 macOS 整包自更新/回滚与正式签名公证（本轮为 macOS runner unsigned-preview 自动 ad-hoc 签名 + 回环解压验签）、Windows 真机绿化版自更新与正式 Authenticode 签名、Windows/macOS 真机托盘/WebView、fnOS/Android/OpenWrt 真机升级；`release` 实际 tag 发布与 OpenWrt 其余架构待后续。

### 5.8 全量 api.js 响应字段契约与 PR MIPS 门禁（2026-12-29）

- **全量前端契约测试**：新增 `eui-service/tests/api_response_contracts.rs` 与 `fixtures/api_response_contracts.json`，以表驱动覆盖 `fixtures/api_endpoints.json` 全部 76 个 `api.js` 端点（含 2 个历史死接口的 404 契约）；断言 HTTP 状态、`{code,data}` 外壳、`data` 类型、必需字段/基础类型/非空/固定值、响应头与文件下载 `Body::File` 文件名，并单独校验契约 fixture 与端点清单完全一致（`response_contracts_cover_api_manifest_exactly`）。
- **确定性离线执行**：新增最小测试离线钩子 `EUI_OFFLINE_NETWORK=1`（`download::offline_network_enabled()` 使用 `OnceLock`，`get_api_with_layout`/`download_raw_file_with_layout`/`download_release_file_with_layout` 立即返回离线错误；`nat_check::default_nat_check_json()` 改走 `NatCheckConfig::offline()` 返回 `{"tcp":"unknown","udp":"unknown"}`），生产默认行为不变；契约测试在隔离临时布局预置配置/缓存/任务状态/日志/代理缓存/访问密码，并对 `windows.download_mgr_pro` 等后台任务等待落盘后清理。
- **本地门禁**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` **224 passed / 0 failed**（`api_response_contracts` 2/2，耗时约 7s）；此前并行负载下 `eui-et-process` 的 `check_peers_max_wait_returns_partial_and_adapter_method_works` 时序抖动本轮全量复跑未再出现（6/6 通过），单独重跑亦通过。
- **PR MIPS 编译门禁**：`rust-ci.yml` 新增 `mips-compile-smoke` 复用 `rust-mips.yml`，并将 `rust-mips.yml` 纳入 push/PR 路径触发；2026-12-29 run `52485140698`（commit `88b8a88`）**14/14 success**（新增 `mips_24kc`/`mipsel_24kc` 两个 MIPS job 均通过）。
- **重装后本地打包/环境核验**：Windows 原生 `package-desktop.py --skip-build --skip-frontend --out-dir <隔离临时目录>` 成功产出 `EasyTier-EUI-windows-x86_64-2.7.020701-957009.zip`（2,785,911 B，内含 `EasyTier-EUI/eui-desktop.exe`）及 `BUILD_INFO.txt`/`checksums.txt`/`artifact-sizes.json`；Android 本地 `package-android.py --skip-rust --offline --skip-frontend --skip-lint` 在 Gradle 配置阶段因离线缓存缺 `com.android.application:8.9.0` 失败，且本机缺 `cargo-ndk` 与 Rust Android targets（仅能复用已有 `jniLibs`），记录为本地依赖阻塞；WSL 可选功能 `VirtualMachinePlatform`/`Microsoft-Windows-Subsystem-Linux` 为禁用状态且当前 shell 非管理员，未启用/重启，`D:\wsl\backups` 与 `ext4.vhdx` 未触碰。
- **仍待外部环境**：真实 Windows Authenticode 证书、Apple 签名/公证 secrets、Windows/macOS/Android/fnOS/OpenWrt 真机、真实 tag Release 与 iStore 提交；按验收清单如实保持未勾选，不伪造证据。

### 5.9 统一 `EasyTier-EUI` 打包命名（2026-12-29）

- 所有打包产物文件名与 CI artifact 名称统一以 `EasyTier-EUI` 开头且带对应版本号：Linux `EasyTier-EUI-linux-<glibc|musl>-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`（如 `EasyTier-EUI-linux-musl-aarch64-3.0.020701.tar.gz`）、Windows/macOS 本地 headless `EasyTier-EUI-windows-x64-<ver>.zip` / `EasyTier-EUI-macos-<arch>-<ver>.tar.gz`、OpenWrt `EasyTier-EUI_<ver>_<arch>.ipk` / `EasyTier-EUI-luci-app-easytier-eui_*` / `EasyTier-EUI-app-meta-easytier-eui_*`（SDK 产物在收集时按同规则重命名，内部包名 `eui` / `luci-app-easytier-eui` / `app-meta-easytier-eui` 保持不变以兼容 opkg/apk）；Windows/macOS 桌面、Android、fnOS 原有 `EasyTier-EUI-*` 命名保持一致。
- `rust-build.yml` / `rust-mips.yml` / `rust-fnos.yml` / `rust-openwrt.yml` 的 artifact 名与发布收集目录同步改为 `EasyTier-EUI-*`；`release_asset_keys` 支持新 Linux 资产名（未发布旧名，不保留旧 `eui-linux-*` 兼容解析）；体积阈值规则与 `verify-android-frontend.mjs` 模拟资产同步更新。
- 本地验证：`py_compile`、`node --check`、`check-openwrt-sources.py`（69 checks）、`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace --all-features --offline` **224 passed**；用临时隔离目录实跑 `package-linux.py` / `package-windows.py` / `package-macos.py` / `package-openwrt.py` 确认输出均为 `EasyTier-EUI*` 且带版本号（如 `EasyTier-EUI-linux-musl-aarch64-3.0.020701.tar.gz`、`EasyTier-EUI-windows-x64-3.0.020701.zip`、`EasyTier-EUI-macos-arm64-3.0.020701.tar.gz`）；CI 结果待本轮提交实跑回填。
