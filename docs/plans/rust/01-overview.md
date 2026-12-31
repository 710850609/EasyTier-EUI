# EasyTier-EUI Rust 后端改造设计（总纲）

> 目标：保留 Vue 3 前端，用 Rust 重写 Python 后端，覆盖 Windows / macOS / Linux / Android / OpenWrt / 飞牛 fnOS；低内存、可控构建、可维护；EasyTier 核心继续使用官方 `easytier-core` 与 Rust FFI 动态库。
>
> 本文件是**总纲（01）**，只承载不变决策、边界与指路；各模块的详细改造设计见同目录 02–09 细分文档。

## 1. 目标、非目标与关键约束

### 1.1 目标

- 一套 Rust workspace 提供全部后端能力，不再使用 Python 运行时。
- 保留现有 Vue 3 + Varlet 前端，保持现有 `/api/{module}/{function}` 契约与 `base_uri` 路由（见 `03-control-plane.md`）。
- 控制面与数据面解耦：控制面（HTTP/CGI/桌面 WebView 本地 HTTP/浏览器访问）可按需启停；数据面为独立 `easytier-core` 进程或长生命周期 FFI host。
- 核心后端（Process / FFI）是内部实现选择，按平台与部署能力推导，不作为所有平台共享的用户模式：
  - Android 固定内置 FFI；OpenWrt、飞牛固定 Process；
  - Windows 10/11、macOS（及部署了 host 的 Linux）可用高级配置请求可选 FFI。
- 飞牛 fnOS 以 **CGI 为默认/必选入口**（请求级进程，对齐现有 `app/ui/index.cgi`）；Unix Socket 统一网关作为**可选**模式，见 `07-fnos-openwrt.md`。
- Linux 提供两类产物：无头版统一 `eui serve` + 浏览器，仅单一 musl 静态通用包（四架构 x86_64/aarch64/armv7/riscv64）；桌面版提供 x86_64/aarch64/riscv64 Tauri 2 绿色 `tar.gz`，固定 Ubuntu 22.04（glibc 2.35）基线，需目标系统已有 GTK3 / WebKitGTK 4.1 / libsoup3。
- Windows 10/11 x86_64、macOS arm64/x64、Linux x86_64/aarch64/riscv64 提供 Tauri 桌面壳；Windows 不再提供 Win7 构建/安装器/headless 发布包，macOS 不再提供 DMG/headless 发布包；Linux 无头/桌面资产键分别为 `linux-headless-<arch>` / `linux-<arch>`。
- 原 P2 功能（自升级、STUN/natmap、Windows 打包下载等）全部纳入首版迁移。

### 1.2 非目标

- 不重写 EasyTier 内核，不重新实现组网协议。
- 不要求 iPhone、鸿蒙。
- Linux 桌面提供 x86_64/aarch64/riscv64，不发布 deb/rpm/AppImage，也不支持 Debian 10（glibc 2.28，无 WebKitGTK 4.1）；Debian 10 等旧系统使用无头 musl 包 + 浏览器。
- 不支持 Windows 7；Windows 10/11 与 macOS 不发布 headless 包。
- 不引入 Go 后端混编。

### 1.3 关键约束

1. **FFI 必须活在长生命周期进程中**：加载 `libeasytier_ffi` 的进程退出后，FFI 网络实例随之消失。
2. **非 FFI 后端下核心进程脱离控制面**：HTTP/CGI/浏览器页面退出不影响 `easytier-core`。
3. **CGI 是请求级进程**（飞牛默认入口）：不能持有跨请求内存状态、后台线程或 SSE/WebSocket；可选 Unix Socket 网关形态是常驻进程，不受此限，但不作为默认要求。
4. **Android FFI 必须与 `VpnService` 协同**：TUN fd 由 Kotlin 提供，Rust 接收 fd 并调用 FFI；多实例共享虚拟网卡使用批量绑定 `set_tun_fd_all`。
5. **避免后台线程直接操作 Kotlin/Java UI**：轮询或受控事件桥，禁止任意线程直接调用通知/Service。
6. **MIPS 为一等目标**：固定工具链 + `-Z build-std`；依赖尽量纯 Rust；OpenWrt MIPS 构建与测试阻塞发布。
7. **不泄漏 FFI panic/未定义行为**：跨 C ABI、JNI 边界必须捕获 unwind、校验参数和所有权。

