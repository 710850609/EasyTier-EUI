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
- 桌面：托盘/单实例/下载桥（`window_open`）回归；旧版用户会话级自启动清理与系统级 STUN 开机自启按 `05-gui-desktop.md` / `18-boot-agent-autostart.md` 验收。
- Android：JNI 烟雾、VpnService fd 权限、授权/撤销/磁贴、通知线程、进程重启恢复、`AndroidBridge` 各方法；FFI 仅随 APK 内置、无运行时下载。
- 飞牛：CGI（默认）+ 可选 Unix Socket 网关同请求集响应一致；开机恢复。
- OpenWrt：全架构构建；mips/mipsel QEMU + 真机核心/TUN。
- Linux 无头：musl 静态产物无 glibc/GTK 依赖；浏览器冒烟；Linux 桌面：固定 Ubuntu 22.04（glibc 2.35）基线构建（riscv64 使用固定 riscv64 sysroot 交叉编译），动态符号最高 `GLIBC_2.35` 校验，tar.gz 回环解压校验 `eui-desktop` 可执行位与 `core/`。
- 桌面：Windows 10/11 x64 绿化 zip（`EasyTier-EUI/eui-desktop.exe`）、macOS arm64/x64 `.app.zip`（顶层 `EasyTier-EUI.app`、`ditto` 打包、可执行位/符号链接/签名回环校验）与 Linux x86_64/aarch64/riscv64 绿色 tar.gz（顶层 `EasyTier-EUI/`，需 GTK3 / WebKitGTK 4.1 / libsoup3）；macOS 自更新整包替换与回滚。
- 子命令/feature：`serve`/`cgi`/`core-host`/`embed-frontend`/`desktop` 裁剪，确认 OpenWrt/飞牛不带 GUI/FFI host/多余传输依赖；`desktop` feature 由 `eui-desktop` 启用并在编译期内嵌 `product_variant=desktop`。

## 2. CI 矩阵

- 每个 PR：格式、clippy、单元测试、HTTP/CGI/socket 集成、旧数据夹具、`check_peers` 双路径、PC FFI 激活/回滚；MIPS 构建 + QEMU；Linux musl 构建冒烟。
- 发布矩阵（每平台单一清晰产物）：
  - `eui`（无头）：Linux 四架构（x86_64/aarch64/armv7/riscv64）各一个单一 musl 静态通用包 `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`（4 个），以及 OpenWrt 全架构（含 mips/mipsel）、飞牛标准/用户版；OpenWrt/飞牛不发布桌面包。
  - `eui-desktop`（桌面）：Windows 10/11 x64（`EasyTier-EUI-windows-x86_64-<ver>.zip`）、macOS arm64/x64（`EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`）与 Linux x86_64/aarch64/riscv64（`EasyTier-EUI-linux-<arch>-<ver>.tar.gz`，固定 Ubuntu 22.04 / glibc 2.35 基线）；不发布 NSIS/MSI/DMG/deb/rpm/AppImage、Win7、Windows/macOS headless 包。
  - Android APK：按 ABI 内置 `libeui_android.so` + `libeasytier_ffi.so`，无运行时下载。
  - Windows/macOS 已移除本地 headless 开发包脚本；Linux 桌面由 `package-desktop.py` 产出、无头由 `package-linux.py` 产出。
- MIPS：专用镜像固定 nightly/musl-cross/build-std；编译、打包、QEMU 冒烟为发布阻塞；真机 TUN/核心为发布前检查。
- Windows 7：不再支持，不构建、不打包、不发布，也不保留 `win7` feature/工具链任务。
- 安全：`cargo audit`、`cargo deny`，限制依赖与许可证。

## 3. 内存 / 体积 / 性能验收

