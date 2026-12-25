# 15 — Android 前端按钮/接口联调验证清单（FFI + Core 模式）

> 目标：确认 Android 前端每个页面、每个按钮/操作触发到的后端接口，在 **FFI 模式**（Android 实际使用，`FfiAdapter`）与 **Core 模式**（进程适配器，`ProcessAdapter`）下均返回预期结果，不出现 toast 报错/500/404。
>
> 本地联调方式：以 `eui` 本地控制面（同一 `ActionRouter` + `Dispatcher` + 前端 `dist`）分别挂 `FfiAdapter`（mock FFI dylib，Android FFI 契约一致）与 `ProcessAdapter`（fake `easytier-core`/`easytier-cli` 桩），按前端真实请求路径与 payload 逐项触发；Android 专属 JNI/`AndroidBridge` 由前端 stub + JNI 单元测试覆盖。
>
> 结果列：`通过` = 返回 HTTP 200 且 `code=0` 或预期业务错误；`失败` = 非预期错误；`不适用/跳过` = 该端未开放或依赖真机。

## 1. 启动、导航与全局

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| G1 | 全局 | settings | 首屏 `Layout` 调用 `settings.sys_info?keys=platform,repo_stars,release_info,build_version,et_version,update_notify_kernel,update_notify_app_level` | 200/`code=0`，含 `platform=android`、版本字段；仓库字段离线时为空对象/0 不报错 | 通过 | 通过 | |
| G2 | 全局 | settings | 设置页/配置页调用完整 `settings.sys_info` | 200/`code=0`，含 `https_available/https_enabled/access_password_enabled/local_access_auth/access_token_ttl/is_local` 等 | 通过 | 通过 | |
| G3 | 全局 | 静态资源 | 加载 `/index.cgi/`、JS/CSS/图片静态资源 | 200，入口 HTML 可渲染，资源 200 | 通过 | 通过 | |
| G4 | 全局 | 路由 | 底部/侧边导航切换 Nodes/Config/Settings/Software 子项 | 页面正常挂载，不出现 404 资源/接口 | 通过 | 通过 | 前端本地动作 |
| G5 | 全局 | 鉴权 | 未启用密码时任意接口免鉴权；启用后带 `eui_token` Cookie 访问 | 免鉴权 200；启用后无 token 401 + `X-Auth-Required: 1`，登录后携带 Cookie 正常 | 通过 | 通过 | |

## 2. 鉴权（AuthLogin / ResetPasswordDialog / Settings 安全）

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| A1 | 登录弹窗 | auth | 输入密码点击登录 `auth.login` | 未启用密码返回业务提示；启用密码正确后 200/`code=0` + `Set-Cookie`，错误 401 | 通过 | 通过 | |
| A2 | 设置-安全 | auth | 设置/修改/清除访问密码 `auth.set_password` | 200/`code=0`，返回 `{enabled,message}`，设置后下发/清除 Cookie | 通过 | 通过 | |
| A3 | 设置-安全 | auth | 开关本地访问认证 `auth.set_local_access_auth` | 未启用密码时业务提示；启用密码后 200/`code=0` | 通过 | 通过 | |
| A4 | 设置-安全 | auth | 修改令牌有效期 `auth.set_token_ttl` | 200/`code=0`，返回夹取后的 `token_ttl` | 通过 | 通过 | |
| A5 | 忘记密码 | auth | `auth.reset_password` | 200/`code=0`，生成新随机密码并写入文件 | 通过 | 通过 | |
| A6 | 下载交付 | auth | 下载前取一次性令牌 `auth.get_download_token` | 未启用密码返回空 token；启用后返回 token，下载 URL 可一次性访问 | 通过 | 通过 | |