## 2. 架构总览

### 2.1 分层

```text
┌─────────────────────────────────────────────────────────────┐
│ 前端 Vue 3                                                   │
│  普通浏览器 / 桌面 WebView / Android WebView                 │
└───────────────────────────┬─────────────────────────────────┘
                            │ HTTP / CGI / Unix-Socket 网关
┌───────────────────────────▼─────────────────────────────────┐
│ eui-http：请求/响应、路由、鉴权、静态、下载、错误映射          │
│   （feature: server=TCP/TLS, cgi=CGI, 另见 socket 网关）      │
└───────────────────────────┬─────────────────────────────────┘
                            │
┌───────────────────────────▼─────────────────────────────────┐
│ eui-service：业务用例（配置/服务/监控/认证/设置/版本/节点/…）  │
└───────────────────────────┬─────────────────────────────────┘
                            │ 只依赖 EtAdapter + facade
┌───────────────────────────▼─────────────────────────────────┐
│ eui-et：ET 调用层（trait + facade + 统一模型 + 统一映射助手）  │
│   ├─ eui-et-process：Process 实现（CLI 子进程 + 系统服务）    │
│   └─ eui-et-ffi    ：FFI 实现（libloading + actor）           │
└───────────────────────────┬─────────────────────────────────┘
                            │
┌───────────────────────────▼─────────────────────────────────┐
│ 数据面                                                        │
│  ├─ 独立 easytier-core 进程（默认 / 系统服务）                │
│  └─ 长生命周期 FFI host 中的 EasyTier FFI 实例                 │
└─────────────────────────────────────────────────────────────┘
```

### 2.2 控制面与数据面生命周期

| 平台 | 控制面入口 | 数据面 | 控制面退出影响 |
|---|---|---|---|
| Windows 10/11 / macOS | 桌面 WebView + 托盘 + 本地 HTTP | 默认独立 `easytier-core`；可选 FFI 由 `eui core-host` 承载 | 不影响核心 |
| Linux 无头（musl 静态） | `eui serve` + 浏览器 | 默认独立 `easytier-core`；可选 FFI（部署 host） | HTTP 退出不影响核心 |
| Linux 桌面（x86_64） | Tauri 2 WebView + 托盘 + 进程内 HTTP | 默认独立 `easytier-core`；可选 FFI（`--core-host` 子进程） | 关闭窗口仅隐藏托盘 |
| OpenWrt | `eui serve` HTTP | 固定独立 `easytier-core` | HTTP 退出不影响核心 |
| 飞牛 fnOS | `eui cgi`（默认/必选）；`eui` Unix Socket 网关（可选） | 固定独立 `easytier-core` / 系统服务 | 请求结束不影响核心 |
| Android | Activity WebView + 本地 HTTP；Kotlin 前台服务 | APK 内置 Rust FFI + `VpnService` | 停 HTTP 不影响 FFI |

### 2.3 发布产物

收敛为 **3 类**（每平台单一清晰产物）：

```text
1. eui               无界面统一程序：serve / cgi / core-host 子命令（feature 裁剪）
                     Linux 无头（四架构单一 musl 静态包）、OpenWrt、fnOS 发布
2. eui-desktop       Tauri 2 桌面壳：Windows 10/11 x64、macOS arm64/x64、Linux x86_64/aarch64/riscv64
                     Windows：EasyTier-EUI-windows-x86_64-<ver>.zip
                     macOS：EasyTier-EUI-macos-<arm64|x64>-<ver>.zip（顶层 EasyTier-EUI.app）
                     Linux：EasyTier-EUI-linux-<x86_64|aarch64|riscv64>-<ver>.tar.gz（顶层 EasyTier-EUI/，glibc 2.35 基线）
3. libeui_android.so Android 原生库；与 libeasytier_ffi.so 一起打进 APK
```