口径（已确认，基线已测）：
- **内存**：Python 版 `eui serve` 空闲 VmRSS 实测 **34.0 MB**（见 `tools/ci/memory-baseline.md`）；Rust 版目标 **≤ 17 MB（基线 50%）**，绝对上限 **20 MB（软门禁）**。
- **体积**：各 target 产物（Linux 无头 4 个 tar.gz + Linux 桌面 tar.gz、Windows/macOS 桌面 zip、OpenWrt/fnOS 包、APK 每 ABI）逐 release 记录大小，超阈值**告警**而非硬失败；基线稳定后再收紧为硬门禁。打包脚本已写入 `checksums.txt` / `artifact-sizes.json`，阈值见 `tools/ci/size-baseline.json`，汇总见 `tools/ci/artifact_size_report.py` 生成的 `artifacts/SIZE_REPORT.md`。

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
| `docker/rust-linux-desktop-2204.Dockerfile` | Linux 桌面 Tauri 2 固定构建环境（Ubuntu 22.04 / glibc 2.35 + GTK3 / WebKitGTK 4.1 / libsoup3 + Node 24 + Tauri CLI） | 新增，仅作 CI/本地构建容器，不产出 Docker 镜像产物；由 `tools/ci/run-linux-desktop-2204.sh` 调用 |
| `docker/rust-glibc228.Dockerfile` | 历史 glibc 2.28 无头构建环境（Debian 10 buster + buster 交叉工具链） | 已不再被 workflow 引用，保留作历史归档 |

### 5.2 新增 Rust 工作流

| 工作流 | 触发 | 内容 |
|---|---|---|
| `rust-ci.yml` | `push`/`pull_request`，paths：`rust/**`、`frontend/**`、`openwrt/**`、`tools/**`、`version.env`、`CHANGELOG.md`、`.github/docker/**`、`docs/plans/rust/**`、`.github/workflows/rust-*.yml` | 快速门禁：`quick-gate`（ubuntu/windows/macOS）`cargo fmt --check`、`clippy -D warnings`、`cargo test`（`setup-python 3.12` 跑 TOML 写回交叉验证）、`eui` feature 构建；`desktop-gate`（ubuntu/windows/macOS）对独立 Tauri workspace 执行 fmt/clippy/test；`tooling-gate` 跑 `tools/ci` 与 `tools/package` Python 单测、Python/shell/JS 语法检查及 `version.env`/`CHANGELOG.md` Release 说明校验；`resource-gate` 用 `tools/ci/check_eui_memory.py` 校验 Rust `eui serve` ≤17MB；`audit-deny` 跑 `cargo audit`、`cargo deny`；`linux-build-smoke` 对 x86_64/aarch64 musl 构建并校验静态链接，另有 OpenWrt 静态/打包冒烟与 MIPS 编译冒烟 |
| `rust-build.yml` | `workflow_dispatch` + tag 触发（`push.tags: v*`） | 发布构建：`version-info` → 前端一次构建 → 矩阵构建 Linux 4 个无头 musl 静态包（x86_64/aarch64/armv7/riscv64，Ubuntu 24.04 / 24.04-arm）与 Tauri 桌面 6 包（Windows x64 绿化 zip、macOS x64/arm64 `.app.zip`、Linux x86_64/aarch64/riscv64 绿色 tar.gz，经 `package-desktop.py`；Linux 桌面分别用 Ubuntu 24.04 / 24.04-arm 在固定 Ubuntu 22.04 / glibc 2.35 容器内原生架构构建，riscv64 在 x86_64 上用固定 Ubuntu 22.04 riscv64 sysroot 交叉镜像构建并统一校验 `GLIBC_<=2.35`；Windows 不生成 NSIS/MSI、macOS 不生成 DMG、Linux 桌面不生成 deb/rpm/AppImage）；并调用 MIPS/mipsel、OpenWrt 24.10.8 ipk / 25.12.7 apk × x86_64/aarch64_generic、fnOS 双版本、Android；上传 artifact 并写入体积清单；tag 推送或手动 `release_mode=draft|publish` 时 `release` job（`contents: write`）仅收集 zip/tar.gz/fpk/apk/ipk 并生成 `checksums.txt` 发布到 GitHub Release |
| `rust-android.yml` | `workflow_call` + push paths `android-rust/**`、`rust/apps/eui-android/**` | 先构建 `rust/apps/eui-android` cdylib（各 ABI），再构建 `android-rust/` APK 并内置 `libeui_android.so`；与 `build-android.yml`（Python 版）并行出包做灰度 |
| `rust-fnos.yml` | `workflow_dispatch` + `workflow_call`（由 `rust-build.yml` 调用） | 飞牛 CGI 包（`eui cgi` + `index.cgi` 包装入口）；显式构建标准版 `frontend/dist` 与用户版 `frontend/dist-user`（各自 `BASE_URI`），产出标准版 + 用户版 `.fpk`，自动解码签名 secrets |
| `rust-mips.yml` | `workflow_call`（被 `rust-build.yml` 调用） | 专用 mips 镜像：固定 nightly + `RUSTC_BOOTSTRAP=1` + `-Z build-std=std,panic_abort` + musl-cross；编译 + 打包 + QEMU 冒烟，失败阻塞发布 |