## 3. 配置页（Config / QuickSetupWizard / NetworkCheckDialog）

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| C1 | 配置页 | configs | 页面加载配置列表 `configs.list_config_files` | 200/`code=0`，返回配置文件名数组 | 通过 | 通过 | |
| C2 | 配置页 | configs | 选择配置加载详情 `configs.get` | 200/`code=0`，返回 TOML JSON 对象；不存在返回 `{}` | 通过 | 通过 | |
| C3 | 配置页 | configs | 加载局域网 IP 建议 `configs.list_lan_ips` | 200/`code=0`，返回 CIDR 字符串数组 | 通过 | 通过 | |
| C4 | 配置页 | configs | 快速组网解析 TOML `configs.parse_toml` | 合法 TOML 返回解析对象；空/缺 `network_name`/语法错返回业务提示 | 通过 | 通过 | |
| C5 | 配置页/向导 | configs | 新建/保存配置 `configs.save`（含 `_profile/_new_config`） | 200/`code=0`，返回 `{profile}`，配置落盘可再读取 | 通过 | 通过 | |
| C6 | 配置页 | configs | 保存后 Android 单配置自动开启自启 `services.auto_start(enabled=true)` | 200/`code=0`，`et_run.json` 记录 autostart | 通过 | 通过 | |
| C7 | 配置页 | services | 查询运行状态 `services.status` / 启动 `services.start` / 停止 `services.stop` | 均 200/`code=0`；状态与 start/stop 一致 | 通过 | 通过 | |
| C8 | 配置页 | services | 重启并回滚 `services.restart` | 200/`code=0`，返回 `{success,rollback,error}`；配置缺失时失败结果可读 | 通过 | 通过 | |
| C9 | 配置页 | configs | TOML 编辑器读取 `configs.get_toml` 并保存 `configs.save_toml` | 200/`code=0`，保存后重新读取一致 | 通过 | 通过 | |
| C10 | 配置页 | configs | 复制分享配置 `configs.get_share_config_str` | 200/`code=0`，返回含 `dhcp=true` 的分享 TOML | 通过 | 通过 | |
| C11 | 配置页 | configs | 下载分享配置 `configs.download_share_config`（+一次性 token） | 200，文件下载响应（`Content-Disposition`），启用密码时带 token 可下载 | 通过 | 通过 | |
| C12 | 配置页 | configs | 删除配置 `configs.delete` | 200/`code=0`，配置、运行实例/自启记录清理 | 通过 | 通过 | |
| C13 | 配置页 | configs | 重命名配置 `configs.rename` | 200/`code=0`，返回 `{name,profile}`，旧文件移除 | 通过 | 通过 | |
| C14 | 配置页 | peers | 加载/刷新初始节点 `peers.public_peers` | 200/`code=0`，返回节点数组；离线时业务错误或缓存结果 | 通过 | 通过 | |
| C15 | 配置页 | peers | 初始节点测速 `peers.check_peers` | 200/`code=0`，返回带 `status/relay/latency` 的节点数组 | 通过 | 通过 | |
| C16 | 配置页/节点页 | monitor | 拉取节点列表 `monitor.list`（`relay_path/proxy_info` 组合） | 200/`code=0`，返回 PeerView 数组；未启动/无实例返回空数组 | 通过 | 通过 | |
| C17 | 网络诊断弹窗 | configs/services/monitor/peers/settings | 打开诊断：`configs.get` + `services.status` + `monitor.list` + `peers.public_peers/check_peers` + `settings.sys_info` | 组合请求均不报错或按预期返回业务结果，诊断弹窗可展示 | 通过 | 通过 | |
| C18 | 快速组网向导 | configs/services/peers/monitor | 完成向导：`parse_toml`/`configs.save`/`services.auto_start`/`services.restart`/`configs.list_config_files`/`configs.get`/`peers.public_peers` | 保存成功，返回 `serviceOk/serviceError`，列表刷新 | 通过 | 通过 | |

## 4. 节点页（Nodes）

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| N1 | 节点页 | configs | 页面加载配置状态列表 `configs.list_config_status` | 200/`code=0`，条目含 `{name,profile,autostart,running}` | 通过 | 通过 | |
| N2 | 节点页 | monitor | 轮询节点 `monitor.list`（含 `profile/relay_path/proxy_info`） | 200/`code=0`，运行中返回节点数组，未运行返回空数组 | 通过 | 通过 | |
| N3 | 节点页 | services | 点击启动 `services.start` | 200/`code=0`，运行状态变 true，节点刷新 | 通过 | 通过 | |
| N4 | 节点页 | services | 点击停止 `services.stop` | 200/`code=0`，运行状态变 false | 通过 | 通过 | |
| N5 | 节点页 | services | 点击重启 `services.restart` | 200/`code=0`，`success/data` 与 toast 匹配 | 通过 | 通过 | |

