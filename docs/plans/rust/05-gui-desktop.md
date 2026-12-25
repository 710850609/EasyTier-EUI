# 05 — 桌面 GUI 选型与改造

> 现状：`main_desktop.py` / `main_ui.py` 使用 **pywebview（WebView2/WKWebView）+ pystray + PyInstaller**，且有一整套踩坑兼容逻辑。Rust 化必须先做选型决策，再逐条评估等价功能覆盖。

## 0. 访问方式判定（Win7 / Linux 权威矩阵）

按「WebView GUI + 托盘 → 托盘 + 浏览器 → 仅浏览器」三级：

| 平台 / 条件 | 访问方式 | 类别 |
|---|---|---|
| Windows 10/11 x64，WebView2 可用 | Tauri 窗口(WebView2) + 系统托盘（`system_tray_enabled=true` 默认） | ① WebView GUI + 托盘 |
| Windows 10/11 x64，`system_tray_enabled=false` | 仅 Tauri 窗口，无托盘（关窗即退出） | ① 变体（无托盘） |
| Windows 10/11 x64，WebView2 缺失/被禁用 | 系统托盘保留（管核心 + HTTP），改为**打开系统浏览器**到 `127.0.0.1:<port>` | ② 托盘 + 浏览器 |
| Windows 7 SP1 x64 | `eui-win7-x64`（内置 tray 模式）：**系统托盘 + 打开系统浏览器**到 `127.0.0.1:<port>`（无 WebView2 窗口）；无 Explorer / 托盘创建失败时回退 ③ | ② 托盘 + 浏览器（默认），③ 回退 |
| Linux（glibc≥2.28 / musl 1.2.6+，x86_64/aarch64，桌面或服务器） | `eui serve` + **仅打开浏览器**（默认固定 ③；①/② 为可选增强，见下） | ③ 仅浏览器（默认） |
| macOS | Tauri 窗口(WKWebView) + 菜单栏/Dock 托盘 | ① WebView GUI + 托盘 |

判定条件：
- ① → ② 仅在 Windows 10/11 且 WebView2 不可用（缺失 / LTSC 无 Edge 运行库 / 被组策略禁用）时发生；② 的托盘仍承担「显示界面(打开浏览器)/停止组网并退出/退出 UI」。
- **Win7 默认 ②**：托盘（`Shell_NotifyIcon`，Win2k 起可用）与打开浏览器（`ShellExecute(url)`）在 Win7 无版本限制；真正的限制只在 WebView2/Rust 目标，而后者我们本就要为 `eui-win7-x64` 出专用目标，故加托盘近零额外成本。无 Explorer（精简版）或托盘创建失败时回退 ③。
- **Linux 默认 ③**：① 需 WebKitGTK（glibc 桌面可装、musl/Alpine 基本无、无头无，且有 4.0/4.1 分裂与上游弃用风险）；② 需 StatusNotifierItem 宿主（KDE 原生、GNOME 需扩展、无头无）。两者退化不可靠、维护成本高，收益小，故不放进默认矩阵；若将来确需 Linux 桌面窗口，作为可选 feature 单独评估。
- 现有 Python 版 Linux 有 pystray 托盘 + pywebview(GTK) 窗口，Rust 版决定不保留，统一 ③。
- Win7 可手动安装 WebView2 **109**（最后支持 Win7 的版本），技术上能渲染 GUI；但 109 已 EOL（无安全更新）、且需冻结旧 Rust 工具链或 Tier-3 `win7` 目标 + build-std、Tauri 2 不支持 Win7 → 决定不做 WebView GUI，保持 ②（托盘 + 浏览器）。
- Linux 托盘碎片化：GNOME 默认无托盘（需 AppIndicator 扩展）、KDE 原生、XFCE 有、Wayland 下 XEmbed 不可用（需 SNI/DBus）、无头无宿主；运行时探测 `org.kde.StatusNotifierWatcher` 可行但需额外维护与多 DE 回归，收益小 → 默认 ③。

## 1. 现状盘点（pywebview 方案）

- 进程模型：`controller`（常驻托盘 + 启动 HTTP）与 `webview`（窗口子进程）分离；`--webview-role` 区分。
- 已解决的关键坑（迁移时必须逐条评估去留）：
  1. WebView2 子进程锁冲突与孤儿进程清理（`_terminate_child_processes`）；
  2. http→https 自动升级/HTTPS-First 绕过（`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`、按 `scheme` 分 `data/webview/{scheme}`）；
  3. splash 与主窗口共用 UI 线程编排 + `webview_ready.flag` 就绪标志；
  4. PyInstaller onefile `_MEIPASS2` 复用竞态；
  5. Windows 托盘暗色（`uxtheme` 序数 135/136）、macOS `NSApplicationActivationPolicyAccessory` 隐藏 Dock；
  6. HTTPS 实际协议探测回退（`_probe_server_https`）。
