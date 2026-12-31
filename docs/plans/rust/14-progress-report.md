# 14 — 进度汇总（开发 / 测试 / 验收范围）

> 更新时间：2026-12-29（全量 `api.js` 响应字段契约 + PR MIPS 门禁）
> 配套文档：`11-acceptance-checklist.md`（逐项验收勾选）、`12-implementation-plan.md`（M0–M9 里程碑）、`09-testing-ci.md`（测试矩阵 / CI 门禁）。
> 使用方式：每次里程碑推进或跑完验证后更新本文件与 `11` 的勾选，避免只靠口头同步。

## 1. 总览

| 项目 | 当前状态 |
|---|---|
| 当前阶段 | **M0–M9 实现/本地自动化与 GitHub Actions 全平台打包闭环 ✅（2026-12-28 单一产物收敛矩阵实跑通过：`rust-build` run `52214310600`（`7f1a2e8`）25 success + release skipped、23 个 artifacts；`rust-ci` run `52214290149` 12/12；`rust-android` run `52214290148` 4/4）；2026-12-29 补齐 `api.js` 全量 76 端点响应字段契约与 PR MIPS 编译冒烟，`rust-ci` run `52485140698`（`88b8a88`）14/14 success；真机（Windows 10/11/macOS 桌面、OpenWrt、飞牛、Android）/灰度/签名公证待外部环境** |
| 代码规模 | workspace 13 个 member（11 crate + `eui` + `eui-android`）；另含独立 Tauri 2 工程 `rust/apps/eui-desktop` |
| 本地测试 | `cargo test --workspace --all-features --offline` **224 passed / 0 failed**（2026-12-29 复跑，新增 `api_response_contracts` 2 项全量契约）；`eui-desktop` 独立 workspace `cargo check --offline` 通过；重装后 Windows `package-desktop.py --skip-build --skip-frontend` 打包复验通过（2,785,911 B zip）；Android 本地打包因 Gradle 离线缓存缺 AGP 8.9.0 / cargo-ndk 与 Android targets 缺失阻塞 |
| 代码门禁 | 本地 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` 全绿；`cargo audit`/`cargo deny` 历史通过且 CI `audit-deny` 通过；Python `py_compile`、Node `node --check`、workflow YAML 解析通过；`win7` feature 已移除；GitHub Actions `rust-ci` run `52485140698` **14/14** 通过（新增 MIPS `mips_24kc`/`mipsel_24kc` 编译冒烟） |
| 验收清单 | `11` 共 35 项，已勾选 **26 / 35**（A 3/3、B 10/10、C 5/5、D 1/7、E 5/5、F 0/2、门禁 2/3；Windows 7 项废弃，新增 Windows/macOS 桌面唯一产物与 macOS `.app.zip`/自更新校验项；当前矩阵 CI 实跑见 §22，不替代真机/灰度勾选） |
| 本机构建产物 | 2026-12-28 单一产物矩阵 CI（run `52214310600`）已产出并回填：Windows 桌面 zip 6,064,603 B；macOS arm64/x64 `.app.zip` 6,466,171 / 6,794,388 B；Linux 8 包 2,341,464–2,997,015 B；Android 双 ABI 12,671,285 / 13,337,123 B；fnOS/OpenWrt/MIPS 见 §22.3 与 `tools/ci/memory-baseline.md`。历史旧产物尺寸见 §13/§20。 |
| 内存指标 | Linux(glibc) 空闲 `eui serve` VmRSS **2.7 MB**（目标 ≤17 MB，Python 基线 34.0 MB）；Windows 空闲 WorkingSet **5.41 MB**（记录见 `tools/ci/memory-baseline.md`） |
| Git 状态 | 当前分支 `feature/rust`；最新代码提交 `88b8a88` 已推送（全量契约测试 + 离线钩子 + PR MIPS 门禁），文档回填随后提交；既有未跟踪用户文件未纳入提交；`rust-ci` run `52485140698` 14/14 通过 |

## 2. 开发进度（按里程碑）

| 里程碑 | 范围 | 状态 | 已完成（证据） | 还缺什么 |
|---|---|---|---|---|
| 步骤 0 | 工具链 | ✅ | Rust 1.100.1（cargo/rustfmt/clippy）、Android targets、cargo-ndk 4.1.2、JDK17、SDK/NDK 26.1.10909125、Gradle 8.14.3；WSL2 `Ubuntu-26.04`（26.04.1 LTS）已重装到 `D:\wsl\Ubuntu-26.04` | WSL 旧数据不可恢复；新 WSL 尚未装 Rust/Node 等开发依赖 |
| M0 | workspace 骨架 | ✅ | 13 member + 排除 `eui-desktop`；`cargo fmt/clippy/test` 本地通过 | CI 未真实跑过 |
| M1 | `eui-domain` + `eui-config` | ✅ | 路径/安全校验；`Layout`/settings/et_run/tasks/TOML/原子写；与 Python 双读 parity（`tools/compat-check/dump.py` + `eui-config/tests/parity.rs`）；真实脱敏样本 `legacy.rs`（8 tests） | 与 Python 版写回交叉读已在 legacy 数据上完成：`tools/compat-check/dual_run_legacy_api.py`（隔离副本 + 临时 `eui-pydeps`）同一批只读/解析 API 双跑 13/13 通过（§13），TOML 写回由 `tomllib` 校验 |
| M2 | `eui-platform` + `eui-process` | ✅ | `env`/`paths`/`privilege`（UAC/pkexec/sudo/osascript）/`single_instance`/`autostart`（注册表/desktop/plist）/`net`（LAN IP + 默认网关）/`logging`（5MB×5 滚动 + 热调级）/`alloc`/`fs`（原子写/安全拼接）；`eui-process` `spawn`（detached + Job Object）/`pid`（启动时间 + exe + argv_hash 校验）/`status`（stale 清理 + 端口探活）/`stop`（TERM→KILL/进程树）/`lock`（内核锁）+ `fake-proc` 假进程桩集成测试（30 tests，含跨进程强杀释放锁/Job Object 关闭杀子进程） | 真机 UAC/pkexec 弹窗与 macOS/Linux 实机自启留待 D 真机 |
| M3 | `eui-et` | ✅ | `EtAdapter`/`SystemServiceControl`/`TunFdInjection`、`EtFacade`、`CoreBackend` resolve、`models`（补全 §2.4 原始模型）、`mapping`（CLI/FFI 共用 `peers_from_route_list`/`peers_from_collect_info`/`pair_to_view`/`relay_path`/`proxy_info` CIDR 匹配）、`state`、`ipc.rs`（§5 信封 + 4B BE 长度前缀帧）；4 份脱敏 fixtures（`cli_route_list`/`cli_peer`/`cli_proxy`/`ffi_collect_network_infos`）映射为同一 `PeerView` | 无（本里程碑编码与夹具验证已闭环） |
| M4 | `eui-et-process` | ✅ | `cli.rs`（原 `cmd.rs` 迁移+别名）、`service.rs`（`service install` 含 2.7.0/Nightly `--core-args`、跳过缺失配置、写 `et_run.json`；服务分流 `start/stop/status`）、`get_peers` 双分支（`peer` vs `route list`+`proxy`）与 `portal` 缺失/`failed to connect` 兜底、`command::run_cmd_timeout`（带超时 CLI 查询与 CREATE_NO_WINDOW）、`check_peers`（TCP `connect_timeout` RPC 就绪 + 提前退出快速失败 + CLI 轮询 + RAII 零宽限回收）、`fake-easytier-core`/`fake-easytier-cli` 二进制桩 + `process_e2e.rs` 5 项端到端测试全绿 | 无（本里程碑编码与桩测试已闭环） |
| M5 | `eui-et-ffi` + `eui-core-host` | ✅ | FFI：`symbols.rs`（`C-unwind` 符号表 + 能力位）、`metadata.rs`（`{version,source,checksum,abi_caps}` 落盘/加载 + 布局）、`actor.rs`（单线程串行 + shutdown）、`FfiAdapter`（1s TTL `_ffi_cache` 与 run/retain 失效、`collect_network_infos_raw`、`check_peers` RAII `TempRetainGuard` 排除临时实例、`free_string` 配对、同运行时 `catch_unwind` 接住 panic → `CoreError`）、mock cdylib（状态化实例/计数器/可控错误/`mock_reset_state`）；`eui-core-host`：`ipc.rs`（Windows named pipe 预创建下一实例 + 连接重试；Unix socket 0600 + stale 清理）、`host.rs`（6 个 `HostOp` 分发、未知 op/坏 JSON 返回 `InvalidRequest` 且不断连、`shutdown` 自连接唤醒 accept）、`client.rs`（`RpcFfiClient` 实现 `EtAdapter`、错误码还原 `CoreError` 变体）；测试：`ffi_m5.rs` 6 项 + 库内 panic 捕获单测 + `core_host_ipc.rs` 3 项（真实 mock DLL 全链路/并发/大帧/协议错误/子进程 FFI 崩溃隔离）全绿 | Windows/Unix 两侧测试均已通过（WSL 实跑 `cfg(unix)` Unix Socket 分支；修复 Linux PIE 无法 dlopen 的单测、改用系统 libc 验证缺符号）；真实 `easytier_ffi` 动态库已在本机真实栈验证，`examples/verify_real.rs` 待实机复核 |
| M6 | `eui-http` + `eui-service` | ✅ | 统一 `Dispatcher`（HTTP/CGI/wire 共用）；`ActionRouter` 已接入 `auth`/`configs`/`services`/`monitor`/`settings`/`et_core`/`peers`/`et_app`/`et_eui`/`windows`/`stun`；**传输**：`http_wire.rs` 轻量 HTTP/1.1（keep-alive/chunked/64KB 文件流式）、`server.rs` 自管 TCP accept + rustls 同端口协议嗅探（首字节 `0x16` 走 TLS，明文 301 到 https，发送 close_notify）、`UnixHttpServer`（`cfg(unix)` 0600 socket + 清理）；**HTTPS**：`https_cert.rs` 用 `ring` ECDSA P-256 手写 X.509 v3 PEM（离线无 `rcgen`；路径 `data/https/server.crt|server.key`、0600、SAN 对齐 Python、`force` 重签，`set_https_enabled(true)` 写盘+持久化）；**鉴权/日志**：`AttemptGuard` 落盘 `data/attempt_guard.json`（墙钟毫秒，CGI 跨进程锁定生效）、PBKDF2/令牌 Python 3.12 golden（`tools/compat-check/golden/pbkdf2_legacy.json`）、`settings.set_log_level` 热重载 tracing EnvFilter；**NAT**：`nat_check.rs` 移植 NatterCheck TCP/UDP STUN 探测（mock STUN 服务器本地分类测试），`StunService::nat_check_with` 可离线注入；**parity 修复**：`et_app.get_download_url` 缺失资产返回 `platform_arch_not_found`、`sys_info.et_version` 优先 `setting.json.et_version`（FFI/Nightly）、清理 `et_eui.rs`/`stun.rs` 乱码注释；测试：`eui-http` 31（WSL 含 Unix socket）、`eui-service` 39（含 `m6_contracts.rs` 5 + `three_transports.rs` 1）全绿；新增 `api.js` 清单契约（76 端点 → 74 有效路由全覆盖 + 2 个历史死接口白名单）、全量 76 端点响应字段契约（`api_response_contracts.rs` + fixture，含 `EUI_OFFLINE_NETWORK=1` 离线钩子）与 Python/Rust 双跑 13/13；修复 `configs.get_toml` 换行归一化；`ureq`/`rustls` 升级至 rustls 0.23.49 + ureq 3.6.0 | WSL Linux 已实跑 Unix Socket（`three_transports_return_identical_responses` 与 `unix_socket_serves_http_and_cleans_up` 通过）；`stun.nat_check` 公网真实结果待 D 真机；HTTPS 证书为 ECDSA P-256（离线无 `rcgen`，功能等价，若需严格 RSA 待可联网后替换）；全量响应字段契约已补齐（2/2，CI 14/14） |
| M7 | `apps/eui` 组合根 | ✅ | **配置**：`config.rs` 读取 `eui.toml` `[server]`（host/port/base_uri/https/socket，`toml_edit` 忽略未知字段），`EUI_*` 环境变量优先；**组合根**：`compose_auto` 读取 `setting.json.et_mode=="ffi"` → `core-host` feature 下用 `RpcFfiClient`（`endpoint_available` 探活，不可用回退 Process），无 `core-host` 时进程内 `FfiAdapter` 兜底；**进程生命周期**：`eui-platform::signal`（Unix SIGINT/SIGTERM、Windows `SetConsoleCtrlHandler`）+ `SingleInstanceGuard` 全局单实例锁（serve 用 `data/eui-single-instance.lock`、core-host 用 `core-host.lock`）；**子命令**：`serve`（TCP/HTTPS/UDS 模式、日志初始化、优雅退出）、`cgi`（`eui.toml`/env base_uri、日志）、`core-host`（`FfiAdapter::load_first` 候选直装/版本目录、`EUI_FFI_LIB`/`EUI_CORE_HOST_ENDPOINT` 覆盖、信号唤醒退出）；**feature 裁剪**：`serve`/`cgi`/`core-host`/`embed-frontend`/`desktop` 可选（`win7` 已移除），`desktop` 透传到 `eui-service` 编译期产品形态；独立 `cargo check` 通过；测试：`eui` config/compose + `m7.rs` 二进制集成：serve 单实例+TCP+退出后锁释放、cgi 响应、core-host 子进程 IPC 往返+shutdown | Unix SIGTERM 实跑用例 `cfg(unix)` 待 Linux CI/WSL；`eui.toml` 目前只读（尚未提供保存 API）；真机托盘/WebView 交互待验证 |
| M8 | 桌面壳 + Android | ✅（本地） | Android：`eui-android` 13 个 JNI 导出（新增 `configurePaths(filesDir, externalFilesDir)`；`Layout::with_dirs`/`Layout::android` 映射 `filesDir/data/setting.json`、`external/config`、`external/logs`、`filesDir/libs`、`filesDir/frontend`）、Kotlin `NativeBridge.kt`/`App.kt`/`MainActivity.kt` 已接线、`gradlew :app:compileDebugKotlin --offline` 通过、`eui-android` 6 tests；桌面壳：进程内启动 `eui` HTTP（`127.0.0.1:0`，不抢 headless 锁）、托盘菜单、关闭窗口隐藏到托盘、「停止组网并退出」先停服务、`window_open` 桥注入、自启动、`--core-host` 隔离、`eui` 以 `serve,core-host,embed-frontend,desktop` 编译；Windows 绿化 zip 与 macOS `.app.zip` 由 `package-desktop.py` 产出，macOS 自更新整包替换/回滚 | 真机/模拟器回归：VpnService 授权/撤销、磁贴、通知、自升级、灰度；桌面真实 Tauri 交互托盘/WebView2/WKWebView、macOS `ditto`/codesign/整包替换与 Windows 真机自更新、正式签名/公证 |
| M9 | 交叉编译 + CI | ✅（新矩阵实跑通过） | 全平台统一打包脚本 `tools/package/package-{android,linux,fnos,openwrt}.py` + `package-desktop.py` 与统一版本配置 `version.env`/`version_info.py`；产物写 `BUILD_INFO.txt`/`checksums.txt`/`artifact-sizes.json`，`size-baseline.json` 超阈值告警；`rust-build.yml` 收敛为 Linux 8 个无头包 + Windows/macOS 3 个桌面 zip + MIPS/OpenWrt/fnOS/Android，Release 仅收集 zip/tar.gz/fpk/apk/ipk；移除 `build-win7`、Windows/macOS headless 构建与 NSIS/MSI/DMG 收集，并删除本地 headless 打包脚本；`rust-ci.yml` feature check 更新为 `serve cgi core-host serve,core-host desktop`；新矩阵实跑 run `52214310600`（`7f1a2e8`）**25 success + release skipped、23 个 artifacts**，`rust-ci` run `52214290149` 12/12，`rust-android` run `52214290148` 4/4；glibc 四架构 `max_glibc=2.28`、musl 四架构静态 `needed=(none)`（§16/§17/§18/§22） | MIPS/QEMU/OpenWrt 真机 TUN、fnOS 真机开机恢复、Android 真机灰度；真实 Release 发布、macOS/Windows 真机自更新与正式签名公证、OpenWrt 其余架构待后续 |

## 3. 测试进度

### 3.1 命令与结果（2026-12-24 本机快照；最新门禁见 §13）

| 命令 / 项目 | 结果 |
|---|---|
| `cargo test --workspace --all-features --offline` | ✅ 173 passed，0 failed |
| `eui-desktop` `cargo test --lib` / `cargo check`（独立 workspace） | ✅ 2 passed / check 通过 |
| `android-rust` `gradlew :app:compileDebugKotlin --offline` | ✅ BUILD SUCCESSFUL |
| `cargo fmt --all -- --check` | ✅ 通过 |
| `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings` | ✅ 0 警告（待每次提交前复跑） |
| `android-rust`: `gradlew assembleDebug` | ✅ 产出双 ABI debug APK（`splits.abi`，非 fat APK） |
| `eui-desktop`: `cargo build` | ✅ debug 可执行文件产出（运行时窗口/托盘未验） |
| `tools/compat-check`（Python 参考双读） | ✅ `dump.py` 生成的 `golden/parity.json` 与 `eui-config/tests/parity.rs` 通过 |
| `tools/ci/mem_baseline.py` | ✅ 基线已记录（Linux 2.7 MB / Windows 5.41 MB） |

### 3.2 测试分布（2026-12-24 快照 173 个 + 桌面壳 2 个独立单测；最新 206 tests，见 §13）

| 模块 | 测试数 | 覆盖重点 |
|---|---:|---|
| `eui-config` | 9 | settings/et_run/tasks/TOML 注释与未知字段保留、与 Python parity、Android `Layout::android` 映射 |
| `eui-http` | 29 | 路由/base_uri、静态文件、RFC5987 下载、PBKDF2/HMAC token/CSRF/一次性下载 token、参数合并、CGI 输出；M6：`http_wire` 解析/响应/文件流/301、自签证书生成/PEM/SAN/强制重签、HTTPS 真实 rustls 握手 + 明文 301、Python PBKDF2/令牌 golden、Unix socket `cfg(unix)` 用例 |
| `eui-et-ffi` | 18 | mock cdylib 加载/符号缺失/能力位/`collect_network_infos`/`parse_config`/TUN 冒烟；M5：TTL 缓存与失效、free_string 配对、TUN 错误聚合、check_peers RAII 清理、FfiActor 串行、同运行时 `C-unwind` panic 捕获、元数据落盘 |
| `eui-et` | 14 | 后端解析、facade、映射助手与 4 份 CLI/FFI fixture、IPC 分帧/信封、状态 |
| `eui-et-process` | 14 | 命令/服务/端口/解析单测 + 假 core/cli 桩 `process_e2e` 5 项（check_peers 4 场景 + 前台/系统服务全链路） |
| `eui-service` | 39 | 配置 CRUD/share/rollback、实例启停/重启/自启、鉴权全链路、HTTP/CGI 一致性、前端字段契约、zip（STORED/DEFLATE）、任务状态缓存、peers/stun；M6：HTTPS 设置+证书落盘、日志热重载、AttemptGuard 跨进程锁定、迁移 P1 端点契约/200 vs 500、下载 token 白名单、STUN NAT 类型 TCP/UDP 本地 mock 分类、三 transport 一致（HTTP/CGI/wire + Unix socket `cfg(unix)`） |
| `eui-core-host` | 3 | 真实 mock FFI 经 named pipe 全链路（start/status/snapshot/check_peers/stop）、并发客户端、1MB+ 大帧、未知 op/坏 JSON/缺参不断连、错误码映射、shutdown 干净退出、子进程 FFI 崩溃隔离 |
| `eui-android` | 6 | mock facade 下 start/stop/status、peers JSON、version、profile 校验、Android 布局映射（filesDir/external）与 `configurePaths` 空值校验 |
| `eui-desktop`（独立） | 2 | `eui serve` 监听行解析/URL 构建、`window_open` URL 校验 |
| `apps/eui` | 10 | 组合根 Process/FFI(RpcFfiClient)/自动回退、`eui.toml`/env 配置优先级、`serve` 单实例+TCP+锁释放、`cgi` 输出、`core-host` 子进程端到端（mock DLL + IPC + shutdown） |
| `eui-domain` | 2 | 安全/密码原语 |
| `eui-platform` | 17 | 环境/LAN IP/日志热调级/轮转、路径、自启注册表、单实例锁、原子写、zip slip、特权、退出信号标志 |
| `eui-process` | 12 | 文件锁、进程命令、Job Object、跨进程强杀释放锁、stale PID 清理、端口探活、进程树清理 |
| `mock-easytier-ffi` / `eui-desktop` | 0 | 桩库与桌面壳无单测 |

### 3.3 尚未建立的验证夹具（对应 `11` §G）

- M6：`api.js` 端点清单与全量响应字段契约已补齐（`eui-service/tests/fixtures/api_endpoints.json` 76 端点 → 74 有效路由覆盖 + 2 个 `known_dead` 白名单；新增 `api_response_contracts.rs` + `fixtures/api_response_contracts.json` 覆盖全部 76 端点并校验与清单完全一致，A 第 3 项已勾选）。
- M8：Android 真机/模拟器 VpnService/通知/磁贴/自升级、桌面壳 Tauri 托盘/WebView 运行时验证（本机无真机/桌面交互环境）。
- M9：MIPS/QEMU、fnOS 真机开机恢复、OpenWrt 真机 TUN；Windows 10/11 与 macOS 真机桌面、绿化 zip/`.app.zip` 自更新与签名公证；MIPS 以外的其余 OpenWrt 架构体积记录。（旧矩阵 GitHub Actions 全平台实跑与四架构 glibc 2.28 基线容器已完成，见 §16/§17/§18；`cargo audit`/`cargo deny`、压测、musl 符号检查、统一打包脚本与产物校验已在本地完成，见 §13；单一产物新矩阵已实跑通过，见 §22。）
- E：当前发布矩阵各 target 产物体积已在 run `52214310600` 回填；OpenWrt 其余架构体积记录待接入矩阵。

## 4. 验收范围与结果（对应 `11-acceptance-checklist.md`）

> 勾选项以 `11` 原文为准，本表只做范围汇总。当前 **26 / 35** 通过（门禁 2/3，发布门禁待真机/签名；Windows 7 项已废弃）。

| 范围 | 项数 | 已通过 | 状态说明 |
|---|---:|---:|---|
| A. 行为等价（双跑） | 3 | 3 | ✅ 配置/TOML 双读 parity；✅ legacy-data 整批只读/解析 API 双跑 13/13（`dual_run_legacy_api.py`，结果 `artifacts/verify-legacy-api-dualrun.json`）；✅ `api.js` 全量 76 端点响应字段契约（`api_response_contracts.rs` 2/2，CI run `52485140698` 14/14） |
| B. 契约（`cargo test` + CI） | 10 | 10 | ✅ 全部通过；WSL Linux 实跑 `three_transports_return_identical_responses` 与 `unix_socket_serves_http_and_cleans_up` |
| C. 数据兼容 | 5 | 5 | ✅ `setting.json`/`et_run.json` 往返 + 未知字段保留、PBKDF2 旧哈希可登录、TOML 写回 Python `tomllib` 可读、带编号 `core/`/未知缓存保留、`tasks/*.json` 中断恢复 |
| D. 平台（运行态） | 7 | 1 | 🟡 6 项待自动/真机/QEMU：Windows 桌面绿化 zip 真机自更新/托盘/WebView2、macOS `.app.zip`/`ditto`/codesign 与整包自更新、OpenWrt mips/mipsel 与其他架构、飞牛、Android；✅ Linux glibc 2.28/musl 静态校验已接入 CI 并通过（Windows 本地打包结构已复验，macOS 打包/回环验签已由 CI 实跑，均不替代真机项） |
| E. 性能 / 资源 | 5 | 5 | ✅ Linux VmRSS 2.7 MB、Windows WorkingSet 5.41 MB、`eui.exe` 422 KB、压测；✅ 当前发布矩阵各 target 产物体积与超阈值告警已在 CI run `52214310600` 记录/无告警（详见 `tools/ci/memory-baseline.md`；OpenWrt 其余架构未入矩阵） |
| F. 灰度（发布前） | 2 | 0 | Android Python vs Rust 灰度、桌面 Win10/11 + macOS 内测均未开始 |
| 门禁 | 3 | 2 | ✅ PR 门禁（`rust-ci` run `52485140698` 14/14，含 MIPS 编译冒烟）；✅ 资源门禁；❌ 发布门禁平台真机/签名/真实 tag Release 待补 |

**整体验收结论**：本地可自动化的核心库、全量前端 API 契约、构建冒烟与 PR 门禁已全部闭合；真机/平台矩阵、灰度与签名公证仍未达到发布判定条件。

## 5. 未提交改动与风险提示

- **未提交**：`rust/`（含桌面壳）、`android-rust/`、`.github/workflows/rust-*.yml`、`docs/plans/rust/`、`docs/rules/shell-safety.md`、`docs/rules/project_rules.md`、`AGENTS.md` 等；建议在完成一轮本地门禁后尽快分批提交，避免再次丢失。
- **数据安全约束**：见 `docs/rules/shell-safety.md`（禁止 `$home` 等自动变量、递归删除白名单校验、WSL 备份等）。
- **WSL 环境**：新 `Ubuntu-26.04` 已装在 D 盘，但旧 `ext4.vhdx` 不可恢复；WSL 内开发依赖尚未重装。
- **待清理**（需确认）：`D:\eui-recovery\` 恢复产物（约 15 GB）、Gradle 损坏包 `D:\x64\gradle-dist\gradle-8.14.3-bin.zip.corrupt.bak`、安装镜像 `D:\wsl\download\ubuntu-26.04.1-wsl-amd64.wsl`。

## 6. 下一阶段优先级与断点（2026-12-24 重启前收尾）

> 门禁基线：`cargo fmt --all`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` **全部通过**；Windows + WSL Linux 均通过（最新 206 tests passed）；桌面壳 `cargo check`/`cargo test --lib` 通过；Android Kotlin 编译通过；`cargo audit`/`cargo deny` 通过；验收清单 **21 / 34**（详见 §13）。

1. **P0 — CI 实跑**：GitHub Actions 实跑 `rust-ci.yml`/`rust-build.yml`/`rust-fnos.yml`/`rust-mips.yml`/`rust-android.yml`，验证各 target 交叉编译、MIPS/QEMU、打包脚本与 artifact 上传；WSL 已实跑 `cargo test --workspace --all-features`（含 Unix Socket 用例）。
2. **P0 — 新矩阵 CI 与真机/灰度**：提交后实跑 `rust-build.yml` 验证 Windows 绿化 zip、macOS `.app.zip`（`ditto`/可执行位/符号链接/ad-hoc/codesign 回验）与 Linux 8 包；真机/灰度覆盖 OpenWrt mips/mipsel QEMU/真机 TUN、飞牛 fnOS CGI + `.fpk` 开机恢复 + 可选 socket 网关、Android `android-rust`（VpnService/磁贴/通知/自升级/灰度）、Windows 10/11 + macOS 桌面托盘/WebView 与自更新整包替换、正式签名公证（Windows 7 已移出支持范围）。
3. **P1 — 剩余验收夹具与 B/C 范围补齐**：~~`api.js` 清单驱动路由契约、legacy-data API Python vs Rust 双跑；`cargo audit`/`cargo deny` 执行~~（已在 §13 完成）；余下 `api.js` 其余端点响应字段级断言。
4. **P1 — 打包完善**：按 §22 单一产物矩阵补齐 OpenWrt 其余架构 CI 与产物、各 target 体积回填（Windows/macOS 新 zip、Linux 8 包；glibc 2.28 基线容器验证、musl 依赖检查与压测已在 §13/§18 完成）。
5. **提交**：按里程碑拆分 commit，确保 `cargo fmt/clippy/test` 全绿后入库。

### 断点注意事项

- **死锁已修复**：`download.rs` 三个任务构造函数曾在结构体字面量内先 `state.lock().clone()`（`MutexGuard` 临时变量活到语句结束）再调 `task_id()`（二次加锁），导致 `cache_state_roundtrip` 死锁；已改为先取 `base` 局部变量，单测 0.06s 通过。
- **编码注意**：`et_eui.rs`/`stun.rs` 内少量**注释**曾被 PowerShell 5.1 `Get-Content`/`Set-Content` 错误转码为 mojibake（仅在注释内，不影响代码、测试与 clippy；后续用 `edit` 工具顺手改回中文）。**严禁再用 PowerShell 文本命令改写 UTF-8 源文件**，一律用 `edit`/`write` 工具或 Python `encoding='utf-8'`。
- **测试耗时提示**：`frontend_field_contracts` 跑 `settings.sys_info?keys=...,release_info,repo_stars` 时若缓存不存在会后台拉 GitHub（约 19s）；后续可注入 mock 或预置新鲜缓存避免测试依赖外网速度。

## 7. 本机全平台构建与冒烟（2026-12-24 晚）

### 7.1 构建前调整

- **feature 进一步裁剪**（`rust/apps/eui/Cargo.toml`、`src/compose.rs`）：`serve`/`cgi` 不再依赖 `eui-et-ffi`；仅 `core-host` feature 引入 `eui-core-host`/`eui-et-ffi`。无 `core-host` 构建（飞牛/OpenWrt/Linux 包、Win7 方案）不提供 FFI 子进程，`compose_auto` 在无宿主时回退 Process 适配器。
- **跨目标修复**：`eui-platform::alloc::tune_allocator` 的 `mallopt` 限定 `target_os="linux", target_env="gnu"`（musl/Android bionic 无 `mallopt`）；`signal.rs` 函数指针转换补 `as *const ()` 消除警告；`privilege.rs` 仅 Windows/test 保留 `quote_cmdline_only`，消除跨目标 dead_code。
- **飞牛脚本**：统一由 `tools/package/package-fnos.sh` 构建 `x86_64-unknown-linux-musl` 静态 `eui`（`--no-default-features --features cgi`），复用 `EasyTier-EUI`/`EasyTier-EUI.User` 模板、ET `2.7.1`（优先本地 `easytier-linux-x86_64-2.7.1.zip`，缺失下载）、`frontend/dist`，走官方 `fnpack cert import` + `fnpack build` 签名；CGI wrapper 以 `APPDEST="$DIR/.."` 执行 `$APPDEST/bin/eui cgi`。
- **OpenWrt 结论**：`tools/package/package-openwrt.sh` 已参数化 `arch`、可选前端与 ET core 目录，不内置多架构分支；`a53/a7/mips/mipsel/riscv64` 由 CI 矩阵按 target 传入（交叉工具链/`-Z build-std` 在 CI 准备）。ipk 为 opkg/ipkg 兼容外层 gzip tar（`./debian-binary` + `./control.tar.gz` + `./data.tar.gz`）。
- **Linux 包脚本**：新增 `tools/package/package-linux.sh`，输出 `eui-linux-<x64|arm64|armv7|riscv64>-<libc>.tar.gz`。
- **冒烟脚本**：新增 `tools/ci/smoke-linux-eui.sh`、`smoke-fnos-fpk.sh`、`smoke-openwrt-ipk.sh`，覆盖 serve/API/静态资源、fpk 签名目录与 CGI 调用、ipk 结构与脚本语法。

### 7.2 本机产物与验证结果

| 产品 | 产物路径（相对仓库根） | 大小 | 本机验证 |
|---|---|---:|---|
| 飞牛标准版 `.fpk` | `artifacts/fnos/EasyTier-EUI-fnos-x86_64-2.7.020701-957009.fpk` | 12,709,718 B | `fnpack` 签名成功；`smoke-fnos-fpk.sh` 通过（CGI 返回 200 / `build_version`） |
| 飞牛用户版 `.fpk` | `artifacts/fnos/EasyTier-EUI.User-fnos-x86_64-2.7.020701-957009.fpk` | 12,710,151 B | 同上（appname=`EasyTier-EUI.User`） |
| Linux 静态 musl 包 | `artifacts/linux/eui-linux-x64-musl.tar.gz` | 2,803,110 B | `file`/`ldd` 确认 `static-pie` statically linked；`smoke-linux-eui.sh` 通过 |
| OpenWrt `eui` ipk | `artifacts/openwrt/eui_2.7.020701-957009_x86_64.ipk` | 12,686,474 B | `smoke-openwrt-ipk.sh` 通过（结构/init 语法/serve API） |
| OpenWrt LuCI 壳 ipk | `artifacts/openwrt/luci-app-easytier-eui_2.7.020701-957009-1_all.ipk` | 1,568 B | ipkg 结构校验 |
| Windows 后端包 | `artifacts/windows/eui-windows-x64.zip` | 2,584,818 B | 内置最新 `eui.exe`；解包结构校验 |
| Windows 桌面壳包 | `artifacts/windows/eui-desktop-windows-x64.zip` | 5,237,757 B | `eui-desktop.exe` release + 最新 `eui.exe` + `frontend` 结构校验 |
| Android release APK | `artifacts/android/release/EasyTier-EUI-arm64-v8a-release.apk` | 12,466,145 B | 含最新 `libeui_android.so`（含 `AndroidHooks`/新 JNI 方法）与 `libeasytier_ffi.so` |
| Android release APK | `artifacts/android/release/EasyTier-EUI-x86_64-release.apk` | 13,119,719 B | 同上 |
| Android debug APK | `artifacts/android/debug/EasyTier-EUI-{arm64-v8a,x86_64}-debug.apk` | 17,798,162 / 18,806,788 B | 同上（含最新 JNI） |

说明：

- Android release APK 因本机离线缺 `lint-gradle`，需跳过 `lintVitalAnalyzeRelease`/`lintVitalReportRelease`/`lintVitalRelease` 任务；编译、R8/资源与签名均已完成（`assembleDebug` 正常）。Android 真机 VpnService/磁贴/自升级等仍未验证。
- WSL `Ubuntu-26.04` 中 musl target 需对 `rust-toolchain.toml` 固定的 `1.100.1` 工具链执行 `rustup target add --toolchain 1.100.1-x86_64-unknown-linux-gnu x86_64-unknown-linux-musl`（stable 与 1.100.1 两份工具链并存，缺少前者会导致 `can't find crate for core`）。
- Windows 桌面壳 `eui-desktop.exe` 尚未跑交互式托盘/WebView 与签名公证；飞牛/OpenWrt 仍缺真机安装与开机恢复验证。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline`（**173 passed**）在本轮构建改动后全部复跑通过；桌面壳 2 单测此前通过。

## 8. Android 按钮/接口联调与缺陷修复（2026-12-24 晚）

- **验证清单**：`docs/plans/rust/15-android-frontend-verification.md` 覆盖页面-模块-操作场景-期望-结果，分别列出 FFI 与 Core 结果。
- **本地联调脚本**：新增 `tools/ci/verify-android-frontend.mjs`。FFI 模式以 `ANDROID_ROOT`/`ANDROID_DATA_DIR`/`ANDROID_EXTERNAL_DIR` 构造 Android 布局，启动 `eui core-host` + `eui serve`；Core 模式启动 `eui serve`。支持 `--core-dir` 指向真实 `temp/EasyTier-EUI/core`（真实 `easytier_ffi.dll`、真实 `easytier-core.exe`/`easytier-cli.exe`），不传时使用 mock/fake 桩快速回归。两种模式均按前端真实 API 路径/payload 请求，并以 Chrome headless + CDP 真实点击（配置保存、节点启动、设置操作、导航、`AndroidBridge` stub）。结果：真实 FFI + 真实 Core **118/118 通过**（记录 `artifacts/verify-android-frontend-real.json`；另用 `7easytier_ffi.dll` 复跑 FFI 59/59 通过），mock/fake 回归 **118/118 通过**（`artifacts/verify-android-frontend.json`）。
- **修复 1（任务状态被覆盖）**：`AsyncTask` 将裸 `TaskState` 写到与包装任务相同的 `tasks/<kind>/<id>.json`，后台进度更新会覆盖完整 `DownloadTaskState`/`UpdateTaskState`/`InstallCoreTaskState`，前端轮询下载/更新/内核安装进度随机报“任务不存在”。改为 `AsyncTask` 仅维护内存状态，由包装类型原子落盘完整结构；新增并发回归测试 `download::tests::wrapper_task_state_not_overwritten_by_inner_updates`。
- **修复 2（Core 自启后节点为空）**：`InstanceService::auto_start`/`rename_profile` 覆盖了 `ProcessAdapter::install` 写入的新 `rpc_portal`，系统服务模式下 `monitor.list` 返回空数组。现保留 install 生成/落盘的 `rpc_portal`；新增回归测试 `service::tests::auto_start_preserves_rpc_portal_written_by_system_service_install`。
- **修复 3（Android FFI 内核安装依赖外部 `tar`）**：`et_core.rs` 原调用 `tar -xzf` 解包 FFI 发布包，Android 无该命令；改为纯 Rust gzip+tar 解析（支持 ustar prefix 与 GNU longname），新增单测 `et_core::tests::extract_tar_gz_entry_handles_nested_and_longname`。
- **修复 4（FFI `collect_network_infos` 返回条数被当成错误，真机 `ffi call failed: unknown ffi error` 根因）**：真实 FFI 成功返回写入实例条数（`>=0`）、失败返回负数；Rust 原按 `ret != 0` 判错，加载真实 `easytier_ffi.dll` 后 `monitor.list` 必现 `unknown ffi error`（`get_error_msg` 无消息）。现按 `ret < 0` 判错、按返回 `count` 读取并释放条目；mock 同步改为返回真实 count 作为回归保护。
- **修复 5（Core 停止实例后设置内核日志级别报 500）**：`ProcessAdapter.change_log_level` 对历史 `et_run.json` 中已停止实例的旧 `rpc_portal` 调用 CLI 失败；现对齐 Python 仅对运行中的前台实例调用；新增回归测试 `process_e2e::change_log_level_skips_stopped_instances`。
- **门禁复跑**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` 全部通过（**177 passed**，较上轮 +4 回归测试）。

## 9. Android 7 项运行问题修复与全平台重打包（2026-12-24 晚二）

本轮按用户反馈的 7 个问题继续修复，全部使用本地真实 `temp/EasyTier-EUI/core`（`easytier_ffi.dll`/`easytier-core.exe`/`easytier-cli.exe`）联调，并重新构建全部平台产物：

1. **FFI 下载内核版本报 `.dylib` 未找到**：`eui-service/src/et_core.rs` 与 `apps/eui/src/compose.rs` 统一改为按平台解析 FFI 库名（Android/Linux → `libeasytier_ffi.so`、Windows → `easytier_ffi.dll`、macOS → `libeasytier_ffi.dylib`）；Android 仍用纯 Rust gzip+tar 解包提取 `libeasytier_ffi.so` 到 `filesDir/libs/`。
2. **GitHub 加速检测无检测时间/延迟**：新增 `eui-service/src/github_mirror.rs`（DNS TXT 发现、并发 HEAD 延迟/64KB 吞吐/API 探测、缓存 `github_proxy.json` 与排序）；`api/settings/github_mirrors`（含 `refresh=true`）返回真实 `delay`（秒）、`throughput`（B/s）、`status`、`supports_api`、`supports_range`、`file_size`、`label`。真实网络实测 S21 `delay0=0.22s throughput0≈846KB/s`、S21b 刷新后 `delay0=0.17s throughput0≈1.1MB/s`。
3. **`check_peers` 延迟全为 1ms**：真实 FFI pbjson 把 `uint64`（`latency_us`/`path_latency_latency_first`/`rx_bytes`/`tx_bytes`）序列化为 JSON 字符串；`eui-et/src/mapping.rs::value_as_f64` 兼容数字/字符串并接入延迟/丢包统计与 `check_peers`。真实公网节点 `check_peers` 实测 `status=1 latency=42ms`（修复前回落 `max(1)` 为 1ms），并新增 `pbjson_uint64_string_stats_are_parsed` 单测与联调断言（mock 12~15ms / 真实 >1ms）。
4. **节点列表无上传/下载数据**：`sum_stat`/`get_rx_bytes`/`get_tx_bytes` 改为 `value_as_f64` 解析真实字符串字节数；真实公网节点 `monitor.list` 实测远端节点 `lat_ms=38.53ms rx=513.00 B tx=564.00 B`，联调脚本新增 `--probe-peer` 校验非本地节点流量/延迟字段。
5. **Android VPN 启动/阻断撤销通知/快捷磁贴**：新增 `apps/eui-android/src/{adapter,vpn,jni_bridge}.rs` 与 Kotlin `AndroidHooks.kt`：`AndroidFfiAdapter` 包装 `FfiAdapter`（`supports_multi_instance=true`、多实例虚拟 IP/路由/魔法 DNS/流量/MTU 聚合、监控线程 60s 周期通知与路由变化同步、`stopVpn` 清理），通过 JNI 静态回调 `startVpn/showNotification/stopVpn` 驱动 `EasyTierManager`/`EasyTierVpnService` 启动通知、系统撤销（`onRevoke` 通知保留并通过 `stopAllNetworks` 清理）、`NativeBridge.startAutoNetworks/isAnyNetworkRunning/stopAllNetworks` 接入磁贴与 `VpnCoordinatorService`（不再盲目遍历所有 toml）。
6. **Android 开启 HTTPS 后“重启 Web 服务”无法访问/端口不是 15666**：`eui-http::HttpServer::start_managed`/`ServerShutdown` 支持停止并释放监听；新增 `apps/eui-android/src/http_runtime.rs`（`ManagedHttp` 固定 `0.0.0.0:15666`、读 `setting.json.https_enabled` 构证书启用同端口 HTTP/HTTPS 协议嗅探、同端口停止重建并重试绑定）；`ActionRouter` 增加 `restart_web` 回调与设置变更 hook（同步 Kotlin 日志级别/WebView 调试/忽略 SSL 错误/HTTPS 状态）；新增同端口 HTTP↔HTTPS 切换单测与 `build_android_http_server_honors_https_setting` 单测。
7. **Android 开启“启动重连”后打开应用不自动组网**：`eui-android` HTTP 启动成功后按进程一次启动后台线程执行 `InstanceService::start_all()`（尊重 `et_run.json` 的 `autostart`）与 `StunService::start_enable()`；磁贴启动改用 `startAutoNetworks`；新增 `service::tests::start_all_only_starts_autostart_profiles_and_stop_all_clears` 回归测试。

验证结果：

- **Rust 门禁**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` 全部通过（**198 passed**，本轮 +21 单测/回归）。
- **Android Kotlin**：`gradlew :app:compileDebugKotlin --offline` 通过；release/debug 重新打包（跳过离线缺失的 3 个 lintVital 任务），APK 内含新 `libeui_android.so` 与 R8 保留的 `AndroidHooks`。
- **本地联调（mock/fake）**：`node tools/ci/verify-android-frontend.mjs --modes ffi,core --json artifacts/verify-android-frontend.json` → **120/120 通过**（新增 S21b `refresh=true` 真测、C15 延迟 >1ms 断言）。
- **本地真实栈**：`--core-dir temp/EasyTier-EUI/core --modes ffi,core` → **120/120 通过**（`artifacts/verify-android-frontend-real.json`）；另 `--modes ffi --core-dir ... --probe-peer tcp://39.98.39.206:55599` → **60/60 通过**（`artifacts/verify-android-frontend-real-probe.json`：`check_peers status=1 latency=42`，节点 `rx=513.00 B tx=564.00 B lat=38.53`）。
- **全平台重打包**（最新产物，版本 `2.7.020701-957009`）：
  - Android：`artifacts/android/release/EasyTier-EUI-{arm64-v8a,x86_64}-release.apk`、`artifacts/android/debug/EasyTier-EUI-{arm64-v8a,x86_64}-debug.apk`
  - Windows：`artifacts/windows/eui-windows-x64.zip`、`eui-desktop-windows-x64.zip`（内置最新 `eui.exe`）
  - 飞牛：`artifacts/fnos/EasyTier-EUI-fnos-x86_64-2.7.020701-957009.fpk`、`EasyTier-EUI.User-...fpk`（`fnpack` 签名 + `smoke-fnos-fpk.sh` 通过）
  - Linux：`artifacts/linux/eui-linux-x64-musl.tar.gz`（`static-pie` + `smoke-linux-eui.sh` 通过）
  - OpenWrt：`artifacts/openwrt/eui_2.7.020701-957009_x86_64.ipk`、`luci-app-easytier-eui_2.7.020701-957009-1_all.ipk`（`smoke-openwrt-ipk.sh` 通过）
- **对照 Python FFI→Kotlin 调用清单补齐遗漏（后续补充）**：
  - `manager.getDeviceName()`：新增 `AndroidHooks.getDeviceName()` / `jni_bridge::get_device_name()` / `VpnBridge::get_device_name()`；`AndroidFfiAdapter::start_network` 在 `hostname` 为空时注入设备名后再 `FfiAdapter::start_network_content` 启动（保留 TOML 注释/字段），对齐 Python `ffi_adapter.start_network`。
  - 其余 Python 调用逐一对应：`showNotification`、`startVpn`、`stopVpn`、`setLogLevel`、`setWebviewDebug`、`setIgnoreSslErrors` 均通过 `AndroidHooks` 静态方法与 Rust `jni_bridge` 接通（`getEasyTierManager` 对应 `App.easyTierManager`/`MainActivity.easyTierManager`）。
  - **JNI 类加载关键修复**：Android 上 Rust 工作线程/JNI 新附着线程直接 `FindClass` 找不到应用类；改为在 Kotlin 进入的 `NativeBridge.init` 线程缓存 `AndroidHooks` GlobalRef，后台回调复用并清理异常。已用桌面 JVM + 假 `AndroidHooks` + mock FFI 实跑验证 `getDeviceName`/`showNotification`/`startVpn`/`stopVpn` 全部命中。
  - 启动失败检查 `error_msg` 并回收实例/停 VPN；多实例启动时通知文案走聚合；Android APK 已再次重打（`arm64-v8a` 12,470,265 B / `x86_64` 13,123,071 B；debug 17,802,080 / 18,810,983 B）。

## 10. Android 统一打包脚本与版本注入（2026-12-25）

对照旧 `.github/workflows/build-android.yml` 的打包步骤，新增本地/CI 共用的统一脚本：

- **统一脚本**：
  - `tools/package/package-android.py`：核心实现（Python 3.7+，Windows/Linux/macOS 均可运行）
  - `tools/package/package-android.sh`：Linux / macOS / WSL / Git Bash 入口
  - `tools/package/package-android.cmd`：Windows cmd 入口
- **旧 Action 行为对照**：
  | 旧 `build-android.yml` | 新统一脚本 |
  |---|---|
  | `easytier_ref` 构建/缓存 `libeasytier_ffi.so` | CI `build-ffi.yml` 生成 `android-aarch64` + `android-x86_64`；脚本 `--ffi-dir ffi-libs` 集成，本地直接使用 `jniLibs/<abi>/libeasytier_ffi.so` |
  | `npm install && npm run build`、复制 `frontend/dist` 到 Android assets | 脚本自动检测 `frontend/dist`，缺失时执行 `npm install && npm run build`，同步到 `android-rust/app/src/main/assets/frontend` |
  | `sed` 写 `run_configs.py BUILD_VERSION` | Rust 构建期 `EUI_BUILD_VERSION` 注入 `settings_service::build_version()` 并同步 Gradle `versionName`（不再修改受控源码） |
  | `sed` 写 `android/app/build.gradle versionName` | Gradle `build.gradle` 读取 `EUI_BUILD_VERSION`/`EUI_VERSION_CODE` 环境变量；`aapt dump badging` 已验 `versionName=2.7.020701-957009` |
  | `sed` 写 `ffi_adapter.py _FFI_LIB_VERSION` | 从 `libeasytier_ffi.so` 自动识别（或 `--ffi-version`）并通过 `EUI_FFI_VERSION` 注入 `eui-et-ffi::builtin_version()`；APK 内 `libeui_android.so` 已验包含 `2.7.1-0d9c52b1-20261115` |
  | 单 ABI `abiFilters` + 多 job | `--abis arm64-v8a,x86_64` / `EUI_ABIS` 单次 cargo ndk 多 ABI + Gradle splits |
  | `APK_KEYSTORE_BASE64` 解码 | 脚本支持 `APK_KEYSTORE_BASE64`（CI secret）或本地 `android-rust/release.keystore` |
  | `assembleRelease/Debug`、按 arch+version 重命名 APK | `--build-type release/debug/both`；输出 `EasyTier-EUI-android-{aarch64|x86_64}-{version}.apk` 及兼容别名，写入 `BUILD_INFO.txt` |
- **内置 FFI 版本语义**：`FfiAdapter::get_version()` 返回 `EUI_FFI_VERSION`；`et_core::install_ffi` 对齐 Python：请求版本与内置 FFI 归一化版本一致时删除手动 FFI 覆盖并清空 `setting.json.et_version` 直接使用内置库（新增 `builtin_ffi_version_matches_only_same_normalized_version` 单测）。
- **本地验证**：`cmd /c tools\package\package-android.cmd --offline --build-type both` 通过；产出：
  - `artifacts/android/release/EasyTier-EUI-android-aarch64-2.7.020701-957009.apk`（12,471,377 B）
  - `artifacts/android/release/EasyTier-EUI-android-x86_64-2.7.020701-957009.apk`（13,126,343 B）
  - debug 版本同名规则（16,920,969 / 17,905,811 B）；兼容别名同步更新
  - `aapt dump badging`：`versionName='2.7.020701-957009'`；`BUILD_INFO.txt`：`ffi_version=2.7.1-0d9c52b1-20261115`
- **GitHub Actions 复用**：`rust-android.yml` 改为 `build-ffi`（复用 `build-ffi.yml` 两个 ABI）→ `build-apk`（下载 FFI、调用 `bash tools/package/package-android.sh`、上传带版本号 APK）；`rust-build.yml` 补 `secrets: inherit` 以传递 keystore secret。`package-android.sh`/`.py` 语法检查与 workflow YAML 解析通过；Rust workspace **199 passed**。

## 11. 全平台统一打包脚本与统一版本配置（2026-12-25）

在 Android 统一脚本基础上，把 Windows / Linux / macOS / fnOS / OpenWrt 的打包逻辑全部收口为
「Python 核心 + `.sh` / `.cmd` 薄入口」，并由根目录统一版本配置驱动：

- **统一版本配置**：
  - 新增 `version.env`：`EUI_BUILD_VERSION`（应用版本）、`EUI_ET_VERSION`（EasyTier 版本）、
    `EUI_ET_REF`（FFI 源码 ref，默认 `v<EUI_ET_VERSION>`）、`EUI_VERSION_CODE`（Android versionCode）。
  - 新增 `tools/package/version_info.py` + `package_common.py`，统一解析优先级为
    **命令行参数 > 环境变量 > `version.env` > Rust `settings_service.rs`**，并输出到 GitHub Actions outputs。
  - `rust-build.yml` 新增 `version-info` job，Windows/Linux/macOS 矩阵、`rust-fnos.yml`、`rust-mips.yml`、
    `rust-android.yml`、`build-ffi.yml` 全部消费同一组输出；`build-ffi.yml` 默认按 `EUI_ET_REF` 拉取源码并校验
    `easytier/Cargo.toml` 版本与 `EUI_ET_VERSION` 一致。
  - `build-info.sh` 也优先读取 `version.env`，旧版 Python 构建脚本/工作流保持同一套版本语义。
- **统一脚本**：
  - `package-android.py`（已存在，增加 `--et-version` 与 FFI/ET 版本一致性校验、BUILD_INFO 写 et_version）
  - `package-windows.py/.sh/.cmd`：构建/复用 `eui.exe`、同步前端、输出 `eui-windows-x64.zip`（可选桌面壳）、
    `BUILD_INFO.txt`；
  - `package-linux.py/.sh/.cmd`：输出 `eui-linux-{x64|arm64|armv7|riscv64}-{musl|glibc}.tar.gz`；
  - `package-macos.py/.sh/.cmd`：输出 `eui-macos-{x64|arm64}.tar.gz`；
  - `package-fnos.py/.sh/.cmd`：构建 `eui cgi`、自动下载/复用统一 ET 版本的 `easytier-core/easytier-cli`、
    支持 `--appname both`、签名自动检测与 base64 secrets 解码、`manifest`/`index.cgi`/`app/ui/config` 生成；
  - `package-openwrt.py/.sh/.cmd`：生成 `eui_*.ipk` + `luci-app-easytier-eui_*.ipk`，可选
    `--include-et-core/--et-core-dir/--et-zip` 内置统一 ET 版本 core；
  - `package.sh` / `package.cmd`：统一分发器；fnOS 打包统一使用 `tools/package/package-fnos.sh`。
- **Workflow 对齐**：
  - `rust-build.yml`：版本解析 → 前端一次构建并上传 artifact → 各平台矩阵统一调用脚本；
    Windows 调用 `package-windows.py`，Linux/macOS 调用 `package-linux.sh`/`package-macos.sh`；
  - `rust-fnos.yml`：删除内联裁剪/打包逻辑，统一调用 `package-fnos.sh --appname both` 并注入签名 secrets；
  - `rust-mips.yml`：保留 `-Z build-std` 编译，打包统一调用 `package-openwrt.sh`；
  - `rust-android.yml`：新增 `version-info`，按统一 ET ref 调 `build-ffi.yml`，APK 打包传 version/et_version/version_code；
  - `rust-build.yml` 调 `rust-fnos`/`rust-android` 均 `secrets: inherit`。
- **本地验证**：
  - 全部 Python 脚本 `py_compile` 通过；全部 shell 脚本 `bash -n` 通过；5 份 Rust workflow YAML 解析通过；
  - Windows 本地生成 `eui-windows-x64.zip`、Linux/macOS `tar.gz`、无签名双版 `.fpk`、含内置 core 的双 `.ipk`；
    结构/权限/`manifest`/`index.cgi`/`BUILD_INFO` 校验通过；
  - WSL 使用统一脚本真实构建 `eui cgi`（x86_64 musl）+ 自动签名生成双版 `.fpk`，`smoke-fnos-fpk.sh` 通过；
  - WSL `smoke-openwrt-ipk.sh` 与 `smoke-linux-eui.sh` 对统一脚本产物校验通过（`build_version=2.7.020701-957009`）。

## 12. 验收缺口补齐（2026-12-25 晚）

本轮继续补齐 `11-acceptance-checklist.md` 中可在本机自动验证的缺口：

1. **C 数据兼容 3 项闭合**：
   - **TOML 写回 Python 可读**：`eui-config/tests/legacy.rs::toml_writeback_is_readable_by_python`，写回后调用带 `tomllib` 的 Python（`backend/.venv` / `EUI_PYTHON` / CI Python 3.12）解析并校验字段、注释与未知字段；`rust-ci.yml` 增加 `setup-python 3.12`。
   - **带编号 core 与未知缓存保留**：`et_core.rs::merge_core_preserves_numbered_and_unknown_files`，验证安装新 core 仅覆盖同名 `easytier-core/easytier-cli`，保留 `easytier-core-2.6.4`、`easytier-web-*.exe`、`wintun.dll`、`unknown.cache`。
   - **任务中断恢复**：`TaskState` 增加可选 `worker_pid`（序列化不暴露到 API），`AsyncTask` 记录 worker PID；`download::recover_interrupted_tasks` 在 `serve` 启动时扫描并在读取进度时懒惰恢复，将无存活 worker 的 RUNNING 任务标记 FAILED 且允许新任务重试；`download.rs::interrupted_tasks_are_marked_failed_and_allow_retry` 覆盖三类任务与活跃 worker 误伤保护。
2. **B 契约 3 transport 闭合**：
   - WSL Linux 实跑 `cargo test --workspace --all-features`：`three_transports_return_identical_responses`、`unix_socket_serves_http_and_cleans_up` 通过；
   - 顺带修复 Linux 侧测试兼容：`FfiAdapter._lib` 改为 `Option<Library>` 避免测试 dlopen PIE 测试进程、缺符号测试改用系统 libc、`quote_cmdline_only` 仅 Windows 编译、Unix 下未使用变量清理、`write_atomic` 临时文件名增加原子序号避免并发同纳秒碰撞。
3. **打包产物校验与体积门禁**：
   - 所有 `package-*.py` 输出目录新增 `checksums.txt`（SHA256）与 `artifact-sizes.json`，按 `tools/ci/size-baseline.json` 超阈值告警；
   - 新增 `tools/ci/artifact_size_report.py` 汇总生成 `artifacts/SIZE_REPORT.md`；`tools/ci/memory-baseline.md` 回填各 target 现有体积记录；
   - 新增 `tools/ci/check_eui_memory.py`（Linux `/proc` 实测 VmRSS + 阈值门禁），`rust-ci.yml` 增加 `resource-gate` job（≤17MB），并在 `eui feature builds` 增加 `serve,win7`。
4. **当前门禁结果**：
   - Windows：`cargo test --workspace --all-features --offline` **202 passed / 0 failed**；`cargo fmt` / `clippy -D warnings` 通过；
   - WSL Linux：`cargo test --workspace --all-features --offline` **202 passed / 0 failed**；`clippy -D warnings` 通过；
   - 内存门禁脚本对 Linux musl 产物最新实测 `VmRSS=2.2 MB ≤ 17 MB`（另一次测量 1.86 MB）；
   - `11` 验收清单更新为 **19 / 34**（A 1/3、B 10/10、C 5/5、D 0/6、E 3/5、F 0/2、门禁 0/3）。
5. **仍未完成**：见 `14` §3.3 / §6，主要是 GitHub Actions 实跑、真机/模拟器（Win7/OpenWrt/飞牛/Android/桌面 Tauri）、MIPS/QEMU、`api.js` 全量契约、legacy-data 整批双跑、压测、`cargo audit/deny` 与未构建 target 体积回填。

## 13. 自动化缺口闭合与依赖安全升级（2026-12-25 晚）

本轮把剩余可在本机自动验证的项闭合，并重打受依赖升级影响的全部产物：

1. **前端契约与旧数据双跑**：
   - 新增 `tools/compat-check/extract_api_manifest.py`，从 `frontend/src/utils/api.js` 提取 **76** 个端点到 `eui-service/tests/fixtures/api_endpoints.json`；
   - `actions.rs::api_manifest_routes_are_covered` 校验 **74** 个有效端点全部有路由覆盖；`services.system_service`、`stun.test_push_txt` 两个 Python 参考后端与前端视图均未实现/未调用的历史死接口记入 `known_dead` 白名单并断言白名单不变；
   - 新增 `tools/compat-check/dual_run_legacy_api.py`：把 `temp/EasyTier-EUI` 旧数据只读复制到隔离临时目录，同一批只读/解析 API 分别调用 Python 参考后端（临时 `eui-pydeps` 注入 tomlkit/psutil/dnspython 等，不污染 venv）与 Rust `eui serve`，逐字段比对 `{code,data}`，**13/13 PASS**（输出 `artifacts/verify-legacy-api-dualrun.json`）；
   - 双跑发现并修复 `configs.get_toml` 换行差异：新增 `normalize_universal_newlines` 对齐 Python 文本模式（`\r\n`/`\r` → `\n`），单测 `normalize_universal_newlines_matches_python_text_mode`；移除 Python 侧不存在的 `et_core.get_log_level` 用例、修正 `et_app.get_download_url` 参数。
2. **依赖安全与许可证门禁**：
   - `cargo audit`（WSL cargo-audit 0.23.0）修复 7 个公告：升级 `rustls 0.23.49`（`rustls-no-provider` + `ring`）、`ureq 3.6.0`（`webpki-roots` + gzip/json）、`rustls-webpki 0.103.17`、`webpki-roots 1.0.12`；显式安装 ring `CryptoProvider`，避开 aws-lc 构建链；Cargo.lock 170 个依赖扫描 **0 漏洞**；
   - `cargo deny check bans licenses sources`（WSL cargo-deny 0.22.3）：**bans ok / licenses ok / sources ok**；`rust/deny.toml` 允许列表加入 `GPL-3.0-only`，所有 workspace crate 显式声明 `license = "GPL-3.0-only"`；
   - rustls 0.23 API 适配：`CertificateDer`/`PrivateKeyDer`、`ServerConfig::builder_with_provider(...).with_safe_default_protocol_versions()`、`ServerCertVerifier` 的 TLS1.2/1.3 签名校验；ureq 3 `Agent::config_builder` / `resp.body_mut().read_json()` / `ureq::Error::StatusCode` 适配。
3. **Linux 二进制门禁、压测与桌面壳测试**：
   - 新增 `tools/ci/check_linux_binary.py`（glibc 符号上限/依赖检查、musl 静态检查、禁止 GTK/WebKit 等依赖）并接入 `rust-ci.yml` musl 构建步骤；本机 WSL 构建的 glibc 产物最高 `GLIBC_2.39`（本机 glibc 2.43），2.28 基线仍需 2.28 容器/CI；musl 产物实测 `libc=musl ok=True needed=(none)`；
   - 新增 `eui-service/tests/stress.rs`：`concurrent_polling_and_log_tail_no_race`（8 线程并发配置/状态/节点/日志 tail）与 `download_streaming_multiple_connections`（4 连接 1MB 流式下载），通过；
   - 桌面壳独立 workspace `cargo test --lib` 2 passed。
4. **门禁复跑**：
   - Windows：`cargo fmt --all -- --check` 通过、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings` 0 警告、`cargo test --workspace --all-features --offline` **206 passed / 0 failed**；
   - WSL Linux（rustls/ureq 升级后首次）：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace --all-features --offline` **206 passed / 0 failed**（含 `three_transports` Unix Socket 实跑）；
   - `py_compile`、全部 shell `bash -n`、Rust workflow YAML 解析、`git diff --check` 通过。
5. **依赖升级后全平台重打包与复验（`2.7.020701-957009`）**：

   | 产物 | 路径 | 大小 | 复验 |
   |---|---|---:|---|
   | Windows headless zip | `artifacts/windows/eui-windows-x64.zip` | 2,751,837 B | 统一脚本 `package-windows.cmd --offline` 重打，结构/版本校验 |
   | Windows desktop zip | `artifacts/windows/eui-desktop-windows-x64.zip` | 5,536,847 B | 同上（`eui-desktop.exe` + 最新 `eui.exe` + frontend） |
   | Android release APK | `artifacts/android/release/EasyTier-EUI-android-{aarch64,x86_64}-2.7.020701-957009.apk` | 12,660,229 / 13,323,215 B | `package-android.cmd --offline --build-type both` 重打；`verify-android-frontend.mjs --modes ffi,core` 120/120 通过 |
   | Android debug APK | `artifacts/android/debug/EasyTier-EUI-android-{aarch64,x86_64}-2.7.020701-957009.apk` | 19,204,609 / 20,313,593 B | 同上 |
   | Linux musl tar.gz | `artifacts/linux/eui-linux-x64-musl.tar.gz` | 2,982,424 B | WSL 统一脚本重打；`static-pie`；`smoke-linux-eui.sh` 通过；`check_linux_binary.py --libc musl` 通过 |
   | fnOS 标准版 fpk | `artifacts/fnos/EasyTier-EUI-fnos-x86_64-2.7.020701-957009.fpk` | 12,913,682 B | 签名成功；`smoke-fnos-fpk.sh` 通过（CGI 200 / build_version） |
   | fnOS 用户版 fpk | `artifacts/fnos/EasyTier-EUI.User-fnos-x86_64-2.7.020701-957009.fpk` | 12,914,215 B | 同上 |
   | OpenWrt eui ipk | `artifacts/openwrt/eui_2.7.020701-957009_x86_64.ipk` | 12,863,903 B | `smoke-openwrt-ipk.sh` 通过（结构/脚本语法/serve API） |
   | OpenWrt LuCI ipk | `artifacts/openwrt/luci-app-easytier-eui_2.7.020701-957009-1_all.ipk` | 1,511 B | ipkg 结构校验 |

   - `artifacts/SIZE_REPORT.md` 已按最新产物刷新（`tools/ci/artifact_size_report.py`）；各目录 `checksums.txt`/`artifact-sizes.json`/`BUILD_INFO.txt` 已由打包脚本重写；
   - 验收清单 `11` 更新为 **21 / 34**（A 2/3、B 10/10、C 5/5、D 0/6、E 4/5、F 0/2、门禁 0/3）。
6. **仍需外部环境补齐**：
   - GitHub Actions 实际触发运行与各交叉编译/上传路径；
   - 真机/模拟器：Android（VpnService 授权/撤销/TUN/通知/磁贴/`AndroidBridge`/自升级/灰度）、Win7 SP1 虚拟机、OpenWrt MIPS/mipsel QEMU 与真机 TUN 及其他架构、飞牛真机安装/开机恢复/可选 socket 网关、macOS 真机 `.app`/`.dmg`/codesign/notarize、Windows Tauri 真实托盘交互与 NSIS/MSI 签名安装器；
   - Linux glibc 2.28 符号上限需在 2.28 基线容器或 CI 中验证；
   - `api.js` 其余端点响应字段级断言、未构建 target 体积记录（Win7/arm64/armv7/riscv64/OpenWrt 其余架构）。

## 14. OpenWrt / iStore 标准包源、嵌入前端与 24.10/25.12 方案落地（2026-12-25）

按 `17-openwrt-istore-packaging.md` 完成 OpenWrt / ImmortalWrt / iStoreOS 标准包源与本地/CI 闭环：

1. **标准包源码（同一份源码供 SDK 与本地打包复用）**：
   - `openwrt/eui/`：`Makefile`（`RUST_PKG_FEATURES:=serve,embed-frontend`、`CARGO_PKG_ARGS+=--no-default-features` 保留 `--locked`、`CARGO_PKG_VARS` 注入 `EUI_FRONTEND_DIST`/`EUI_REQUIRE_FRONTEND_EMBED=1`，支持 `EUI_LOCAL_SOURCE_DIR` 本地 SDK 构建且跳过源码下载）、procd `easytier-eui.init`（启动前在 `/opt/easytier-eui/core/` 链接 `/usr/bin/easytier-core`/`easytier-cli`，不设置 `EUI_FRONTEND_DIR`）、UCI 默认配置；
   - `openwrt/luci-app-easytier-eui/`：客户端 JS view（`view.extend`/`ui`/`fs`/`poll`，无 Lua/`luci-compat`）+ `menu.d` + `acl.d`，`LUCI_DEPENDS:=+luci-base +eui`、`LUCI_PKGARCH:=all`；
   - `openwrt/easytier-core/Makefile`：按统一 ET 版本从上游源码构建 `/usr/bin/easytier-core` 与 `easytier-cli`（`rust/host` + `protobuf/host`）；
   - `openwrt/istore/app-meta-easytier-eui/`：`META_*` + `include ../../meta.mk`、`config.sh`、`logo.png`（不装应用清单/注册链接）；`openwrt/meta.mk` 随仓库携带供本地/SDK 构建元包。
   - `eui serve`/`cgi`/`core-host` 日志级别支持 `EUI_LOG_LEVEL` 覆盖（对齐 OpenWrt UCI `log_level`），新增单测。
2. **本地 `package-openwrt.py` 与冒烟**：
   - 默认 `--features serve,embed-frontend` + `apply_frontend_embed_env`，包内不再复制 `data/frontend`，init/config 直接复用 `openwrt/eui/files/`，LuCI 包直接复用 `openwrt/luci-app-easytier-eui`（无 Lua/无重复 config/无 `luci-compat`），`--include-meta` 可选生成 `app-meta-easytier-eui` ipk；
   - `smoke-openwrt-ipk.sh <eui-ipk> [luci-ipk] [meta-ipk]` 校验三类包结构/权限/脚本语法/LuCI JS/JSON/嵌入前端 `eui serve` API；`smoke-linux-eui.sh` 第二参数可选（无外置前端时验证内嵌）；
   - 本机用 WSL 构建 `serve,embed-frontend` musl `eui`，重新生成并冒烟：
     - `artifacts/openwrt/eui_2.7.020701-957009_x86_64.ipk`（2,982,437 B，不含 `data/frontend`，serve API `build_version=2.7.020701-957009` 通过）；
     - `artifacts/openwrt/luci-app-easytier-eui_2.7.020701-957009-1_all.ipk`（2,378 B）；
     - `artifacts/openwrt/app-meta-easytier-eui_2.7.020701-957009-1_all.ipk`（12,753 B）。
3. **CI 与静态校验**：
   - 新增 `tools/ci/check-openwrt-sources.py`（68 项检查：eui 内嵌前端/无 FFI/init/config 归属、LuCI JS view + `node --check` + JSON、meta 包边界、easytier-core 源码包、打包脚本默认内嵌前端等），本机通过；
   - `rust-ci.yml` 新增 `openwrt-static` 与 `openwrt-package-smoke`（真实 musl 内嵌前端构建 → 三类 ipk → 冒烟），并加入 `openwrt/**` 触发路径；
   - 新增 `rust-openwrt.yml`（24.10.8 ipk / 25.12.7 apk × x86_64 / aarch64_generic SDK 矩阵，构建 eui/LuCI/meta），`rust-build.yml` 已接入 `call-openwrt`；`rust-mips.yml` 改为先构建前端并以 `serve,embed-frontend` 编译、打包传 `--skip-frontend`。
4. **验证结果**：
   - 修复前端内嵌改动带来的 `eui-http` 测试导入缺失（`dispatcher.rs` 补 `use crate::Body`）并修正 `serve` 集成测试端点；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` **215 passed / 0 failed**（Windows；含内嵌前端测试与新增日志级别测试）；
   - `python -m py_compile`、`node --check`、workflow YAML 解析、WSL `bash -n` 与三类 ipk 冒烟通过。
5. **待外部环境**：`rust-openwrt.yml` SDK 实际下载/构建（24.10 ipk / 25.12 apk、x86_64/aarch64_generic）、OpenWrt 真机/容器安装与 TUN、ImmortalWrt feed 构建与 iStore app-hub 提交（维护者手动 PR）。

## 15. GitHub Actions 实跑与 CI 修复（2026-12-25）

推送 `feature/rust` 后首次触发 `rust-ci.yml` 与 `rust-android.yml`，按失败日志逐项修复：

1. **Rust 工具链/组件未安装到正确工具链**：`actions-rust-lang/setup-rust-toolchain@v1` 在仓库根目录找不到 `rust/rust-toolchain.toml`，默认安装 stable 且缺 `rustfmt/clippy` 与 musl target。各 workflow 显式固定 `toolchain: "1.100.1"`（与 `rust/rust-toolchain.toml` 同步），`quick-gate` 增加 `components: rustfmt, clippy`；`rust-mips.yml` 增加 `RUSTUP_TOOLCHAIN` 防止子目录工具链文件覆盖 nightly。
2. **空内嵌表 clippy 失败**：CI 无 `frontend/dist` 时 `EMBEDDED_FRONTEND_FILE_COUNT=0`，`clippy::absurd_extreme_comparisons` 报错；`eui-http/src/static_files.rs::available()` 加定向 `#[allow]` 并注释说明 dev/test 空表场景。
3. **musl 构建失败**：x86_64 musl 补齐 `--release` 修复 `check_linux_binary.py` 检查路径；`aarch64-unknown-linux-musl` 改用 `ubuntu-22.04-arm` 原生 runner（与 `rust-build.yml` 一致，避免缺 aarch64 cross linker）。
4. **Windows feature builds 失败**：job 级 `defaults.run` 未继承 workflow 级 `shell: bash`，`for ...; do` 被 PowerShell 解析；`quick-gate` 显式设置 `shell: bash`。
5. **Linux 端口测试竞态**：`eui-process::process_integration::fake_port_server_blocks_then_releases_port` 释放临时端口后偶发被占用；改为重试获取可用端口，消除 CI 抖动。
6. **Android 缺少 `NativeBridge.kt`**：`.gitignore` 中未锚定的 `easytier` 规则误忽略 `android-rust/app/src/main/java/com/easytier/eui/NativeBridge.kt`，导致 CI Kotlin 编译 `Unresolved reference 'easytier'/'NativeBridge'`；改为 `/easytier` 并补提交 `NativeBridge.kt`。
7. **`rust-ci.yml` 实跑全绿**（run `51810785063`，commit `401dd95`，9/9 job success）：
   - `fmt + clippy + test (ubuntu-22.04)` / `(windows-2022)`：成功（含 `eui` feature builds：`serve`/`cgi`/`core-host`/`win7`/`serve,win7`）；
   - `audit + deny`、`memory gate (Rust eui serve <=17MB)`、`OpenWrt package sources static checks`、`OpenWrt ipk package smoke (embedded frontend)`：成功；
   - `glibc 2.28 + musl build smoke`：`x86_64-unknown-linux-gnu`、`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`（ubuntu-22.04-arm）全部成功。
8. **其他 workflow 与外部环境**：
   - `rust-android.yml` 实跑全绿（run `51810739249`，commit `74ab59b`，4/4 job success：`version-info`、FFI Android `android-x86_64`/`android-aarch64`、`Android APK (release)`）；
   - `rust-build.yml` / `rust-fnos.yml` / `rust-mips.yml` / `rust-openwrt.yml` 定义在 `feature/rust` 而非默认分支，`workflow_dispatch` API 返回 404，需合并到默认分支或打 `v*` tag 后触发；
   - 本机无 Docker / QEMU / mips/mipsel/aarch64 交叉工具链，MIPS/QEMU 与其余架构交叉产物仍待真机/外部环境；glibc 2.28 已改用 GitHub Actions 上的 Debian buster 容器构建（见 §18）。

## 16. GitHub Actions 全平台打包实跑通过（2026-12-26）

以临时 tag `v0.0.0-ci-packaging-verify` 指向提交 `ade9513` 触发 `Rust build (release)`（workflow run `51882817462`，head `ade9513`，attempt 2，结论 **success**）：

1. **最终结果**：
   - `Rust build (release)`：**23/23 job success**（attempt 2），共上传 **21 个 artifacts**；版本/ET 版本为 `2.7.020701-957009` / `2.7.1`。
   - `Rust CI (gate)`：run `51882817500`，**9/9 job success**；`Rust Android`：run `51882817484`，**4/4 job success**。
   - attempt 1 仅 `eui-macos-arm64` 在排队阶段未分配到 runner（`steps=0`、`runner_name` 为空）被取消；使用 `rerun-failed-jobs` 重跑后 attempt 2 全绿，无代码改动。
   - 覆盖矩阵：`version-info`、`build-frontend`；Windows x64；macOS x64/arm64；Linux x64/arm64 glibc、x64/arm64/armv7/riscv64 musl；MIPS `mips_24kc`/`mipsel_24kc`；fnOS x86_64/aarch64；OpenWrt 24.10.8 ipk + 25.12.7 apk 各 x86_64/aarch64_generic；Android FFI 双 ABI + Android APK release。
   - 产物包括 `eui-windows-x64`、`eui-macos-{x64,arm64}`、`eui-linux-{x64,arm64}-glibc`、`eui-linux-{x64,arm64,armv7,riscv64}-musl`、`eui-{mips,mipsel}_24kc`、`fnos-{x86_64,aarch64}`、`openwrt-{24.10.8-x86_64,24.10.8-aarch64_generic,25.12.7-x86_64,25.12.7-aarch64_generic}`、`EasyTier-EUI-2.7.020701-957009-android` 及 FFI artifacts。
2. **本轮 CI 修复**：
   - `3e2494e`：`eui-config` 临时文件计数器改用 `AtomicU32`，兼容无 64 位原子操作的 MIPS 目标；`eui-platform::privilege` 的 `which`/`try_exec_and_parse` 仅在非 macOS Unix 编译，修复 `-D warnings` 下 macOS 死代码告警。
   - `7bfc739`：OpenWrt 顶层 make 会重写 `MAKEFLAGS`，命令行 `EUI_*` 变量不会转发到包级子 make；改为 export `EUI_PKG_VERSION`/`EUI_PKG_RELEASE`/`EUI_PREBUILT_EUI`/`EUI_LOCAL_SOURCE_DIR`/`EUI_FRONTEND_DIST`/`EUI_ET_VERSION`，Makefile 默认值保持不变，包级版本覆盖不污染 feeds 的 `lang/rust` 等包。
   - `be62f04`：`make defconfig` 会把包依赖缓存到 `tmp/.packagedeps`；准备 feeds 步骤也设置 `EUI_PREBUILT_EUI`，避免缓存成 `rust/host` 源码构建依赖。
   - `ade9513`：SDK 构建中 `package/.../compile` 默认递归编译运行态依赖源码，SDK 缺少 base feed 源码会导致 `luci-base` → `rpcd-mod-luci`/`lucihttp`/`ucode-mod-html` 缺头文件失败；CI 导出 `NO_DEPS=1` 关闭自动依赖递归，显式先构建 `package/feeds/luci/luci-base/host/compile` 与 `csstidy/host/compile`，再按顺序构建 `eui`、`luci-app-easytier-eui`、`istore/app-meta-easytier-eui`。
   - MIPS 使用固定 `nightly-2025-11-01` + `rust-src` + `-Z build-std`，musl 交叉工具链使用 GitHub 镜像 `cross-tools/musl-cross` release `20261001`；macOS runner 使用 `macos-15`，Intel 目标交叉编译。
3. **OpenWrt CI 预编译 `eui` 策略**：
   - 标准源码构建路径（真实 OpenWrt buildroot / SDK 默认）保持 `PKG_BUILD_DEPENDS:=rust/host` + `rust-package.mk` 不变。
   - CI 先以同一 Rust 源码与工具链交叉编译 `serve,embed-frontend` 的 `eui`（`EUI_REQUIRE_FRONTEND_EMBED=1`），再通过导出的 `EUI_PREBUILT_EUI` 让 SDK 直接安装该二进制；`EUI_PKG_VERSION`/`EUI_PKG_RELEASE` 为三个自有包的专属覆盖变量，避免命令行全局 `PKG_VERSION`/`PKG_RELEASE` 影响 feeds 包。
   - `eui` 包仍唯一拥有 `/etc/init.d/easytier-eui` 与 `/etc/config/easytier-eui`，init 启动前在 `/opt/easytier-eui/core/` 建立指向 `/usr/bin/easytier-core`/`easytier-cli` 的符号链接且不设置 `EUI_FRONTEND_DIR`；LuCI 包保持纯客户端 JS view，无 Lua/`luci-compat`。
4. **仍需外部环境**：OpenWrt/ImmortalWrt 真机或容器 TUN 与 iStore app-hub 提交、MIPS QEMU 冒烟、fnOS 真机开机恢复、Android 真机 VpnService/灰度、Win7 SP1 与桌面托盘/WebView 真机、macOS/Windows 签名公证（glibc 2.28 基线已在 §18 补齐）。

## 17. 对照旧版源构建补齐非 Docker 缺口（2026-12-26）

对照旧 `.github/workflows/build.yml` 与统一打包脚本，补齐除 Docker 外的缺失构建产物与平台：

1. **缺口对照与落地**：
   - `build-frontend-user` → `rust-fnos.yml` 显式构建标准版 `frontend/dist` 与用户版 `frontend/dist-user`（`npm run build-user -- --outDir dist-user`，独立 `BASE_URI=/cgi/ThirdParty/EasyTier-EUI.User/index.cgi`），`package-fnos.py` 新增 `--user-frontend-dist` 与 `BUILD_INFO.user_frontend_base`，用户版 `.fpk` 不再复用标准版前端；`smoke-fnos-fpk.sh` 校验两类 `index.html` 的 `BASE_URI/assets/`。
   - `build-windows-amd64` / `build-macos-{amd64,arm64}` 桌面 GUI → 新增 `tools/package/package-desktop.py`/`.sh`/`.cmd`（接入 `package.sh`/`package.cmd`），基于 Tauri CLI 2 构建 Windows NSIS+MSI 与 macOS x64/aarch64 DMG，统一重命名为 `eui-desktop-<ver>-x64-setup.exe`/`eui-desktop-<ver>-x64.msi`/`eui-desktop-<ver>-<x64|aarch64>.dmg` 并写 `BUILD_INFO.txt`/`checksums.txt`/`artifact-sizes.json`；前端通过 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1` 内嵌进 `eui`；无签名凭据时输出 `signing=unsigned-preview`。
   - `build-linux-riscv64` / `build-linux-armv7` 及 x64/arm64 glibc → 原 `tools/ci/install-glibc-cross.sh`（Ubuntu 22.04 apt 交叉工具链，glibc 2.35）已废弃；改为 `.github/docker/rust-glibc228.Dockerfile`（Debian 10 buster，glibc 2.28 + buster 交叉工具链）在 `rust-build.yml` 四个 glibc 架构中通过 `tools/ci/run-linux-glibc228.sh` + `tools/ci/build-linux-glibc228.sh` 容器内交叉构建（`.github/workflows/rust-ci.yml` 新增 `linux-glibc228-gate` 四架构门禁）；`package-linux.py` 默认执行 `check_linux_binary.py --max-glibc 2.28`（musl 强制静态链接），`check_linux_binary.py` 实跑四架构 glibc 均为 `max_glibc=2.28`。本轮还修复 `riscv64gc-unknown-linux-musl` target 默认非静态的问题：`package-linux.py` 在 `RUSTFLAGS` 中追加 `-C target-feature=+crt-static`（保留 CI 的 `-D warnings`），并新增 `rust/.cargo/config.toml` 为直接 cargo 构建提供 target rustflags（否则动态依赖 `/lib/ld-musl-riscv64.so.1`，被 `package-linux.py` 校验拦截）。
   - 计划中的 Win7（旧版源无此专用构建）→ `rust-build.yml` 新增 `build-win7`：job 级 `RUSTUP_TOOLCHAIN=nightly-2025-11-01` 覆盖 `rust/rust-toolchain.toml`，`--no-default-features --features serve,win7,embed-frontend --target x86_64-win7-windows-msvc -Z build-std=std,panic_abort`；`package-windows.py` 新增 `--variant win7`，产出 `eui-win7-x64.zip`、`platform=win7-x64` 且跳过桌面壳。
   - `release` 汇总发布 → `rust-build.yml` 新增 `release` job（`permissions: contents: write`，tag push 或手动 `publish_release=true` 触发）：下载全部 artifacts，按安装包后缀收集并生成 `checksums.txt`，通过 `softprops/action-gh-release@v2` 发布；仅上传安装产物（过滤 BUILD_INFO/checksums/中间文件）。按用户要求不做 Docker 镜像/多架构 manifest。
2. **实跑结果（run `51899083566`，commit `f88815a`，`workflow_dispatch`）**：
   - **29/29 可执行 job success**（30 job，`Publish GitHub Release` 因未开启 `publish_release` skipped），共 **27 个 artifacts**；`frontend-dist`、Android FFI 双 ABI、fnOS x86_64/aarch64、OpenWrt 4 组、MIPS 2 组、Android APK 全部成功。
   - 新增产物尺寸：`eui-desktop-windows-x64` 10,588,843 B（含 NSIS 4,429,551 B + MSI 6,393,856 B）；`eui-desktop-macos-x64` 6,649,672 B（DMG 6,688,298 B）；`eui-desktop-macos-arm64` 6,492,695 B（DMG 6,528,431 B）；`eui-win7-x64` 2,659,591 B（内层 zip 2,660,499 B）；`eui-linux-armv7-glibc` 2,443,014 B；`eui-linux-riscv64-glibc` 2,609,700 B；`eui-linux-x64-glibc` 2,874,595 B；`eui-linux-arm64-glibc` 2,807,498 B；fnOS `fnos-x86_64` 25,834,588 B、`fnos-aarch64` 21,860,348 B。
   - 下载并检查桌面壳/Win7 artifact：Windows 桌面壳 `BUILD_INFO` 为 `tauri_version=2.7.20701-39519`、macOS 为 `2.7.20701-957009`、均 `signing=unsigned-preview`、`features=serve,core-host,embed-frontend`、`frontend_embed=true`；Win7 为 `variant=win7`、`platform=win7-x64`、`features=serve,win7,embed-frontend`。
3. **CI 首轮失败与修复（run `51896981781` → `f88815a`）**：
   - macOS 桌面壳因 `AUTOSTART_NAME` 仅在 Windows 使用而触发 dead_code 错误 → 加 `#[cfg(windows)]`；
   - Win7 job 在 `rust/` 目录下被 `rust-toolchain.toml` 覆盖为 stable，`-Z` 被拒 → job 级设置 `RUSTUP_TOOLCHAIN: nightly-2025-11-01`；
   - Windows MSI 拒绝大于 65535 的纯数字预发布字段（`957009`）→ `package-desktop.py` 新增 `normalize_windows_msi_semver`，将超限预发布字段折算到 `1..65535`（`2.7.20701-39519`），文件名与 `BUILD_INFO.version` 保持统一版本，`tauri_version` 记录实际传给 Tauri 的值。
4. **本地校验**：全部打包/CI Python `py_compile`、shell `bash -n`、Rust workflow YAML 解析、`git diff --check` 通过；本机用 `nightly-2025-11-01` + `build-std` 实际编译 `x86_64-win7-windows-msvc` 并用 `package-windows.py --variant win7` 打包通过；`package-desktop.py` 用假 NSIS/MSI 与 DMG bundle 目录验证重命名、semver 折算与 manifest 生成；fnOS 双版本 `.fpk` 用独立 `dist-user` 冒烟验证标准/用户 `BASE_URI` 不串；`eui-desktop` 独立 workspace `cargo check` 通过。
5. **未完成/限制**：桌面壳签名/公证与 Windows 证书签名（当前仅 unsigned 预览包，需外部证书 secrets）；真实 Win7 SP1/桌面托盘/WebView 真机验证；Release job 实际 tag 发布未触发验证；OpenWrt 其余架构矩阵未扩展；Docker 按范围排除（仅用容器作 glibc 2.28 构建环境）。glibc 2.28 基线已在 §18 补齐并实跑。

## 18. glibc 2.28 基线补齐与实跑（2026-12-26）

1. **实现**：
   - 新增 `.github/docker/rust-glibc228.Dockerfile`（`debian:buster` archive 源 + buster 交叉工具链，glibc 2.28）与 `tools/ci/run-linux-glibc228.sh`（宿主 runner 安装 Rust 1.100.1 与 target，挂载 workspace / `RUSTUP_HOME` / `CARGO_HOME` 运行容器）；
   - 新增 `tools/ci/build-linux-glibc228.sh`：强制校验宿主 glibc 为 2.28，按架构配置 linker/ar 后 `cargo build --release`；
   - `rust-build.yml` 四个 glibc 架构（x86_64 / aarch64 / armv7 / riscv64）全部改为 buster 容器构建，打包用 `--skip-build --eui-bin`；`rust-ci.yml` 新增四架构 `linux-glibc228-gate`；
   - `package-linux.py` 默认调用 `tools/ci/check_linux_binary.py`（glibc `--max-glibc 2.28`、musl 静态依赖），`--skip-binary-check` 可显式跳过；旧 `tools/ci/install-glibc-cross.sh` 标记 deprecated 且输出 2.35 警告；
   - 修复 `riscv64gc-unknown-linux-musl` 默认动态链接：`package-linux.py` 在 `RUSTFLAGS` 追加 `-C target-feature=+crt-static`（保留 CI 的 `-D warnings`），`rust/.cargo/config.toml` 为直接 cargo 构建兜底。
2. **实跑结果**：
   - `rust-ci.yml` run `51913139880`（commit `37b1886`）：**12/12 job success**（含四架构 `glibc 2.28 baseline` 门禁、musl 冒烟、OpenWrt 包冒烟、audit/deny、内存门禁）；
   - `rust-build.yml` run `51913153423`（commit `37b1886`，`workflow_dispatch`）：**30 job（29 success + release skipped），27 个 artifacts**；四架构 glibc 产物日志均为 `max_glibc=2.28 allowed=2.28`（构建与打包两次校验），四架构 musl 产物均为 `needed=(none)`；
   - 产物：`eui-linux-x64-glibc` 2,918,130 B、`eui-linux-arm64-glibc` 2,807,162 B、`eui-linux-armv7-glibc` 2,443,711 B、`eui-linux-riscv64-glibc` 2,608,960 B；`eui-linux-riscv64-musl` 2,663,191 B 已通过静态校验。
3. **仍待外部验证**：真机/模拟器运行态（Win7 SP1、OpenWrt/mips TUN、fnOS 开机恢复、Android 灰度、桌面托盘/WebView）；签名/公证与真实 tag Release 发布。

## 19. OpenWrt 实机验证与 procd env 修复（2026-12-26）

在 ImmortalWrt 25.12.2（r38135-0c4cd0f9920a，x86_64，apk-tools 3.0.5）上实机验证 `openwrt-25.12.7-x86_64`：

1. **上传文件误用**：路由器 `/tmp/upload.apk` 为外层 artifact zip（`PK..`，2,995,587 B，SHA256 `99a024df...`），不是 apk；解压后内部三个 `.apk` 可正常 `apk add --allow-untrusted`。
2. **实机发现并修复 procd env bug**：原 init 脚本多次调用 `procd_set_param env`，procd 每次都会重建 env 表，导致仅最后一个 `EUI_LOG_LEVEL` 生效，`EUI_HOME`/`EUI_HOST`/`EUI_PORT` 丢失，服务实际监听默认 `127.0.0.1:5666`。修复为单次调用传入全部变量（提交 `a5ba49d`），并在 `check-openwrt-sources.py` 与 `smoke-openwrt-ipk.sh` 增加“仅允许一次 `procd_set_param env` 且包含全部变量”的校验。
3. **CI 重构建验证**：`rust-ci.yml` run `51916597799` **12/12 success**；`rust-build.yml` run `51916621289` 的四个 OpenWrt SDK job 全部 success，新 `openwrt-25.12.7-x86_64` artifact（3,000,003 B；`eui-2.7.020701-r957009.apk` 2,984,254 B / SHA256 `a16583736c4414c60e34de7801954bb9078b3631521de467636b429c38efc0f1`）通过 `apk add --allow-untrusted --force-reinstall` 在路由器上覆盖安装。
4. **实机结果**：
   - `ubus call service list` 显示 `EUI_HOME=/opt/easytier-eui`、`EUI_HOST=0.0.0.0`、`EUI_PORT=15666`、`EUI_LOG_LEVEL=warn` 全部生效；
   - `netstat` 显示 `eui` 监听 `0.0.0.0:15666`，`http://10.10.76.120:15666/` 返回 200 与内嵌前端；
   - LuCI 登录后 `/cgi-bin/luci/admin/services/easytier-eui` 返回 200（标题 `ImmortalWrt | EasyTier-EUI`），`/luci-static/resources/view/easytier-eui.js` 返回 200；`/usr/bin/easytier-core`、`/usr/bin/easytier-cli` 已由 init 链接到 `/opt/easytier-eui/core/`。
   - 仍待验证：真实 TUN/组网数据面、其他 OpenWrt 架构（aarch64_generic/mips/riscv64 等）实机。

## 20. Windows 绿化版 exe 与安装版自更新（2026-12-26）

1. **问题**：Tauri 桌面安装包只有 NSIS/MSI，release 缺少前端下载页与 `et_eui.update` 约定的 `EasyTier-EUI-windows-x86_64-<ver>.zip` 绿化版 exe；Rust 自更新仍走旧 Python 的 `EasyTier-EUI.exe` + `assets/upgrade.bat` 布局，与 `eui-desktop.exe` / `eui.exe` 不匹配。
2. **修复**：
   - `package-desktop.py` 新增 Windows 绿化版 zip `EasyTier-EUI-windows-x86_64-<ver>.zip`（`EasyTier-EUI/eui-desktop.exe` + README + BUILD_INFO），并设置 NSIS `installMode=currentUser` 使安装目录可写；`rust-build.yml` 上传该 zip（release job 自动收集）。
   - `et_eui.rs` 自更新按当前可执行文件选择 release asset：桌面 `eui-desktop.exe`/`EasyTier-EUI.exe` 使用 `windows-x86_64`，headless `eui.exe` 使用 `eui-windows-x64`/`windows-headless-x86_64`；解压支持 `EasyTier-EUI/` 旧布局与单顶层目录布局，运行时生成 `upgrade.bat`（等待/终止旧进程、重试替换当前 exe、按需带 `serve` 参数重启），完成后延迟退出当前进程让脚本完成替换。
3. **校验**：新增 Rust 单测覆盖 asset key、更新目录/exe 解析与脚本生成；`cargo fmt --check`、`cargo clippy -p eui-service --all-targets --all-features -- -D warnings`、`cargo test -p eui-service --all-features` 全绿；用假 bundle 跑 `package-desktop.py --skip-build` 验证绿化版 zip 结构（`EasyTier-EUI/eui-desktop.exe`、README、BUILD_INFO）与 `BUILD_INFO`/checksums 生成。
   - 真实 CI 构建 run `51960649607`（commit `933e7ac`）的 `eui-desktop-windows-x64` job success，artifact 内含 `EasyTier-EUI-windows-x86_64-2.7.020701-957009.zip`（6,059,699 B；内层 `EasyTier-EUI/eui-desktop.exe` 18,128,384 B + README + BUILD_INFO），同时含 NSIS 4,432,402 B / MSI 6,402,048 B。
   - 该 run 的非 Windows 编译暴露 Windows 专用 helper 的 dead-code（`-D warnings`），已在 `22abeb0` 用 `#[cfg(any(windows, test))]` 修复；`rust-ci.yml` run `51963495709`（commit `04603c2`）**12/12 success**；`rust-build.yml` run `51961675307`（commit `22abeb0`）25 个非 macOS job 全部 success（4 个 macOS job 因 runner 排队被取消，待后续补跑；此前 `37b1886` 的 macOS 构建已成功）。
4. **仍待验证**：Windows 真机 NSIS 安装后的应用内自更新（下载→退出→替换→重启）与 MSI（若安装到 Program Files 可能需要管理员权限）；签名/公证。

## 21. Linux / macOS / fnOS / OpenWrt / Android 同类问题审计与修复（2026-12-27）

逐项对照 release asset 命名、前端下载页（`et_eui.download_easytier_eui`）与 `et_eui.update` 自更新路径，发现并修复如下同类问题：

1. **Linux（glibc / musl）**：
   - 问题：release 资产是 `eui-linux-<x64|arm64|armv7|riscv64>-<glibc|musl>.tar.gz`，但 `fetch_release_info` 只剥离 `EasyTier-EUI-` / `-<ver>` / `.zip/.fpk/.apk`，未生成 `linux-<arch>` / `linux-musl-<arch>` 键，下载页与自更新均报无 URL；`do_update` 也只按旧 zip + `EasyTier-EUI/` + `assets/upgrade.sh` 处理，不支持 tar.gz 与 `eui` 进程。
   - 修复：`release_asset_keys` 增加 Linux/macOS/桌面 DMG/Windows headless 等别名映射；`download_easytier_eui` 支持 Linux tar.gz（文件名取 URL basename，profile 合并用 tar 解包/重打）；自更新支持 tar.gz 解包、`find_update_root`/`find_update_exe` 识别 `eui`、运行时生成 `upgrade.sh`（等待/终止旧进程、替换当前可执行文件、`nohup eui serve` 重启），完成后延迟退出当前进程。
2. **macOS**：
   - 问题：下载页按钮期望 `macos-aarch64` / `macos-x86_64`；自更新期望同名键；新 release 只有 `eui-macos-{x64,arm64}.tar.gz`（headless）与 `eui-desktop-<ver>-{x64,aarch64}.dmg`（桌面），均无对应键。
   - 修复：`macos-x86_64` / `macos-aarch64` 映射到桌面 DMG（供 MacOS 下载页直接下载 `.dmg`，不再走 zip 合并）；`eui-macos-{x64,arm64}.tar.gz` 映射到 `macos-headless-*` 供 headless `eui` 自更新（复用 Linux tar.gz 更新逻辑）。**macOS 桌面 `.app`（DMG）** 自更新目前显式提示“请下载新的 DMG 安装包更新”（不误用 headless 包替换 `.app`），DMG 自动替换待后续实现。
3. **fnOS（`.fpk`）**：
   - 问题：标准版资产键 `fnos-x86_64` / `fnos-aarch64` 原本可解析，但 `do_update` 的 fnOS 分支仍是旧 Python 布局，尝试复制 `app/backend` 并执行 `.venv/bin/pip install`，而 Rust `.fpk` 的 `app.tgz` 只有 `bin/`（`eui`/core/cli）、`frontend/`、`ui/`，导致更新失败。
   - 修复：fnOS 分支检测到旧 `backend/` 时保留旧逻辑；Rust 布局时复制 `bin` / `frontend` / `ui` 到 `TRIM_APPDEST`（保留数据/配置目录），不再执行 pip；新增 `apply_rust_fn_os_update` 单测。用户版 `EasyTier-EUI.User` 仍不支持自更新。
4. **Android（APK）**：
   - 审计：`package-android.py` 产出 `EasyTier-EUI-android-{aarch64|x86_64}-<ver>.apk`，`release_asset_keys` 生成 `android-aarch64` / `android-x86_64`，与下载页 `arch=aarch64/x86_64` 及 `get_self_update_url`（`os=android` 时忽略当前 exe 名）一致；`do_update` Android 分支只设置 `file_path` 并由前端 `AndroidBridge.installApk` 安装，链路无命名错位。
   - 注意：`version.env` 的 `EUI_VERSION_CODE` 目前为 `1`，正式发布自升级前应按版本递增（避免系统包管理器/商店的版本比较问题）。
5. **OpenWrt（ipk / apk）**：
   - 审计：OpenWrt 包由 opkg/apk 管理，release 资产为 `eui_<ver>_<arch>.ipk` / `eui-<ver>-r<rev>.apk` 及 LuCI/meta 包，不参与 `et_eui.download_easytier_eui` 与通用 Linux 自更新；若放行会让 OpenWrt 误下载通用 musl tar.gz 覆盖包管理文件。
   - 修复：新增 `eui_platform::env::is_openwrt()`（`/etc/openwrt_release`），`EtEuiService::update` 在 OpenWrt 直接返回提示“OpenWrt 请通过 opkg/apk 更新 EasyTier-EUI”；新增 `update.openwrt_use_package_manager` / `update.macos_desktop_use_dmg` 五语言文案。
6. **本地校验**：新增 `release_asset_keys`、各平台 `self_update_asset_keys_for`、`unix_upgrade_script`、`fnos_rust_update_copies_bin_frontend_ui` 单测；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` 全绿（eui-service 45 项单测）。仍待真机/外部环境：Linux/macOS 实际自更新、fnOS 真机 `.fpk` 升级、Android 真机 APK 自升级与 OpenWrt 包管理器升级流程。

## 22. 每平台单一产物收敛（2026-12-28）

按「每平台单一清晰产物」调整分发矩阵、下载/自更新链路、测试与文档；所有产物版本仍由根目录 `version.env` 解析（命令行 > 环境变量 > `version.env` > 默认值）：

### 22.1 最终发布矩阵

| 平台 | 唯一发布产物 | 说明 |
|---|---|---|
| Windows 10/11 x64 | `EasyTier-EUI-windows-x86_64-<ver>.zip` | 内含 `EasyTier-EUI/eui-desktop.exe` + `README.txt` + `BUILD_INFO.txt`；不再发布 NSIS/MSI、Win7、Windows headless 包 |
| macOS arm64/x64 | `EasyTier-EUI-macos-<arm64\|x64>-<ver>.zip` | 顶层 `EasyTier-EUI.app`；不再发布 DMG、macOS headless 包 |
| Linux x64/arm64/armv7/riscv64 | `EasyTier-EUI-linux-<glibc\|musl>-<arch>-<ver>.tar.gz`（共 8 包） | 仅无头 `eui`；每架构保留 glibc 2.28 与 musl 两套 |
| Android | `EasyTier-EUI-<ver>-android.apk` | 分 ABI，内置 `libeui_android.so` + `libeasytier_ffi.so` |
| fnOS | `EasyTier-EUI-fnos-<arch>-<ver>.fpk` / 用户版 | 标准/用户版双包，行为不变 |
| OpenWrt | ipk/apk + LuCI/meta | 24.10 ipk / 25.12 apk，行为不变 |

Windows/macOS 已移除本地 headless 开发包脚本，仅保留 `package-desktop.py` 桌面产物（`EasyTier-EUI-windows-x86_64-<ver>.zip` / `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`）。

### 22.2 代码与打包改动

- **编译期产品形态**：`eui-service` 新增 `desktop` feature，`eui` 透传，`eui-desktop` 启用；`product_variant()` 返回 `desktop|headless`。自更新按 variant 选择资产：Windows/macOS 仅桌面版，Linux 仅无头版；不再依赖 exe 文件名猜测。`win7` feature、`Platform::Windows7` 及相关测试/注释已移除。
- **资产映射**：`release_asset_keys` 映射 Linux 8 包（`linux-<x86_64|aarch64|armv7|riscv64>` / `linux-musl-*`）、Windows 桌面 zip（`windows-x86_64`）、macOS 桌面 zip（`macos-aarch64`/`macos-x86_64`，兼容 `arm64`/`x64` 文件名），并保留 fnOS/Android 映射。
- **macOS 桌面打包**：`package-desktop.py` 以 `targets=["app"]` 构建，使用 `ditto -c -k --keepParent --sequesterRsrc` 打包，保留可执行位/符号链接/签名；生成后立即 `ditto -x -k` 回环解压并校验 `EasyTier-EUI.app` 可执行位与 `codesign --verify --deep --strict`。unsigned-preview 自动执行 `codesign --force --deep --sign -` 后再校验/打包。不移除/改用自定义 zip 解压器。
- **macOS 桌面自更新**：自更新下载 `.app.zip` 后以系统 `ditto -x -k` 解压到应用同目录临时目录，校验 `Contents/Info.plist`、可执行位与 `codesign --verify --deep --strict`；由外部辅助脚本 `upgrade-macos.sh` 等待旧进程退出、备份旧 `.app`、整包替换新 `.app`、替换后再次验签/检查可执行位，失败自动回滚并用 `open -n` 重启，日志写 `<base>/logs/app.log`。不再以 `.app` 路径直接拒绝更新，也不再提示下载 DMG。
- **macOS 下载页**：`MacOS.vue` 移除配置选择弹窗，直接下载 `.app.zip`（后端 `do_download_eui` 对 macOS 直出，不合并 profile）；五语言新增 `software.macOSDirectDownloadNote` 文案说明拖入「应用程序」。
- **Linux 下载页**：启用 musl armv7 下载按钮；Linux 无头自更新保持 tar.gz + `upgrade.sh`；Linux 下载在 profile 为空时直出 tar.gz，非空时合并配置后重打 tar.gz。
- **Windows 桌面打包**：`package-desktop.py` 以 `bundle.active=false`/`targets=[]` 跳过 Tauri bundler，直接整理 `eui-desktop.exe` 为 `EasyTier-EUI-windows-x86_64-<ver>.zip`；配置 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` 时用 `signtool` 对绿化 exe 做 Authenticode 签名（`EUI_SIGNTOOL` 可覆盖路径；`TAURI_WINDOWS_DIGEST_ALGORITHM`/`TAURI_WINDOWS_TIMESTAMP_URL` 继续生效），否则 `signing=unsigned-preview`；Windows 自更新仍下载该 zip 并由 `upgrade.bat` 替换当前 exe/重启。
- **CI/测试**：`rust-build.yml` 移除 Windows/macOS headless 与 `build-win7`，上传 Windows/macOS 桌面 zip，Release 仅收集 zip/tar.gz/fpk/apk/ipk；`rust-ci.yml` eui feature 循环更新为 `serve cgi core-host serve,core-host desktop`；`verify-android-frontend.mjs` 更新模拟 release 资产键、占位文件与 D5 Linux tar.gz 断言；`size-baseline.json` 改为 Windows/macOS 桌面 zip + Linux tar.gz 规则；`memory-baseline.md` 同步记录（`eui-win7-x64` 移出）。
- **文档**：`tools/package/README.md`、`rust/apps/eui-desktop/README.md`、`docs/plans/rust/01/05/09/11/12/13/16/README` 同步最终分发矩阵、打包/自更新/签名与回滚说明。

### 22.3 本地验证与待验证

- **已通过**：workspace `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline`（新增 `release_asset_keys`/`self_update_asset_keys_for`/macOS 更新脚本单测）；`eui-desktop` `cargo check --offline`；Python `py_compile`、Node `node --check`、workflow YAML 解析；Windows 假 bundle 实测 `package-desktop.py --skip-build` 生成 `EasyTier-EUI-windows-x86_64-9.9.90909-12345.zip`（内含 `EasyTier-EUI/eui-desktop.exe` + README + BUILD_INFO）及 `checksums.txt`/`artifact-sizes.json`。
- **GitHub Actions 实跑通过（2026-12-28，commit `7f1a2e8`）**：`rust-ci.yml` run `52214290149` **12/12**（含 `verify-android-frontend.mjs` 新资产键与 D5 断言、feature check）；`rust-android.yml` run `52214290148` **4/4**；`rust-build.yml` run `52214310600` **25 success + `Publish GitHub Release` skipped、23 artifacts**：
  - Windows `eui-desktop-windows-x64`：`bundle.active=false` 跳过 bundler 成功产出 `eui-desktop.exe`；artifact 内 `EasyTier-EUI-windows-x86_64-2.7.020701-957009.zip` 6,064,603 B，内含 `EasyTier-EUI/{eui-desktop.exe,README.txt,BUILD_INFO.txt}`，`signing=unsigned-preview`。
  - macOS arm64/x64：`targets=["app"]` 构建成功；`ditto -c -k --keepParent --sequesterRsrc` 打包 + `ditto -x -k` 回环解压 + `codesign --verify --deep --strict`（unsigned-preview 自动 ad-hoc 签名）全部通过；zip 6,466,171 / 6,794,388 B，顶层唯一目录 `EasyTier-EUI.app`，含 `Contents/MacOS/eui-desktop`（`0755`）、`Contents/_CodeSignature/CodeResources`、`Info.plist`、`icon.icns`。
  - Linux 8 包上传成功（2,341,464–2,997,015 B），OpenWrt 四份 SDK artifact（24.10 ipk / 25.12 apk × x86_64/aarch64_generic）均含 `eui`、`luci-app-easytier-eui`、`app-meta-easytier-eui`（iStore 元包）；Android 双 ABI APK 12,671,285 / 13,337,123 B；fnOS、MIPS 全部成功；`artifact-sizes.json` 无告警。
- **仍待外部环境验证**：真实 macOS 自更新整包替换/回滚与正式签名/公证（需 Apple 凭据）；Windows 真机绿化版自更新与正式 Authenticode 签名（需证书）；macOS/Windows 真机托盘/WebView；fnOS/Android/OpenWrt 真机升级；`Publish GitHub Release` 实际 tag 发布（本轮 `publish_release=false` 跳过）；OpenWrt 其余架构。

## 23. 全量 `api.js` 响应字段契约与重装环境恢复（2026-12-29）

### 23.1 全量契约测试

- **端点清单与 fixture**：`eui-service/tests/fixtures/api_endpoints.json`（由 `tools/compat-check/extract_api_manifest.py` 从 `api.js` 抽取）共 76 个端点；新增 `tests/fixtures/api_response_contracts.json` 逐端点声明期望 HTTP 状态、`{code,data}` 外壳、`data` 类型、必需字段与基础类型、非空字段、固定字段值、必需响应头及文件下载文件名规则。
- **表驱动测试**：`tests/api_response_contracts.rs`：
  - `response_contracts_cover_api_manifest_exactly`：校验契约 fixture 与 `api_endpoints.json` 完全一致（无漏测/多测/重复，method/path 对齐）；
  - `response_contracts_hold_for_all_api_endpoints`：在隔离临时布局预置 `setting.json`、`a.toml`、et_core/eui_core/peer/github_proxy 缓存、下载/更新/安装任务状态、日志文件、下载结果文件、代理与访问密码后，顺序派发全部 76 个端点并逐项断言；文件响应校验 `Body::File` 路径/下载名/MIME，`windows.download_mgr_pro` 后台任务等待状态落盘后清理。
- **离线网络钩子（仅测试开关）**：`download::offline_network_enabled()` 以 `OnceLock` 读取 `EUI_OFFLINE_NETWORK=1`；`get_api_with_layout`、`download_raw_file_with_layout`、`download_release_file_with_layout` 立即返回 `offline network disabled by EUI_OFFLINE_NETWORK`；`nat_check::default_nat_check_json()` 在离线模式走 `NatCheckConfig::offline()` 返回 `{"tcp":"unknown","udp":"unknown"}`。未设置环境变量时生产默认行为不变。
- **PR MIPS 编译冒烟**：`rust-ci.yml` 新增 `mips-compile-smoke` 复用 `rust-mips.yml`，并加入 `rust-mips.yml` 路径触发；2026-12-29 `rust-ci.yml` run `52485140698`（commit `88b8a88`）**14/14 success**（含 `mips_24kc`/`mipsel_24kc` 双端编译冒烟）。

### 23.2 本地门禁与打包环境恢复

- **Rust 门禁（2026-12-29，隔离 `CARGO_HOME`/`CARGO_TARGET_DIR` + 本地 MSVC/Windows SDK）**：
  - `cargo fmt --all -- --check` 通过；
  - `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings` 0 警告；
  - `cargo test --workspace --all-features --offline` **224 passed / 0 failed**（含 `api_response_contracts` 2/2；`eui-et-process` `process_e2e.rs` 6/6 通过，此前并行负载下 `check_peers_max_wait_returns_partial_and_adapter_method_works` 的 2s 时序抖动本轮未复现，单独重跑亦通过）；
  - `git diff --check` 通过。
- **Windows 本地打包复验**：`package-desktop.py --skip-build --skip-frontend --out-dir <隔离临时目录>` 复用既有 `eui-desktop.exe`（9,204,736 B），成功生成 `EasyTier-EUI-windows-x86_64-2.7.020701-957009.zip`（2,785,911 B，内含 `EasyTier-EUI/eui-desktop.exe`）及 `BUILD_INFO.txt`/`checksums.txt`/`artifact-sizes.json`。
- **Android 本地打包阻塞**：Gradle 8.14.3 可启动，但 `--offline` 下 `com.android.application:8.9.0` 插件不在本地缓存，`package-android.py --skip-rust --offline --skip-frontend --skip-lint` 在 Gradle 配置阶段失败；本机另缺 `cargo-ndk` 与 Rust 1.100.1 Android targets，仅可复用 `jniLibs` 中既有 `libeui_android.so`/`libeasytier_ffi.so`。记录为本地依赖/缓存阻塞，不伪造打包通过。
- **WSL 恢复阻塞**：`wsl` 无已安装发行版，`VirtualMachinePlatform`/`Microsoft-Windows-Subsystem-Linux` 为禁用（InstallState=2），当前 shell 非管理员，未启用/重启；`D:\wsl\backups` 备份与 `D:\wsl\Ubuntu-26.04\ext4.vhdx` 未触碰。
- **真机/凭据阻塞（如实保持未勾选）**：Windows Authenticode 证书、Apple 签名/公证 secrets、Windows/macOS/Android/fnOS/OpenWrt 真机验证、真实 tag Release 与 iStore 提交均缺外部条件；D 平台 6 项与 F 灰度 2 项保持未勾选，验收清单当前 **26 / 35**。

## 24. 统一 `EasyTier-EUI` 打包命名（2026-12-29）

- **统一规则**：所有打包产物文件名、归档根目录与 CI artifact 名称均以 `EasyTier-EUI` 开头且带对应版本号，不再使用小写 `eui-*` / `eui_*` 作为产物前缀；内部可执行文件名（`eui` / `eui.exe` / `eui-desktop.exe`）、OpenWrt 包控制字段（`Package: eui` / `luci-app-easytier-eui` / `app-meta-easytier-eui`）与配置/服务名保持不变，避免破坏自更新、opkg/apk 依赖与既有用户配置。
- **产物命名**：
  - Linux：`EasyTier-EUI-linux-<glibc|musl>-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`（8 包，归档根目录同名；如 `EasyTier-EUI-linux-musl-aarch64-3.0.020701.tar.gz`）；
  - Windows/macOS：仅桌面产物 `EasyTier-EUI-windows-x86_64-<ver>.zip` / `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`；已删除本地 headless 打包脚本 `package-windows.py/.sh/.cmd`、`package-macos.py/.sh/.cmd`；
  - OpenWrt：`EasyTier-EUI_<ver>_<arch>.ipk`、`EasyTier-EUI-luci-app-easytier-eui_*.ipk`、`EasyTier-EUI-app-meta-easytier-eui_*.ipk`；SDK 25.12 apk 在收集阶段按 `EasyTier-EUI*` 重命名；
  - Android APK、fnOS 标准/用户版 `.fpk` 原有 `EasyTier-EUI*` 命名保持一致。
- **同步修改**：`package-linux.py`、`package-openwrt.py`、`package.sh`/`package.cmd`；`rust-build.yml` / `rust-mips.yml` / `rust-fnos.yml` / `rust-openwrt.yml` / `rust-ci.yml` 的 artifact 名、输出目录、发布收集与 smoke glob；`et_eui.rs` 的 Linux release asset 映射（仅使用新 `EasyTier-EUI-linux-*` 资产名，未发布旧名不保留旧 `eui-linux-*` 兼容）与单测；`verify-android-frontend.mjs` 模拟资产、`size-baseline.json`、`memory-baseline.md`、`tools/package/README.md` 与规划/验收文档。
- **本地验证**：`py_compile`、`node --check`、`check-openwrt-sources.py`（69 checks）、`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace --all-features --offline` **224 passed / 0 failed**；隔离临时目录实跑 `package-linux.py`，产物为 `EasyTier-EUI-linux-musl-aarch64-3.0.020701.tar.gz`；OpenWrt 产物沿用带版本号的 `EasyTier-EUI_<ver>_<arch>.ipk` + `EasyTier-EUI-luci-app-easytier-eui_*` + `EasyTier-EUI-app-meta-easytier-eui_*`。
- **CI 实跑**：run `52494480775`（commit `34e5ea7`，版本化命名）**14/14 success**；run `52495792169`（commit `36a01d4`，移除 Windows/macOS 本地 headless 脚本）**14/14 success**。
- **说明**：`14` 中 2026-12-28 及更早的 CI 实跑记录保留当时产物名作为历史证据；本轮改名后的新产物名以本节与 `09-testing-ci.md` §5.9 为准。

## 25. Linux 打包重构：无头单一 musl + 桌面固定 glibc 2.35（2026-12-30）

- **目标与决策**：Linux 桌面改为 Tauri 2 glibc 2.35 绿色 `tar.gz`（第一版仅 `x86_64`，不发布 deb/rpm/AppImage）；Linux 无头收敛为单一 musl 静态通用包并显式使用 `headless` 文件名；保留外部 core 模式与各平台内置 core 行为；最低 glibc 作为项目固定基线（`ubuntu:22.04` / glibc 2.35），不作为构建参数。
- **无头包**：`tools/package/package-linux.py` 移除 `--libc`/`--max-glibc`，四架构（x86_64/aarch64/armv7/riscv64）各产出 `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`，`BUILD_INFO` 标注 `variant=headless`、`product_variant=headless`、`libc=musl`；默认仍按 `et_version` 下载内置 `easytier-core` / `easytier-cli`，保留 `--skip-et-core` / `EUI_BUNDLE_CORE=0` 与 `--skip-binary-check`（musl 校验用）。
- **桌面包**：`tools/package/package-desktop.py` 新增 `x86_64-unknown-linux-gnu` 解析与绿色 `tar.gz` 分支（`EasyTier-EUI-linux-x86_64-<ver>.tar.gz`，顶层 `EasyTier-EUI/`，内含 `eui-desktop` + `core/` + `README.txt` + `BUILD_INFO.txt`，归档回环解压校验可执行位与内置 core）；不生成 deb/rpm/AppImage；`BUILD_INFO` 写入 `linux_glibc_baseline=2.35`、`linux_build_image=ubuntu:22.04`。
- **固定 glibc 基线**：新增 `.github/docker/rust-linux-desktop-2204.Dockerfile`（`FROM ubuntu:22.04`，校验 glibc 2.35，安装 GTK3 / WebKitGTK 4.1 / libsoup3 / appindicator / rsvg / ssl / xdo / patchelf / Node 24 / Tauri CLI）与 `tools/ci/run-linux-desktop-2204.sh`（挂载工作区与 Rust 工具链进固定镜像执行 `package-desktop.sh`）；`package-desktop.py` 构建前强制校验 `getconf GNU_LIBC_VERSION == 2.35`，打包前对 `eui-desktop` 强制执行 `check_linux_binary.py --libc glibc`（不提供覆盖/跳过参数），`--skip-build` 复用产物时同样执行；`check_linux_binary.py` 重写为 `--libc musl|glibc`，glibc 上限固化常量 `LINUX_DESKTOP_MAX_GLIBC = (2, 35)`。
- **CI**：`rust-build.yml` Linux 无头矩阵改为 4 个 musl `headless` 包（Ubuntu 24.04 / 24.04-arm）；新增 Linux 桌面 `x86_64-unknown-linux-gnu` 任务，通过固定 Ubuntu 22.04 镜像构建，host Node/Python/Tauri CLI 步骤仅非 Linux 桌面任务执行；`rust-ci.yml` 删除 `linux-glibc228-gate`，保留 x86_64/aarch64 musl 构建冒烟与校验。
- **资产键与自更新**：`et_eui.rs` 同步 `release_asset_keys` / `self_update_asset_keys_for` / 下载接口与单测：Linux 桌面 `linux-<arch>`（历史 `linux-glibc-<arch>` 兼容映射），无头 `linux-headless-<arch>`（保留 `linux-musl-<arch>` 兼容）；旧前端请求 `platform=linux` 交付桌面包、`platform=linux-musl` 兼容映射无头包；Unix 自更新脚本支持 `eui-desktop`（无参数重启）与 `eui`（`serve` 重启）并同步 `core/`。`verify-android-frontend.mjs` mock 资产与 D5/D6 兼容测试同步更新。
- **体积与文档**：`size-baseline.json` 拆分无头（20MB）与 Linux 桌面（30MB）阈值；`tools/package/README.md`、`README.md`、`rust/apps/eui-desktop/README.md`、`docs/plans/rust/{01-overview,07-fnos-openwrt,09-testing-ci,11-acceptance-checklist,16-embed-frontend-single-binary}.md`、`tools/ci/memory-baseline.md` 已同步命名、资产键、固定 Ubuntu 22.04 / glibc 2.35 基线、依赖与 Debian 10 回退说明；历史章节保留旧矩阵作为当时证据。
- **保留项**：旧 glibc 2.28 辅助文件（`.github/docker/rust-glibc228.Dockerfile`、`tools/ci/run-linux-glibc228.sh`、`tools/ci/build-linux-glibc228.sh`、`tools/ci/install-glibc-cross.sh`）不删除但不再被 workflow 引用；未触碰前端代码、未跟踪用户文件与既有未提交改动。
- **本地验证**：`python -m py_compile`（`package-linux.py` / `package-desktop.py` / `package_common.py` / `check_linux_binary.py`）、`node --check tools/ci/verify-android-frontend.mjs`、`bash -n tools/ci/run-linux-desktop-2204.sh`、workflow YAML 解析与脚本参数一致性检查通过；`cargo fmt --check`、相关 Rust 单测结果见本轮最终汇报。
- **待外部环境**：Linux 桌面 Tauri 产物与 glibc 2.35 符号校验需经 CI 的固定 Ubuntu 22.04 容器实跑验证（本机 Windows 无法直接构建）；Linux 无头新名称产物待 CI 实跑后回填体积记录。

## 26. Linux 桌面补齐 aarch64（2026-12-31）

- **目标**：在既有 Linux 桌面 x86_64 之外补齐 `aarch64` 绿色 `tar.gz`，不新增 deb/rpm/AppImage。
- **打包脚本**：`tools/package/package-desktop.py` 的 Linux target 映射新增 `aarch64-unknown-linux-gnu`（`arch=aarch64`），本机 Linux 自动识别 `aarch64/arm64`；产物 `EasyTier-EUI-linux-aarch64-<ver>.tar.gz`，沿用固定 Ubuntu 22.04 / glibc 2.35 基线、回环解压校验与 `check_linux_binary.py --libc glibc` 符号上限校验。
- **CI**：`rust-build.yml` `build-desktop` 矩阵新增 `EasyTier-EUI-linux-aarch64`（`ubuntu-24.04-arm`），通过 `linux_desktop` 标记与 x86_64 共用固定 Ubuntu 22.04 容器构建路径（原生 arm64 Docker 镜像）；job/artifact 名为 `EasyTier-EUI-linux-aarch64`。
- **下载/自更新**：`et_eui.rs` 既有 `release_asset_keys`/`self_update_asset_keys_for` 已支持 `linux-aarch64`，本次补充对应单测断言；前端 Linux 下载页 `aarch64` 按钮现在可直接下载桌面资产。
- **文档与门禁**：`tools/package/README.md`、`rust/apps/eui-desktop/README.md`、`docs/plans/rust/{01-overview,07-fnos-openwrt,09-testing-ci,11-acceptance-checklist,16-embed-frontend-single-binary}.md`、`tools/ci/memory-baseline.md` 已同步 x86_64/aarch64 桌面说明；本地执行 Python 语法检查、workflow YAML 校验、Rust 相关单测与打包脚本 target 解析检查。

## 27. Linux 桌面补齐 riscv64（2026-12-31）

- **目标**：在 Linux 桌面 `x86_64` / `aarch64` 之外补齐 `riscv64` 绿色 `tar.gz`，不新增 deb/rpm/AppImage。
- **打包脚本**：`tools/package/package-desktop.py` 支持 `riscv64gc-unknown-linux-gnu`（`arch=riscv64`），Linux host 自动识别 `riscv64/riscv64gc`；产物 `EasyTier-EUI-linux-riscv64-<ver>.tar.gz`，沿用固定 Ubuntu 22.04 / glibc 2.35 基线校验、tar.gz 回环解压校验与 `check_linux_binary.py --libc glibc` 符号上限校验。
- **交叉构建**：新增 `.github/docker/rust-linux-desktop-riscv64.Dockerfile`——第一阶段在 `riscv64/ubuntu:22.04`（QEMU）内安装 riscv64 的 GTK3 / WebKitGTK 4.1 / libsoup3 / appindicator / rsvg / ssl / xdo 开发包并断言 glibc 2.35，作为 `/opt/riscv64-sysroot`；第二阶段为原生 amd64 Ubuntu 22.04（再次断言 glibc 2.35），安装 `gcc-riscv64-linux-gnu` / `g++-riscv64-linux-gnu` 与 sysroot 包装脚本，并将 sysroot 内绝对路径符号链接规范化为相对链接（`libdbus-1.so` 等绝对链接在 amd64 主机悬空，会回退到静态库 `libdbus-1.a` 并因缺 `libsystemd` 链接失败），Rust/C 编译与链接均在 amd64 执行，无需 QEMU 模拟编译。`tools/ci/run-linux-desktop-2204.sh` 识别 riscv64 target 时自动切换该镜像并注入 `PKG_CONFIG_*`、`CC/CXX/AR/RANLIB_riscv64gc_unknown_linux_gnu` 与 `CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_GNU_LINKER`。
- **CI**：`rust-build.yml` `build-desktop` 矩阵新增 `EasyTier-EUI-linux-riscv64`（`ubuntu-24.04` host，`linux_desktop` + `linux_desktop_riscv64` 标记），使用 `docker/setup-qemu-action@v3` 启用 riscv64 binfmt 仅用于构建 sysroot 阶段；job/artifact 名为 `EasyTier-EUI-linux-riscv64`。
- **下载/自更新**：`et_eui.rs` 既有 `release_asset_keys` / `self_update_asset_keys_for` 已支持 `linux-riscv64`，本次补充对应单测断言；前端 Linux 下载页 `riscv64` 按钮现在可直接下载桌面资产。
- **文档与门禁**：`tools/package/README.md`、`rust/apps/eui-desktop/README.md`、`docs/plans/rust/{01-overview,07-fnos-openwrt,09-testing-ci,11-acceptance-checklist,16-embed-frontend-single-binary}.md`、`tools/ci/memory-baseline.md` 已同步 riscv64 桌面说明；本地完成 Python 语法检查、workflow YAML 解析、`bash -n`、`cargo fmt --check`、`cargo test -p eui-service --lib et_eui::tests`（9 passed）、`cargo clippy -p eui-service --all-targets -- -D warnings`。
- **本地实跑验证（WSL Ubuntu 22.04 + QEMU riscv64 rootfs，无 Docker）**：用 debootstrap 构建 Ubuntu 22.04 riscv64 sysroot（glibc 2.35，安装 GTK3 / WebKitGTK 4.1 / libsoup3 / appindicator 等开发包）并复用相同 pkg-config/交叉环境，`package-desktop.py --target riscv64gc-unknown-linux-gnu --skip-et-core` 成功产出 `EasyTier-EUI-linux-riscv64-3.0.020701-123456.tar.gz`（8,030,616 B，`--skip-et-core` 无内置 core）；`file` 确认 ELF64 RISC-V / RVC / double-float ABI，`check_linux_binary.py --libc glibc` 报告最高 `GLIBC_2.34 <= 2.35`，tar.gz 回环解压与可执行位校验通过。
- **CI 实跑回填**：run `52799197456`（commit `ddc640d`）`EasyTier-EUI-linux-riscv64` **success**（QEMU sysroot 构建 + amd64 交叉编译/链接/打包全链路通过），产物 `EasyTier-EUI-linux-riscv64-3.0.020701-977509.tar.gz` **22,840,532 B（21.78 MB，含内置 core）**，`BUILD_INFO` 标注 `product_variant=desktop`、`linux_glibc_baseline=2.35`、`eui_core=bundled`，`artifact-sizes.json` `warnings=[]`；同 run Linux 桌面 `x86_64` / `aarch64` 均 success。该 run 的 OpenWrt 24.10.8 ipk x86_64 / 25.12.7 apk aarch64_generic 失败于 `Download OpenWrt SDK`（`curl: (92) HTTP/2 stream 0 was not closed cleanly: PROTOCOL_ERROR`，下载服务器连接被重置），`24.10.8 ipk aarch64_generic` 卡在 `Install SDK host tools` 的 apt 近 6 小时，`macos-x64` 未分配到 runner 被取消；整体 run 尚未成功、Draft Release 被阻塞。

## 28. OpenWrt CI 下载重试与超时加固（2026-12-31）

- **根因**：OpenWrt SDK 下载步骤 `curl -fsSL` 无重试、默认协商 HTTP/2，遇到 `downloads.openwrt.org` 连接重置时报 `curl: (92) HTTP/2 stream 0 was not closed cleanly: PROTOCOL_ERROR (err 1)`；`Install SDK host tools` 的 `apt-get` 无超时限制，遇到网络卡顿可挂住直到 job 默认 6 小时超时。
- **修复**：`.github/workflows/rust-openwrt.yml` `sdk-build` job 增加 `timeout-minutes: 120`；`Install SDK host tools` 设置 `DEBIAN_FRONTEND=noninteractive`、`Acquire::http/https::Timeout=30`、`Acquire::Retries=3` 并用 `timeout --kill-after=30s` 限定 `apt-get update`（600s）/ `install`（900s）；`Download OpenWrt SDK` 改为 `curl --http1.1`，在官方 `downloads.openwrt.org` 与清华/NJU/腾讯镜像间轮询，`curl -C -` 断点续传、官方 `sha256sums` 逐次校验、最多尝试 24 次；首次重试 run `52858288733` 证实 246MB SDK 在 53% 处停滞时从 0 重试无法完成，因此又补充了续传与多镜像回退。
- **SDK 缓存**：使用 `actions/cache/restore@v4` / `actions/cache/save@v4` 按 `openwrt-sdk-v1-<sdk>-<arch>` 缓存 `~/.cache/eui-openwrt-sdk/{sdk.tar,file.txt}`；命中时跳过索引/校验/下载并直接解压，未命中时下载校验并解压成功后才保存，后续运行复用缓存，减少对 `downloads.openwrt.org` 直连的依赖。

## 29. 缓存预算、macOS runner/最低版本与 Android FFI 按 ET 版本缓存（2026-12-31）

- **缓存预算（10 GB 上限）**：GitHub Actions 仓库缓存总量 10 GB、未使用约 7 天失效、key 不可变。此前实测 531 条 / ~6.6 GB，其中旧 BuildKit blob ~3.86 GB、旧 other ~1.47 GB 与大量 0 MB `v0-rust-*` 缓存；同时 `rust-cache` 因未指定 `cache-workspaces` 而未能命中 `rust/` 工作区。本次清理过期/无用缓存，并把工作流缓存拆分为：npm 缓存覆盖所有需要 npm 的 job；Cargo registry/git 缓存用于重型桌面与 Android job（`cache-targets: false`）；`target` 目录缓存仅用于 Linux 无头、MIPS、fnOS、OpenWrt 与 `rust-ci` 轻量 job，均显式 `cache-workspaces: rust`（桌面另含独立 workspace `rust/apps/eui-desktop/src-tauri`）。避免 Tauri 桌面/Android 1–2 GB target 目录乘矩阵数量占满缓存。
- **macOS runner 与最低版本**：`rust-build.yml` 中 `EasyTier-EUI-macos-x64` 改用 `macos-26-intel`，`EasyTier-EUI-macos-arm64` 改用 `macos-26`（两个架构统一 macOS 26 版 runner，不混用 `macos-15`）；失败 run `52865163993` 中两个 macOS job 因同时落到 arm64 池被取消的问题不再复现（以新 run 为准）。`rust/apps/eui-desktop/src-tauri/tauri.conf.json` 显式设置 `bundle.macOS.minimumSystemVersion = "15.0"`；`tools/package/package-desktop.py` 读取配置并强制 `MACOSX_DEPLOYMENT_TARGET=15.0`，在 `verify_macos_app` 中校验 `Info.plist` 的 `LSMinimumSystemVersion`，覆盖原始 `.app` 与 zip 回环解压校验。
- **Android FFI 按 ET 版本直接缓存**：明确缓存对象是 EasyTier 内核 FFI（`libeasytier_ffi.so`，来自 EasyTier 源码，不是 eui cdylib）。`build-ffi.yml` 解析 `et_version` 后执行 `actions/cache@v4`，直接缓存单个 `ffi-cache/libeasytier_ffi.so`，key 为 `easytier-kernel-ffi-<et_version>-ndk26-<artifact>`（仅 ET 版本 + ABI + NDK，不含 EUI 应用版本/缓存格式前缀）；命中时跳过 apt/JDK/Android SDK/NDK/cargo-ndk/protoc/Rust/EasyTier clone/编译，仅重新封装上传用的 `easytier-ffi-<artifact>.tar.gz`（`BUILD_INFO.txt` 标注 `cached=true`）；未命中编译后保存单个 `.so` 再封装上传。旧 `build-android.yml` 同样仅缓存单个 `.so` 文件，key 按 ET 版本 `easytier-kernel-ffi-<version>-ndk26-<arch>`。
- **本地验证**：`package-desktop.py` 通过 `py_compile`、`macos_minimum_system_version()` 读取为 `15.0`，`tauri.conf.json` JSON 解析与全部 workflow YAML 解析通过，`git diff --check` 通过。
- **待 CI 验证**：需在下一轮 `rust-build.yml` 实跑确认 macOS `macos-26-intel`/`macos-26` 成功、`Info.plist`/`minos` 为 15.0、OpenWrt SDK 缓存命中，以及 Android `build-ffi` 第二次调用命中 `easytier-kernel-ffi-<et_version>-ndk26-<artifact>`（仅缓存单个 `libeasytier_ffi.so`）且缓存体积受控。