- 不再发布 NSIS/MSI、Windows headless、Win7、macOS DMG/macOS headless 产物。
- `server`/`cgi` 不单独建 crate，作为 `eui-http` 的 feature 模块；`eui-core-host` 为内部 library crate。
- 内部共享库：`eui-domain`、`eui-platform`、`eui-config`、`eui-process`、`eui-et`、`eui-et-process`、`eui-et-ffi`、`eui-service`、`eui-http`。

## 3. 后端选择（CoreBackend）

`CoreBackend { Process, Ffi }` 由平台、部署形态与能力推导，不作为 Android/OpenWrt/飞牛的用户配置，也不做热切换。

| 平台 | 后端规则 |
|---|---|
| Android | 固定 `Ffi`；FFI 随 APK 内置，无 Process 选项 |
| OpenWrt | 固定 `Process`；不部署 FFI host/库 |
| 飞牛 fnOS | 固定 `Process`；不部署 `eui core-host` |
| Windows 10/11、macOS | 默认 `Process`；显式请求 `ffi` 且 host/库可用时启用 `Ffi` |
| Linux | 默认 `Process`；部署 host 且显式配置时请求 `Ffi` |

- `data/setting.json` 的旧 `et_mode` 仅作 PC 高级兼容配置：精确 `ffi` 才请求 `Ffi`（需能力检查）；缺失/`process`/`ffi2` 等旧值按 `Process` 处理并告警；固定平台忽略该字段。
- 保存与生效分离：保存后需"应用并重启核心/应用"才切换（详见 `02-et-adapter.md`）。

## 4. Workspace 与 Crate 划分

crate 按 `foundation / et / control / apps` 四组组织。ET 相关严格遵循「调用层 + 实现」两层（对齐现有 `backend/et_adapters/`）：

| 分组 | Crate | 职责 | 依赖约束 |
|---|---|---|---|
| foundation | `eui-domain` | ID、模型、枚举、错误、端口接口、纯校验规则 | 无平台/IO/FFI 依赖 |
| foundation | `eui-platform` | 环境探测、路径/资源、权限提权、单实例、自启动、网络接口、日志初始化、glibc 分配器调优 | 按 OS 条件编译 |
| foundation | `eui-config` | legacy 目录布局、`eui.toml`/`setting.json`/`et_run.json`/任务文件、TOML 编辑、原子写入 | 依赖 domain/platform |
| foundation | `eui-process` | 通用进程管理（与 EasyTier 无关）：detached 启动、PID/启动时间/可执行路径校验、存活、停止进程树、命令执行 | 可用 sysinfo/平台 API |
| et | `eui-et` | **ET 调用层**：`EtAdapter` trait + `BackendResolver`/facade + 统一模型 + 统一映射助手 | 无 unsafe、无 IO/进程/FFI 细节 |
| et | `eui-et-process` | **Process 实现**：`easytier-core`/`easytier-cli` 子进程 + 系统服务 | 依赖 eui-et + eui-process |
| et | `eui-et-ffi` | **FFI 实现**：libloading、C ABI、FFI actor、实例注册 | unsafe 集中在此；依赖 eui-et |
| et | `eui-core-host` | PC 可选 FFI 的跨进程宿主 + 本地 IPC | 依赖 eui-et-ffi；不进入 Android/OpenWrt/飞牛 |
| control | `eui-http` | 请求/响应、路由、鉴权、静态、下载、错误格式；feature `server`（TCP/TLS）+ `cgi`（CGI） | 基础部分与监听器无关 |
| control | `eui-service` | 业务用例：配置/服务/监控/认证/设置/版本/节点/任务/下载/STUN/升级/Windows 打包/生命周期/TLS | 只依赖 eui-et（trait+facade） |
| apps | `eui` | 唯一 headless 可执行文件：`serve`/`cgi`/`core-host` 子命令 | Linux/OpenWrt/fnOS 无头发布产物；Windows/macOS 仅桌面壳 |
| apps | `eui-desktop` | 桌面壳（托盘、窗口、窗口生命周期内 HTTP） | 仅 Windows 10/11、macOS |
| apps | `eui-android` | JNI/UniFFI 导出、fd 注入、状态查询、HTTP 启停 | Android 原生库；内置 FFI |

