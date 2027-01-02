## 4.1

### 2027-01-01

- 变更：Rust 重写大版本，与 3.0 及之前版本不兼容；3.0 及之前版本无法通过应用内更新升级到 4.x，请手动下载安装新版本
  - 全平台统一发布产物与命名；Windows 改为绿色压缩包，macOS 为包含 EasyTier-EUI.app 的 zip 包，不再提供旧安装器，Linux 分为无头 musl 包与桌面 glibc 包
  - Linux 桌面版支持 x86_64 / aarch64 / riscv64，无头版支持 x86_64 / aarch64 / armv7 / riscv64
  - Rust 后端、Tauri 桌面端、Android Rust FFI/JNI 端与全平台统一打包
  - Windows、Linux、macOS、fnOS、Android 支持应用内更新，统一各平台更新资产识别与自更新路径
  - 新增支持 OpenWrt / iStoreOS 系统，支持 24.10 ipk / 25.12 apk，覆盖 x86_64 / aarch64_generic / mips / mipsel
  - OpenWrt / iStoreOS 采用 UDS-only 监听（不再监听 TCP 15666）、同源内嵌页面与 LuCI 全屏展示，由 LuCI 登录与 uhttpd Basic Auth 鉴权；设置页隐藏安全访问模块，服务未启动时显示极简错误提示
  - fnOS 生命周期由 Rust fn-service 接管，不再依赖 Python
  - Windows、macOS、Linux 桌面版关闭窗口后，兼顾后台运行与重新打开体验，逐级回收内存
  - 新增 STUN 开机自启支持：Windows / macOS / Linux 桌面版提供系统级「开机自启」开关，由 `eui-boot-agent` 在开机时恢复已启用的 STUN 配置（需要管理员授权）；fnOS / OpenWrt / Docker / Linux 无头版仍按原有服务启动流程恢复已启用的 STUN；Android 暂不支持 STUN
