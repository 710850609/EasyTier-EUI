# 11 — 验收清单（写完代码后逐项执行）

> 使用方式：每项 `- [ ]` 打勾；标注【自动】= CI/`cargo test` 覆盖，【双跑】= Python vs Rust 对照，【真机】= 需虚拟机/真机/灰度。
> 关联：`09-testing-ci.md`（测试矩阵/CI/门禁）、`10-implementation-contract.md`（契约）。

## A. 行为等价（双跑对照）

- [x] 【双跑】用 `tests/fixtures/legacy-data`（脱敏，来自 `temp/EasyTier-EUI`）跑同一批 API 用例，Python vs Rust 逐字段比对 `{code,data}`（`tools/compat-check/dual_run_legacy_api.py` 只读复制 legacy 数据到隔离临时目录，13 项 13/13 通过，结果见 `artifacts/verify-legacy-api-dualrun.json`；修复 `configs.get_toml` 换行归一化对齐 Python 通用换行）
- [x] 【双跑】同一份 `setting.json`/`et_run.json`/`config/*.toml` 双读结果一致（`tools/compat-check`：`dump.py` + `golden/parity.json` + `eui-config/tests/parity.rs`，已建并通过）
- [x] 【自动】前端 `api.js` 全量接口响应字段一致（契约测试驱动：`eui-service/tests/api_response_contracts.rs` + `fixtures/api_response_contracts.json` 覆盖 `api_endpoints.json` 全部 76 个端点，校验 fixture 与清单完全一致、HTTP 状态/`{code,data}` 外壳/字段类型与固定值/响应头/文件 `Body::File` 下载名；网络型端点通过 `EUI_OFFLINE_NETWORK=1` 离线钩子与隔离布局种子数据确定性执行，无真实出站请求；本地 `cargo test -p eui-service --test api_response_contracts --offline` 2/2 通过，CI `rust-ci` run `52485140698` 14/14 success）

## B. 契约（`cargo test` + `rust-ci.yml`）

- [x] 【自动】单元：domain/config/mapping/校验/错误码
- [x] 【自动】HTTP / CGI / Unix-socket 三 transport 同一请求集响应一致（`three_transports.rs` 在 WSL Linux 实跑 `three_transports_return_identical_responses` 通过；`eui-http` `unix_socket_serves_http_and_cleans_up` 通过）
- [x] 【自动】base_uri 三段路由 + 静态回退 + 下载 RFC5987
- [x] 【自动】鉴权：登录/限流 `Retry-After`/一次性下载 token/CSRF/仅 HTTPS 下发 Secure Cookie
- [x] 【自动】`check_peers` 双路径（假 `easytier-core` 桩 + mock cdylib）
- [x] 【自动】FFI mock：符号缺失/可选能力位/`KeyValuePair`/panic 捕获/`free_string`（`ffi.rs` + `ffi_m5.rs` 6 项 + `eui-et-ffi` 同运行时 `catch_unwind` 单测 + `core_host_ipc.rs` 子进程崩溃隔离）
- [x] 【自动】`FfiAdapter` 实现 `EtAdapter`（backend/tun/get_version/start/stop/status/get_peers/check_peers/change_log_level/get_logs）+ `TunFdInjection`，mock 冒烟通过
- [x] 【自动】`eui-android` JNI cdylib 导出（init/startNetwork/stopNetwork/status/getPeers/checkPeers/getLogs/getVersion/setTunFdAll/detachTunFdAll），纯逻辑单测通过（JVM 集成测试走 D 真机）
- [x] 【自动】`eui-http` server（TCP）与 cgi 两 transport 落地 + 测试；`apps/eui` `serve`/`cgi` 子命令接线
- [x] 【自动】M9 CI：`rust-ci.yml`（run `51882817500`，9/9）、`rust-android.yml`（run `51882817484`，4/4）、`rust-build.yml` 全平台发布打包（run `51882817462`，attempt 2，23/23 job success、21 artifacts：Windows/macOS/Linux glibc+musl/MIPS/fnOS/OpenWrt 24.10 ipk+25.12 apk/Android APK）全部实跑通过；详见 `14-progress-report.md` §16

## C. 数据兼容