原则：

- 业务 crate 禁止 `unsafe`；FFI/JNI/平台 syscall 只在少数适配 crate。
- `eui-service` 只依赖 `eui-et`（trait + facade），不 import `eui-et-process`/`eui-et-ffi` 具体类型；组合根在 `rust/apps/` 注入具体实现。
- `eui` 通过 feature 裁剪子命令（`serve`/`cgi`/`core-host`/`embed-frontend`/`desktop`），OpenWrt/飞牛不带入 GUI、FFI host 或多余传输依赖；`desktop` feature 由 `eui-desktop` 启用，在编译期内嵌 `product_variant=desktop` 供自更新选择资产。

### 4.1 目录结构（代码工程，逐文件）

```text
EasyTier-EUI/
├─ backend/                        # 现有 Python 后端（保留，不动）
├─ frontend/                       # 现有 Vue 3 + Varlet（保留，不动）
├─ android/                        # 现有 Python(Chaquopy) 安卓工程（过渡期保留，灰度）
├─ android-rust/                   # 新 Rust 安卓工程（Kotlin 壳 + 内置 libeui_android.so）
├─ rust/                           # ★ Rust workspace（独立，类似 backend；不污染根目录）
│  ├─ Cargo.toml                   # workspace 根（成员、依赖版本、profile）
│  ├─ Cargo.lock
│  ├─ rust-toolchain.toml          # 主线固定工具链（仅作用于 rust/）
│  ├─ .cargo/config.toml           # MIPS target、build-std、链接器（可选）
│  ├─ crates/
│  │  ├─ foundation/
│  │  │  ├─ eui-domain/
│  │  │  │  └─ src/lib.rs          # id、模型、错误、端口接口、纯校验规则
│  │  │  ├─ eui-platform/
│  │  │  │  └─ src/
│  │  │  │     ├─ lib.rs
│  │  │  │     ├─ env.rs           # 平台/运行模式探测（fn/docker/android/musl）
│  │  │  │     ├─ paths.rs         # 资源/路径定位
│  │  │  │     ├─ privilege.rs     # 管理员检测、UAC/pkexec/osascript 提权
│  │  │  │     ├─ single_instance.rs
│  │  │  │     ├─ autostart.rs
│  │  │  │     ├─ net.rs           # 网卡/局域网 IP/默认网关
│  │  │  │     ├─ logging.rs       # tracing + 滚动文件 + 运行时调级
│  │  │  │     ├─ alloc.rs         # glibc mallopt / 分配器
│  │  │  │     └─ fs.rs            # 文件移动/删除等
│  │  │  ├─ eui-config/
│  │  │  │  └─ src/
│  │  │  │     ├─ lib.rs
│  │  │  │     ├─ layout.rs        # 旧目录布局（run_configs 等价）
│  │  │  │     ├─ settings.rs      # setting.json
│  │  │  │     ├─ et_run.rs        # et_run.json
│  │  │  │     ├─ toml.rs          # eui.toml / config/*.toml 编辑
│  │  │  │     ├─ tasks.rs         # data/tasks/* 读写
│  │  │  │     └─ atomic.rs        # 临时文件 + 原子写 + 回滚
│  │  │  └─ eui-process/
│  │  │     └─ src/
│  │  │        ├─ lib.rs
│  │  │        ├─ spawn.rs         # detached 启动、进程组/session/Job Object
│  │  │        ├─ pid.rs           # PID 记录/启动时间/可执行路径校验
│  │  │        ├─ status.rs        # 存活检测
│  │  │        ├─ stop.rs          # 优雅停止/超时强杀/停止进程树
│  │  │        ├─ lock.rs          # 文件锁
│  │  │        └─ command.rs       # 命令执行（不经过 shell）
│  │  ├─ et/
│  │  │  ├─ eui-et/                # ET 调用层（无 unsafe/IO/进程/FFI 细节）
│  │  │  │  └─ src/
│  │  │  │     ├─ lib.rs
│  │  │  │     ├─ adapter.rs       # EtAdapter trait + TunFdInjection/SystemServiceControl 分片
│  │  │  │     ├─ facade.rs        # EtFacade + 能力查询
│  │  │  │     ├─ backend.rs       # CoreBackend 推导与能力校验
│  │  │  │     ├─ models.rs        # NetworkInstanceInfo/PeerInfo/Route/… 统一模型
│  │  │  │     ├─ mapping.rs       # 统一快照映射助手（et_util 等价）
│  │  │  │     ├─ state.rs         # 实例状态机
│  │  │  │     └─ ipc.rs           # core-host IPC 协议类型（供 RpcFfiClient）
│  │  │  ├─ eui-et-process/
│  │  │  │  └─ src/
│  │  │  │     ├─ lib.rs
│  │  │  │     ├─ cli.rs           # easytier-core/cli 子进程 + 查询解析
│  │  │  │     ├─ service.rs       # easytier-cli service 系统服务
│  │  │  │     ├─ check_peers.rs   # 临时 core 进程 peer 检测
│  │  │  │     └─ port.rs          # 原子空闲端口分配
│  │  │  ├─ eui-et-ffi/
│  │  │  │  └─ src/
│  │  │  │     ├─ lib.rs
│  │  │  │     ├─ symbols.rs       # 符号声明/能力探测
│  │  │  │     ├─ abi.rs           # KeyValuePair 等 C ABI 类型
│  │  │  │     ├─ actor.rs         # FFI actor 线程
│  │  │  │     ├─ tun.rs           # set_tun_fd_all / detach_tun_fd_all
│  │  │  │     ├─ check_peers.rs   # 临时 FFI 实例 peer 检测
│  │  │  │     └─ metadata.rs      # 库版本/校验和/多版本目录
│  │  │  └─ eui-core-host/
│  │  │     └─ src/
│  │  │        ├─ lib.rs
│  │  │        ├─ host.rs          # 常驻宿主（持有 FFI actor）
│  │  │        └─ ipc.rs           # Unix socket / named pipe 服务端
│  │  └─ control/
│  │     ├─ eui-http/
│  │     │  └─ src/
│  │     │     ├─ lib.rs
│  │     │     ├─ request.rs       # Request
│  │     │     ├─ response.rs      # Response（含文件/下载）
│  │     │     ├─ router.rs        # 路由表 + <module>/<function> 派发
│  │     │     ├─ auth.rs          # 鉴权/限流/一次性 token
│  │     │     ├─ static_files.rs  # 静态回退 + 缓存头
│  │     │     ├─ download.rs      # Content-Disposition / RFC5987 / mime
│  │     │     ├─ server/          # feature server：TCP/TLS/单实例/优雅退出
│  │     │     └─ cgi/             # feature cgi：CGI 环境/stdin/stdout
│  │     └─ eui-service/
│  │        └─ src/
│  │           ├─ lib.rs
│  │           ├─ config/          # ConfigService
│  │           ├─ service/         # InstanceService（启停/自启/系统服务）
│  │           ├─ monitor/         # MonitorService
│  │           ├─ auth/            # AuthService
│  │           ├─ settings/        # SettingsService
│  │           ├─ version/         # VersionService
│  │           ├─ peers/           # PeerService
│  │           ├─ stun/            # StunService
│  │           ├─ update/          # UpdateService（自升级/打包下载）
│  │           ├─ windows/         # WindowsPackageService
│  │           ├─ tasks/           # 任务编排
│  │           ├─ download/        # GitHub/代理/分片下载
│  │           ├─ logs/            # 日志读取
│  │           ├─ lifecycle/       # fnOS 生命周期/开机恢复
│  │           ├─ tls/             # 自签证书
│  │           └─ share/           # 二维码/分享
│  └─ apps/
│     ├─ eui/                      # headless 二进制：Cargo.toml(features: serve/cgi/core-host/embed-frontend/desktop) + src/main.rs
│     ├─ eui-desktop/              # Tauri 2（src-tauri/：tauri.conf.json、main.rs、capabilities、icons）
│     └─ eui-android/              # JNI cdylib → libeui_android.so（src/lib.rs）
├─ resources/frontend-dist/        # 前端构建产物（不提交）
├─ packaging/
│  ├─ windows/ macos/ linux/ openwrt/ fnos/
│  └─ android/                     # 构建 eui-android → 放入 android-rust/app/src/main/jniLibs/<abi> + 签名
├─ tests/{contract,fixtures/legacy-data}/
├─ tools/{ci,mips-toolchain,compat-check}/
├─ docs/ + docs/plans/rust/
└─ …（其余现有目录 EasyTier-* / temp / configs / peers 等，保持不动）
```

