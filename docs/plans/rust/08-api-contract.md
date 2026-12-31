# 08 — API 与功能迁移映射、前后端契约、i18n

## 1. base_uri 契约（前置）

- 前端构建固化 `BASE = '/cgi/ThirdParty/EasyTier-EUI/index.cgi'`（`BASE_URI` 可覆盖），`API_BASE = BASE + '/api'`。
- 后端只认 `/api/{module}/{function}` 三段为 API，余下回退静态资源。
- 路由显式注册，但保留 `<module>/<function>` 兼容派发；参数 = JSON body + query 合并（query 覆盖）。
- 响应统一 `{ code, data }`；错误 `code != 0`；`Retry-After`、`X-Auth-Required: 1`、`Set-Cookie` 等头保持。

## 2. 完整 API/功能映射（按现有 `actions/` + 前端 `api.js`）

| 现有模块 | 端点/函数 | 新服务 | 优先级 |
|---|---|---|---|
| `actions/auth.py` | `login / set_password / reset_password / status` | `AuthService`：密码、token、登录限流、滑动续期 | P0 |
| | `set_local_access_auth / set_token_ttl / get_download_token` | `AuthService`：本地认证开关、token TTL、一次性下载 token | P0 |
| `actions/configs.py` | `list_config_files / list_config_status / get / get_toml / save / save_toml / delete / rename / copy` | `ConfigService`：CRUD、TOML 编辑 | P0 |
| | `list_lan_ips / parse_toml / download_share_config / get_share_config_str` | `ConfigService`：LAN IP、TOML 解析、分享 | P0/P1 |
| `actions/monitor.py` | `list / get_logs` | `MonitorService`：节点/日志查询 | P0 |
| `actions/peers.py` | `check_peers / public_peers / set_peer_source / get_peer_source / set_eui_peer_source / get_eui_peer_source` | `PeerService`：peer 源、检查、缓存 | P1 |
| `actions/services.py` | `status / start / stop / restart / start_all / stop_all` | `InstanceService`：启停/重启/回滚 | P0 |
| | `auto_start / system_service / rename_profile` | `InstanceService`：自启、系统服务、重命名 | P0 |
| `actions/settings.py` | `sys_info / get_log_level / set_log_level / get_logs / download_log / delete_log` | `SettingsService`：系统信息、日志 | P0 |
| | `github_mirrors / release_eui_config / delete_cache` | `SettingsService`：镜像、配置导出、清缓存 | P1 |
| | `set_webview_debug / set_ignore_ssl_errors / set_https_enabled / set_system_tray_enabled` | `SettingsService`：GUI/HTTPS/托盘开关 | P0/P1 |
| | `set_update_notify_kernel / set_update_notify_app_level` | `SettingsService`：更新提醒 | P1 |
| | `shutdown / restart_web` | `SettingsService`：退出/重启 Web | P0 |
| `actions/et_core.py` | `version_list / version_changelog / get_release_info / install / get_install_progress / get_log_level / set_log_level` | `VersionService`：版本/下载/校验/安装 | P1 |
| `actions/et_eui.py` | `get_release_info / get_repo_stars / update / get_update_progress` | `UpdateService`：自升级 + 回滚 | P1 |
| | `download_easytier_eui / get_download_progress / download_result` | `UpdateService`：EUI 打包下载 | P1 |
| `actions/et_app.py` | `get_app_info / get_download_url` | `AppDownloadService`：EasyTier App 客户端下载 | P1 |
| `actions/stun.py` | `nat_check / natmap_version / natmap_install` | `StunService`：NAT 检测、natmap 安装 | P1 |
| | `list_stun / save_stun / delete_stun / start_stun / stop_stun / test_push_txt / start_enable / stop_all` | `StunService`：STUN/natmap 配置与运行 | P1 |
| `actions/windows.py` | `download_mgr_pro / get_download_mgr_pro_progress / download_mgr_pro_result` | `WindowsPackageService`：manager pro 打包/下载 | P1 |

> 原 P2 模块（`UpdateService`/`StunService`/`WindowsPackageService`/`AppDownloadService`）已确认全部纳入首版；P0/P1 只表示首版内实施顺序。

## 3. 前端契约与 JS 桥

| 桥 | 平台 | 用途 | Rust 化后归属 |
|---|---|---|---|
| `window.pywebview.api.window_open(url)` | 桌面 | 下载交付到系统浏览器 | 桌面壳注入等价桥（见 `05-gui-desktop.md`） |
| `window.AndroidBridge.getApiBaseUrl()` | Android | 本地 HTTP base URL | Kotlin 桥保留 |
| `window.AndroidBridge.setThemeMode(mode)` | Android | 主题持久化 | Kotlin 桥保留 |
| `window.AndroidBridge.downloadFile(url, name)` | Android | 系统下载器 | Kotlin 桥保留 |
| `window.AndroidBridge.installApk(path)` | Android | 安装 APK | Kotlin 桥保留 |
| `window.AndroidBridge.readClipboard()` | Android | 剪贴板 | Kotlin 桥保留 |
| `window.AndroidBridge.vibrate/hapticClick/hapticTick` | Android | 触感 | Kotlin 桥保留 |

- `frontend/src/utils/download.js` 的 `deliverDownloadUrl` 分支顺序（pywebview 兼容桥 → AndroidBridge → `<a download>`）必须保留；Rust 桌面壳（Tauri）需注入 `window_open` 同名桥。
- 前端各视图依赖的响应字段（`settings.sys_info` 的 `https_enabled/system_tray_enabled/access_password_enabled/local_access_auth/access_token_ttl/is_local/update_notify_*` 等）以契约测试锁定。

## 4. i18n

- 现状两套语言文件重复维护：后端 `backend/locales/{zh_CN,en_US,zh_TW,de_DE,fr_FR}.py`（`get_message`/`message_key`），前端 `frontend/src/locales/{zh-CN,en-US,zh-TW,de-DE,fr-FR}.js`。
- 前端通过 `Accept-Language` 请求，后端 `parse_accept_language` 选语言并返回本地化错误文案；前端 `api.js` 用 `LANG_TO_ACCEPT_LANGUAGE` 映射。
- Rust 方案（已定，见 `10-implementation-contract.md` §0）：**自建类型化消息表**（`enum MessageKey` + 每语言静态表），保持 `message_key` 语义与 5 语言；前后端文案仍各自维护，但错误码/文案 key 收敛为契约（避免两端漂移）。
- 前端语言映射：`zh/zh-CN、zhtw/zh-TW、en/en-US、de/de-DE、fr/fr-FR`。

## 5. 验收

- 全量端点在 server / cgi / unix-socket 三种 transport 下响应一致，字段对齐前端消费。
- JS 桥各方法、下载交付三分支、i18n 5 语言、错误码文案回归。