- [x] 【自动】TOML 注释/未知字段保留，写回后 Python 版可读（`legacy.rs::toml_writeback_is_readable_by_python` 调用 Python 3.11+ `tomllib` 交叉读取校验）
- [x] 【自动】`setting.json`/`et_run.json` 双向读写，未知字段保留
- [x] 【自动】**PBKDF2 旧哈希可登录**（不换 Argon2id；`tools/compat-check/golden/pbkdf2_legacy.json` Python 3.12 golden + `eui-http/tests/auth.rs` 校验旧哈希与跨端自包含令牌）
- [x] 【自动】带编号 `core/` 文件、未知缓存不被删（`et_core.rs::merge_core_preserves_numbered_and_unknown_files`：升级合并只覆盖同名 core/cli，保留带编号核心、wintun 与未知缓存）
- [x] 【自动】任务中断状态恢复（`tasks/*.json`：`worker_pid` 记录 + `recover_interrupted_tasks`/懒惰恢复，无存活 worker 的 RUNNING 任务标记 FAILED；`download.rs::interrupted_tasks_are_marked_failed_and_allow_retry`）

## D. 平台（虚拟机 / 真机）

- Windows 7 已移出支持范围（不构建、不发布；原 `eui-win7-x64` 验收项废弃）
- [ ] 【自动/真机】Windows 10/11 x64 唯一桌面产物 `EasyTier-EUI-windows-x86_64-<ver>.zip`（`EasyTier-EUI/eui-desktop.exe`）打包结构、绿化自更新替换/重启；Windows 真机托盘/WebView2（CI run `52214310600` 已验证打包结构与 `product_variant=desktop`/`signing=unsigned-preview`；2026-12-29 重装后本地 `package-desktop.py --skip-build --skip-frontend` 复验生成 `EasyTier-EUI-windows-x86_64-2.7.020701-957009.zip` 2,785,911 B 及 `BUILD_INFO.txt`/`checksums.txt`/`artifact-sizes.json`，结构含 `EasyTier-EUI/eui-desktop.exe`；真机自更新/托盘/WebView2 与 Authenticode 签名仍待）
- [ ] 【自动/真机】macOS arm64/x64 唯一桌面产物 `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`（顶层 `EasyTier-EUI.app`）：`ditto` 打包、可执行位/符号链接/`codesign --verify --deep --strict` 回环校验、自更新 `ditto -x -k` + 整包替换/回滚/重启；需 GitHub macOS runner 实跑（CI run `52214310600` 已在 macOS runner 实跑 `ditto` 打包/回环验签与自动 ad-hoc 签名，顶层为 `EasyTier-EUI.app`、可执行位 `0755`；真机自更新整包替换/回滚仍待）
- [ ] 【真机】OpenWrt `mips_24kc`/`mipsel_24kc`：QEMU 冒烟 + 真机核心/TUN
- [ ] 【真机】OpenWrt 其余架构：x86_64 / a53 / a7 / riscv64 / loongarch64 冒烟
- [ ] 【真机】飞牛：CGI 同请求集 + 开机恢复 +（可选）socket 网关
- [ ] 【真机】Android：`android/` vs `android-rust/` 灰度、VpnService 授权/撤销/磁贴/通知、`AndroidBridge`、APK 自升级
- [x] 【自动】Linux 无头 musl 静态产物无 GTK/glibc 动态依赖 + Linux 桌面固定 glibc 2.35 符号上限（`tools/ci/check_linux_binary.py --libc musl|glibc` 已接入 `rust-ci.yml` `linux-build-smoke` 与 `rust-build.yml`：无头四架构为单一 musl 静态包 `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`；桌面 `x86_64`/`aarch64`/`riscv64` 绿色 `tar.gz`，由固定 `ubuntu:22.04`（glibc 2.35）镜像 `.github/docker/rust-linux-desktop-2204.Dockerfile`（x86_64/aarch64 原生）或 `.github/docker/rust-linux-desktop-riscv64.Dockerfile`（riscv64 固定 sysroot 交叉） + `tools/ci/run-linux-desktop-2204.sh` 构建，`package-desktop.py` 强制校验构建环境 glibc==2.35 且对二进制执行 `check_linux_binary.py --libc glibc`（上限固化 2.35，无覆盖参数，`--skip-build` 同样校验）；`riscv64gc-unknown-linux-musl` 经 `package-linux.py` 注入 `RUSTFLAGS` + `rust/.cargo/config.toml` 强制 `crt-static` 后静态链接校验通过；旧 `linux-glibc228-gate` 已移除；CI run `52799197456` Linux 桌面 `x86_64`/`aarch64`/`riscv64` 三 job 均 success，riscv64 含内置 core 产物 22,840,532 B）

