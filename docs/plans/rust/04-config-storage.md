# 04 — 配置与存储

> 对应现有 `backend/utils/run_configs.py`、`app_settings.py`、`et_run_info.py`、`async_task.py`、`https_cert.py` 与 `actions/configs.py`。首版沿用现有磁盘格式，只读兼容 + 原格式写回。

## 1. 目录布局（首版沿用现有格式）

```text
<app_dir>/
  eui.toml                     # [server] host/port
  access_password.txt          # 兼容；密码哈希以 setting.json 为准
  config/*.toml / *.toml.rollback
  data/
    setting.json               # 应用设置（et_mode 仅 PC 可选 FFI、日志、托盘、HTTPS、密码哈希等）
    et_run.json                # {"<profile>.toml": {profile, rpc_portal, autostart, use_system_service, log_level}}
    server.pid / <profile>.pid
    fn_check.txt               # 飞牛开机身份（boot_id）检查
    tasks/install_core/*.json
    download/
    stun/stun.json  stun1/  natmap/  natmap1/
    https/server.crt|server.key
    et_release.json  eui_release.json  eui_repo_stars.json  github_proxy.json
    peer-check-result.json  peer-txt-meta.json
    webview/  webview_ready.flag
    runtime/                   # 新增：socket/锁等，按需创建
  core/                        # easytier-core/cli、FFI 库、wintun/Packet/WinDivert 等
  logs/app.log*  easytier.log*
  upgrade.bat / upgrade.sh
```

- 路径解析统一由 `eui-config::layout` + `eui-platform::env/paths`（等价 `run_configs`）提供；环境变量注入兼容现有部署（`TRIM_APPDEST/TRIM_PKGVAR/TRIM_SHARE_DIR/CONFIG_DIR/CORE_DIR/DATA_DIR/LOG_DIR`、Android `ANDROID_DATA_DIR/ANDROID_EXTERNAL_DIR`）。
- 平台识别：`is_fn_system`（内核 `trim`）、`is_docker`、`IS_ANDROID`、`is_musl_sys`、`get_run_mode`（0 开发/1 打包/2 飞牛）。
- 飞牛 `gateway_socket_path()/gateway_prefix()`（对应 `main_fn.py`）已在 `eui-config::Layout` 实现，`eui serve` 支持 `[server].socket` / `EUI_SOCKET` Unix Socket 网关模式（CGI 仍为默认/必选）。

## 2. TOML / JSON / 状态文件

- `toml_edit` 保留注释、空行、顺序、未知字段；只更新用户修改的键。
- JSON 读取保留未知字段，不"解析成固定结构再整体覆盖"；已知字段类型校验，非法回退默认并告警。
- 写入：临时文件 + 原子 rename + 跨平台 fsync/目录同步。
- `et_run.json`：兼容现有 `"<profile>.toml"` 映射与字段；写回保持前端需要的字段。系统服务模式：多 profile 共享同一 `rpc_portal` 与 `use_system_service=true`。
- 文件锁用于启动/停止互斥（防 CGI 并发重复启动）。
- profile 名禁止路径穿越，由 ID 生成并校验；`security.py` 规则进 `eui-domain`。

## 3. 现有数据兼容策略