## 5. 设置页（Settings）

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| S1 | 设置-外观 | settings | 切换 WebView 调试 `settings.set_webview_debug` | 200/`code=0`，持久化 `webview_debug` | 通过 | 通过 | Android 可见 |
| S2 | 设置-外观 | settings | 切换忽略 SSL 错误 `settings.set_ignore_ssl_errors` | 200/`code=0`，持久化 `ignore_ssl_errors` | 通过 | 通过 | Android 可见 |
| S3 | 设置-外观 | settings | 切换系统托盘 `settings.set_system_tray_enabled` | 200/`code=0`，持久化 `system_tray_enabled` | 通过 | 通过 | PC 可见 |
| S4 | 设置-内核 | et_core | 获取内核版本列表 `et_core.version_list`（refresh=false/true） | 200/`code=0`，返回 `{versions,...}`；离线返回缓存/空列表 | 通过 | 通过 | |
| S5 | 设置-内核 | et_core | 查看更新说明 `et_core.version_changelog` | 200/`code=0`，返回 changelog 字符串/对象 | 通过 | 通过 | |
| S6 | 设置-内核 | et_core | 安装内核 `et_core.install` + 轮询 `et_core.get_install_progress` | 200/`code=0` 返回 `install_id`，进度可查；失败进入 failed 状态并释放任务 | 通过（错误路径+tar.gz 解析单测） | 通过（错误路径+tar.gz 解析单测） | 实际下载依赖外网，离线测任务创建/错误 |
| S7 | 设置-内核 | et_core | 切换内核日志级别 `et_core.set_log_level` / 读取 `et_core.get_log_level` | 200/`code=0`，持久化日志级别；FFI 模式空操作不报错 | 通过 | 通过 | Android 前端隐藏 |
| S8 | 设置-内核 | settings | 切换内核更新提醒 `settings.set_update_notify_kernel` | 200/`code=0`，持久化 | 通过 | 通过 | |
| S9 | 设置-版本 | et_eui | 检查应用更新 `et_eui.get_release_info`（refresh=true/false, no_assets） | 200/`code=0`，返回 `latest_release/latest_prerelease`；离线保留缓存/空对象 | 通过 | 通过 | |
| S10 | 设置-版本 | et_eui | 升级应用 `et_eui.update` + 轮询 `et_eui.get_update_progress` | 200/`code=0` 返回 `update_id`；Android 完成后 `progress.file_path` 指向 APK 供 `installApk` | 通过 | 通过 | 实际下载依赖外网，离线测任务创建/错误 |
| S11 | 设置-版本 | settings | 切换应用更新提醒级别 `settings.set_update_notify_app_level` | 200/`code=0`，持久化 level | 通过 | 通过 | |
| S12 | 设置-安全 | settings | 释放 eui 配置 `settings.release_eui_config` | 非飞牛 200/`code=0`，生成 `eui.toml`（已存在返回提示） | 通过 | 通过 | Android 前端隐藏 |
| S13 | 设置-安全 | settings | 开关 HTTPS `settings.set_https_enabled` | 200/`code=0`，生成/复用证书并持久化 `https_enabled` | 通过 | 通过 | Android 可见判断 https_available |
| S14 | 设置-安全 | settings | 重启 Web 服务 `settings.restart_web` | 200/`code=0` + 提示信息 | 通过 | 通过 | |
| S15 | 设置-维护 | peers | 读取/切换测试节点源 `peers.get_eui_peer_source` / `peers.set_eui_peer_source` | 200/`code=0`，返回/保存 `source=test|stable` | 通过 | 通过 | |
| S16 | 设置-维护 | peers | 保存初始节点源 `peers.set_peer_source` | 200/`code=0`，持久化 `peer_source` 数组 | 通过 | 通过 | |
| S17 | 设置-维护 | settings | 设置应用日志级别 `settings.set_log_level` | 200/`code=0`，持久化 `log_level` | 通过 | 通过 | |
| S18 | 设置-维护 | settings | 清空日志 `settings.delete_log` | 200/`code=0`，返回提示字符串 | 通过 | 通过 | |
| S19 | 设置-维护 | settings | 下载日志 `settings.download_log`（+ token） | 200，`application/zip` 下载响应；日志目录不存在时业务提示 | 通过 | 通过 | |
| S20 | 设置-维护 | settings | 清理缓存 `settings.delete_cache` | 200/`code=0`，返回提示字符串 | 通过 | 通过 | |
| S21 | 设置-开发 | settings | GitHub 加速检测 `settings.github_mirrors`（refresh） | 200/`code=0`，返回镜像列表（含 fallback） | 通过 | 通过 | |
| S22 | 设置-关于 | settings | 刷新仓库统计/发布信息 `settings.sys_info` 组合字段 | 200/`code=0`，不阻塞页面 | 通过 | 通过 | |
| S23 | 设置-关于 | settings | 关闭应用 `settings.shutdown` | 200/`code=0` + 提示信息（Android 前端不显示） | 通过 | 通过 | |
| S24 | 设置-版本 | et_eui | 检查应用更新下载/交付 `et_eui.download_result` 与 `auth.get_download_token` | 已完成任务返回文件下载；未完成/不存在返回业务错误 | 通过 | 通过 | |

