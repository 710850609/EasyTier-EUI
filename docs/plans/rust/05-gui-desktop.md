# 05 — 桌面 GUI 选型与改造

> 现状：`main_desktop.py` / `main_ui.py` 使用 **pywebview（WebView2/WKWebView）+ pystray + PyInstaller**，且有一整套踩坑兼容逻辑。Rust 化必须先做选型决策，再逐条评估等价功能覆盖。

## 0. 访问方式判定（Linux / Windows / macOS 权威矩阵）

按「WebView GUI + 托盘 → 托盘 + 浏览器 → 仅浏览器」三级：

| 平台 / 条件 | 访问方式 | 类别 |
|---|---|---|
| Windows 10/11 x64，WebView2 可用 | Tauri 窗口(WebView2) + 系统托盘（`system_tray_enabled=true` 默认） | ① WebView GUI + 托盘 |
| Windows 10/11 x64，`system_tray_enabled=false` | 仅 Tauri 窗口，无托盘（关窗即退出） | ① 变体（无托盘） |
| Windows 10/11 x64，WebView2 缺失/被禁用 | 系统托盘保留（管核心 + HTTP），改为**打开系统浏览器**到 `127.0.0.1:<port>` | ② 托盘 + 浏览器 |
| Linux（glibc≥2.28 / musl 1.2.6+，x86_64/aarch64/armv7/riscv64，桌面或服务器） | `eui serve` + **仅打开浏览器**（默认固定 ③；①/② 为可选增强，见下） | ③ 仅浏览器（默认） |
| macOS arm64/x64 | Tauri 窗口(WKWebView) + 菜单栏/Dock 托盘 | ① WebView GUI + 托盘 |

判定条件：
- ① → ② 仅在 Windows 10/11 且 WebView2 不可用（缺失 / LTSC 无 Edge 运行库 / 被组策略禁用）时发生；② 的托盘仍承担「显示界面(打开浏览器)/停止组网并退出/退出 UI」。
- **Windows 7 不再支持**：不发布 Win7 专用构建、安装器或 headless 包；Windows 仅支持 Windows 10/11 x64 的 Tauri 桌面壳（绿化 zip 为唯一发布产物）。
- **Linux 默认 ③**：① 需 WebKitGTK（glibc 桌面可装、musl/Alpine 基本无、无头无，且有 4.0/4.1 分裂与上游弃用风险）；② 需 StatusNotifierItem 宿主（KDE 原生、GNOME 需扩展、无头无）。两者退化不可靠、维护成本高，收益小，故不放进默认矩阵；若将来确需 Linux 桌面窗口，作为可选 feature 单独评估。
- 现有 Python 版 Linux 有 pystray 托盘 + pywebview(GTK) 窗口，Rust 版决定不保留，统一 ③。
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
- 开箱提供托盘、单实例，以及 macOS `.app`+签名+公证、Windows 代码签名的打包/签名工具链（`tauri.conf.json` + Tauri CLI/`signtool`）；
- 桌面壳很薄（窗口 + 托盘 + 进程内 `eui` HTTP 服务），业务都在共享 `eui` 库，Tauri 只当外壳，不引入其 IPC 业务逻辑；
- 发布只保留单一桌面归档：Windows `EasyTier-EUI-windows-x86_64-<ver>.zip`，macOS `EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`（顶层 `EasyTier-EUI.app`）；不发布 NSIS/MSI/DMG。

弃用方案：

| 方案 | 不采用原因 |
|---|---|
| A. 保留 pywebview 薄壳 | 仍是 Python 库，违背"去 Python" |
| B. wry + tao + tray-icon | 体积略小（约 2–5 MB），但打包/签名/公证需自建，得不偿失 |

关键事实：

