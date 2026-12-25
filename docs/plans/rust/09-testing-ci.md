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
- Windows 7：`eui-win7-x64` 在 Win7 SP1 虚拟机 + Edge/Chromium 109 前端关键流程。
- 子命令/feature：`serve`/`cgi`/`core-host`/`win7` 裁剪，确认 OpenWrt/飞牛/Win7 不带 GUI/FFI host/多余传输依赖。

## 2. CI 矩阵

- 每个 PR：格式、clippy、单元测试、HTTP/CGI/socket 集成、旧数据夹具、`check_peers` 双路径、PC FFI 激活/回滚；MIPS 构建 + QEMU；Linux glibc/musl 构建冒烟。
- 发布（3 类产物）：
  - `eui`：Windows 10/11 x64、Win7 专用 `eui-win7-x64`、macOS、Linux glibc 2.28 + musl 1.2.6+（x86_64/aarch64/armv7/riscv64）、OpenWrt 全架构（含 mips/mipsel）；飞牛启用 `cgi`/socket 网关 feature，OpenWrt 最小构建禁用 `cgi`/`core-host`，Win7 禁用 `cgi`/`core-host`/FFI。
  - `eui-desktop`：仅 Windows 10/11、macOS。
  - Android APK：按 ABI 内置 `libeui_android.so` + `libeasytier_ffi.so`，无运行时下载。
- MIPS：专用镜像固定 nightly/musl-cross/build-std；编译、打包、QEMU 冒烟为发布阻塞；真机 TUN/核心为发布前检查。
- Windows 7：独立镜像/任务固定 `x86_64-win7-windows-msvc` 或冻结兼容工具链；Win7 SP1 + Edge/Chromium 109 回归通过才发布。
- 安全：`cargo audit`、`cargo deny`，限制依赖与许可证；Win7 兼容包固定依赖单独审计。

## 3. 内存 / 体积 / 性能验收

口径（已确认，基线已测）：
- **内存**：Python 版 `eui serve` 空闲 VmRSS 实测 **34.0 MB**（见 `tools/ci/memory-baseline.md`）；Rust 版目标 **≤ 17 MB（基线 50%）**，绝对上限 **20 MB（软门禁）**。
- **体积**：各 target 产物（`eui` 各 target、`eui-win7-x64`、APK 每 ABI）逐 release 记录大小，超阈值**告警**而非硬失败；基线稳定后再收紧为硬门禁。打包脚本已写入 `checksums.txt` / `artifact-sizes.json`，阈值见 `tools/ci/size-baseline.json`，汇总见 `tools/ci/artifact_size_report.py` 生成的 `artifacts/SIZE_REPORT.md`。

基线测量（结果见 `tools/ci/memory-baseline.md`，脚本 `tools/ci/mem_baseline.py`）：
- Python `eui serve` 空闲 VmRSS = 34.0 MB（已含 `mallopt(M_ARENA_MAX=2)` 调优）；
- 已补：Rust `eui serve` 实测值 Linux glibc VmRSS 2.7 MB / Windows WorkingSet 5.41 MB（见 `tools/ci/memory-baseline.md`；CI 门禁脚本 `tools/ci/check_eui_memory.py` 限制 ≤17 MB）；`easytier-core` 单实例、FFI host、系统服务增量仍待真机/扩展档位测量；
- glibc 下若实测存在 malloc arena 膨胀，启动早期 `mallopt(M_ARENA_MAX=2)`（必要时 `malloc_trim`）或改用 mimalloc/jemalloc；非 glibc 跳过。

性能压测：
- 轮询并发、`get_peers`/`collect_network_infos` 缓存命中、日志 tail、下载流式，确认无锁竞争/内存泄漏。

## 4. 发布门禁汇总

- 功能门禁：全量 API 契约通过（三 transport）；`check_peers` 双路径；P2 模块（自升级/STUN/Windows 打包/App 下载）全部可用。
- 兼容门禁：旧数据夹具双向可读；未知字段/注释/profile 不变。
- 平台门禁：Win7 冒烟、OpenWrt mips/mipsel QEMU + 真机、飞牛 CGI（+ 可选网关）、Android 授权/撤销/通知。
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

### 5.2 新增 Rust 工作流

| 工作流 | 触发 | 内容 |
|---|---|---|
| `rust-ci.yml` | `push`/`pull_request`，paths：`rust/**`、`frontend/**`、`tools/**`、`docs/plans/rust/**` | 快速门禁：`cargo fmt --check`、`clippy -D warnings`、`cargo test`（`setup-python 3.12` 跑 TOML 写回交叉验证）、`cargo audit`、`cargo deny`；`resource-gate` 用 `tools/ci/check_eui_memory.py` 校验 Rust `eui serve` ≤17MB；MIPS build-std 编译冒烟；glibc 2.28 / musl 构建冒烟 |
| `rust-build.yml` | `workflow_dispatch`（平台开关）+ tag 触发 | 发布构建：matrix 构建 `eui`（Windows 10/11、`eui-win7-x64`、macOS、Linux glibc 2.28 + musl、OpenWrt 全架构含 mips/mipsel、riscv64、armv7）；`eui-desktop`（Win10/11、macOS，Tauri bundler + 签名/公证）；上传 artifact + 体积记录 |
| `rust-android.yml` | `workflow_call` + push paths `android-rust/**`、`rust/apps/eui-android/**` | 先构建 `rust/apps/eui-android` cdylib（各 ABI），再构建 `android-rust/` APK 并内置 `libeui_android.so`；与 `build-android.yml`（Python 版）并行出包做灰度 |
| `rust-fnos.yml` | `workflow_dispatch` + tag | 飞牛 CGI 包（`eui cgi` + `index.cgi` 包装入口），可选 Unix Socket 网关变体 |
| `rust-mips.yml` | `workflow_call`（被 `rust-build.yml` 调用） | 专用 mips 镜像：固定 nightly + `RUSTC_BOOTSTRAP=1` + `-Z build-std=std,panic_abort` + musl-cross；编译 + 打包 + QEMU 冒烟，失败阻塞发布 |