## 6. STUN 页面（Android 菜单隐藏，覆盖核心模式与 FFI 路由）

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| T1 | STUN | stun | 列表加载 `stun.list_stun` / 版本 `stun.natmap_version` | 200/`code=0`，空配置返回空数组/未安装版本 | 通过 | 通过 | |
| T2 | STUN | stun | 保存/删除配置 `stun.save_stun` / `stun.delete_stun` | 200/`code=0`；缺字段/重复端口返回业务提示 | 通过 | 通过 | |
| T3 | STUN | stun | 启动/停止 `stun.start_stun` / `stun.stop_stun` | 200/`code=0` 或缺少 natmap 二进制时业务提示；停止更新配置 | 通过 | 通过 | |
| T4 | STUN | stun | NAT 检测 `stun.nat_check` / 安装 natmap `stun.natmap_install` | 200/`code=0`，返回结构化结果；安装失败返回业务提示 | 通过（nat_check；natmap_install 未实跑） | 通过（nat_check；natmap_install 未实跑） | 依赖外网时仅校验错误路径 |

## 7. 软件下载页（Software 子页面）

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| D1 | 软件-Android | et_app | 页面加载 `et_app.get_app_info` | 200/`code=0`，返回 `{release,prerelease}`；离线不崩溃 | 通过 | 通过 | |
| D2 | 软件-Android | et_eui | 页面加载 `et_eui.get_release_info?refresh=true` | 200/`code=0`，返回版本信息 | 通过 | 通过 | |
| D3 | 软件-Android | et_app | 点击下载 APK `et_app.get_download_url({type:'apk',arch,prerelease})` | 200/`code=0` 返回 URL；无资产/离线返回业务提示 | 通过 | 通过 | |
| D4 | 软件-Android | et_eui | 点击下载易组网 APK `et_eui.download_easytier_eui` + 进度 + 结果 | 200/`code=0`；进度/结果接口可用；Android 交给 DownloadManager | 通过 | 通过 | 实际下载依赖外网 |
| D5 | 软件-Windows/Linux/MacOS | et_app/et_eui | 页面加载与下载按钮 `get_app_info/get_download_url` + `et_eui` 任务 | 同上，按平台/架构返回或业务提示，任务接口可用 | 通过 | 通过 | |
| D6 | 任务中心 | et_eui | 轮询下载/更新任务 `et_eui.get_download_progress` / `get_update_progress` | 200/`code=0`，任务状态推进到成功/失败，不产生未捕获错误 | 通过 | 通过 | |

## 8. Android JS 桥与 JNI（本地 stub / 单元测试）