- `backend/`、`frontend/`、`android/` 现有工程保持不动（`android/` 过渡期保留，与 `android-rust/` 并存做灰度）。
- `rust/` 是唯一 Cargo workspace 根；`rust-toolchain.toml` 仅作用于 `rust/`，不污染其它子项目。
- `eui-android`（Rust cdylib）由 `rust/` 工作区构建，产物 `libeui_android.so` 由 `packaging/android` 放入 `android-rust/app/src/main/jniLibs/<abi>/`；迁移完成后删除 `android/`，`android-rust/` 取代其位。
- 兼容逻辑集中在 `eui-config`，OS 环境/路径差异在 `eui-platform`；业务 crate 不直接拼接磁盘路径。
- `eui-service` 的每个子模块对应 `08-api-contract.md` 的一个服务；`eui-et`/`eui-et-process`/`eui-et-ffi` 细节见 `02-et-adapter.md`。
- MIPS 的 target/build-std/链接器配置放 `rust/.cargo/config.toml` + CI（`tools/ci`、`tools/mips-toolchain`），工具链版本固定；生成物（`rust/target/`、`frontend-dist/`、`jniLibs/` 中 `.so`、打包输出）不入库。

## 5. ET 调用层接口摘要

详细设计见 `02-et-adapter.md`，此处仅给边界：