### 5.3 关键配置

- **工具链固定**：`rust/rust-toolchain.toml`（主线 `1.100.1`）；MIPS 独立 job 固定 `nightly-2025-11-01` + `RUSTUP_TOOLCHAIN` + `-Z build-std`，不污染主线。
- **缓存**：`Swatinem/rust-cache`（按 target/toolchain 分离）；Linux 无头 musl 用固定 musl-cross 工具链，`riscv64gc-unknown-linux-musl` 由 `package-linux.py` 在 `RUSTFLAGS` 强制 `-C target-feature=+crt-static`（CI 的 `-D warnings` 不覆盖），`rust/.cargo/config.toml` 为直接 cargo 构建兜底；Linux 桌面使用固定 `ubuntu:22.04` 镜像（x86_64/aarch64 用 `.github/docker/rust-linux-desktop-2204.Dockerfile`，riscv64 用 `.github/docker/rust-linux-desktop-riscv64.Dockerfile` 构建固定 riscv64 sysroot 后交叉编译，统一由 `tools/ci/run-linux-desktop-2204.sh` 调度），`package-desktop.py` 校验构建环境 glibc==2.35 并强制 `check_linux_binary.py --libc glibc` 符号上限 2.35（基线固化不可覆盖）。
- **签名/公证 secret**：桌面发布读取 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT`（`package-desktop.py` 用 `signtool` 对绿化 exe 做 Authenticode 签名）与 `APPLE_CERTIFICATE`/`APPLE_CERTIFICATE_PASSWORD`/`APPLE_SIGNING_IDENTITY`/`APPLE_ID`/`APPLE_PASSWORD`/`APPLE_TEAM_ID`（macOS 签名/公证）；空 secret 会在 `package-desktop.py` 中剔除，按 `unsigned-preview` 处理。macOS 无 Apple 凭据时会自动 ad-hoc 签名以保证自更新 `codesign` 校验可通过。
- **内存/体积门禁**：`rust-ci.yml` 或 `rust-build.yml` 加一个 Linux job 跑 `tools/ci/mem_baseline.py`，对比 `tools/ci/memory-baseline.md` 基线（Rust `eui serve` ≤ 17 MB），超阈值告警；体积逐 release 记录到产物清单。
- **交付格式**：Windows 仅 `EasyTier-EUI-windows-x86_64-<ver>.zip`（内含 `EasyTier-EUI/eui-desktop.exe`）；macOS 仅 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`（顶层 `EasyTier-EUI.app`，`ditto -c -k --keepParent --sequesterRsrc` 打包并回环解压校验）；Linux 桌面 `EasyTier-EUI-linux-<x86_64|aarch64|riscv64>-<ver>.tar.gz`（顶层 `EasyTier-EUI/`，glibc 2.35 基线）与 Linux 无头 4 个 `EasyTier-EUI-linux-headless-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`（musl 静态通用包）。

### 5.4 过渡与收尾

- 过渡期：Python 的 `build.yml`/`build-android.yml` 与 Rust 的 `rust-*.yml` 并行运行，各自出包（Android 即 `android/` vs `android-rust/` 两 APK）。
- 收尾：Rust 全量灰度稳定后，归档/删除 Python 构建工作流，`rust-build.yml` 成为主发布入口；`build-ffi.yml` 保留（FFI 库来源不变）。

### 5.5 产出物清单（GitHub Actions 上传的包）