| 现有数据 | 兼容策略 |
|---|---|
| `eui.toml` | 读 `[server] host/port`；保存保留未知字段与格式 |
| `data/setting.json` | 保留全部未知字段；`et_mode` 仅 PC 高级兼容，固定平台忽略并告警，旧值不静默改写 |
| `data/et_run.json` | 兼容现有结构，缺字段用默认，不强制升级 schema |
| `config/*.toml` / `.rollback` | 保留 `[[peer]]`、`[flags]`、`[dns]`/records 及未知字段；保存前备份，启动失败回滚 |
| `access_password.txt` 与哈希 | 继续读取/验证，不重置凭据，不写日志 |
| `data/https/server.crt|key` | 复用；仅用户明确操作时重生成，限制私钥权限 |
| `server.pid` / `<profile>.pid` | stale/running 判断，校验进程身份，不盲目 kill |
| `data/tasks/{download,update,install_core}/*.json` | 记录可选 `worker_pid`；启动/读取时 worker 已消失的 RUNNING 任务标记为 FAILED，允许重试 |
| `stun/stun.json` `stun1/` `natmap/` `natmap1/` | 业务配置/外部程序目录，不删 |
| `peer-check-result.json` `peer-txt-meta.json` | 可重建缓存，能解析则复用，损坏则重建 |
| `et_release.json` 等网络缓存 | 过期/非法重建，不阻塞升级 |
| `data/download/` | 临时目录，可清理半成品，不删已完成任务记录 |
| `data/webview/` `webview_ready.flag` | UI 缓存/就绪标记，清理不影响业务 |
| `logs/*.log*` | 保持目录与文件名，轮转后缀兼容 |
| `core/` 现有文件 | 首版直接使用未带编号的 core/cli/FFI；保留 `easytier-web*.exe`、`wintun.dll`、`Packet.dll`、`WinDivert64.sys` |
| `core/` 带编号文件 | 原样保留不删不擅自启用；后续可提供"扫描并导入版本" |
| `upgrade.bat` / `upgrade.sh` / `update_dns_dynv6.*` | 自升级迁入 Rust 前保留并保持可执行路径 |

## 4. 任务系统（对齐 `async_task.py`）

- 任务模型 + `data/tasks/{type}/{id}.json` 读写归 `eui-config`；编排归 `eui-service::tasks`。
- 类型：`download`（DownloadTask）、`update`（UpdateTask）、`install_core`（InstallCoreTask）；字段对齐现有（task_id/total_progress/current_progress/description/status，加类型特有字段）。
- 后台执行：detached worker 进程（`eui-process`），**不再 fork**、不依赖 CGI 内线程；CGI 只写任务文件 + 轮询。

## 5. 迁移与验收

- v1 默认不搬移旧文件；新布局仅作为未来可选显式迁移（迁移前备份、失败回滚、核心运行中禁止）。
- 回归用脱敏旧数据夹具：读取配置/设置/元数据/任务；保存后注释/未知字段/profile 名不变；写回仍可被 Python 版读取；带编号核心文件与未知缓存不被删除。
- 真实数据含 `network_secret`、访问密码、TLS 私钥，禁止入库或进 CI 日志。
- 自升级不得修改/清空未知旧数据文件；无法识别的文件默认只读保留。

## 6. `backend/utils` 功能映射（速查）

| 现有文件 | 新位置 |
|---|---|
| `run_configs.py` | `eui-config::layout` + `eui-platform::env/paths` |
| `app_settings.py` | `eui-config::settings` + `eui-service::settings` |
| `et_run_info.py` | `eui-config::et_run` + `eui-et` 状态机 |
| `process_util.py` | `eui-process`（通用）+ `eui-et-process`（ET 语义） |
| `common_util.py` | `eui-process::command` + `eui-platform::fs` |
| `permissions_util.py` | `eui-platform::privilege/paths` + `eui-process` |
| `async_task.py` | `eui-service::tasks` + `eui-config::tasks` + `eui-process` |
| `log_util.py` | `eui-platform::logging` |
| `log_reader.py` | `eui-service::logs` |
| `mem_util.py` | `eui-platform::alloc` |
| `security.py` | `eui-domain` 纯校验 |
| `validators.py` | `eui-http` + `eui-service` |
| `ip_util.py` | `eui-platform::net` |
| `dns_util.py` | `eui-service::net::dns` |
| `github_util.py` | `eui-service::download`（github 子模块，实现要点见 `10-implementation-contract.md` §9） |
| `et_util.py` | `eui-service::version` + `eui-et::mapping` + `eui-et-ffi::metadata` |
| `https_cert.py` | `eui-service::tls` + `eui-http::server` |
| `fn_service.py` | `eui-service::lifecycle::fnos` + `eui-platform::boot` + `packaging/fnos` |
| `qrcode_util.py` | `eui-service::share` / `eui` 启动提示 |
