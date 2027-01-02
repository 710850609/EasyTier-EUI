<p align="center">
  <img src="backend/assets/icon.png" width="80" alt="EasyTier-EUI" />
</p>

<h1 align="center">易组网 / EasyTier-EUI</h1>

![Downloads](https://img.shields.io/github/downloads/710850609/EasyTier-EUI/total?color=blue)
![Version](https://img.shields.io/github/v/release/710850609/EasyTier-EUI?color=blue)
![Stars](https://img.shields.io/github/stars/710850609/EasyTier-EUI?style=social)
![License](https://img.shields.io/github/license/710850609/EasyTier-EUI)

<p align="center">
  <strong>简体中文</strong> | <a href="README_EN.md">English</a>
</p>

## 目录

- [简介](#简介)
- [快速开始](#快速开始)
- [功能简介](#功能简介)
- [UI 界面说明](#ui-界面说明)
- [Android 版本说明](#android-版本说明)
- [技术栈](#技术栈)
- [开发运行](#开发运行)
- [其他链接](#其他链接)
- [贡献](#贡献)
- [支持项目](#支持项目)
- [开源协议](#开源协议)

## 简介

EasyTier-EUI 是简化使用 [EasyTier](https://github.com/EasyTier/EasyTier) 的 Web UI 管理工具，可快速组网，关闭界面后不影响组网运行。

当前 4.x 版本已使用 **Rust** 重写后端与桌面壳，保留 Vue 3 + Varlet UI 前端，支持 Windows、macOS、Linux、Android、fnOS、OpenWrt / iStoreOS 与 Docker。

> 注意：Rust 4.x 是重大版本变更，与 3.0 及更早版本不兼容；旧版本无法通过应用内更新升级到 4.x，请手动下载安装。

## 快速开始

### 直接运行

1. 前往 [Releases](https://github.com/710850609/EasyTier-EUI/releases) 页面，下载对应平台产物：
   - Windows：`EasyTier-EUI-windows-x86_64-*.zip`
   - macOS：`EasyTier-EUI-macos-<arm64|x64>-*.zip`
   - Linux 桌面版：`EasyTier-EUI-linux-<x86_64|aarch64|riscv64>-*.tar.gz`
   - Linux 无头版：`EasyTier-EUI-linux-headless-<arch>-*.tar.gz`
   - fnOS：`EasyTier-EUI-fnos-<arch>-*.fpk`
   - OpenWrt / iStoreOS：`*.ipk` / `*.apk`
   - Android：`EasyTier-EUI-android-*.apk`
2. 解压对应产物并运行：
   - Windows：运行 `EasyTier-EUI/eui-desktop.exe`（需要 WebView2；若 WebView2 缺失，会自动保留托盘并使用默认浏览器打开界面）
   - macOS：解压后打开 `EasyTier-EUI.app`；当前为 ad-hoc / 未公证预览包，首次打开若被 Gatekeeper 拦截，可右键 `EasyTier-EUI.app` → 打开，或到系统设置 → 隐私与安全性中允许打开（详见压缩包内 `README.txt`）
   - Linux 桌面版：运行 `EasyTier-EUI/eui-desktop`
   - Linux 无头版：运行 `EasyTier-EUI/eui serve`，使用浏览器访问
3. 在「配置」页面添加组网配置，新手推荐快速模式配置，填入网络名和密钥即可
4. 其它设备加入虚拟网络：在「应用」菜单，根据设备系统架构选择对应安装包并加入组网
5. 在「节点」页面查看组网状态，完成

> Linux 无头版默认监听 `127.0.0.1:5666`，会在日志输出访问地址和二维码；需要局域网其他设备访问时设置 `EUI_HOST=0.0.0.0` 并配置访问密码与防火墙。无头版运行 `eui serve`，停止使用 `eui stop`（只停止 HTTP 服务进程，不停止已运行网络实例）。

Windows 桌面版若 WebView2 Runtime 不可用，会自动切换为“系统托盘 + 默认浏览器”模式；可通过环境变量 `EUI_DESKTOP_BROWSER_FALLBACK=1` 强制使用该模式。

### Docker 部署

使用 `docker-compose.yml` 一键启动：

```bash
# 一键下载配置并启动
wget https://raw.githubusercontent.com/710850609/EasyTier-EUI/main/docker-compose.yml && mkdir -p ./config ./logs && docker compose up -d --pull always
```

- 镜像基于 Linux musl 无头版 `eui serve` 运行，容器内默认 `EUI_HOST=0.0.0.0`
- 兼容旧 `PORT` 环境变量并映射为 Rust 的 `EUI_PORT`
- 配置和数据保存在当前目录下 `./config`、`./logs`
- 挂载 `/dev/net/tun` 并授予 `NET_ADMIN` / `NET_RAW` 权限

Docker 镜像支持多架构：

| 架构 | 镜像标签 |
|:---|:---|
| amd64 / arm64 / riscv64 | `latest`（正式版） |
| amd64 / arm64 / riscv64 | `edge`（预发版） |
| amd64 / arm64 / riscv64 | `dev`（开发 / draft 构建） |

使用 `docker-compose.yml` 默认访问地址：`http://<宿主机IP>:15666`。

## 功能简介

- 支持多平台

| 平台 | 架构 | 备注 |
|---|---|---|
| Windows | x86_64 | Windows 10/11，Tauri 2 桌面版（WebView2）；WebView2 不可用时自动回退为托盘 + 默认浏览器 |
| macOS | arm64, x64 | Tauri 2 桌面版（WKWebView），发布 `.app.zip`；正式签名/公证待完善 |
| Linux 桌面版 | x86_64, aarch64, riscv64 | Tauri 2 桌面版（WebKitGTK）；glibc >= 2.35，需 GTK3 / WebKitGTK 4.1（>= 2.40）/ libsoup3，如 Ubuntu 22.04+、Debian 12+ |
| Linux 无头版 | x86_64, aarch64, armv7, riscv64 | 单一 musl 静态通用包，`eui serve` + 浏览器访问，不依赖系统 glibc / GTK |
| FnOS / FygoOS | x86_64, aarch64 | Rust CGI / 生命周期服务；标准版（root 运行）+ 用户版（非 root） |
| OpenWrt / iStoreOS | x86_64, aarch64_generic, mips_24kc, mipsel_24kc | 支持 24.10 `.ipk` / 25.12 `.apk`；UDS-only 监听、LuCI 全屏 iframe、uhttpd Basic Auth |
| Android | arm64-v8a, x86_64 | Android 8.0+（API 26+）；Kotlin WebView + Rust JNI + FFI；Android VPN Service 创建 TUN |
| Docker | amd64, arm64, riscv64 | Rust 无头版运行时镜像，支持 `latest` / `edge` / `dev` 标签 |

> Windows 7 已不再支持，不提供 Win7 构建包；Windows/macOS 不提供无头发布包；Windows 不发布 NSIS/MSI，macOS 不发布 DMG。

### 核心特色

- **一键快速组网**：仅填入网络名和密钥即可秒级启动，关闭界面不影响组网运行
- **跨平台支持**：Windows / macOS / Linux / Android / OpenWrt / fnOS / Docker 一套界面统一管理
- **Rust 后端与低内存**：控制面与数据面解耦，无头版单一 musl 静态包
- **完整的组网资源**：内置各平台组网应用下载、快速组网指引与 Docker 使用说明
- **可视化配置**：图形化编辑 EasyTier 常见配置项，冷门配置可直接编辑配置文件
- **多语言界面**：简体中文 / 繁體中文 / English / Deutsch / Français
- **Android 便捷控制**：快捷设置磁贴、前台服务通知、多配置同时运行；无 TUN 模式不启动系统 VPN，可与其他 VPN 共存
- **系统托盘常驻**：Windows / macOS / Linux 桌面版支持系统托盘；STUN 页提供独立的系统级「开机自启」开关（需管理员授权，由 `eui-boot-agent` 开机时运行，无需登录即可恢复已启用的 STUN 配置）
- **OpenWrt / iStoreOS 集成**：UDS-only 服务、LuCI 全屏管理页面、uhttpd Basic Auth 鉴权

核心功能详见下面的 [UI 界面说明](#ui-界面说明)。

## UI 界面说明

### 节点

- 查看各个节点的组网状态：延迟、穿透方式、NAT 类型、连接协议等
- 支持查看节点中继路径
- 支持查看节点子网路由和代理协议（KCP/QUIC 等，安卓版不支持）
- 主机名列悬浮显示对应服务节点 URI
- 支持按需设置显示列信息、显示普通节点、服务节点、代理协议
- 支持设置数据刷新速度
- 支持查看 EasyTier 运行日志

### 配置

- 支持多种新增模式：快速模式（仅填网络名和密钥）、自定义模式、扫描二维码添加、从剪贴板导入
- 支持界面可视化配置 EasyTier 常见配置项；冷门配置可通过编辑配置文件手动修改
- 支持多个配置、配置改名、删除
- 支持设置开机自启（安卓版本为「启动重连」：打开应用/启动指定配置时自动恢复该配置的组网，默认开启，可在配置页针对单个配置精细化控制）
- 支持分享网络：生成二维码或复制到剪贴板，将当前配置分享给其它设备
- 支持服务节点检测，包括：可用性、延迟、可中转
- 支持子网代理（含网段映射）、UDP 广播中继、连接代理、自定义路由、端口转发、出口节点、Socks5 代理
- 支持自定义魔法 DNS 顶级域名
- 支持本机检测初始节点连接
- 内置 EasyTier 文档与 DeepWiki AI 问答入口，方便查阅配置说明

### 应用

- 支持 EasyTier 其它平台、架构的组网应用下载，包括：Windows、Linux、macOS、FnOS、Android、iOS、HarmonyOS，方便下载安装，为快速组网作准备
- 易组网、easytier-manager-pro 应用下载时，会内置当前设备组网配置，方便快速组网
- Docker 页面提供使用说明

### STUN

- 支持 STUN 监听地址配置，提供 NAT 穿透辅助
- 支持端口转发，解决应用端口冲突问题
- 桌面版提供独立于单个 STUN 配置的系统级「开机自启」开关：开启时通过管理员授权注册系统任务（Windows 计划任务 / macOS LaunchDaemon / Linux systemd oneshot），开机后由 `eui-boot-agent` 自动恢复已启用的 STUN 配置；关闭或卸载会清理系统任务；fnOS / OpenWrt / Docker / Linux 无头版 / Android 不显示该开关
- 无头服务（fnOS / OpenWrt / Docker / Linux 无头）启动时仍自动恢复自启组网与已启用的 STUN；桌面版启动时仅执行开机任务（STUN）
- 停止全部组网及 OpenWrt / fnOS 服务停止时同步停止 STUN；安卓版本暂不支持 STUN

### 日志

- 查看 EasyTier 运行日志，方便排查问题

### 设置

- 支持设置界面主题，包括：暗黑模式、亮色模式、毛玻璃效果开关
- 支持多语言切换（简体中文 / 繁體中文 / English / Deutsch / Français）
- Windows / macOS / Linux 桌面版支持系统托盘开关（可在设置页关闭）
- 支持 EasyTier 查看各个版本的更新内容、GitHub 下载量、安装指定内核版本，无须访问 GitHub 即可查看最新和历史版本信息
- 支持易组网稳定版、预发版查看更新内容、自更新
- 支持设置自定义可选初始节点（数据来自网络社区）
- 支持 GitHub 辅助下载，内置多代理节点自动测速择优，方便前端设备下载 GitHub 资源
- 支持自定义服务器 IP 和端口
- 支持清理日志和缓存
- 支持开发者选项

## 界面

### 大屏界面

| 快速组网 | 节点管理 | STUN 穿透 |
|----------|----------|-----------|
| ![快速组网](assets/pc/01-quick-setup.png) | ![节点管理](assets/pc/02-nodes.png) | ![STUN 穿透](assets/pc/03-stun.png) |

### 小屏界面

| 节点管理 | 配置管理 | 网络体检 | 设置 |
|----------|----------|----------|------|
| ![节点管理](assets/mobile/01-nodes.png) | ![配置管理](assets/mobile/02-config.png) | ![网络体检](assets/mobile/03-network-check.png) | ![设置](assets/mobile/04-settings.png) |

## Android 版本说明

### 实现原理

Android 版本使用 Kotlin 薄壳 + Rust JNI 原生库 + Android WebView，与桌面版共享 Vue 前端代码与 Rust 控制面逻辑；不再使用 Python / Chaquopy。

| 层级 | 桌面版 | Android 版 |
|------|--------|------------|
| UI 框架 | Tauri 2 WebView | Android WebView |
| 原生壳 | Rust + Tauri 2 | Kotlin 2.0.0 + Android VPN Service |
| 后端 / 控制面 | Rust `eui` / `eui-desktop` | Rust `libeui_android.so`（JNI） |
| EasyTier 核心 | 独立 `easytier-core` 进程 / FFI | FFI 直接调用 `libeasytier_ffi.so` |
| 虚拟网卡 | 系统 TUN / Wintun | Android VPN Service |
| 前端 | Vue 3 + Varlet UI | 同桌面版（复用） |

### 权限说明

- **VPN 权限**：普通模式首次启动组网时，系统会弹出 VPN 连接授权对话框，需点击「允许」才能创建虚拟网卡
- **通知权限**（Android 13+）：用于显示组网运行状态通知
- **存储权限**：用于保存配置文件、日志等数据

### 使用注意事项

1. **VPN 独占**：Android 系统仅允许同时运行一个 VPN 服务。若启动了其它 VPN 应用（如 Clash、加速器、广告拦截器等），普通模式 VPN 会被系统断开并收到通知提示
2. **无 TUN 模式**：开启「无 TUN 模式」后不创建系统 VPN，仅使用普通前台服务保活，不会断开其他 VPN；可通过端口转发等方式访问虚拟网络
3. **前台服务**：组网运行期间会在通知栏显示「易组网」常驻通知，这是 Android 系统后台保活要求
4. **后台运行**：建议在系统设置中将易组网加入电池优化白名单，避免后台被系统限制
5. **网络切换**：切换 Wi-Fi 或移动数据时，VPN 会自动重连，无需手动操作
6. **设备架构**：默认支持 `arm64-v8a` 与 `x86_64`
7. **启动恢复**：支持打开应用时自动恢复上一次未手动关闭的组网（默认开启），可在「配置」页面按单个配置控制
8. **IPv6 与魔法 DNS**：VPN 支持 IPv6 与魔法 DNS，MTU 默认 1300（参考官方 Android 固定值）
9. **内核版本选择**：支持在设置中选择 EasyTier 内核版本
10. **多配置**：支持多配置同时运行（需 EasyTier 2.7.1 及以上内核版本）；混合运行时会只把非无 TUN 实例加入共享 VPN
11. **快捷设置磁贴**：可将「易组网」添加到系统快捷设置面板，点击磁贴即可快速启动 VPN，无需打开应用
12. **静默启动**：通过快捷设置磁贴启动 VPN 时，默认不打开 WebView 界面，仅在后台运行并显示系统通知

### 安装方式

前往 [Releases](https://github.com/710850609/EasyTier-EUI/releases) 页面，下载 `EasyTier-EUI-android-*.apk` 安装包直接安装即可。

## 技术栈

| 层级 | 桌面版技术 | Android 版技术 |
|------|------------|----------------|
| 桌面 / 移动壳 | Tauri 2（WebView2 / WKWebView / WebKitGTK） | Kotlin 2.0.0 + Android WebView |
| 前端 | Vue 3 + Varlet UI | 同桌面版（复用） |
| 后端 | Rust（`eui` / `eui-desktop`） | Rust JNI（`libeui_android.so`） |
| 组网内核 | EasyTier（独立进程 / FFI） | EasyTier FFI（`libeasytier_ffi.so`） |
| 原生能力 | 系统托盘 / 系统级 STUN 开机自启 / WebView2 回退 | Android VPN Service / 前台服务 / 磁贴 |

## 开发运行

> 当前 4.x 版本默认运行与发布链路已迁移到 Rust；`backend/` 目录为旧 Python 版本遗留代码，不参与新版本运行与默认 CI 构建。

### 打包构建平台范围

Rust 新版统一打包脚本（`tools/package/`）在各宿主平台上可构建的产物范围：

| 构建宿主 | 可构建产物 | 说明 |
|---|---|---|
| **Linux / WSL** | Linux 无头 `tar.gz`：`musl` 静态 × `x86_64` / `aarch64` / `armv7` / `riscv64`（4 个） | 无头版为 musl 静态通用包；桌面版固定在 Ubuntu 22.04（glibc 2.35）镜像构建 |
| Linux / WSL | Linux 桌面 `tar.gz`：`x86_64` / `aarch64` / `riscv64`（3 个） | 需 GTK3 / WebKitGTK 4.1 / libsoup3；riscv64 使用固定 sysroot 交叉编译 |
| Linux / WSL | 飞牛 fnOS `.fpk`：`x86_64` / `aarch64` 标准版与用户版（4 个） | 需要 Linux + `fnpack` 签名 |
| Linux / WSL | OpenWrt：`x86_64` / `aarch64_generic` 的 24.10 `.ipk` / 25.12 `.apk`；MIPS `mips_24kc` / `mipsel_24kc` `.ipk` | 另有通用 `package-openwrt.py` 支持已有二进制的本地 ipk 打包 |
| Linux / WSL | Android APK（默认 `arm64-v8a` / `x86_64`）；Android FFI `.so` | 需要 JDK 17、Android SDK/NDK、`cargo-ndk`、FFI `.so` |
| **Windows** | Windows 桌面 `.zip`（`x86_64`） | 仅桌面壳，不生成 headless / NSIS / MSI；需要 MSVC + Tauri CLI；内含 `eui-boot-agent.exe` |
| Windows | Android APK（默认 `arm64-v8a` / `x86_64`） | 通过 Android NDK/Gradle 交叉编译，需要 JDK 17、SDK/NDK、`cargo-ndk` 与 FFI `.so` |
| **不可直接构建** | Linux / fnOS / OpenWrt 包的 Windows 原生交叉编译；macOS 桌面包 | Linux 系列请使用 WSL/Linux；macOS 必须在 macOS 构建 |

详细脚本、环境依赖与 CI 说明见 [`tools/package/README.md`](tools/package/README.md)。

### 环境要求

| 组件 | 版本 | 用途 |
|------|------|------|
| Rust | `1.100.1`（见 `rust/rust-toolchain.toml`） | Rust 后端 / 桌面壳 / Android 原生库 |
| Node.js | 20+（CI 使用 24 构建） | 前端构建 |
| Python 3 | 3.7+ | 打包脚本（运行时不依赖 Python） |
| JDK | 17 | Android 构建 |
| Android SDK + NDK | API 35 / NDK 26 | Android 构建 |
| MSVC / Tauri CLI | VS 2022 Build Tools + Tauri 2 CLI | Windows 桌面构建 |
| GTK3 / WebKitGTK 4.1 / libsoup3 | 见 `tools/package/README.md` | Linux 桌面构建 / 运行 |

### 桌面版系统级开机自启与目录要求

- Windows / macOS / Linux 桌面绿色包内均附带 `eui-boot-agent`（与主程序同目录；macOS 为 `EasyTier-EUI.app/Contents/MacOS/eui-boot-agent`），用于系统级开机任务，不依赖用户登录或桌面 UI 启动。
- 开启 STUN 页「开机自启」或关闭时清理系统任务都需要管理员授权（Windows UAC / macOS 管理员授权 / Linux `pkexec` 或 `sudo`）；取消授权或失败时开关保持关闭并提示错误。
- 请将绿色版放在固定目录后再开启开机自启；移动目录、重命名或更换安装位置后，系统任务仍指向旧路径，STUN 页会提示重新开启。桌面自更新会同步替换 `eui-boot-agent`，原路径不变时无需重新注册。
- 系统任务只执行固定程序 `eui-boot-agent` 与固定参数 `--home <数据目录>`，不保存任意命令，也不接管 EasyTier 组网配置自启。

### 准备 EasyTier 核心

发布包已内置对应平台 EasyTier core（`core/` 目录，包含 `easytier-core` 与 `easytier-cli`）。源码运行或手动部署时，也可通过界面「设置」中的内核安装功能下载并切换；或手动将对应平台的 `easytier-core` / `easytier-cli` 放入数据目录（`EUI_HOME` / `EUI_BASE_DIR` 或可执行文件目录）下的 `core/` 中。

### 前端（Vue 3 + Varlet UI）

```bash
cd frontend

# 安装依赖
npm install

# 开发模式（Vite 热更新，端口 5173）
npm run dev

# 生产构建（输出到 frontend/dist）
npm run build
```

### Rust 无头版（开发运行）

```bash
# 构建前端后，将 frontend/dist 指定给 eui serve
cd rust
EUI_FRONTEND_DIR=../frontend/dist cargo run -p eui --features serve,embed-frontend -- serve
```

启动后访问 `http://127.0.0.1:5666`（默认 base URI 为 `/cgi/ThirdParty/EasyTier-EUI/index.cgi`）；可设置 `EUI_HOST=0.0.0.0`、`EUI_PORT` 或使用 `eui.toml` 修改监听地址。

停止服务：

```bash
./target/debug/eui stop
```

### Rust 桌面版（Windows / macOS / Linux）

桌面壳位于 `rust/apps/eui-desktop/src-tauri`，使用 Tauri 2，链接 `eui` 库并在进程内启动本地 HTTP 服务。推荐通过统一打包脚本构建：

```bash
# Windows（需要 MSVC + Tauri CLI）
python tools/package/package-desktop.py --target x86_64-pc-windows-msvc

# macOS（在 macOS 主机构建）
python tools/package/package-desktop.py --target aarch64-apple-darwin

# Linux 桌面（在固定 Ubuntu 22.04 镜像中构建）
bash tools/ci/run-linux-desktop-2204.sh --target x86_64-unknown-linux-gnu --out-dir artifacts/desktop-linux
```

Windows 桌面版需要 WebView2 Runtime；当 WebView2 缺失或 WebView 创建失败时，会自动使用系统托盘 + 默认浏览器模式。Linux 桌面版需要目标系统已安装 GTK3 / WebKitGTK 4.1（>= 2.40）/ libsoup3；Debian 10 等旧系统请使用无头版。

### Android

Android 端使用 `android-rust/` 工程：Kotlin 壳 + `libeui_android.so`（Rust JNI）+ `libeasytier_ffi.so`（EasyTier FFI）。推荐使用统一打包脚本：

```bash
# Linux / macOS / WSL
bash tools/package/package-android.sh --build-type both

# Windows
tools\package\package-android.cmd --build-type both
```

构建前需要准备 JDK 17、Android SDK/NDK、`cargo-ndk` 与对应 ABI 的 FFI `.so`（`arm64-v8a` / `x86_64`）；通常由 `.github/workflows/rust-android.yml` 自动构建 `libeasytier_ffi.so` 后提供。详细参数与本地构建说明见 [`tools/package/README.md`](tools/package/README.md)。

### 版本配置

版本统一由根目录 `version.env` 控制（`EUI_APP_VERSION` / `EUI_ET_VERSION` / `EUI_PRERELEASE` / `EUI_ANDROID_VERSION_CODE`），具体规则见 [`docs/rules/changelog.md`](docs/rules/changelog.md) 与 [`tools/package/README.md`](tools/package/README.md)。

## 其他链接

- <a href="https://github.com/EasyTier/EasyTier" target="_blank" rel="noopener noreferrer">EasyTier 源码</a>
- <a href="https://easytier.cn" target="_blank" rel="noopener noreferrer">EasyTier 文档</a>
- <a href="https://www.varletjs.com/#/zh-CN" target="_blank" rel="noopener noreferrer">Varlet 文档</a>

## 贡献

欢迎提交 Issue 和 Pull Request！

- 🐛 [提交 Bug 反馈](https://github.com/710850609/EasyTier-EUI/issues/new?template=bug_report.yml)
- ✨ [提出功能建议](https://github.com/710850609/EasyTier-EUI/issues/new?template=feature_request.yml)

## 支持项目

如果这个项目对你有帮助，欢迎 **Star ⭐** 或是 赞赏 支持！

- 爱发电主页：<https://ifdian.net/a/easytier-eui>

<p align="center">
  <img src="frontend/public/images/reward_code.jpg" width="200" />
</p>

## 开源协议

本项目基于 [GPL-3.0 License](LICENSE) 开源。