| ID | 页面 | 模块 | 操作场景（前端触发） | 期望 | FFI 结果 | Core 结果 | 备注 |
|---|---|---|---|---|---|---|---|
| B1 | 全局 | AndroidBridge | 主题切换调用 `setThemeMode`；下载交付调用 `downloadFile`；APK 安装调用 `installApk`；剪贴板调用 `readClipboard`；点击/边界触感调用 `hapticClick/hapticTick/vibrate` | JS 桥方法被调用且无异常；无桥时回退浏览器路径 | 通过（浏览器 stub 实测） | 通过（浏览器无桥路径） | Kotlin 侧本地 stub 验证 |
| B2 | 启动 | NativeBridge | `init/configurePaths/startHttpServer/startNetwork/stopNetwork/status/getPeers/checkPeers/getLogs/getVersion/setTunFdAll/detachTunFdAll/startAutoNetworks/isAnyNetworkRunning/stopAllNetworks/isHttpsEnabled` + `AndroidHooks` 回调 | JNI 符号齐全；空路径拒绝；init 幂等；startHttpServer 返回固定 15666/同端口重启；AndroidHooks 保留 | 通过（JNI 符号/本地单测；待真机） | 通过（JNI 符号/本地单测；待真机） | Android 真机/模拟器验证 |
| B3 | 前台服务 | EasyTierManager/VpnService | 配置启动后触发 VPN/TUN fd 绑定、通知、磁贴状态 | 启动网络后 VPN 服务被拉起、TUN fd 绑定成功；停止后解绑 | 未验证（需真机 VpnService） | 不适用 | 依赖真机 VpnService 授权 |

## 9. 本地联调结论与遗留

本地联调命令：

```bash
cd rust && cargo build --release -p eui --no-default-features --features serve,cgi,core-host --offline
# mock 联调（快速回归）
node tools/ci/verify-android-frontend.mjs --modes ffi,core --json artifacts/verify-android-frontend.json
# 真实 FFI + 真实 Core 联调（使用仓库 temp/EasyTier-EUI/core 下的真实库/二进制）
node tools/ci/verify-android-frontend.mjs --modes ffi,core \
  --core-dir "D:/git-space/EasyTier-EUI/temp/EasyTier-EUI/core" \
  --json artifacts/verify-android-frontend-real.json
```

执行结果（2026-12-24）：

- **真实 FFI + 真实 Core**（`--core-dir temp/EasyTier-EUI/core`）：
  - FFI：`eui core-host` 加载真实 `easytier_ffi.dll`，使用 Android 布局（`ANDROID_ROOT`/`ANDROID_DATA_DIR`/`ANDROID_EXTERNAL_DIR`），59 项通过；另用 `7easytier_ffi.dll` 复跑 59 项通过。
  - Core：`ProcessAdapter` 使用真实 `easytier-core.exe`/`easytier-cli.exe`，59 项通过（不注册真实 Windows 系统服务，其余接口/前端点击全跑）。
  - 合计 `pass=118 partial=0 fail=0`，记录在 `artifacts/verify-android-frontend-real.json`；真实环境 `monitor.list` 返回 `peers=1`（本地节点），浏览器真实点击无错误。
- **Mock 联调**（快速回归）：FFI/Core 各 59 项通过，记录在 `artifacts/verify-android-frontend.json`。
- Rust 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`cargo test --workspace --all-features --offline` 全部通过（177 tests）。

本次修复的真实缺陷：