- `EtAdapter` trait 对齐现有 `IEasyTierAdapter`：`get_version / start_network / stop_network / status / get_peers / check_peers / change_log_level / get_logs`。
- 平台/实现差异用 **trait 分片** 而非把方法堆进一个大 trait：
  - `TunFdInjection`：`set_tun_fd_all / detach_tun_fd_all`（仅 FFI/Android）；
  - `SystemServiceControl`：`install/status/start/stop/uninstall`（仅 Process）。
- `BackendResolver`（对应 `facade.py`）按 `CoreBackend` 选择实现，暴露 `supports_multi_instance()`、`get_service_adapter()` 等能力查询。
- 统一模型对应 `models.py`（`NetworkInstanceInfo`/`PeerInfo`/`Route`/…），统一映射助手对应 `et_util.py`（`addr_to_ipv4`/`humanize_bytes`/`format_nat_type`/`latency_to_ms`/…）。
- **统一快照映射上移到调用层**：process/ffi 只产出原始输出（`easytier-cli route list` / `collect_network_infos`），由 `eui-et` 统一映射为 `NetworkSnapshot`，消除现有 `core_foreground_adapter` 与 `ffi_adapter` 的重复拼装。
- `check_peers` 双路径：Process 用临时 core 进程，FFI 用临时实例，签名与返回结构一致（`{success:{uri:{latency,hostname,relay}}, fail:[uri]}`）。
- PC 可选 FFI 跨进程调用：`RpcFfiClient` 是 `eui-core-host` 的 IPC 传输层，不是第二套业务接口。

## 6. 文档地图

> 编号说明：**01 = 本总纲**，细分文档从 02 起，见 `README.md` 索引。