## E. 性能 / 资源

- [x] 【自动】内存：Rust `eui serve` 空闲 VmRSS **2.7 MB**（glibc 2.43 权威实测）≤ **17MB** ✅（`tools/ci/memory-baseline.md` 已回填）
- [x] 【自动】内存（Windows 冒烟）：WorkingSet 5.41 MB / PrivateBytes 1.04 MB（`tools/ci/memory-baseline.md`）
- [x] 【自动】体积（首个 target）：`eui.exe`（strip+lto+z）**422 KB**（记录 `tools/ci/memory-baseline.md`）
- [x] 【自动】体积：当前发布矩阵各 target 产物记录 + 超阈值告警（`checksums.txt`/`artifact-sizes.json`/`size-baseline.json` 与 `memory-baseline.md` 已回填；CI run `52214310600`：Windows 桌面 zip 5.78 MB、macOS 6.17/6.48 MB、Linux 8 包 2.34–2.86 MB、Android 12.08/12.72 MB、fnOS、OpenWrt/MIPS，均无超阈值告警；OpenWrt 其余架构尚未接入矩阵；Win7 不再记录）
- [x] 【自动】压测：轮询并发 / `get_peers` 缓存 / 日志 tail / 下载流式，无锁竞争/内存泄漏（`eui-service/tests/stress.rs`：`concurrent_polling_and_log_tail_no_race` 8 线程并发调用配置/状态/节点/日志 tail、`download_streaming_multiple_connections` 4 连接 1MB 流式下载；全量 workspace 206 passed）

## F. 灰度（发布前）

- [ ] 【真机】Android Python 版 vs Rust 版同批灰度（崩溃率 / 关键路径）
- [ ] 【真机】桌面 Win10/11 + macOS 内测：托盘 / 单实例 / 下载桥 / HTTPS / 整包自更新（macOS `ditto` + codesign 回滚）/ 系统级 STUN 开机自启

## G. 验证夹具与测试桩清单（按里程碑补齐）

> 后续里程碑「自动验证」所需的输入物，目前尚未建，须在对应里程碑内一并产出。已建的打 ✅。