- JS 桥：`window.pywebview.api.window_open(url)` 由 `main_desktop.Api.window_open` 提供，前端 `download.js` 依赖它做下载交付。

## 2. 选型决策（已定：Tauri 2）

**决定：`eui-desktop` 采用 Tauri 2**，理由：

- 内置 wry（WebView2/WKWebView），可直接加载 `eui serve` 的本地 HTTP URI；
- 开箱提供托盘、单实例、自启动插件，以及 macOS `.app`+签名+公证、Windows 安装器+代码签名的打包/签名工具链（`tauri.conf.json` + `tauri-action`/`tauri signer`）；
- 桌面壳很薄（窗口 + 托盘 + 启停本地 HTTP），业务都在 `eui serve`，Tauri 只当外壳，不引入其 IPC 业务逻辑。

弃用方案：

| 方案 | 不采用原因 |
|---|---|
| A. 保留 pywebview 薄壳 | 仍是 Python 库，违背"去 Python" |
| B. wry + tao + tray-icon | 体积略小（约 2–5 MB），但打包/签名/公证需自建，得不偿失 |

关键事实：

- wry/Tauri 共用系统 WebView（Windows=WebView2、macOS=WKWebView、Linux=WebKitGTK），**都不打包 WebView 内核**，体积差异只在壳层（约 2–5 MB），不构成决策理由。
- **Win7 不受益**：Win7 受 WebView2 Runtime 109 与 Rust 目标限制，本项目 Win7 走「托盘 + 浏览器」模式（无 WebView2 窗口），与 Tauri/wry 无关。
- Tauri 的签名/公证是**工具链**，证书与 Apple 凭据仍需自备。

## 3. 桌面壳职责（Tauri）

- 托盘、单实例、自启动；打开窗口时启动本地 HTTP（`eui serve`，127.0.0.1 随机端口 + token），窗口加载该地址（window `url` 配置）。
- 关闭窗口只释放窗口与本地 HTTP，不等于退出核心；"退出并停止组网"为显式菜单动作。
- 菜单：显示窗口 / 停止组网并退出 / 退出 UI。
- 核心在 Process 后端由独立 `easytier-core` 运行；若 PC 高级配置请求 FFI，桌面壳只负责启动/连接独立 `eui core-host`，不在窗口进程加载 FFI。

## 4. JS 桥替换

- 前端 `download.js` 依赖 `window.pywebview.api.window_open`（桌面下载交付到系统浏览器）。
- Tauri 桌面壳用 `invoke`/`WebviewWindow` 初始化脚本注入等价桥，保留 `window_open(url)` 能力（如 `window.__TAURI_INTERNALS__` 或自定义 `window.pywebview` 兼容垫片），否则桌面端下载静默失效。
- 桥清单见 `08-api-contract.md`（`window_open` 桌面 / `AndroidBridge.*` Android）。

## 5. Windows 版本基线

- Windows 10/11 x86_64：桌面壳 + WebView2 检测/引导；隐藏控制台；托盘主题适配。
- Windows 7 SP1 x64：**托盘 + 浏览器模式** `eui-win7-x64`（固定 Process，无 WebView2/FFI；托盘用 `Shell_NotifyIcon`）。Rust 1.78 起官方最低 Win10、WebView2 109 是最后 Win7 版本、Tauri 2.12 起放弃 Win7，故 Win7 不提供 WebView2 桌面壳。
  - 构建：`x86_64-win7-windows-msvc`（Tier 3 + build-std）或冻结兼容工具链，独立 `win7` 配置/CI 镜像固定版本；TLS 用 rustls；Win7 虚拟机冒烟。
  - 数据面：随包 `easytier-core/cli` 验证 Win7 兼容（必要时固定源码版本构建）；验证 `wintun.dll`/`WinDivert64.sys`/`Packet.dll`。
  - 前端：兼容 Chromium/Edge 109（最后可用版本）；仅可信本机/局域网 + 强制访问密码。

## 6. macOS

- Tauri bundler 产出 `.app`，配合 `tauri-action`/`tauri signer` 完成签名 + 公证（`signingIdentity` + 公证凭据）；关闭窗口后 Dock/托盘按设置；隐藏 Dock 用 accessory 策略。

## 7. 验收

- 桌面壳启动/托盘/单实例/自启动/下载桥回归；Win7 `eui-win7-x64` 冒烟 + Edge/Chromium 109 前端关键流程。