| 文档 | 内容 |
|---|---|
| `02-et-adapter.md` | ET 调用层（trait/facade/模型/映射）+ Process/FFI/系统服务实现 + `check_peers` 双路径 + 版本/多库 |
| `03-control-plane.md` | HTTP/CGI/Unix-Socket 网关、base_uri 契约、路由、鉴权/限流、静态/下载 |
| `04-config-storage.md` | 目录布局、TOML/JSON/任务、legacy 兼容、迁移 |
| `05-gui-desktop.md` | 桌面 GUI 选型、托盘、JS 桥、Windows/macOS 打包与自更新 |
| `06-android.md` | Kotlin+JNI+FFI、VpnService、AndroidBridge、通知/磁贴、APK 自升级 |
| `07-fnos-openwrt.md` | fnOS CGI（+ 可选网关）、OpenWrt mips/mipsel 一等目标、libc 基线 |
| `08-api-contract.md` | 完整 API/功能映射、前后端契约、i18n、JS 桥 |
| `09-testing-ci.md` | 测试矩阵、CI / GitHub Actions 工作流、内存/体积门禁、验收标准 |
| `10-implementation-contract.md` | 实现契约：trait 签名、serde 模型、FFI ABI、IPC 协议、错误码、HTTP 库/i18n 选型 |
| `11-acceptance-checklist.md` | 验收清单：行为等价/契约/兼容/平台/性能/灰度逐项勾选 |
| `12-implementation-plan.md` | 实现计划：难度分级、分工、里程碑顺序、初级落地支撑 |

## 7. 分阶段实施

- **Phase 0**：按 4.1 初始化 workspace、legacy 布局/配置模型、日志、错误类型、`eui` 子命令骨架 + feature 裁剪；旧数据夹具兼容测试；API 契约与 HTTP/CGI 适配器。
- **Phase 1**：`eui-et` 调用层 + `eui-et-process`（含系统服务、`check_peers` Process 路径）；配置 CRUD、鉴权、单实例、设置基础接口；Linux/浏览器模式、Win/mac 开发模式跑通。
- **Phase 2**：`eui-et-ffi` + `eui-core-host`；Android 原生库 + 前台服务/VpnService 闭环。
- **Phase 3**：Tauri 桌面壳（Win10/11 zip、macOS `.app.zip`、Linux x86_64/aarch64/riscv64 glibc 2.35 绿色 tar.gz）、Linux 四架构单一 musl 静态无头 tar.gz、OpenWrt 全架构（含 mips/mipsel 一等目标）、飞牛 CGI（+ 可选网关）、Android APK、签名/公证。
- **Phase 4**：P2 全部迁入（版本下载/安装、自升级、STUN/natmap、Windows 打包下载、节点测速），作为首版发布门禁。

## 8. 已确认决策与待确认项

已确认（2026-12-23）：

1. 后端由平台/部署推导，不做全局 `et_mode` 热切换；Android 固定 FFI，OpenWrt/飞牛固定 Process，PC 可选 FFI。
2. `mips_24kc`/`mipsel_24kc` 为一等发布目标。
3. Linux 无头版统一 `eui serve` + 浏览器，四架构各一个 musl 静态通用包；桌面版支持 x86_64/aarch64/riscv64，固定 Ubuntu 22.04（glibc 2.35）基线并需 GTK3 / WebKitGTK 4.1 / libsoup3（2026-12-30 更新，取代此前“Linux 仅无头/8 包”决策；2026-12-31 补齐 aarch64 桌面，随后补齐 riscv64 桌面交叉构建）。
4. Windows 仅支持 Windows 10/11 x64 Tauri 桌面壳（绿化 zip 唯一发布产物）；macOS 仅 arm64/x64 Tauri 桌面 `.app.zip`（不再发布 DMG/headless）；Windows 7 不再支持。
5. P2 全部纳入首版。
6. ET 采用「调用层（trait+facade+统一映射）+ 实现（process/ffi/系统服务）」两层，对齐现有 `et_adapters/`。
7. `check_peers` 必须同时支持 CLI（临时 core）与 FFI（临时实例）两条路径。
8. `backend/` 保留不删除。
9. 飞牛 fnOS 默认仅 CGI（请求级），Unix Socket 网关作为可选模式。
10. Android 保留应用内 APK 自升级（`et_eui.update` + `AndroidBridge.installApk`，与"FFI 仅随 APK 内置"不冲突）。
11. 桌面 GUI 采用 **Tauri 2**（内置 wry，加载 `eui serve` 本地 HTTP；打包/签名/公证用 Tauri bundler + `tauri-action`）。
12. Android 过渡期双工程灰度：`android/`（Python）与 `android-rust/`（Rust）并行构建，迁移完成后 `android-rust/` 取代 `android/`；Rust JNI cdylib 在 `rust/apps/eui-android`。