1. **任务进度 JSON 被覆盖**（下载/更新/内核安装任务轮询偶发或必现“任务不存在”）：`AsyncTask` 曾把裸 `TaskState` 写到与包装任务（`DownloadTask`/`UpdateTask`/`InstallCoreTask`）相同的 `<id>.json` 路径，后台线程更新时覆盖完整状态；现改为内存状态、由包装类型原子落盘完整结构（新增并发回归测试）。
2. **Core 系统服务自启后节点列表为空**：`services.auto_start` / `rename_profile` 在 `adapter.install()` 写入新 `rpc_portal` 后又被旧 `EtRunInfo` 覆盖，导致 `monitor.list` 查不到 portal 返回 `[]`；现保留 install 生成的 `rpc_portal`（新增回归测试）。
3. **Android FFI 内核安装依赖外部 `tar`**：原实现调用系统 `tar` 解包 `.tar.gz`，Android 无该命令必然报错；现改为纯 Rust gzip+tar 解析（支持 ustar prefix / GNU longname，新增单测）。
4. **FFI `collect_network_infos` 返回值语义错误（真机报 `ffi call failed: unknown ffi error` 的根因）**：真实 FFI 成功时返回写入实例条数（`>=0`），失败才返回负数；Rust 曾把非 0 当错误并调用 `get_error_msg`（无错误消息时回落为 `unknown ffi error`）。现改为 `ret < 0` 才是错误，按返回 `count` 读取/释放条目；mock 也改为返回真实 count，避免再漏测。
5. **Core 模式停止实例后切换日志级别报 500**：`ProcessAdapter.change_log_level` 曾对 `et_run.json` 中所有历史实例（含已停止、旧 `rpc_portal`）调用 CLI；现对齐 Python，仅对运行中的前台实例调用，新增回归测试 `process_e2e::change_log_level_skips_stopped_instances`。

仍未真机验证：B3 Android VpnService/TUN/通知/磁贴/应用内安装；S6/T4 真实联网下载安装；Windows 桌面壳交互；真实 FFI 在本机 Windows 用 `easytier_ffi.dll` 验证，Android 真机仍需用内置 `libeasytier_ffi.so` 回归。

## 10. 第二轮 7 项问题修复后回归（2026-12-24 晚二）

- **JNI 契约扩展**：`NativeBridge` 新增 `isHttpsEnabled()`、`startAutoNetworks()`、`isAnyNetworkRunning()`、`stopAllNetworks()`；`AndroidHooks` object 通过 `@JvmStatic` 暴露 `startVpn/stopVpn/showNotification/getDeviceName/setLogLevel/setWebviewDebug/setIgnoreSslErrors/setHttpsEnabled/isChineseLocale`，R8 规则保留；对标 Python FFI 调用补齐 `getDeviceName`（hostname 为空注入设备名）、`error_msg` 启动失败清理与多实例启动聚合通知。`AndroidHooks` 类引用改为在 `NativeBridge.init` 的 JVM 线程缓存 GlobalRef，避免 Android 后台 JNI 线程 `FindClass` 失败导致通知/VPN 回调静默丢失。
- **Mock/fake 联调**：FFI + Core 各 60 项全部通过（**120/120**，`artifacts/verify-android-frontend.json`）；S21/S21b 校验真实 `delay/throughput/supports_api/status` 字段，C15 校验 mock 延迟 12~15ms（非 1ms）。
- **真实栈联调**：`--core-dir temp/EasyTier-EUI/core --modes ffi,core` **120/120**（`artifacts/verify-android-frontend-real.json`），其中 S21b `refresh=true` 真实延迟/吞吐与 `S13/S14` HTTPS 开关/重启接口通过。
- **真实公网节点探针**：`--modes ffi --core-dir ... --probe-peer tcp://39.98.39.206:55599` **60/60**（`artifacts/verify-android-frontend-real-probe.json`）：`C15 status=1 latency=42`（`check_peers` 真实延迟不再全 1ms）；`C16 peers=2`，远端节点 `rx=513.00 B tx=564.00 B lat=38.53ms`（修复前上传/下载为空）。
- **HTTP/HTTPS 重启与启动重连**：`http_runtime` 同端口切换测试、`build_android_http_server_honors_https_setting`、`ActionRouter` hooks 测试、`start_all` 自启测试全部通过；Android release/debug APK 已重打并确认新 JNI 符号与 `AndroidHooks` 在包内。
- **Rust 门禁**：workspace **199 passed / 0 failed**；`cargo fmt --all -- --check`、`clippy -D warnings` 通过。
- **未真机验证**：Android 真机 VpnService 授权/TUN fd 绑定/系统撤销/通知/磁贴实际点击、Android 内 HTTPS 证书 WebView 放行、启动重连真机冷启动；上述由 JNI/Rust 单测与本地真实栈联调覆盖，待真机回归。