- 变更：内置 EasyTier 内核升级至 2.7.2
- 变更：移除设置页关闭易组网按钮及对应关闭接口
- 修复：子网 CIDR 恢复选择预设或自定义输入
- 修复：安卓开启无 TUN 模式后仍启动系统 VPN，导致其他 VPN 连接断开 ([Issue #20](https://github.com/710850609/EasyTier-EUI/issues/20))
- 优化：Windows 桌面版缺少 WebView2 或 WebView 创建失败时，自动保留系统托盘并改用默认浏览器打开界面
- 优化：设置页刷新易组网与内核版本时按应用/内核范围局部更新提醒，减少重复请求并保持更新红点同步
- 修复：OpenWrt / iStoreOS 设置页自更新支持按系统版本与架构下载安装包并通过 opkg/apk 安装重启
- 修复：Docker 容器内支持应用自更新并在替换文件后自动重启服务
- 修复：手动发布 Release tag 与历史版本一致，不再添加 v 前缀
- 优化：macOS 桌面包附带 Gatekeeper 首次启动手动放行说明
- 优化：fnOS 自更新移除旧版外置 frontend 兼容逻辑，仅更新内嵌前端所需文件
- 优化：版本更新检查与版本缓存刷新策略
- 新增：桌面版 STUN 页提供系统级「开机自启」开关，由独立 `eui-boot-agent` 注册 Windows 计划任务 / macOS LaunchDaemon / Linux systemd oneshot，开机无需登录即可恢复已启用的 STUN 配置；该开关需要管理员授权，仅桌面版显示，关闭时清理任务与开关配置，桌面产物与自更新同步包含并替换 `eui-boot-agent`；移动目录或任务路径失效时 STUN 页会提示重新开启
- 变更：移除桌面版托盘「开机自启动」菜单项及旧版用户会话级自启动注册代码，桌面启动时自动清理旧版遗留项；系统级开机自启统一由 STUN 页开关提供，不再随用户登录自动启动桌面 UI
- 优化：桌面端启动时仅执行开机任务（STUN），不再无条件恢复组网配置；无头服务启动行为保持不变
- 优化：桌面端固定端口被占用时自动回退随机端口
- 优化：桌面端启动时减少主题闪烁
- 优化：Android 支持同端口切换 HTTP/HTTPS，重启失败时自动回滚
- 修复：停止全部组网时同时停止所有 STUN，避免残留后台进程；OpenWrt / iStoreOS 服务停止与卸载时完整停止组网和 STUN，启动时恢复自启组网与已启用 STUN；Linux 无头版、Docker 与无头服务启动时恢复自启组网与已启用 STUN，桌面版启动时仅执行开机任务（STUN），桌面托盘停止组网等待清理完成后再退出
- 优化：Android 移除无效的 STUN 自启尝试
- 新增：OpenWrt / ImmortalWrt / iStoreOS 自动网络集成：为运行中的组网自动分配唯一 TUN 设备名并维护独立 netifd 接口与防火墙区域，放行公网监听端口，提供每个配置独立的 LAN→EasyTier、EasyTier→LAN、EasyTier→WAN、WAN→EasyTier 访问控制（默认全部关闭，WAN→EasyTier 带风险提示）；设置页提供总开关，自有配置与托管清单位于数据目录，仅操作自身 `eui_` UCI 配置；停止/卸载时清理并重载 network/firewall，新增 `eui openwrt-cleanup` 兜底；不包含通断检测（ping 监控/自动重启）；兼容 fw3/fw4（防火墙 zone 名限制 11 字节、删除缺失 section 幂等、配置变更时完整重建规则/转发）

---

- Changed: Major Rust rewrite, incompatible with 3.0 and earlier versions; versions 3.0 and earlier cannot be upgraded to 4.x through in-app updates. Please download and install the new version manually
  - Unified release artifacts and naming across platforms; Windows now uses a portable zip, macOS uses a zip containing EasyTier-EUI.app, legacy installers are no longer provided, and Linux is split into headless musl packages and desktop glibc packages
  - Linux desktop supports x86_64 / aarch64 / riscv64; headless supports x86_64 / aarch64 / armv7 / riscv64
  - Rust backend, Tauri desktop app, Android Rust FFI/JNI, and unified cross-platform packaging
  - In-app updates are supported on Windows, Linux, macOS, fnOS, and Android, with unified release asset recognition and self-update paths
  - Added support for OpenWrt / iStoreOS, supporting 24.10 ipk / 25.12 apk and covering x86_64 / aarch64_generic / mips / mipsel
  - OpenWrt / iStoreOS uses UDS-only listening (no longer listens on TCP 15666), same-origin embedded pages, and LuCI fullscreen display, authenticated by LuCI login and uhttpd Basic Auth; the security access section is hidden in settings, and a minimal error hint is shown when the service is not running
  - fnOS lifecycle is handled by Rust fn-service and no longer depends on Python
  - After closing the window, Windows, macOS, and Linux desktop apps keep background operation and reopen experience while gradually reclaiming memory
  - Added STUN boot autostart support: Windows / macOS / Linux desktop editions provide a system-level "Boot Autostart" switch, with `eui-boot-agent` restoring enabled STUN profiles at boot (administrator authorization required); fnOS / OpenWrt / Docker / Linux headless editions keep restoring enabled STUN profiles through their existing service startup flow; Android does not support STUN yet
- Changed: Built-in EasyTier core upgraded to 2.7.2
- Changed: Removed the shutdown EasyTier-EUI button and its corresponding shutdown API from the settings page
- Fixed: Subnet CIDR restored support for selecting presets or custom input
- Fixed: Android still started the system VPN when no-TUN mode was enabled, disconnecting other VPN connections ([Issue #20](https://github.com/710850609/EasyTier-EUI/issues/20))
- Improved: Windows desktop now keeps the system tray and falls back to the default browser when WebView2 or WebView creation is unavailable
- Improved: Settings refresh now updates app/kernel update reminders by scope, reducing duplicate requests while keeping update badges in sync
- Fixed: OpenWrt / iStoreOS in-app self-update now downloads the matching series/arch bundle and installs via opkg/apk, then restarts the service
- Fixed: Docker containers now support in-app self-update with automatic service restart after replacing files
- Fixed: Manual release tags now match historical version naming without a `v` prefix
- Improved: macOS desktop packages now include a README with Gatekeeper first-launch instructions
- Improved: fnOS self-update removed legacy external frontend compatibility and only updates files required by the embedded frontend
- Improved: Version update checks and version cache refresh strategy
- Added: System-level "Boot Autostart" switch on the desktop STUN page uses the standalone `eui-boot-agent` to register a Windows scheduled task / macOS LaunchDaemon / Linux systemd oneshot, restoring enabled STUN profiles at boot without user login; requires administrator authorization, is shown only on desktop builds, cleans up the system task when disabled, and desktop packages plus self-update include and replace `eui-boot-agent`; moving the app directory or a missing/mismatched task is flagged on the STUN page so it can be re-enabled
- Changed: Removed the desktop tray "Auto-start at login" menu item and legacy per-user session autostart registration, and desktop startup now cleans up legacy entries; system-level boot autostart is provided solely by the STUN page switch, and the desktop UI no longer starts automatically at user login
- Improved: Desktop startup now executes only boot tasks (STUN) instead of unconditionally restoring network profiles; headless startup behavior is unchanged
- Improved: Desktop automatically falls back to a random port when the fixed port is in use
- Improved: Reduced theme flash during desktop startup
- Improved: Android supports switching between HTTP/HTTPS on the same port and automatically rolls back on restart failure
- Fixed: Stopping all networks now also stops all STUN processes to avoid leftover background processes; OpenWrt / iStoreOS service stop and uninstall now fully stop networks and STUN, and service start restores autostart networks and enabled STUN; Linux headless, Docker, and headless services restore autostart networks and enabled STUN on startup, the desktop app runs only boot tasks (STUN) on startup, and the desktop tray waits for cleanup to finish before exiting
- Improved: Removed the ineffective STUN startup attempt on Android
- Added: OpenWrt / ImmortalWrt / iStoreOS automatic network integration: assigns a unique TUN device name and maintains an independent netifd interface and firewall zone for running profiles, allows public listener ports, and provides per-profile LAN→EasyTier, EasyTier→LAN, EasyTier→WAN, and WAN→EasyTier access controls (all off by default, with a risk warning for WAN→EasyTier); includes a master switch in Settings, stores its own config and managed manifest in the data directory, and only touches its own `eui_` UCI configuration; cleans up and reloads network/firewall on stop/uninstall, with `eui openwrt-cleanup` as a fallback; does not include connectivity checks (ping monitoring/auto-restart); supports both fw3 and fw4 (11-byte firewall zone names, idempotent deletion of missing sections, and full rule/forwarding rebuild on config changes)

## 3.0
- 新增：新增配置项：自动获取公网IPv6、共享公网IPv6子网、公网IPv6子网前缀
- 优化：分享网络配置，支持识别混合自建stun节点或社区节点
- 修复：win系统支持下载20261109版本 natmap
- 修复：安卓非aarch64版本、部分安卓系统加载内置内核失败问题
- 变动：不再提供 armv7 和 x86 架构安卓版本
----
- 新增：【设置】页面新增「安全访问」：访问密码 + HTTPS 访问([Issues #16](https://github.com/710850609/EasyTier-EUI/issues/16))
- 新增：【设置】页面支持导出日志
- 优化：STUN dynv6 的 httpToken 字段改为密码输入框，支持显示/隐藏
- 优化：前端统一各页面配色
- 优化：【节点】页面配置名过长显示问题
----
- 新增：【设置】页面支持设置牌有效期
- 新增：飞牛版本加入证书签名
- 优化：移动端tip弹出溢出屏幕问题
- 优化：win、mac版本启动显示等待画面
- 优化：部分操作提供震动触感
- 变更：根据飞牛新上架版本限制，统一上游使用新版本号规则
----
- 新增：【配置】页面支持压缩算法 LZO、 UDP 向前纠错（需要内核>=2.7.1）
- 优化：界面UI
----
- 新增：【配置】支持配置魔法 DNS 静态记录区域（需要内核>=2.7.1）
- 变更：内置内核 EasyTier 版本升级为 2.7.1
- 优化：【配置】扫码支持双指缩放摄像头取景
- 优化：界面UI
----
- 新增：【配置】页面支持主题色设置
- 新增：【配置】页面支持简单网络体检
- 优化：飞牛版本适配 App WebUI 容器
- 优化：扫码识别成功率
- 优化：飞牛应用图标
- 优化：新快速组网向导
- 优化：界面UI
----
- 优化：界面UI
----
- New: Added config options: auto-acquire public IPv6, share public IPv6 subnet, and public IPv6 subnet prefix
- Improved: Shared network config now supports identifying mixed self-hosted STUN nodes or community nodes
- Fixed: Windows now supports downloading natmap version 20261109
- Fixed: Android non-aarch64 versions and some Android systems failing to load the built-in core
- Changed: No longer providing armv7 and x86 architecture Android versions
---- 
- New: Added "Secure Access" on the [Settings] page: access password + HTTPS access
- New: [Settings] page supports exporting logs
- Improved: STUN dynv6 httpToken field now uses a password input with show/hide toggle
- Improved: Refactored the frontend unified colors across pages
- Improved: [Node] Page configuration name too long display issues
----
- New: [Settings] page now supports configuring Token Validity
- New: Certificate signing added to the Feiniu build
- Improved: Fixed the mobile tooltip overflowing off-screen issue
- Improved: Windows and macOS versions show a waiting screen on startup
- Improved: Added haptic feedback (vibration) for some actions
- Changed: To comply with Feiniu's new listing version restrictions, upstream now uniformly adopts the new version numbering rules
----
- Added: The [Configuration] page now supports the LZO compression algorithm and UDP Forward Error Correction (FEC) (requires kernel >= 2.7.1)
- Improved: UI
----
- Added: [Configuration] Support for configuring Magic DNS static record zones (requires kernel >= 2.7.1)
- Changed: Built-in EasyTier kernel upgraded to version 2.7.1
- Improved: [Configuration] QR code scanning now supports pinch-to-zoom on the camera viewfinder
- Improved: UI
----
- Added: [Configuration] page now supports theme color settings
- Added: [Configuration] page now supports a simple network health check
- Improved: Feiniu build now compatible with the App WebUI container
- Improved: QR code scanning recognition success rate
- Improved: Feiniu app icon
- Improved: New quick network setup wizard
- Improved: UI
----
- Improved: UI
----

##  2.7
- 优化：安卓首个配置，默认开启启动重连功能
- 优化：安卓快捷设置磁贴启动VPN，默认不打开WebView界面，静默后台运行，仅显示系统通知，减少运存使用（参考值：90-60MB）
- 修复：安卓快捷设置磁贴启动VPN，默认当前设备显示localhost，而不是设备名称
----
- 优化：减少滚动日志大小，安卓版本默认关闭日志
- 优化：安卓版本快捷设置磁贴状态显示，更精准
- 优化：安装内核显示进度
- 优化：保存配置时，如果是运行中配置，且保存的配置没启动成功，则回滚到上一个配置
- 修复：修复启动应用时 stun 没自动恢复启动（仅 FnOS / FygoOS / Docker 版本支持开机运行）
----
- 优化：【配置】页面，新增 DeepWiKi AI 问答入口 
- 优化：减少STUN日志生成量
- 修复：清理日志后，stun 报错找不到日志目录
----
- 修复：部分场景下，自更新失败
- 修复：重命名后，自启被关闭
- 新增：Windows、MacOS 版本支持系统托盘开关，可选在【设置】页面关闭([Issues #11](https://github.com/710850609/EasyTier-EUI/issues/11))
- 新增：安卓版本支持多配置同时运行（需要 EasyTier 2.7.1及其以上版本）
---
- 优化：Linux版本stun keep live期间断网处理（飞牛系统自更新的，需要重启stun才生效）
- 优化：飞牛版本兼容云电脑环境状态识别

----
- Optimization: Enable auto-reconnect by default for the first configuration on Android
- Optimization: Android Quick Settings tile now starts VPN silently in the background without opening the WebView, showing only system notification, reducing memory usage (reference: 90→60MB)
- Fix: Android Quick Settings tile VPN start now displays actual device name instead of "localhost"
----
- Optimization: Reduced rolling log size, logging is disabled by default on Android
- Optimization: More accurate status display for the Android Quick Settings tile
- Optimization: Show installation progress for the core
- Optimization: When saving a config, if the running config fails to start after saving, it now rolls back to the previous config
- Fix: Fixed STUN not auto-restarting when the app starts (only FnOS / FygoOS / Docker versions support running at boot)
----
- Improvement: Added DeepWiki AI Q&A entry on the [Config] page
- Improvement: Reduced STUN log generation volume
- Fix: STUN reported log directory not found error after clearing logs
----
- Fix: Self-update failed in some scenarios
- Fix: Auto-start was disabled after renaming
- New: Windows and macOS versions now support system tray toggle, with an option to disable it on the [Settings] page ([Issues #11](https://github.com/710850609/EasyTier-EUI/issues/11))
- New: Android version now supports running multiple configs simultaneously (requires EasyTier 2.7.1 or above)
----
- Optimization: On Linux, handle network disconnection during STUN keep-alive (for FeiNiu system self-updates; requires restarting STUN to take effect)
- Optimization: FeiNiu version now supports state detection in cloud computer (desktop) environments, accommodating suspend/wake behavior

## 2.6
*鉴于EasyTier2.7.0版本存在已知问题较多，此版本默认内核仍为2.6.4，想尝鲜的可到【配置】页面自行切换内核*
----
- 新增：【节点】页面，主机名列悬浮显示对应服务节点的URI
- 优化：【配置】页面，安卓版本支持本机检测初始节点连通
- 修复：兼容EasyTier2.7.0内核
-----
- 优化：安卓版本默认开启打开时恢复上一次未关闭组网功能
- 优化：GitHub资源下载优化
- 修复：【节点】页面，PC版本节点检测异常问题
- 修复：linux-aarch64 系统 natmap 下载失败问题
- 修复：没有配置且后台获取公共节点时，日志输出解析配置文件失败问题
-----
- 优化：配置文件名开放更宽松字符限制，并前端提示受限错误提示
-----
- 优化：【STUN】页面natmap 下载安装，避免弱网环境下安装提示错误
----
- 新增：【节点】页面，卡片列表支持显示公共节点对应的监听地址
- 优化：【配置】页面，PC版本开机自启适配 EasyTier 2.7.0 新增 --core-args 参数
- 修复：适配 EasyTier 2.7.0 更严格的配置文件校验。TOML配置文件加密算法配置key由 compression 改为 data_compress_algo，选项值为 None、 Zstd
----
- 新增：支持安卓快捷设置磁贴
----
- 优化：适配 EasyTier 新发版规则，支持 Nightly 预发版本下载
- 修复：PC版本设置开机自启，兼容含空格的安装路径 ([Issues #13](https://github.com/710850609/EasyTier-EUI/issues/13))
----
- 优化：【配置】页面，内核 Nightly 版本识别
- 优化：分享配置时，自动识别本地STUN地址，实现一次获取可用自建STUN配置
- 优化：EasyTier文档快捷入口，从【设置】页面移动到【配置】页面
- 优化：安卓版本【设置】页面的【启动重连】功能，迁移到【配置】页面，多配置下精准控制启动。需要重新设置生效
- 修复：PC版本已设置开机自启、运行时，保存配置后，【节点】页面看不到节点信息
- 修复：适配兼容2.7.0以上，2.6.4以下运行，TOML配置文件加密算法 data_compress_algo，选项值改为兼容值：1（None）、2（Zstd）
-----
- 优化：扫码支持打开闪光灯
- 优化：内核更新标识，Nightly 版本不提示更新

----
- New: [Nodes] page, hover on hostname column to display the corresponding service node's URI
- Improved: [Config] page, Android version now supports local initial node connectivity check
- Fixed: Compatibility with EasyTier 2.7.0 core
----
- Improved: Android version enables auto-reconnect on launch to restore the last unclosed network by default
- Improved: Optimized GitHub resource downloads
- Fixed: [Nodes] page, PC version node detection issue
- Fixed: natmap download failure on linux-aarch64 systems
- Fixed: Log output showing config file parse error when no config exists and fetching public peers in background
-----
- Improved: Config filenames now allow more relaxed character restrictions, with restricted error prompts shown on the frontend
-----
- Improved: [STUN] page natmap download and installation, preventing false error prompts caused by concurrent requests on slow networks
----
- New: [Nodes] page, card list now supports displaying the listening addresses corresponding to public nodes
- Improved: [Config] page, PC version auto-start on boot adapts to EasyTier 2.7.0's new --core-args parameter
- Fixed: Adapted to EasyTier 2.7.0's stricter config file validation. TOML config file encryption algorithm config key changed from `compression` to `data_compress_algo`, with option values `None` and `Zstd`
----
- New: Support Android Quick Settings Tile
----
- Improved: Adapted to EasyTier's new release rules, supporting Nightly pre-release version downloads
- Fixed: PC version auto-start on boot, compatible with installation paths containing spaces ([Issues #13](https://github.com/710850609/EasyTier-EUI/issues/13))
----
- Improved: Kernel Nightly version detection on the [Config] page
- Improved: Auto-detect local STUN address when sharing config, enabling one-click retrieval of available self-hosted STUN config
- Improved: Moved the EasyTier documentation quick entry from the [Settings] page to the [Config] page
- Improved: Migrated the [Startup Reconnect] feature from the Android [Settings] page to the [Config] page, allowing precise per-profile startup control. Re-configuration required to take effect
- Fixed: On PC, node info not visible on the [Nodes] page after saving config when auto-start on boot was already enabled and running
- Fixed: Compatibility with versions ≥2.7.0 and <2.6.4; TOML config encryption algorithm `data_compress_algo` option values changed to compatible values: 1 (None), 2 (Zstd)
----
- Improved: Flashlight support for QR code scanning
- Improved: Kernel update indicator — Nightly versions no longer show update notifications

##  2.5
- 优化：【配置】页面统一下拉输入框显示背景
- 修复：尝试修复docker版本自更新需要更新2次才成功
----
- 新增：【配置】页面新增配置项：UDP广播中继，并调整聚合新子模块：连接代理
- 优化：【配置】页面首次新增支持：扫码、读剪切板、快速、自定义多种新增模式。优化新增配置流程，减少不必要的点击操作
- 优化：【配置】页面扫码组件替换为qr-scanner，提高二维码识别成功率
- 修复：【配置】页面-分享配置，在开启加密时，分享的配置无法加入虚拟网络
----
- 新增：实验性功能 STUN监听地址，参考 亮一光 大佬实现
  - 安卓版本不支持
  - FnOS / FygoOS / Docker 版本支持开机运行
  - 其它版本仅支持随应用启动
- 修复：飞牛版本stun执行脚本无权限问题
- 修复：清理日志，支持stun日志
- 修复：切换页面时，偶发未能终止节点页面定时查询
----
- 优化：【STUN】页面支持转发端口，以解决应用端口冲突问题，优化相关提示文案
- 优化：安卓版本被其它VPN抢占时，通知栏提示VPN被停止
- 修复：安卓版本，小米15点击通知栏进入应用后，页面无法使用

<br>

----

- Optimized: [Config] page unified dropdown input box background display
- Fixed: Docker version self-update required two update attempts to succeed
---- 
- New: [Config] page added configuration item: UDP Broadcast Relay, and consolidated new sub-module: Connection Proxy
- Improved: [Config] page first-time add now supports multiple modes: QR scan, clipboard, quick, and custom. Optimized new config flow to reduce unnecessary clicks
- Improved: [Config] page replaced QR scan component with qr-scanner, improving QR code recognition success rate
- Fixed: [Config] page - shared config with encryption enabled could not join the virtual network
----
- New: Experimental feature - STUN listen address, inspired by 亮一光 (LiangYiGuang)
  - Not supported on Android
  - FnOS / FygoOS / Docker versions support auto-start on boot
  - Other versions only support launching with the app
- Fixed: FnOS version STUN execution script permission denied issue
- Fixed: Cleaned up logs, added STUN log support
- Fixed: When switching pages, occasionally failed to stop the node page's periodic polling requests
- Fixed: Android version, Xiaomi 15 clicking notification bar to enter app causes page to become unusable
----
- Optimized: [STUN] page supports forwarding port to resolve application port conflicts, optimized related hint copy
- Optimized: Android version shows Toast notification with stop reason when VPN is preempted by other apps
- Fixed: Android version, Xiaomi 15 clicking notification bar to enter app causes page to become unusable

##  2.4
- 新增：【节点】页面支持查看中继路径（默认开启）
- 新增：【配置】页面支持自定义魔法DNS顶级域名
- 优化：安卓版本默认MTU为1300（参考官方安卓2.6.4版本固定值）
- 优化：ffi模式选择内置版本时，跳过下载内核
- 优化：【节点】页面更多菜单显示，优化节点排序
- 优化：【配置】页面统一更多按钮菜单
- 修复：适配安卓、飞牛App导航栏、全面屏（有手势线）、全面屏（无手势线）
- 修复：开启魔法DNS后，无法通过魔法DNS域名访问
----
- 新增：【节点】页面支持查看 代理/协议，可查看节点代理CIDR，或是激活的KCP/QUIC代理协议（受限于et内核，安卓版不支持）
- 优化：【节点】页面的 中继路径 改为 中继节点（受限于et内核支持，不显示完整路径）
- 修复：飞牛用户版启动失败问题
----
- 新增：【节点】页面支持查看 EasyTier 日志
- 优化：【节点】页面的 代理/协议 改名 子网路由，避免歧义
- 优化：【应用】-Docker 合并优化启动命令
- 优化：【配置】新增配置，默认不启用 系统转发，避免某些设备开启防火墙导致子网代理不可用
- 修复：飞牛用户版统，改遗留的残血版名称，统一用户版
- 修复：某些场景下，跨配置修改导致配置参数污染问题

<br>

----

- New: [Nodes] page now supports viewing relay paths (enabled by default)
- New: [Config] page now supports custom Magic DNS top-level domain
- Improved: Android default MTU set to 1300 (reference from official Android 2.6.4 fixed value)
- Improved: FFI mode skips kernel download when selecting built-in version
- Improved: [Nodes] page more menu display and node sorting
- Improved: [Config] page unified more button menu
- Fixed: Adapted navigation bar and full-screen display for Android and FnOS (with/without gesture line)
- Fixed: Magic DNS domain not accessible when Magic DNS is enabled
----
- New: [Nodes] page now supports viewing Proxy/Protocol, allowing you to view node proxy CIDRs or active KCP/QUIC proxy protocols (limited by ET kernel, Android version not supported)
- Improved: [Nodes] page relay path renamed to relay node (limited by ET kernel support, full path not displayed)
- Fixed: FnOS user edition startup failure issue
----
- New: [Nodes] page now supports viewing EasyTier logs
- Improved: [Nodes] page Proxy/Protocol renamed to Subnet Routing to avoid ambiguity
- Improved: [App] - Docker merged and optimized startup command
- Improved: [Config] New config defaults to not enabling system forwarding, avoiding subnet proxy being unavailable when firewall is enabled on certain devices
- Fixed: FnOS user edition, changed legacy 'crippled version' naming to unified 'user edition'
- Fixed: In certain scenarios, cross-config modification caused configuration parameter pollution

##  2.3
- 新增：安卓版支持应用启动重连，自动运行上次未手动关闭的配置 ([Feature #9](https://github.com/710850609/EasyTier-EUI/issues/9))
- 优化：安卓版VPN支持IPv6、支持魔法DNS、支持MTU、根据物理网络自适应是否计量网络
- 优化：安卓版VPN排除干扰电话服务、常见推送服务、系统服务。手动强制路由时，尽量保证系统正常运行
- 修复：安卓版未能显示多个连接协议
----
- 优化：【设置】页面响应，各个页面亮模式视觉优化、安全区域适配、底部菜单栏毛玻璃效果
----
- 废弃：【应用】-IOS TestFlight 废弃
- 新增：【应用】-IOS 支持跳转App Store正式版下载
- 优化：小屏幕底部菜单、二级菜单及其页面显示
- 修复：【节点】页面底部安全区域适配
- 修复：ffi模式下，【节点】页面没显示ipv6相关协议，如：tcp6，udp6

<br>

----

- New: Android version now supports app startup reconnect, automatically running the last config that was not manually stopped ([Feature #9](https://github.com/710850609/EasyTier-EUI/issues/9))
- Improved: Android VPN now supports IPv6, Magic DNS, MTU, and adaptive metered network detection based on physical network
- Improved: Android VPN excludes interference with phone services, common push services, and system services. When manually forcing routes, system operations are preserved as much as possible
- Fixed: Android version failed to display multiple connection protocols
----
- Optimized: [Settings] page responsiveness, light mode visual refinements across all pages, safe area adaptation, bottom navigation bar frosted glass effect
----
- Deprecated: [App] - iOS TestFlight deprecated
- New: [App] - iOS supports redirecting to App Store for official release download
- Improved: Small screen bottom menu, sub-menu and page display
- Fixed: [Nodes] page bottom safe area adaptation
- Fixed: Under FFI mode, [Nodes] page did not display IPv6-related protocols, such as tcp6, udp6

##  2.2
- 新增：【配置】支持二维码分享网络、支持扫描二维码增加配置
  - 仅支持https方式访问才能扫码（浏览器安全限制）
- 优化：【配置】只提交最小有效配置
- 优化：【节点】安卓版显示当前设备名
- 优化：安卓通知自适应中/英文显示，增加显示vpn uptime
- 修复：安卓后台被杀，小概率无法直接进入app
----
- 新增：【配置】支持从剪贴板添加配置
- 新增：【设置】增加GitHub反馈入口
- 新增：【应用】-Android 支持x86_64和x86架构
- 优化：【配置】扫码新增时，支持不填写配置名称，识别成功后立即保存
- 修复：【配置】保存配置时，界面设置没覆盖到配置已有配置项
- 修复：飞牛版本、Linux版本（非开机自启模式）、MacOS版本（非开机自启模式）、Docker版本下，关闭组网后，组网进程未被完全终止 ([issues #5](https://github.com/710850609/EasyTier-EUI/issues/5))
----
- 新增：安卓版本支持选择EasyTier内核版本
---- 
- 新增：安卓版本增加开屏动画，优化视觉体验
- 新增：【设置】-其它支持自定义可选初始节点
- 修复：飞牛版本在2.0时引入，某些情况下导致系统重启报错 ([issues #6](https://github.com/710850609/EasyTier-EUI/issues/6))
----
- 优化：【设置】合并请求，减少网络请求次数，按需请求必要数据返回，减少流量消耗
- 优化：安卓版本第一次申请摄像头权限后，页面被重置，操作中断不友好
- 优化：整体UI视觉，更圆润、更轻盈
- 优化：飞牛版本启动端口占用时，抛出 EasyTier 报错提示
- 修复：自定义初始节点默认易组网维护节点时，没显示在配置可选列表中

<br>

----

- Added: [Config] Support QR code sharing for network config, support scanning QR code to add config
  - QR scanning requires HTTPS access (browser security restriction)
- Improved: [Config] Only submit minimal valid configuration
- Improved: [Peers] Display current device name on Android
- Improved: Android notification adapts to Chinese/English display, added VPN uptime display
- Fixed: Rare issue where Android app couldn't be opened directly after being killed in background
----
- Added: [Config] Support adding configuration from clipboard
- Added: [Settings] Add GitHub feedback entry
- Added: [App] Android now supports x86_64 and x86 architectures
- Improved: [Config] QR scan add now supports saving without entering a config name, saves immediately after recognition
- Fixed: [Config] UI settings were not overriding existing config items when saving configuration
- Fixed: On FNOS, Linux (non-autostart mode), and macOS (non-autostart mode) and Docker, the networking process was not fully terminated after stopping the network (https://github.com/710850609/EasyTier-EUI/issues/5)
----
- Added: Android version supports selecting EasyTier kernel version
---- 
- Added: Splash screen animation on Android for improved visual experience
- Added: [Settings] - Support for custom optional initial nodes
- Fixed: FnOS version 2.0 caused system reboot error in certain cases ([issues #6](https://github.com/710850609/EasyTier-EUI/issues/6))
----
- Optimized: Merged requests in Settings to reduce network requests, fetch only necessary data on demand, and reduce data consumption
- Optimized: Fixed the issue where the page would reset after the first camera permission request on Android, causing an unfriendly interruption
- Optimized: Refined the overall UI visuals for a rounder and lighter appearance
- Optimized: Added EasyTier error prompt when the startup port is occupied on the FnOS version
- Fixed: Custom initial nodes defaulting to the EasyTier maintenance node were not showing in the configurable options list


## 2.1
- 新增：【配置】-自定义路由
- 修复：易组网安卓版本下载、更新问题、去除不支持的开机自启配置
- 修复：易组网windows，MacOS版本桌面图标统一为新图标

<br>

----

- Added: [Config] - Custom Routes
- Fixed: EasyTier-EUI Android download/update issues, removed unsupported auto-start configuration
- Fixed: EasyTier-EUI Windows and macOS desktop icons unified to new icon

##  2.0
- 新增: 易组网使用独立Logo
- 新增: 支持安卓易组网版本
  - 安卓不支持多配置同时运行（受限于 Android 系统限制）
  - 安卓不支持热更新 Easytier 内核（受限于 Android 系统限制）
  - 安卓不支持设置 EasyTier 日志级别（受限于 EasyTier FFI 接口兼容支持）
  - 安卓不支持开机自启
- 新增：【设置】支持设置易组网日志级别
- 新增：【设置】支持清理易组网日志
- 优化: 界面UI优化, 弹窗更清晰, 适配小屏幕组件展示 
- 优化: 后端调用 Easytier 内核实现优化
- 修复: 【配置】保存某些配置项空字符串问题

<br>

----

- New: EasyTier-EUI now uses its own independent logo
- New: Android version support
  - Android does not support running multiple configs simultaneously (limited by Android system restrictions)
  - Android does not support hot-updating the EasyTier core (limited by Android system restrictions)
  - Android does not support setting EasyTier log level (limited by EasyTier FFI interface compatibility)
  - Android does not support auto-start on boot
- New: [Settings] Support setting EasyTier-EUI log level
- New: [Settings] Support clearing EasyTier-EUI logs
- Improved: UI enhancements, clearer dialogs, optimized component display for small screens
- Improved: Backend EasyTier core integration optimized
- Fixed: [Config] Empty string issue when saving certain config items

##  1.6
- 新增：【配置】-代理与转发，支持网段映射
- 修复：【配置】-代理与转发，网段映射为空时，保存启动失败问题
- 新增：支持 musl Linux，支持 x86_64, aarch64, riscv64 架构
- 新增：支持 docker 部署
- 新增：【应用】-【Docker】页面增加docker版本使用说明
- 修复：自定义易组网IP为0.0.0.0时，win、macos版本启动界面加载失败
- 变更：新增配置默认：延迟优先模式、启用通信的加密
- 修复：默认生成relay_network_whitelist = ""，导致不支持转发 ([issue #3](https://github.com/710850609/EasyTier-EUI/issues/3))

<br>

----

- New: [Configuration] - Proxy & Forwarding, now supports subnet mapping
- Fix: [Config] - Proxy & Forward, save startup failure when subnet mapping is empty
- New: Support for musl Linux, supporting x86_64, aarch64, riscv64 architectures
- New: Support for Docker deployment
- New: [Apps] - [Docker] page added with Docker version usage guide
- Fix: Windows and macOS versions failed to load the startup interface when the custom EasyTier-EUI IP was set to 0.0.0.0
- Changed: New default config options: latency-first mode, enable communication encryption
- Fix: Default relay_network_whitelist = "" caused forwarding to fail ([issue #3](https://github.com/710850609/EasyTier-EUI/issues/3))


##  1.5
- 优化：整体视觉优化，更通透，更立体
- 新增：支持国际化，支持多语言
----
- 新增：【设置】页面增加【毛玻璃效果】选项，用户可按需关闭毛玻璃效果，避免老硬件性能不足显示卡顿
- 修复：Linux版本启动提示无可执行权限问题
- 优化：小屏幕适配，默认只显示核心数据，避免信息过载
- 优化：统一多语言命令，飞牛用户版改回：易组网 (用户版)
- 新增：【应用】-【MacOS】页面增加 [socoldkiller/easytier-macos](https://github.com/socoldkiller/easytier-macos) 下载链接
----
- 优化：【应用】官方应用下载优选GitHub加速地址，避免下载失败
- 新增：【设置】页面，【其它】模块增加【辅助GitHub下载】功能，支持前端设备无法下载其它GitHub资源问题
- 修复：配置开机自启时，【设置】页面修改内核日志级别后，未能自动重启，导致设备下线问题
- 优化：【配置】页面控件提示文案展示，监听器增加IPv6地址选项
---
- 新增：支持生成自定义服务IP端口配置，在【设置】页面生成配置后，手动修改重启生效

<br>

----
- Optimized: Overall visual refinement — more transparent, more dimensional
- New: Internationalization support, multi-language support
----
- New: Added Glassmorphism toggle in [Settings], allowing users to disable the frosted glass effect to prevent performance stutter on older hardware
- Fixed: Linux version startup prompt about missing executable permissions
- Optimized: Small screen adaptation — core data displayed by default to avoid information overload
- Optimized: Unified multilingual naming; FeiNiu User Edition reverted to: EasyTier (User Edition)
- New: Added socoldkiller/easytier-macos download link in [Apps] - [macOS]
---- 
- Optimized: Official app downloads in [Apps] now prefer GitHub-accelerated mirrors to avoid download failures
- New: Added GitHub Download Assistant in [Settings] - [Others] module, helping front-end devices that cannot access GitHub resources directly
- Fixed: After changing kernel log level in [Settings], auto-restart failed during boot-startup configuration, causing device to go offline
- Optimized: Improved tooltip copy in [Configuration] page; listener options now include IPv6 address support
----
- New: Support for generating custom service IP/port configurations. Generate in [Settings], then manually edit and restart to apply


## 1.4
- 优化：GitHub资源下载，优化识别处理加速地址返回HTTP状态码 567，导致下载失败情况
- 优化：UI视觉效果，更通透
- 优化：【配置】页面移动端适配
----
- 优化：【配置】页面新增模式关闭逻辑，避免误操作引起报错
- 优化：【节点】页面移动端自适应，默认卡片列表显示，可手动切换到表格显示
- 优化：前端页面显示存储KEY，从etLite改为eui，废弃旧命名，避免歧义。界面会重置默认渲染样式，重新设置即可
- 优化：【节点】页面弹出选择项中，【列选择】改名【数据项选择】避免误解
----
- 优化：飞牛系用户版，改名：易组网(残血版)，避免用户误解
- 优化：【应用】中各官方应用，最新版 改为 预发版
- 优化：【应用-FnOS】 aarch64 按钮，改名 arm64 ，方便更多人理解
----
- 优化：【配置】中编辑文件页面更通透，优化渲染字体，尽量更符合编码视觉习惯，易区分易混淆字符，如：0Ol1
- 优化：【节点】页面延迟时间显示，增加颜色提示，方便用户判断网络延迟是否正常

##  1.3
- 优化：【应用-Linux】使用简介文案，减少歧义误解
- 优化：【应用-IOS】使用简介文案，减少歧义误解
- 优化：【配置】高级设置，【子网代理】增加 CIDR 前缀24长度类型选项
- 修复：【应用-Linux】armv7识别架构错误，下载失败问题，支持版本过低问题
- 新增：【配置】增加支持UI配置【延迟P2P】、【需要P2P】、【socks5端口】、【出口节点】、【实际接收限速】、【端口转发】。独立【代理与转发】新模块
----
- 优化：【设置】安装升级易组网过程，不停止EasyTier服务，避免组网中断
---- 
- 优化：易组网Linux x86_64版本，支持glibc2.28及其以上版本
- 优化：【配置】分享网络，仅导出必要的组网配置
- 优化：提高应用图标清晰度
- 修复：【配置】删除多余的【使用用户态协议栈】选项
- 新增：【配置】增加【禁用UPnP】选项

## 1.2
- 修复：【应用】未能正常下载问题
- 修复：Windows版本易组网自更新，没有启动成功
- 优化：【设置】界面自更新易组网，可查看更新进度
- 新增：飞牛用户版版本，以非root权限运行。默认开启no_tun
- 新增：【设置】界面中 关于 显示是否为用户版

## 1.1
- 优化：【设置】界面一些文案描述优化，避免误解
- 优化：【应用-Linux】易组网界面、使用简介说明优化
- 优化：运行提权逻辑，仅后端服务提权运行
- 优化：Windows版本易组网，不使用UPX压缩，避免杀软误报
- 修复：Linux、Mac版本易组网，在有桌面环境未能自动打开浏览器
- 修复：Linux、Mac版本易组网安装内核时，无法替换，导致安装失败
- 修复：安装内核时，Windows、Linux、Mac系统服务自启，运行中的ET，没停止成功，导致windows版本安装失败，Linux、Mac版本安装后原运行中的ET服务启动失败
----
- 优化：自升级脚本，避免相互阻塞，添加日志记录，方便查看升级过程
- 优化：Linux版本易组网 ctrl+c 关闭逻辑，避免未停止HTTP服务
- 优化：【设置】界面打开自动检查最新版本
- 优化：【设置】界面易组网新版提示
- 优化：【应用】Windows、Linux、MacOS、FnOS版本易组网下载，显示下载进度
- 优化：【应用】EasyTier 管理器下载，显示下载进度
- 修复：【配置】界面普通新增，没有子网代理下拉选项


## 1.0
- 修复：上一个版本易组网下载内置配置失败问题
- 修复：上一个版本【配置】界面节点检测没按可用优先排序问题
- 修复：非飞牛版本切换开机自启，某些情况下重复启动问题
- 优化：GitHub资源下载速度
- 优化：【配置】界面初始节点刷新整合节点下载和节点检测功能
- 优化：【配置-高级-子网代理】界面支持可选当前设备IPv4地址，方便快速设置
- 优化：支持安装路径包含空格
- 优化：【设置-关于】界面优化布局
- 新增：【设置】界面显示EasyTier-EUI安装目录
- 新增：【设置】界面支持自更新
- 新增：【设置-内核】界面支持设置内核日志级别
- 新增：Linux版本【设置】界面 支持关闭 易组网
- 新增：【设置】界面支持查看更新内容
- 变更：【设置】界面不用选择GitHub加速地址，且默认不显示
----
- 优化：【节点】界面默认显示 穿透方式、Nat类型
- 优化：【应用】中各个版本易组网的提示文案
- 优化：【配置】界面高级设置提示文案显示
- 优化：网页标题显示易组网版本号
- 优化：飞牛版本适应系统时间校准导致误识别未运行问题
- 优化：【应用】Linux、安卓、MacOS 的EasyTier GUI下载速度，自动加上加速下载地址
- 新增：【设置】界面支持删除缓存
- 新增：【应用-Linux】界面支持下载EasyTier GUI rpm包
----
- 优化：GitHub资源缓存使用，避免高度访问出现限制
- 优化：【配置】界面提示文案遮挡问题
- 优化：整体视觉样式
- 新增：【设置】界面中，易组网更新日志显示当次版本下载量
----
- 优化：【设置】新增向导初始节点检查逻辑，更合适不同模式新增
- 优化：GitHub加速地址获取
- 修复：Windows, MacOS, Linux 版本易组网重复运行启动问题
- 修复：Linux版本易组网启动、停止脚本运行异常问题
- 修复：飞牛版本易组网自更新支持新依赖更新
----
- 优化：Toast支持换行，优化视觉
- 优化：易组网版本信息增加显示刷新时间
- 优化：【应用-Windows】增加易组网和EasyTier管理器冲突点说明
- 优化：下拉框圆角，优化视觉效果
- 新增：【配置】界面初始节点说明，增加社区节点提供者
----
- 优化：【配置】界面社区节点介绍，适配小屏移动端安全底部，确保能退出弹窗，优化视觉效果
- 优化：【设置】界面易组网版本详情展示，去除表头，使用简易文本代替
----
- 优化：ET、易组网版本获取时间限制逻辑，最小时限1分钟一次
- 修复：Linux版本易组网启动脚本多次启动无法提示重复运行
- 新增：【应用-Linux】界面增加使用简介

## 0.9
- 优化：飞牛系统增加日志记录，方便调试和定位应用运行状态问题
- 优化：优化快速配置和普通配置模式过程
- 优化：Linux版本默认不绑定 127.0.0.1 IP，并尝试本地浏览器打开页面，方便快速访问
- 优化：Windows版本弹UAC授权提示，确保EasyTier内核有管理员权限运行
- 优化：【应用】中各个版本显示中文版本号文案
- 优化：【设置】GitHub加速地址增加测速显示
- 优化：非飞牛版本易组网程序压缩包，独立文件夹，方便不同解压软件解压后文件零散
- 新增：【应用-Linux】界面支持下载易组网Linux版本
- 新增：【设置-关于】界面显示GitHub下载量
- 新增：飞牛版本增加安装向导同意root权限运行提示
- 变更：程序包改名 EasyTier-EUI]()

## 0.8
- 修复：【应用】中各个版本易组网下载失败问题
- 修复：飞牛系统保存配置后开机自启被重置问题
- 修复：GitHub加速下载失败问题
- 修复：window版本某些功能下弹命令窗口问题
- 优化：为兼容Linux不同架构版本运行，统一不使用webview，只提供http服务
- 优化：程序启动时自动申请管理员权限，以确保EasyTier内核有管理员权限运行
- 优化：【设置】界面默认不显示开发者选项
- 新增：支持本地初始节点检测：可用性、延迟、可中转
- 新增：支持 Linux armv7 架构

## 0.7
- 优化：PC端独立窗口模式运行
- 优化：配置页面视觉优化
- 优化：快速设置模式增加自动检测节点是否可用
- 优化：适配EasyTier v2.6.4版本开始，安卓apk下载地址变化
- 优化：【应用】易组网下载支持指定内置配置
- 优化：【应用】EasyTier管理器下载支持指定内置配置
- 优化：pc端改用独立窗口模式运行
- 新增：【应用-FnOS】界面支持下载易组网FnOS版本
- 新增：支持多配置
- 新增：支持开机自启
- 新增：支持配置改名称
- 新增：配置运行的开启、停止
- 新增：分享配置到剪切板

## 0.6
- 修复：网络不好的情况下，获取公共节点报错
- 新增：【设置-关于】界面显示构建版本号
- 新增：【应用-Linux】界面支持下载易组网Linux版本
- 新增：【应用-MacOS】界面支持下载易组网MacOS版本

## 0.5
- 优化：服务重启识别，确保飞牛在线检查正确
- 优化：配置-初始化节点使用txt协议，解决国内网络环境节点识别问题（新特性，在未来某个时间点将下线旧协议，会影响到使用动态节点的组网，请尽量升级新版本）
- 优化：默认配置监听增加 facktcp 协议
- 优化：当内核缺失时，提示用户安装内核
- 优化：默认配置不开启KCP, QUIC协议
- 优化：缩短ET服务关闭等待时间为5秒，提高界面响应速度
- 优化：支持windows版本、Linux-x86_64版本（待验证）、Linux-aarch64版本（待验证）、Linux-riscv64版本（待验证）、Mac-x86_64版本（待验证）、Mac-aarch64版本（待验证）
- 新增：设置-网络新增 加速地址 ghproxy.net, gh.felicity.ac.cn
- 新增：配置-检测节点在当前easytier运行网络是否可用
- 新增：支持下载windows易组网版本

## 0.4
- 修复：更新时，数据被重置问题
- 修复：兼容获取配置初始化节点配置不存在
- 优化：安装默认配置中，给定随机网络名称、网络密码
- 优化：补充魔法DNS说明
- 新增：配置支持设置压缩算法

## 0.3
- 修复：MTU保存值类型错误导致启动失败
- 修复：配置项 enable_ipv6 显示文案和保存值歧义
- 修复：配置项 enable_encryption 显示文案和保存值歧义
- 优化：配置页面视觉优化
- 优化：设置-关于显示
- 优化：节点NAT类型转译细化类型
- 优化：配置-初始节点显示文案，显示节点使用的GitHub加速地址
- 优化：UI重启服务，飞牛误识别服务异常退出问题
- 新增：设置-内核支持检查、安装版本
- 新增：设置-网络支持设置github加速地址
- 新增：配置支持线程数、加密算法、转发白名单配置选项
- 新增：支持初始节点数据刷新
- 新增：支持引导下载windows gui版本

## 0.2
- 修复：编辑配置文件删减选项后，未保存生效的问题
- 修复：节点列表中，协议过长显示不全的问题
- 新增：可视化配置TUN接口名称
- 新增：可视化配置MTU

## 0.1
- 初版