待确认项：

- （无方向性待确认项）
- 内存/体积验收口径已定并测得基线：Python `eui serve` 空闲 34.0 MB → Rust 目标 ≤ 17 MB、上限 20 MB；体积记录告警（见 `09-testing-ci.md`、`tools/ci/memory-baseline.md`）。

## 9. 风险总表

| 风险 | 缓解 |
|---|---|
| FFI host 生命周期错误导致断网 | FFI 只在长期宿主；控制面只发命令；明确 owner |
| MIPS 交叉编译/依赖不支持 | 专用镜像固定 nightly/musl-cross/build-std；限制依赖；编译/打包/QEMU 阻塞发布；真机 TUN 验证 |
| Windows 绿化目录只读 | 启动/更新前检查可写性并提示迁移/管理员运行；用户目录 `EUI_HOME`/`EUI_BASE_DIR` 覆盖 |
| macOS `.app.zip` 元数据/签名 | 仅用 `ditto -c -k --keepParent --sequesterRsrc` 打包并回环解压校验；自更新用 `ditto -x -k` + `codesign --verify --deep --strict`，辅助脚本整包替换/回滚 |
| Linux 无头/桌面兼容 | 无头 musl 静态通用包（不依赖 glibc/WebKitGTK/GTK）；桌面固定 Ubuntu 22.04（glibc 2.35）镜像构建 + 符号上限检查；Debian 10 仅用无头包 |
| 旧数据兼容/`et_mode` 旧值 | legacy 布局；保未知字段；`ffi2` 等旧值不静默当 `ffi`；固定平台不切换 |
| PC 可选 FFI 激活失败 | 预检 host/库后再停实例；失败回滚旧后端与配置 |
| FFI ABI/版本变化 | 符号能力探测；非 Android 多版本目录；Android 随 APK 内置；mock 测试 |
| JNI 线程/附件问题 | JNI 边界集中；轮询优先；不任意线程调 UI |
| CGI 超时/无状态缺失 | 长任务独立 worker；状态落盘；请求级测试 |
| TOML 保存破坏注释 | `toml_edit` + 回归 + 原子写 |
| PID 复用误杀 | 启动时间 + 可执行路径校验；文件锁；系统服务单一 owner |
| 依赖过多/包体大 | crate 分层；`eui` feature 裁剪；OpenWrt/飞牛与桌面无头构建不带 GUI |
| 快照映射重复/不一致 | 映射上移到 `eui-et` 统一助手；契约测试对齐前端字段 |

## 10. 验收标准

- 功能：现有 `/api/{module}/{function}` 全量端点通过契约测试（HTTP 与 CGI/socket 网关同响应）。
- 兼容：脱敏旧数据夹具读写回后仍可被 Python 版读取；未知字段/注释/profile 名不变。
- 内存：Python `eui serve` 空闲 VmRSS 基线 **34.0 MB**，Rust 版目标 **≤ 17 MB**、绝对上限 **20 MB**；glibc 下按需 `mallopt(M_ARENA_MAX=2)` 或换 mimalloc/jemalloc（见 `tools/ci/memory-baseline.md`）。
- 体积：Windows 桌面 zip、macOS `.app.zip`、Linux 无头 4 个 tar.gz + Linux 桌面 tar.gz、APK 每 ABI 逐 release 记录大小，超阈值告警（基线稳定后收紧为硬门禁）。
- 平台：Windows 10/11 桌面绿化版、macOS `.app.zip` 自更新整包替换、OpenWrt mips/mipsel QEMU + 真机、飞牛 CGI（+ 可选网关）、Android 授权/撤销/通知均通过对应子文档测试矩阵。