统一命名（所有发布/打包产物均以 `EasyTier-EUI` 开头且带对应版本号）：Linux 无头 `EasyTier-EUI-linux-headless-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`；Linux 桌面 `EasyTier-EUI-linux-<x86_64|aarch64|riscv64>-<ver>.tar.gz`；Windows 桌面 `EasyTier-EUI-windows-x86_64-<ver>.zip`；macOS 桌面 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`；Android `EasyTier-EUI-android-<arch>-<ver>.apk`、fnOS `EasyTier-EUI-fnos-<arch>-<ver>.fpk`、OpenWrt `EasyTier-EUI_<ver>_<arch>.ipk` / `EasyTier-EUI-luci-app-easytier-eui_*.ipk` / `EasyTier-EUI-app-meta-easytier-eui_*.ipk`；全部附 `checksums.txt`。

| 工作流 | 目标 | 产出物 |
|---|---|---|
| `rust-build.yml` | Windows 10/11 x64 | `EasyTier-EUI-windows-x86_64-<ver>.zip`（唯一 Windows 发布产物；内含 `EasyTier-EUI/eui-desktop.exe` + README + BUILD_INFO；不再发布 Windows headless、NSIS/MSI 或 Win7 包） |
| | macOS arm64 / x64 | `EasyTier-EUI-macos-arm64-<ver>.zip` / `EasyTier-EUI-macos-x64-<ver>.zip`（唯一 macOS 发布产物；顶层 `EasyTier-EUI.app`，`ditto` 打包并回环校验；不再发布 DMG 或 headless tar.gz） |
| | Linux x86_64 / aarch64 / riscv64 桌面 | `EasyTier-EUI-linux-<x86_64\|aarch64\|riscv64>-<ver>.tar.gz`（顶层 `EasyTier-EUI/`，固定 Ubuntu 22.04 / glibc 2.35 基线；x86_64/aarch64 原生架构构建，riscv64 用固定 riscv64 sysroot 交叉编译，需 GTK3 / WebKitGTK 4.1 / libsoup3） |
| | Linux 无头 x64 / arm64 / armv7 / riscv64 | `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`（4 个单一 musl 静态通用包，不区分 glibc/musl） |
| | OpenWrt（当前矩阵） | 24.10.8 `EasyTier-EUI_<ver>_<arch>.ipk` / 25.12.7 `EasyTier-EUI-<ver>-r<rev>.apk`（x86_64 / aarch64_generic）+ `EasyTier-EUI-luci-app-easytier-eui_*` / `EasyTier-EUI-app-meta-easytier-eui_*`；MIPS `mips_24kc` / `mipsel_24kc` 由 `rust-mips.yml` 构建；`easytier-core` 以官方 release 为准，不内置 FFI；armv7/riscv64/loongarch64 等其余架构尚未接入矩阵 |
| | fnOS | `EasyTier-EUI-fnos-<arch>-<ver>.fpk` + `EasyTier-EUI.User-fnos-<arch>-<ver>.fpk`（x86_64/aarch64；`eui cgi` + `index.cgi` 包装入口；用户版使用 `dist-user` 前端与 `BASE_URI=/cgi/ThirdParty/EasyTier-EUI.User/index.cgi`） |
| `rust-android.yml` | `android-rust` | `EasyTier-EUI-<ver>-android.apk`（分 ABI：arm64-v8a / x86_64 必选，armeabi-v7a 可选），内置 `libeui_android.so` + `libeasytier_ffi.so` |
| `build-ffi.yml`（复用） | 各平台 | `libeasytier_ffi.so` / `easytier_ffi.dll` / `libeasytier_ffi.dylib`（作为 rust-build / APK 的内置输入） |
| `rust-ci.yml` | PR | 不产发布包；可上传测试报告（可选） |

- 签名/公证：无 secret 时产出 **unsigned-preview 预览包**并显式标注；有 secret 才出签名/公证正式包。macOS 预览包自动执行 ad-hoc 签名并回环验证 `codesign --verify --deep --strict`。
- 内存/体积报告：`rust-build.yml` 附内存基线对比与各 target 体积清单（对齐 §3、`tools/ci/memory-baseline.md`）。
- Windows/macOS 仅保留桌面产物，不再保留本地 headless 开发包脚本或产物；Linux 桌面由 `package-desktop.py` 产出（x86_64/aarch64/riscv64），Linux 无头为 4 个单一 musl 静态包。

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
- `package-desktop.py`：Windows `bundle.active=false`/`targets=[]` 仅整理 `eui-desktop.exe` 为 `EasyTier-EUI-windows-x86_64-<ver>.zip`（可选 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` + `signtool` 签名）；macOS `targets=["app"]`，`ditto -c -k --keepParent --sequesterRsrc` 打包并回环解压验证，unsigned-preview 自动 ad-hoc 签名；Windows/macOS 已移除本地 headless 开发包脚本。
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