- wry/Tauri 共用系统 WebView（Windows=WebView2、macOS=WKWebView），**都不打包 WebView 内核**，体积差异只在壳层（约 2–5 MB），不构成决策理由。
- **Windows 仅 Windows 10/11 x64**：Windows 7 已不在支持范围，不再维护专用工具链/托盘浏览器构建。
- Tauri 的签名/公证是**工具链**，证书与 Apple 凭据仍需自备；未被 Tauri bundler 覆盖的 Windows 绿化 exe 由 `package-desktop.py` 调用 `signtool` 签名（配置 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` 时）。

## 3. 桌面壳职责（Tauri）

- 托盘、单实例；进程内启动 `eui` HTTP 服务（`127.0.0.1` 随机端口，纯 HTTP），窗口加载该地址（window `url` 配置）；不再派生 `eui serve` 子进程。
- 关闭窗口仅隐藏到托盘，不等于退出核心；"退出并停止组网"为显式菜单动作，先 `POST /api/services/stop_all` 再停止 HTTP 并退出。
- 菜单：打开界面 / 停止组网并退出 / 退出 UI。不再提供托盘/用户会话级开机自启动；系统级 STUN 开机自启由 STUN 页开关与 `eui-boot-agent` 负责（见 `18-boot-agent-autostart.md`），桌面启动时清理旧版遗留自启项。
- 核心在 Process 后端由独立 `easytier-core` 运行；若 PC 高级配置请求 FFI，桌面壳只负责以当前可执行文件的 `--core-host` 子命令启动独立 FFI 宿主，不在窗口进程加载 FFI。
- 编译期启用 `eui` 的 `desktop` feature，自更新按 `product_variant=desktop` 选择桌面资产（Windows `windows-x86_64`、macOS `macos-aarch64`/`macos-x86_64`）。

## 4. JS 桥替换

- 前端 `download.js` 依赖 `window.pywebview.api.window_open`（桌面下载交付到系统浏览器）。
- Tauri 桌面壳用 `invoke`/`WebviewWindow` 初始化脚本注入等价桥，保留 `window_open(url)` 能力（如 `window.__TAURI_INTERNALS__` 或自定义 `window.pywebview` 兼容垫片），否则桌面端下载静默失效。
- 桥清单见 `08-api-contract.md`（`window_open` 桌面 / `AndroidBridge.*` Android）。

## 5. Windows 桌面打包与自更新

- 仅支持 Windows 10/11 x86_64：桌面壳 + WebView2 检测/引导/回退系统浏览器；隐藏控制台；托盘主题适配。
- 唯一发布产物：`EasyTier-EUI-windows-x86_64-<ver>.zip`，内含 `EasyTier-EUI/eui-desktop.exe`、`README.txt`、`BUILD_INFO.txt`；不生成 NSIS/MSI，不发布 headless 包。
- `package-desktop.py` 以 `bundle.active=false` / `targets=[]` 跳过 Tauri 安装器打包，直接整理 `eui-desktop.exe`；配置 `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT` 时复制 exe 后用 `signtool` 做 Authenticode 签名（`EUI_SIGNTOOL` 可覆盖路径），否则 `signing=unsigned-preview`。
- 数据目录默认是 exe 所在目录（可用 `EUI_HOME`/`EUI_BASE_DIR` 覆盖）；目录只读时启动/更新前应检查并提示迁移或管理员运行。
- 自更新按编译期 `desktop` variant 选择 `windows-x86_64` zip，解压到 `_update/` 后由 `upgrade.bat` 等待退出、替换当前 exe 并重启。

## 6. macOS 桌面打包与自更新

- 唯一发布产物：`EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`，顶层为 `EasyTier-EUI.app`；不生成 DMG，不发布 headless 包。
- 必须使用 `ditto -c -k --keepParent --sequesterRsrc` 打包，保留可执行位、符号链接与签名；打包后立即 `ditto -x -k` 回环解压并校验可执行位与 `codesign --verify --deep --strict`。
- 未配置 `APPLE_*` 签名凭据时自动执行 `codesign --force --deep --sign -`（ad-hoc）再校验，`BUILD_INFO` 仍标注 `signing=unsigned-preview`；配置凭据时由 Tauri 使用正式签名/公证。
- 应用内自更新按 `macos-aarch64`/`macos-x86_64` 选择资产，下载 zip 后用 `ditto -x -k` 解压到应用同目录临时目录，校验可执行位与 `codesign --verify --deep --strict`；随后由外部辅助脚本等待旧进程退出、备份并整包替换 `.app`、再次验签，失败自动回滚并重启，日志写 `<base>/logs/app.log`。
- 关闭窗口后 Dock/托盘按设置；隐藏 Dock 用 accessory 策略；数据目录为 `~/Library/Application Support/EasyTier-EUI`。

## 7. 验收

- 桌面壳启动/托盘/单实例/下载桥回归（不含用户会话级自启动）；Windows 10/11 绿化 zip 与 macOS `.app.zip` 打包结构、可执行位/签名、自更新整包替换与回滚回归；Windows 7 不在验收范围。