### 5.3 关键配置

- **工具链固定**：`rust/rust-toolchain.toml`（主线）；MIPS/Win7 用独立 job 的 `RUSTUP_TOOLCHAIN` + build-std，不污染主线。
- **缓存**：`Swatinem/rust-cache`（按 target/toolchain 分离）；glibc 2.28 产物用基线容器，musl 用固定 musl 1.2.6+ 工具链。
- **签名/公证 secret**：Tauri 桌面发布需 `WINDOWS_CERTIFICATE`/`WINDOWS_CERTIFICATE_PASSWORD`（Authenticode）、`APPLE_CERTIFICATE`/`APPLE_CERTIFICATE_PASSWORD`/`APPLE_SIGNING_IDENTITY`/`APPLE_ID`/`APPLE_PASSWORD`/`APPLE_TEAM_ID`（公证）。
- **内存/体积门禁**：`rust-ci.yml` 或 `rust-build.yml` 加一个 Linux job 跑 `tools/ci/mem_baseline.py`，对比 `tools/ci/memory-baseline.md` 基线（Rust `eui serve` ≤ 17 MB），超阈值告警；体积逐 release 记录到产物清单。
- **Win7**：独立 job 用 `x86_64-win7-windows-msvc`（Tier 3）+ build-std，或冻结兼容工具链镜像；Win7 SP1 虚拟机冒烟为发布前检查。

### 5.4 过渡与收尾

- 过渡期：Python 的 `build.yml`/`build-android.yml` 与 Rust 的 `rust-*.yml` 并行运行，各自出包（Android 即 `android/` vs `android-rust/` 两 APK）。
- 收尾：Rust 全量灰度稳定后，归档/删除 Python 构建工作流，`rust-build.yml` 成为主发布入口；`build-ffi.yml` 保留（FFI 库来源不变）。

### 5.5 产出物清单（GitHub Actions 上传的包）

统一命名 `eui-<os>-<arch>[-<variant>]`、桌面 `eui-desktop-<os>-<arch>`、Android `...-android.apk`、fnOS `...-fnos-<arch>.fpk`、OpenWrt `eui_<ver>_<arch>.ipk`；全部附 `checksums.txt`。

| 工作流 | 目标 | 产出物 |
|---|---|---|
| `rust-build.yml` | Windows 10/11 x64 | `eui-windows-x64.zip`（eui.exe + 前端 dist + core/cli/FFI/wintun 等运行时） |
| | Windows 7 SP1 x64 | `eui-win7-x64.zip`（serve + 托盘，固定 Process，无 FFI） |
| | macOS x64 / arm64 | `eui-macos-x64.tar.gz` / `eui-macos-arm64.tar.gz` |
| | Linux glibc x64 / arm64 | `eui-linux-x64-glibc.tar.gz` / `eui-linux-arm64-glibc.tar.gz` |
| | Linux musl x64 / arm64 / armv7 / riscv64 | `eui-linux-x64-musl.tar.gz` / `eui-linux-arm64-musl.tar.gz` / `eui-linux-armv7-musl.tar.gz` / `eui-linux-riscv64-musl.tar.gz` |
| | OpenWrt 各架构 | `eui_<ver>_<arch>.ipk`（x86_64 / aarch64_cortex-a53 / arm_cortex-a7_neon-vfpv4 / mips_24kc / mipsel_24kc / riscv64 / loongarch64）+ `luci-app-easytier-eui_<ver>_all.ipk`；`easytier-core` 以官方 release 为准，不内置 FFI |
| | fnOS | `EasyTier-EUI-fnos-<arch>-<ver>.fpk`（`eui cgi` + `index.cgi` 包装入口） |
| | 桌面 Windows | `eui-desktop-<ver>-x64-setup.exe`(NSIS) + `eui-desktop-<ver>-x64.msi`，Authenticode 签名 |
| | 桌面 macOS | `eui-desktop-<ver>-aarch64.dmg` / `x64.dmg`（含 .app，签名 + 公证） |
| `rust-android.yml` | `android-rust` | `EasyTier-EUI-<ver>-android.apk`（分 ABI：arm64-v8a / x86_64 必选，armeabi-v7a 可选），内置 `libeui_android.so` + `libeasytier_ffi.so` |
| `build-ffi.yml`（复用） | 各平台 | `libeasytier_ffi.so` / `easytier_ffi.dll` / `libeasytier_ffi.dylib`（作为 rust-build / APK 的内置输入） |
| `rust-ci.yml` | PR | 不产发布包；可上传测试报告（可选） |

- 签名/公证：无 secret 时产出 **unsigned 预览包**并显式标注；有 secret 才出签名/公证正式包。
- 内存/体积报告：`rust-build.yml` 附内存基线对比与各 target 体积清单（对齐 §3、`tools/ci/memory-baseline.md`）。