- 所有打包产物文件名与 CI artifact 名称统一以 `EasyTier-EUI` 开头且带对应版本号：Linux `EasyTier-EUI-linux-<glibc|musl>-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`（如 `EasyTier-EUI-linux-musl-aarch64-3.0.020701.tar.gz`）、Windows 桌面 `EasyTier-EUI-windows-x86_64-<ver>.zip`、macOS 桌面 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`、OpenWrt `EasyTier-EUI_<ver>_<arch>.ipk` / `EasyTier-EUI-luci-app-easytier-eui_*` / `EasyTier-EUI-app-meta-easytier-eui_*`（SDK 产物在收集时按同规则重命名，内部包名 `eui` / `luci-app-easytier-eui` / `app-meta-easytier-eui` 保持不变以兼容 opkg/apk）；Android、fnOS 原有 `EasyTier-EUI-*` 命名保持一致。Windows/macOS 不提供 headless 包，已删除 `package-windows.py`/`package-macos.py` 及入口脚本。
- `rust-build.yml` / `rust-mips.yml` / `rust-fnos.yml` / `rust-openwrt.yml` 的 artifact 名与发布收集目录同步改为 `EasyTier-EUI-*`；`release_asset_keys` 支持新 Linux 资产名（未发布旧名，不保留旧 `eui-linux-*` 兼容解析）；体积阈值规则与 `verify-android-frontend.mjs` 模拟资产同步更新。
- 本地验证：`py_compile`、`node --check`、`check-openwrt-sources.py`（69 checks）、`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace --all-features --offline` **224 passed**；用临时隔离目录实跑 `package-linux.py` / `package-openwrt.py` 确认输出均为 `EasyTier-EUI*` 且带版本号（如 `EasyTier-EUI-linux-musl-aarch64-3.0.020701.tar.gz`）；Windows/macOS 仅通过 `package-desktop.py` 生成桌面 zip。CI `rust-ci.yml` run `52495792169`（commit `36a01d4`）**14/14 success**。

### 5.10 Linux 打包重构：无头单一 musl + 桌面固定 glibc 2.35（2026-12-30）

- **Linux 无头**：`package-linux.py` 移除 `--libc` / `--max-glibc`，四架构（`x86_64` / `aarch64` / `armv7` / `riscv64`）各只产出一个单一 musl 静态通用包 `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`；`BUILD_INFO` 标注 `variant=headless`、`product_variant=headless`、`libc=musl`；仍默认内置按 `et_version` 下载的 `easytier-core` / `easytier-cli`，保留 `--skip-et-core` / `EUI_BUNDLE_CORE=0`。
- **Linux 桌面**：`package-desktop.py` 新增 `x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu` 与绿色 `tar.gz` 分支，产物 `EasyTier-EUI-linux-<x86_64|aarch64>-<ver>.tar.gz`（顶层 `EasyTier-EUI/`，含 `eui-desktop` + `core/` + `README.txt` + `BUILD_INFO.txt`，归档回环解压校验），不生成 deb/rpm/AppImage；`BUILD_INFO` 写入 `linux_glibc_baseline=2.35`、`linux_build_image=ubuntu:22.04`。
- **固定 glibc 2.35 基线**：桌面构建固定 `.github/docker/rust-linux-desktop-2204.Dockerfile`（`FROM ubuntu:22.04`，预装 GTK3 / WebKitGTK 4.1 / libsoup3 / Node 24 / Tauri CLI）+ `tools/ci/run-linux-desktop-2204.sh`；`package-desktop.py` 构建前强制校验 `getconf GNU_LIBC_VERSION == 2.35`，打包前/后均执行 `check_linux_binary.py <eui-desktop> --libc glibc`（上限固化 2.35，无 CLI 覆盖参数），`--skip-build` 复用产物时同样校验。兼容范围：Ubuntu 22.04+、Debian 12+ 等已有 GTK3 / WebKitGTK 4.1（>=2.40）/ libsoup3 的系统；Debian 10（glibc 2.28 且无 WebKitGTK 4.1）仅使用无头 musl 包 + 浏览器。
- **`check_linux_binary.py`**：改为 `--libc musl|glibc`（默认 musl），musl 校验静态链接与无动态 `NEEDED` / 禁止依赖；glibc 解析 `readelf --version-info` 校验最高 `GLIBC_* <= 2.35`；`package-linux.py` 无参调用即 musl 校验，`package-desktop.py` 显式传 `--libc glibc`。
- **CI/工作流**：`rust-build.yml` Linux 无头矩阵改为 4 个 musl `headless` 包（Ubuntu 24.04 / 24.04-arm），Linux 桌面矩阵包含 `x86_64-unknown-linux-gnu`（Ubuntu 24.04）与 `aarch64-unknown-linux-gnu`（Ubuntu 24.04 arm），分别在固定 Ubuntu 22.04 镜像内原生架构构建（host Node/Python/Tauri CLI 步骤仅非 Linux 桌面执行）；`rust-ci.yml` 移除 `linux-glibc228-gate`，保留 x86_64/aarch64 musl 构建冒烟与 `check_linux_binary.py --libc musl`。
- **资产键与自更新**：`et_eui.rs` 映射 Linux 桌面 `linux-<arch>`（及历史 `linux-glibc-<arch>` → `linux-<arch>` 兼容）、无头 `linux-headless-<arch>`（保留 `linux-musl-<arch>` 兼容）；`self_update_asset_keys_for` 按 `product_variant=desktop|headless` 分离桌面与无头候选；旧前端 `platform=linux` 仍交付桌面、`platform=linux-musl` 兼容映射无头；Unix 更新脚本同时支持 `eui-desktop` 与 `eui` 并同步 `core/`。`verify-android-frontend.mjs` mock 资产与 D5/D6 兼容测试同步更新。
- **体积阈值与规范**：`size-baseline.json` 拆分 `EasyTier-EUI-linux-headless-*.tar.gz`（20MB）与 Linux 桌面 `EasyTier-EUI-linux-[!h]*.tar.gz`（30MB）；`tools/package/README.md`、`README.md`、`rust/apps/eui-desktop/README.md` 已写入命名、资产键、固定 glibc 2.35 基线与最低系统要求；旧 glibc 2.28 辅助文件（`.github/docker/rust-glibc228.Dockerfile`、`tools/ci/run-linux-glibc228.sh`、`tools/ci/build-linux-glibc228.sh`、`tools/ci/install-glibc-cross.sh`）保留但不再被 workflow 引用。
- **验证**：`py_compile`、`node --check tools/ci/verify-android-frontend.mjs`、`bash -n tools/ci/run-linux-desktop-2204.sh`、工作流 YAML/脚本参数静态检查与相关 Rust 单测（见 `14-progress-report.md` §25）；Linux 桌面产物的真实构建与运行冒烟需经 CI/容器实跑（本机 Windows 无法直接构建）。

### 5.11 Linux 桌面补齐 aarch64（2026-12-31）

- **打包脚本**：`package-desktop.py` 支持 `aarch64-unknown-linux-gnu`（`arch=aarch64`），Linux 自动识别 host `aarch64/arm64`；产物 `EasyTier-EUI-linux-aarch64-<ver>.tar.gz`，仍复用固定 `ubuntu:22.04` / glibc 2.35 基线、回环解压与 `check_linux_binary.py --libc glibc` 校验；不新增 deb/rpm/AppImage。
- **CI**：`rust-build.yml` `build-desktop` 新增 `EasyTier-EUI-linux-aarch64`（`ubuntu-24.04-arm`，原生 arm64 Docker 构建），与 x86_64 共用 `linux_desktop` 容器化路径；`Artifact/job` 名统一为 `EasyTier-EUI-linux-aarch64`。
- **下载/自更新**：`linux-aarch64` 资产键映射与桌面自更新选包逻辑已由既有 Rust 实现覆盖，并补充单测断言；前端 Linux 下载页现有 `aarch64` 按钮直接生效。

### 5.12 Linux 桌面补齐 riscv64（2026-12-31）

- **打包脚本**：`package-desktop.py` 支持 `riscv64gc-unknown-linux-gnu`（`arch=riscv64`），Linux 自动识别 host `riscv64/riscv64gc`；产物 `EasyTier-EUI-linux-riscv64-<ver>.tar.gz`，仍复用固定 Ubuntu 22.04 / glibc 2.35 基线、回环解压与 `check_linux_binary.py --libc glibc` 符号上限校验，不新增 deb/rpm/AppImage。
- **交叉构建**：新增 `.github/docker/rust-linux-desktop-riscv64.Dockerfile`：第一阶段在 `riscv64/ubuntu:22.04`（QEMU）内安装 riscv64 的 GTK3 / WebKitGTK 4.1 / libsoup3 等开发包并断言 glibc 2.35，作为 `/opt/riscv64-sysroot`；最终镜像为原生 amd64 Ubuntu 22.04（再次断言 glibc 2.35），安装 `gcc-riscv64-linux-gnu`/`g++-riscv64-linux-gnu` 与 sysroot 包装脚本，并将 sysroot 内绝对路径符号链接规范化为相对链接（如 `libdbus-1.so -> /lib/riscv64-linux-gnu/...` 在 amd64 主机解析为悬空，导致链接器回退到 `libdbus-1.a` 并缺 `libsystemd`），Rust/C 编译与链接均在 amd64 执行，无需 QEMU 模拟编译。`tools/ci/run-linux-desktop-2204.sh` 检测到 riscv64 target 时自动切换交叉镜像并注入 `PKG_CONFIG_*`、`CC_riscv64gc_unknown_linux_gnu`、`CXX_*`、`AR_*`、`RANLIB_*` 与 target linker。
- **CI**：`rust-build.yml` `build-desktop` 新增 `EasyTier-EUI-linux-riscv64`（`ubuntu-24.04` host，`linux_desktop` + `linux_desktop_riscv64` 标记），使用 `docker/setup-qemu-action@v3` 启用 riscv64 binfmt 仅在构建 sysroot 阶段模拟；job/artifact 名为 `EasyTier-EUI-linux-riscv64`。
- **下载/自更新**：`linux-riscv64` 资产键映射与桌面自更新选包逻辑由既有 Rust 实现覆盖，并补充 `release_asset_keys` / `self_update_asset_keys_for` 单测断言；前端 Linux 下载页现有 `riscv64` 按钮直接生效。
- **CI 实跑**：run `52799197456`（commit `ddc640d`）`EasyTier-EUI-linux-riscv64` **success**，sysroot QEMU 构建与 amd64 交叉编译/打包全流程通过；产出 `EasyTier-EUI-linux-riscv64-3.0.020701-977509.tar.gz` 22,840,532 B（21.78 MB，含内置 core），`BUILD_INFO` 标注 `product_variant=desktop`、`linux_glibc_baseline=2.35`、`eui_core=bundled`，`artifact-sizes.json` 无告警；同 run Linux 桌面 `x86_64` / `aarch64` 均 success（该 run 的 OpenWrt SDK 下载失败与本次改动无关）。

### 5.13 OpenWrt CI 下载重试与超时加固（2026-12-31）

- **问题**：run `52799197456` 中 `call-openwrt / 24.10.8 ipk x86_64` 与 `25.12.7 apk aarch64_generic` 下载 OpenWrt SDK 时 `curl: (92) HTTP/2 stream 0 was not closed cleanly: PROTOCOL_ERROR` 失败；`24.10.8 ipk aarch64_generic` 卡在 `Install SDK host tools` 的 `apt-get` 近 6 小时，导致 run 长期 `in_progress`、`release` job 被阻塞。
- **修复**：`rust-openwrt.yml` `sdk-build` job 增加 `timeout-minutes: 120`；`Install SDK host tools` 显式 `DEBIAN_FRONTEND=noninteractive`，apt 使用 `Acquire::http/https::Timeout=30`、`Acquire::Retries=3`，并用 `timeout 600/900` 限定 `apt-get update/install`；`Download OpenWrt SDK` 使用 `curl --http1.1 --connect-timeout 30 --speed-time 60 --speed-limit 1024`（小文件 `--max-time 60 --retry 3`），在 `downloads.openwrt.org` 与清华/NJU/腾讯 OpenWrt 镜像间轮询，支持 `curl -C -` 断点续传、逐次校验官方 `sha256sums`，并最多尝试 24 次；遇到低速（<1KB/s 持续 60s）或连接错误只重试当前 partial 文件，不会从 0 重新下载 246MB 的 SDK。
- **SDK 缓存**：使用 `actions/cache/restore@v4` / `actions/cache/save@v4` 按 `openwrt-sdk-v1-<sdk>-<arch>` 缓存 `~/.cache/eui-openwrt-sdk/{sdk.tar,file.txt}`；命中时跳过目录索引、校验与下载并直接解压，未命中时仅在下载校验并解压成功后保存缓存，后续 run 复用稳定缓存，避免反复直连 `downloads.openwrt.org`。

### 5.14 缓存预算、macOS runner/最低版本与 Android FFI 按 ET 版本缓存（2026-12-31）

- **缓存策略（10 GB 仓库缓存上限）**：
  - 所有需要 npm 的构建 job 保留/补齐 `actions/setup-node` 的 `cache: 'npm'`（含 `rust-build.yml` 桌面 Windows/macOS job；`frontend/package-lock.json` 作为依赖路径）。
  - Rust 缓存统一显式指定 `cache-workspaces`（否则根目录无 Cargo 工作区，缓存长期为空）：轻量 job（Linux 无头 4 架构、MIPS 2 架构、fnOS 2 架构、OpenWrt 4 个 SDK job、`rust-ci` 门禁/冒烟 job）启用目标目录缓存并指向 `rust`；重型 Tauri 桌面与 Android job 仅共享 Cargo registry/git 缓存（`cache-targets: false`，桌面额外声明 `rust/apps/eui-desktop/src-tauri` 独立 workspace），避免每个平台 1–2 GB 的 `target` 目录占满 10 GB；`build-ffi.yml` 保持 `cache: false`，由 FFI 产物缓存直接跳过构建。
- **macOS runner 与最低系统版本**：
  - `rust-build.yml` macOS x64 改为 `macos-26-intel`、arm64 统一改为 `macos-26`，保持两个架构均使用 macOS 26 版 runner 镜像构建；不再混用 `macos-15` 与 `macos-26`。
  - `tauri.conf.json` 显式设置 `bundle.macOS.minimumSystemVersion = "15.0"`；`package-desktop.py` 读取该配置注入 `MACOSX_DEPLOYMENT_TARGET=15.0`，并在 `verify_macos_app` 中校验 `Info.plist` 的 `LSMinimumSystemVersion == 15.0`（原始包及 zip 回环解压后都校验）。
- **Android FFI 产物缓存（按 EasyTier 版本）**：
  - `build-ffi.yml` 缓存的是 **EasyTier 内核 FFI**（`libeasytier_ffi.so`，由 EasyTier 源码 `easytier-contrib/easytier-ffi` 编译，不是 eui 的 CDylib）。在解析 `et_version` 后使用 `actions/cache@v4` 直接缓存单个 `ffi-cache/libeasytier_ffi.so`，key 为 `easytier-kernel-ffi-<et_version>-ndk26-<artifact>`（只含 ET 版本 + ABI + NDK，不含 EUI 应用版本/缓存格式前缀）；命中时跳过 Linux 依赖、JDK、Android SDK/NDK、cargo-ndk、protoc、Rust、EasyTier 源码 clone/版本校验/编译，仅把单个 `.so` 重新封装为上传用的 `easytier-ffi-<artifact>.tar.gz`（附 `BUILD_INFO.txt` 标注 `cached=true`）；未命中编译后保存单个 `.so` 并封装上传包。
  - 旧 `build-android.yml` 同步将 `.so` 缓存 key 改为按 ET 版本 `easytier-kernel-ffi-<version>-ndk26-<arch>`（去掉 commit 短哈希与版本前缀维度）。
  - 仍遵循 GitHub Actions Cache 约束：key 不可变、未使用约 7 天失效、总上限 10 GB，超出时按 LRU 淘汰旧缓存；ET 版本升级会生成新 key。