| 里程碑 | 需要的夹具 / 桩 | 状态 |
|---|---|---|
| M1 配置 | `tools/compat-check/dump.py` + `golden/parity.json` + `eui-config/tests/parity.rs`（Python `json`/`tomllib` 参考对照） | ✅ 已建 |
| M3 映射 | `eui-et/tests/fixtures/`：`easytier-cli -o json route list` / `peer` 与 `collect_network_infos` 的**脱敏** JSON 样本，映射为同一 `PeerView` | ✅ 已建（`cli_route_list.json`/`peer`/`ffi_collect_network_infos.json` + `proxy`，4 个 fixture 测试通过） |
| M4 check_peers | 假 `easytier-core`/`easytier-cli` 二进制桩（输出固定 JSON、模拟 RPC 延迟/永不监听/提前退出）+ `process_e2e.rs` 5 项端到端（含 `ProcessAdapter` 前台/系统服务 `--core-args` 全链路） | ✅ |
| M5 FFI | mock cdylib crate（提供 REQUIRED/可选符号、可控返回值与 panic）+ `eui-et-ffi/tests/ffi_m5.rs`（TTL 缓存/失效/free 配对/TUN 聚合/check_peers RAII）+ `eui-core-host/tests/core_host_ipc.rs`（IPC 全链路/协议错误/子进程隔离） | ✅ 已建并通过 |
| M6 控制面 | ① API 用例集（method+path+body → 期望 `{code,data}`），HTTP/CGI/socket 三 transport 跑同一份；② 鉴权 golden（PBKDF2 旧哈希样本 → 登录成功，脱敏）；③ base_uri 三段路由用例 | ✅ 本机可验证项已建：`three_transports.rs`（HTTP/CGI/内存 wire 同请求集一致；Unix socket 已在 WSL 实跑通过）、`auth.rs` Python 3.12 PBKDF2/令牌 golden、`m6_contracts.rs`（HTTPS 设置/证书生成、日志热重载、AttemptGuard 跨进程锁定、新端点契约、一次性下载 token 白名单、HTTP 200 vs 500 区分） |
| M6 前端契约 | 用 `api.js` 接口清单驱动 + 响应字段断言 | ✅ 已建：`tools/compat-check/extract_api_manifest.py` 从 `api.js` 抽取 76 个端点生成 `eui-service/tests/fixtures/api_endpoints.json`；`actions.rs::api_manifest_routes_are_covered` 校验 74 个有效端点全部有路由（仅 `services.system_service`/`stun.test_push_txt` 两个 Python 参考后端同样缺失、前端未调用的遗留包装除外）；13 项 API 已做 Python vs Rust 全字段双跑；新增 `api_response_contracts.rs` + `fixtures/api_response_contracts.json` 覆盖全部 76 个端点的响应字段/类型/固定值/响应头/文件下载契约并校验与清单完全一致（2 tests 通过，CI run `52485140698` 14/14） |
| M6 内存 | Rust `eui serve` 实测（`tools/ci/mem_baseline.py`，≤17MB） | ✅ 已实测并回填 Linux VmRSS 2.7 MB / Windows WorkingSet 5.41 MB（`tools/ci/memory-baseline.md`） |
| M8/M9 | 真机 / 灰度（见 D/F）；CI 交叉编译矩阵（`09-testing-ci.md` §5） | 🟡 部分：JNI cdylib（含 `configurePaths` + `Layout::android` 映射）+ `android-rust/NativeBridge.kt` 契约 + Kotlin 编译通过；桌面壳托盘/系统级 STUN 开机自启/`eui serve` 端口解析/`window_open` 桥已实现（`cargo check` + 2 单测）；全平台统一打包脚本（`tools/package/package-{android,windows,linux,macos,fnos,openwrt}.py` + `.sh`/`.cmd`）与统一版本配置 `version.env` / `version_info.py` 已就绪，打包脚本写入 `BUILD_INFO.txt`、`checksums.txt`、`artifact-sizes.json`，体积告警规则 `tools/ci/size-baseline.json` + `artifact_size_report.py` 已建；OpenWrt/iStore 标准包源（`openwrt/eui`、`luci-app-easytier-eui` JS view、`easytier-core`、`istore/app-meta-easytier-eui`）与 `rust-openwrt.yml` 24.10 ipk / 25.12 apk SDK 矩阵、`check-openwrt-sources.py` 静态校验、`smoke-openwrt-ipk.sh` 三类 ipk 冒烟已落地；本机已产出并冒烟 Windows（后端/桌面壳）、Android 双 ABI release/debug APK、飞牛标准/用户版签名 `.fpk`、Linux 静态 musl tar.gz、OpenWrt x86_64 eui/LuCI/meta `.ipk`（`artifacts/`，详见 `14-progress-report.md` §7/§9/§11）；GitHub Actions 实跑：`rust-ci` 9/9 全绿（run `51882817500`）、`rust-android` 4/4 全绿（run `51882817484`）、`rust-build` 全平台打包 23/23 全绿（run `51882817462`，attempt 2；21 artifacts，含 OpenWrt 4 个 SDK 包与 Android APK）；真机 / 灰度 / 签名公证待补 |

## 门禁

- [x] 【自动】PR：`fmt/clippy/test/audit/deny` + 契约 + 旧数据夹具 + MIPS 编译冒烟（`rust-ci.yml` 新增 `mips-compile-smoke` 调用 `rust-mips.yml`，并纳入 `rust-mips.yml` 路径触发；2026-12-29 run `52485140698` 14/14 success：fmt/clippy/test ubuntu+windows、audit/deny、glibc 2.28 四架构、musl 两架构、OpenWrt 静态与包冒烟、memory gate、MIPS `mips_24kc`/`mipsel_24kc` 编译冒烟全部通过）
- [ ] 【自动】发布：功能/兼容/平台/质量四类全绿（`09-testing-ci.md` §4；功能/兼容/质量自动化已通过，平台门禁的真机项与 Authenticode/Apple 签名公证、真实 tag Release 仍待，见 D/F 与 `14-progress-report.md` §23）
- [x] 【自动】资源：内存 ≤17MB + 体积告警（`check_eui_memory.py` + `artifact-sizes.json` 已接入 `rust-ci.yml`；CI run `51810785063` 的 `memory gate` 与 `OpenWrt ipk package smoke` 生成 `artifact-sizes.json`/`checksums.txt` 成功）

> GitHub Actions 全平台打包实跑（2026-12-26）：`rust-build` run `51882817462`（commit `ade9513`，attempt 2）23/23 job success、21 个产物全部上传，含 OpenWrt 24.10.8 ipk / 25.12.7 apk（x86_64 + aarch64_generic）、MIPS 双端、fnOS 双架构、Windows/macOS/Linux 全矩阵及 Android APK；`rust-ci` run `51882817500` 9/9、`rust-android` run `51882817484` 4/4。OpenWrt CI 使用交叉编译预构建 `eui` + `EUI_PREBUILT_EUI`（标准源码路径 `rust/host` 保持不变），包级 `EUI_PKG_VERSION`/`EUI_PKG_RELEASE`、`NO_DEPS=1` 与显式主机工具构建策略详见 `14-progress-report.md` §16。
>
> 发布判定：A/B/C/E + PR 门禁全绿，D/F 按平台覆盖（Windows 10/11/macOS/Linux 桌面、OpenWrt/飞牛/Android 为发布阻塞项，须真机/灰度通过；Windows 7 已移出支持矩阵）。当前唯一发布矩阵：Windows 仅桌面绿化 zip、macOS 仅 `.app.zip`、Linux 无头仅四架构单一 musl 静态 tar.gz + Linux 桌面 x86_64/aarch64/riscv64 绿色 tar.gz（固定 Ubuntu 22.04 / glibc 2.35 基线，需 GTK3 / WebKitGTK 4.1 / libsoup3；riscv64 用固定 sysroot 交叉编译；Debian 10 仅用无头包）、Android/fnOS/OpenWrt 保持现有包；资产键 Linux 桌面 `linux-<arch>`、无头 `linux-headless-<arch>`（兼容旧 `linux-musl-<arch>`）。
>
> 2026-12-28 单一产物矩阵实跑：`rust-build.yml` run `52214310600`（commit `7f1a2e8`）25 success + `Publish GitHub Release` skipped、23 artifacts；`rust-ci.yml` run `52214290149` 12/12、`rust-android.yml` run `52214290148` 4/4 全绿；Windows/macOS 桌面 zip 结构、macOS `ditto`/回环验签/可执行位与 OpenWrt iStore 元包均已抽检通过。
>
> 2026-12-29 契约补齐与 PR 门禁：`rust-ci.yml` run `52485140698`（commit `88b8a88`）14/14 success（新增 MIPS 双端编译冒烟）；本地 workspace `cargo test --workspace --all-features --offline` **224 passed / 0 failed**，`api_response_contracts` 2/2 通过；重装后 Windows 桌面打包冒烟通过；Android 本地打包因 Gradle 离线缓存缺 AGP 8.9.0、cargo-ndk/Android targets 缺失暂阻塞，WSL 可选功能禁用且无管理员权限未启用，真机/凭据项保持未勾选。
>
> 2026-12-29 打包命名统一：所有打包产物文件名、归档根目录与 CI artifact 名称统一以 `EasyTier-EUI` 开头并带对应版本号（Linux `EasyTier-EUI-linux-<glibc|musl>-<arch>-<ver>.tar.gz`、Windows 桌面 `EasyTier-EUI-windows-x86_64-<ver>.zip`、macOS 桌面 `EasyTier-EUI-macos-<arch>-<ver>.zip`、OpenWrt `EasyTier-EUI_<ver>_<arch>.ipk` / `EasyTier-EUI-luci-*` / `EasyTier-EUI-app-meta-*`）；Windows/macOS 已移除本地 headless 开发包脚本，仅保留桌面产物；内部二进制名与 OpenWrt 控制包名保持不变，Linux 自更新仅使用新 `EasyTier-EUI-linux-*` 资产名（详见 `09-testing-ci.md` §5.9、`14-progress-report.md` §24）。
>
> 2026-12-30 Linux 打包重构：Linux 无头收敛为单一 musl 静态通用包 `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`（四架构，移除 `--libc`/`--max-glibc` 与 glibc 无头包）；Linux 桌面 `x86_64`/`aarch64` 绿色 `tar.gz` `EasyTier-EUI-linux-<arch>-<ver>.tar.gz`，固定 `ubuntu:22.04`（glibc 2.35）镜像内原生架构构建并强制符号上限校验，依赖 GTK3 / WebKitGTK 4.1（>=2.40）/ libsoup3，不发布 deb/rpm/AppImage；Debian 10（glibc 2.28）使用无头 musl 包 + 浏览器；资产键 `linux-<arch>` / `linux-headless-<arch>`（兼容 `linux-musl-<arch>`）同步下载与自更新（详见 `09-testing-ci.md` §5.10、`14-progress-report.md` §25）。
