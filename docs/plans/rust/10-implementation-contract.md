# 10 — 实现契约（接口 / 模型 / 协议 / 选型）

> 本文是写代码前必须钉死的实现级契约：trait 签名、serde 模型、FFI ABI、IPC 协议、错误码、HTTP 库/i18n 选型。所有字段对齐现有 `backend/` 代码，保证与前端契约和旧数据兼容。
> 关联：`02-et-adapter.md`（结构）、`03-control-plane.md`（控制面）、`04-config-storage.md`（存储）、`08-api-contract.md`（对外 API）。

## 0. 全局选型（定案）

| 项 | 选型 | 依据 / 约束 |
|---|---|---|
| 运行时 | **无 async 运行时（不引入 tokio）**；同步 + 有界线程池；FFI 用专用 actor 线程 | 低内存、低配设备、MIPS 目标；`02-et-adapter.md` §3.3 |
| HTTP server（`server` feature） | **`tiny_http`（同步、有界线程池）**；TLS 用 **rustls** 手动包装 accept 循环（自签证书） | 对应 `http_server.py` 的 ThreadingMixIn + ssl；若 TLS 包装成本过高，回退 `axum`(hyper+rustls) 仅用于 server feature，业务层仍传输无关 |
| HTTP client（下载/github/升级） | **`ureq`（同步、rustls）** + 小型线程池做并发分片 | 对应 `github_util.py`（requests + ThreadPoolExecutor） |
| 日志 | `tracing` + `tracing-subscriber` + `tracing-appender`（滚动 5MB×5）+ 运行时调级 | 对应 `log_util.py` |
| i18n（后端错误文案） | **自建类型化消息表**（`enum MessageKey` + 每语言静态表），5 语言 parity | 对应 `locales/*.py`；不用 fluent（无复数/语法需求，徒增复杂度） |
| 密码哈希 | **PBKDF2-HMAC-SHA256**（对齐现有 `auth.py`，`PBKDF2_ITERATIONS`） | ⚠️ 现有 `setting.json` 的 `access_password_salt/hash` 已是 PBKDF2-SHA256，为兼容旧密码**不能换成 Argon2id**（否则老用户登录失败）；后续可"验证旧 + 重新哈希"渐进迁移 |
| token 签名 | HMAC-SHA256（`_sign`/`_verify`） | 对齐 `auth.py` |
| TOML / JSON | `toml_edit` / `serde`+`serde_json` | 对齐 `tomlkit`/`json` |
| TLS / 证书 | `rustls`；自签证书生成用 `rcgen`（SAN 收集对齐 `https_cert.py`） | 飞牛不启用 |
| 密码学 | `pbkdf2`+`sha2`+`hmac`；CSPRNG 用 `rand`/`getrandom` | |

## 1. 错误模型

```rust
// eui-et/src/error.rs（业务/ET 层共用）
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("profile not found: {0}")]       ProfileNotFound(String),
    #[error("profile invalid: {0}")]         ProfileInvalid(String),
    #[error("core not running: {0}")]        CoreNotRunning(String),
    #[error("rpc not ready: {0}")]           RpcNotReady(String),
    #[error("start failed: {0}")]            StartFailed(String),
    #[error("cli failed: {0}")]              CliFailed(String),
    #[error("ffi symbol missing: {0}")]      FfiSymbolMissing(String),
    #[error("ffi call failed: {0}")]         FfiCallFailed(String),
    #[error("unsupported: {0}")]             Unsupported(String),
    #[error("path traversal")]               PathTraversal,
    #[error(transparent)] Io(#[from] std::io::Error),
}
```

- `eui-http` 将 `CoreError` 映射为 HTTP 错误 JSON `{code, data}` + 状态码（对齐 `dispatcher.py` 的 except 链：`HttpException`→对应状态码、`ImportError`→500、`AttributeError`→404、其他→500）。
- `eui-service` 对外的业务错误用 `MessageKey` + 本地化文案（对齐 `HttpException(message_key)`）。

## 2. `eui-et` 调用层契约

### 2.1 `EtAdapter`（对齐 `IEasyTierAdapter`）

```rust
pub trait EtAdapter: Send + Sync {
    fn backend(&self) -> CoreBackend;                                   // Process | Ffi
    fn get_version(&self) -> Result<String, CoreError>;
    fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<(), CoreError>;
    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError>;
    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError>;
    fn get_peers(&self, instance: &InstanceId, opts: PeerQuery) -> Result<Vec<PeerView>, CoreError>;
    fn check_peers(&self, uris: Vec<String>, max_wait: Duration) -> Result<PeerCheckResult, CoreError>;
    fn change_log_level(&self, level: LogLevel) -> Result<(), CoreError>;
    fn get_logs(&self, query: LogQuery) -> Result<LogPage, CoreError>;
}

pub struct PeerQuery { pub relay_path: bool, pub proxy_info: bool }     // 对齐 get_peers(relay_path, proxy_info)
pub struct LogQuery { pub lines: u32, pub offset: u64 }                 // 对齐 get_logs({lines,offset})
pub struct LogPage { pub lines: String, pub offset: u64, pub appending: bool }
```

### 2.2 能力分片（避免强迫所有实现）

```rust
pub trait TunFdInjection {                                             // 仅 FFI/Android
    fn set_tun_fd_all(&self, fd: RawFd) -> Result<(), CoreError>;
    fn detach_tun_fd_all(&self) -> Result<(), CoreError>;
}

pub enum ServiceStatus { NotInstalled, Stopped, Running }              // 仅 Process
pub trait SystemServiceControl {
    fn install(&self, profiles: &[InstanceId], log_level: LogLevel) -> Result<(), CoreError>;
    fn uninstall(&self) -> Result<(), CoreError>;
    fn service_status(&self) -> Result<ServiceStatus, CoreError>;
    fn start_service(&self) -> Result<(), CoreError>;
    fn stop_service(&self) -> Result<(), CoreError>;
}
```

> 注意：`set_tun_fd_all`/`detach_tun_fd_all` **不是 FFI 符号**，而是 facade 级循环：`set_tun_fd_all(fd)` = 对每个实例 `set_tun_fd(name, fd)`；`detach_tun_fd_all()` = 对每个实例 `set_tun_fd(name, 0)`（对齐 `ffi_adapter.py` 249–277 行）。

### 2.3 facade / resolver

```rust
pub struct EtFacade { inner: Box<dyn EtAdapter> }
impl EtFacade {
    pub fn resolve(input: &BackendInput) -> Result<Self, CoreError>;   // 对齐 get_facade()
    pub fn tun(&self) -> Option<&dyn TunFdInjection>;
    pub fn system_service(&self) -> Option<&dyn SystemServiceControl>;
    pub fn supports_multi_instance(&self) -> bool;
    // 委托 EtAdapter 方法
}
```

`BackendInput { platform, pc_advanced_choice: Option<CoreBackend>, ffi_available, ffi_host_available }`（同总纲 §3）。

### 2.4 统一模型（对齐 `models.py`，serde snake_case）

```rust
#[derive(Serialize, Deserialize, Default)]
pub struct NetworkInstanceInfo {
    pub dev_name: String,
    pub my_node_info: Option<NodeInfo>,
    pub events: Vec<String>,
    pub routes: Vec<Route>,
    pub peers: Vec<PeerInfo>,
    pub peer_route_pairs: Vec<PeerRoutePair>,
    pub running: bool,
    pub error_msg: Option<String>,
    pub foreign_network_summary: Option<RouteForeignNetworkSummary>,
}

pub struct NodeInfo { pub virtual_ipv4: Option<Ipv4Inet>, pub hostname: String, pub version: String,
    pub ips: Option<serde_json::Value>, pub stun_info: Option<StunInfo>,
    pub listeners: Vec<Url>, pub vpn_portal_cfg: Option<String> }
pub struct StunInfo { pub udp_nat_type: i32, pub tcp_nat_type: i32, pub last_update_time: i64,
    pub public_ip: Vec<String>, pub min_port: i32, pub max_port: i32 }
pub struct Route { pub peer_id: i64, pub ipv4_addr: Option<Ipv4Inet>, pub next_hop_peer_id: i64,
    pub cost: i32, pub proxy_cidrs: Vec<String>, pub hostname: String,
    pub stun_info: Option<StunInfo>, pub inst_id: String, pub version: String }
pub struct PeerInfo { pub peer_id: i64, pub conns: Vec<PeerConnInfo> }
pub struct PeerConnInfo { pub conn_id: String, pub my_peer_id: i64, pub is_client: bool, pub peer_id: i64,
    pub features: Vec<String>, pub tunnel: Option<TunnelInfo>, pub stats: Option<PeerConnStats>, pub loss_rate: f64 }
pub struct TunnelInfo { pub tunnel_type: String, pub local_addr: Option<Url>, pub remote_addr: Option<Url> }
pub struct PeerConnStats { pub rx_bytes: i64, pub tx_bytes: i64, pub rx_packets: i64, pub tx_packets: i64, pub latency_us: i64 }
pub struct Url { pub url: String }
pub struct Ipv4Inet { pub address: Option<Ipv4Addr>, pub network_length: i32 }
pub struct Ipv4Addr { pub addr: i64 }
pub struct PeerRoutePair { pub route: Option<Route>, pub peer: Option<PeerInfo> }
pub struct RouteForeignNetworkSummary { pub hostname: String, pub virtual_ipv4: Option<Ipv4Inet>, pub cost: i32 }
```

### 2.5 统一映射输出（对齐 `_get_peers_by_route` / `_get_route_info_dict`）

```rust
#[derive(Serialize, Clone, Debug)]
pub struct PeerView {
    pub cidr: String, pub ipv4: String, pub hostname: String,
    pub cost: String,          // "Local" | 数字字符串（format_cost）
    pub lat_ms: String, pub loss_rate: String,
    pub rx_bytes: String, pub tx_bytes: String,
    pub tunnel_proto: String, pub nat_type: String,
    pub id: String, pub version: String,
    pub relay_path: Vec<RelayHop>,
    pub proxy_cidrs: Vec<String>,
    pub proxy_info: Vec<ProxyInfo>,   // {proxy_ip, transport_type[]}
    pub peer_uri: Option<String>,
}
pub struct RelayHop { pub hostname: String, pub remote_addrs: Vec<String> }
pub struct ProxyInfo { pub proxy_ip: String, pub transport_type: Vec<String> }
```

映射助手（对齐 `et_util.py`）：`normalize_version / addr_to_ipv4 / inet_to_str / uuid_to_str / is_ipv6_url / is_ipv6_tunnel / humanize_bytes / latency_to_ms / format_nat_type / format_cost / get_latency_ms / get_loss_rate / get_rx_bytes / get_tx_bytes / get_conn_protos / get_remote_addrs`。这些集中在 `eui-et::mapping`，process/ffi 只产出原始 JSON。

### 2.6 `check_peers` 结果（双路径同构）

```rust
pub struct PeerCheckResult { pub success: BTreeMap<String, PeerReach>, pub fail: Vec<String> }
pub struct PeerReach { pub latency_ms: u64, pub hostname: String, pub relay: bool }
```

## 3. `eui-et-process` 契约

- 启动（foreground）：`easytier-core -c <toml> -r 127.0.0.1:<port> --file-log-dir <log_dir> --file-log-level <level> --file-log-size 20`。
- 端口：原子空闲端口分配（默认起始 16888），写回 `et_run.json.rpc_portal`。
- PID 元数据：`{pid, start_time, exe, argv_hash, rpc_portal, log_level, profile}`，启动时间 + 可执行路径校验防 PID 复用。
- 查询：`easytier-cli --rpc-portal <portal> -o json peer | route list | proxy`；`-v` 走 `route list`（含 relay_path）。
- 日志级别：`easytier-cli --rpc-portal <portal> logger set <level>`（`off→disabled`、`warn→warning`）。
- 系统服务（background）：多 profile 合并单服务、单 `rpc_portal`（默认 16999）；`easytier-cli service install ... [--core-args] ...`（2.7.0 起 core 参数放 `--core-args` 后）；`service status`（running/stopped/not installed）。
- 分流（对齐 `core_adapter.py`）：`start/stop/status` 按 `use_system_service` 走 fg/bg；`get_peers/get_logs` 恒走 fg CLI。
- `check_peers`（Process）：临时 core（`--no-listener --private-mode true --rpc-portal <rand> --network-name <rand> --network-secret <rand> -p <uri>...`）→ TCP 探测 RPC 就绪（10s）→ 循环 `easytier-cli -v -p ... -o json peer` 比对 → 停临时进程。

## 4. `eui-et-ffi` 契约（C ABI）

必需符号（缺失即报错）：

| 符号 | 签名（ctypes → Rust） |
|---|---|
| `parse_config` | `fn(c_char_p) -> c_int` |
| `run_network_instance` | `fn(c_char_p) -> c_int` |
| `retain_network_instance` | `fn(*mut c_char_p, c_size_t) -> c_int` |
| `collect_network_infos` | `fn(*mut KeyValuePair, c_size_t) -> c_int` |
| `set_tun_fd` | `fn(c_char_p, c_int) -> c_int` |
| `get_error_msg` | `fn(*mut c_char_p)` |
| `free_string` | `fn(c_void_p)` |

可选符号（缺则记能力位，接口返回"版本不支持"）：

| 符号 | 签名 |
|---|---|
| `call_json_rpc` | `fn(c_char_p, c_char_p, c_char_p, c_char_p, *mut c_char_p) -> c_int`（v2.7.0+） |
| `start_config_server_client` | `fn(c_char_p, c_char_p, c_char_p, c_int, c_void_p, c_void_p) -> c_int`（v2.7.0+，⚠️ 第 4 参 argtypes 为 c_int 但现有调用传字符串 `sec`，实现时须对照 easytier-ffi 头文件修正） |
| `stop_config_server_client` | `fn() -> c_int` |
| `is_config_server_client_connected` | `fn() -> c_int` |

`KeyValuePair { key: *mut c_void, value: *mut c_void }` 只在 `eui-et-ffi` 内出现。

`collect_network_infos` 返回：`KeyValuePair` 数组（容量 `_MAX_INSTANCE_COUNT = 20`），`key`=实例名、`value`=该实例 `NetworkInstanceInfo` 的 JSON 字符串（§2.4）。读后立即 `free_string(key)/free_string(val)`。

- 加载顺序：非 Android「手动安装目录 → 内置目录」；Android 仅 `nativeLibraryDir`。
- 缓存：`_ffi_cache` TTL 1s，`retain_network_instance`/版本切换后失效。
- `check_peers`（FFI）：临时 TOML（`no_listener=true, private_mode=true` + `[[peer]]`）→ `parse_config` + `run_network_instance` → 轮询 `collect_network_infos` 命中 `peer_route_pairs` → `finally` `retain_instances(排除临时实例)`。
- 版本元数据：`core/<version>/<target-triple>/libeasytier_ffi.*` + `{version, source, checksum, abi_caps}`。

## 5. `eui-core-host` IPC 协议

- 传输：Unix domain socket `data/runtime/core-host.sock`（权限 0600）或 Windows named pipe `\\.\pipe\easytier-eui-core-host`。
- 分帧：长度前缀（4 字节 BE）+ JSON，或单行 JSON；首版用**长度前缀**。
- 信封：

```jsonc
// 请求
{"id":"uuid","op":"start|stop|status|snapshot|check_peers|shutdown","params":{...}}
// 成功
{"id":"uuid","ok":true,"result":{...}}
// 失败
{"id":"uuid","ok":false,"error":{"code":"StartFailed","message":"..."}}
```

- `op` 对齐 `EtAdapter` 方法；`snapshot` = `get_peers(relay_path, proxy_info)`。`RpcFfiClient` 实现 `EtAdapter`，是传输层不是第二套业务接口。

## 6. `eui-http` 契约

```rust
pub struct Request { pub method: Method, pub path: String, pub query: QueryMap,
    pub headers: HeaderMap, pub body: Vec<u8>, pub peer_addr: IpAddr, pub base_uri: String }
pub struct Response { pub status: u16, pub headers: HeaderMap, pub body: Body }  // Body = Json | File(stream)
```

- 路由：显式注册 + `<module>/<function>` 兼容派发（`/api/{module}/{function}` 三段）；非 API 回退静态资源（`..` 拒绝，空 → `index.html`）。
- `base_uri`：`BASE = '/cgi/ThirdParty/EasyTier-EUI/index.cgi'`（`BASE_URI` 可覆盖），`API_BASE = BASE + '/api'`；`base_uri != '/'` 先 replace，不匹配 302。
- 鉴权（对齐 `auth.py`）：
  - 密码：PBKDF2-HMAC-SHA256（`PBKDF2_ITERATIONS=120000`，16 字节盐），`access_password_salt`/`access_password_hash`（hex）存 `setting.json`；常量时间比较。
  - token：自包含 HMAC-SHA256 签名令牌。`payload = str(exp)`（过期时间戳），`signing_key = b"{salt_hex}:{pwd_hash_hex}"`（冒号连接），`token = "{base64url(payload)}.{sig}"`；Cookie `eui_token`（`Path=/; HttpOnly; SameSite=Strict; Max-Age={ttl}[; Secure]`）；滑动续期：剩余 ≤ `ttl/2` 才重新签发。TTL 默认 30 分钟，夹取 `[60s, 7d]`。
  - 限流：`_AttemptGuard` 计数 + `Retry-After` 头（CGI 下落盘）；
  - 一次性下载 token：目录 `data/download_tokens/{nonce}.json`（存 `{exp}`，TTL 60s），签名校验 + 存在性 + 校验后**立即删除（一次性）** + `_sweep` 过期清理；白名单端点（`settings.download_log`、`et_eui.download_result`、`windows.download_mgr_pro_result`、`configs.download_share_config`）；
  - 仅 HTTPS 下发 `Secure` Cookie；**本机回环视为本机（`is_local_ip`，仅 `127.0.0.1`/`::1`/`localhost`，不含局域网）**；CSRF（`Sec-Fetch-Site: cross-site` 或 `Origin != Host`，仅对 POST/PUT/DELETE 等状态变更方法）。
- 静态：hash 资源 `max-age=31536000, immutable`；`html` `no-cache`。
- 下载：mime 映射 + `Content-Length` + RFC5987 `filename*` + 64KB 流式。

## 7. `eui-config` 契约（路径 + serde schema）

路径常量（对齐 `run_configs.py`）：`CONFIG_DIR/CORE_DIR/NATIVE_LIB_DIR/DATA_DIR/LOG_DIR/FRONTEND_PATH/UPGRADE_SCRIPT_PATH` + `et_config_file/et_config_files/et_pid_file/et_peer_meta_file/et_peer_check_result_file/et_run_file/fn_check_file/gateway_socket_path/gateway_prefix`。

```rust
// setting.json（保留未知字段；serde flatten 未知键）
#[derive(Serialize, Deserialize, Default)]
pub struct AppSettings {
    pub et_mode: Option<String>,                 // 仅 PC：None|"process"|"ffi"|其他旧值
    pub log_level: Option<String>,
    pub et_version: Option<String>,
    pub system_tray_enabled: Option<bool>,
    pub https_enabled: Option<bool>,
    pub webview_debug: Option<bool>,
    pub ignore_ssl_errors: Option<bool>,
    pub access_password_salt: Option<String>,
    pub access_password_hash: Option<String>,
    pub local_access_auth: Option<bool>,
    pub access_token_ttl_seconds: Option<i64>,
    pub enabled_start_recovery: Option<bool>,
    pub update_notify_kernel: Option<...>,
    pub update_notify_app_level: Option<...>,
    pub peer_source: Option<String>,
    #[serde(flatten)] pub unknown: serde_json::Map<String, serde_json::Value>,
}

// et_run.json：{ "<profile>.toml": EtRunInfo }
#[derive(Serialize, Deserialize)]
pub struct EtRunInfo {
    pub profile: String,
    pub rpc_portal: Option<String>,
    pub autostart: bool,
    pub use_system_service: bool,
    pub log_level: String,       // 默认 "error"
}

// tasks/<type>/<id>.json（对齐 async_task._build_save_data）
#[derive(Serialize, Deserialize)]
pub struct TaskState {
    pub task_id: String, pub total_progress: i32, pub current_progress: i32,
    pub description: String, pub status: i32,          // 0 running / 1 success / 2 failed
    // 类型特有：DownloadTask{download_id,file_path,file_name} UpdateTask{update_id,update_version,file_path} InstallCoreTask{install_id}
}
```

## 8. 落地顺序与验收

1. `eui-domain`（模型/错误/InstanceId 校验）→ 2. `eui-config`（layout/serde/原子写）→ 3. `eui-platform`（env/paths/privilege/单实例/日志）→ 4. `eui-process`（通用进程）→ 5. `eui-et`（trait+facade+mapping）→ 6. `eui-et-process` → 7. `eui-et-ffi` + `eui-core-host` → 8. `eui-http` + `eui-service` → 9. `apps`（eui/eui-desktop/eui-android）。

验收：
- 契约测试：`NetworkInstanceInfo` 用脱敏 `collect_network_infos` JSON 反序列化通过；`PeerView` 用 `_get_peers_by_route`/`_get_route_info_dict` 两份样本映射一致；
- 旧数据：PBKDF2 旧哈希可登录（不换 Argon2id）、`et_run.json`/`setting.json` 双向读写、TOML 注释保留；
- FFI：mock cdylib 按 §4 签名加载 + 缺符号/可选符号能力位 + `check_peers` 双路径。

## 9. 主动下载实现要点（`eui-service::download`，对齐 `github_util.py`）

> 「下载」分两类，勿混淆：
> - **主动下载**（本节）：后端作为 HTTP 客户端从 GitHub 拉取 EasyTier 包/升级包，走异步任务 + 进度文件。
> - **响应下载**（`03-control-plane.md` §6）：服务端把本地文件作为 HTTP 响应流式下发（`Content-Disposition`/RFC5987）。
>
> 主动下载触发点：`et_core.install`、`et_eui.update`/`download_easytier_eui`、`stun.natmap_install`、`windows.download_mgr_pro`；任务类型 `DownloadTask`/`UpdateTask`/`InstallCoreTask`（`eui-service::tasks` + `eui-config::tasks` 进度文件）。

### 9.1 基线能力（对齐现有 Python，必须保留）

- 客户端：`ureq` **Agent**（连接池复用，替代 requests Session；CGI/低配下不重连）。
- 测速：HEAD 延迟 + 64KB 吞吐量 + API 支持三合一；可用→吞吐→延迟加权排序；`SUFFICIENT_PROXY_COUNT=3` 提前终止。
- 分片并行：`Range` 分片、多镜像故障转移、临时目录 + 原子 move、大小完整性校验、小文件(<5MB)跳过并行。
- 异步任务：detached worker 进程（不 fork、不 CGI 内线程），进度写 `data/tasks/<type>/<id>.json`，前端轮询 `get_*_progress`。

### 9.2 优化要求（按优先级）

| 项 | 内容 | 优先级 |
|---|---|---|
| A. 镜像加权分配 | 按测速吞吐量把分片**分散**到多个镜像（快镜像多分片、慢镜像少分片），避免所有分片抢最快镜像导致过载/慢镜像闲置 | 首版 |
| D. 流式合并 | 合并分片用 64KB buffer 顺序写，或分片按序 append 到最终文件；不整块 `read()` 进内存 | 首版 |
| E. 无锁原子进度 | `AtomicU64` 累计已下载字节，按阈值（每 1% 或 256KB）才回调，避免每 chunk 加锁 | 首版 |
| B. 自适应并发 | 并发数/分片大小按文件大小、可用镜像数、平台内存自适应（OpenWrt/128MB 低配走单线程/小并发） | 二阶段 |
| C. 测速缓存/学习 | 只对新节点/上次失败节点测速；结果按 target 缓存；记录实际下载吞吐量做学习式排序（代替每次 64KB 重测） | 二阶段 |
| F. 分片断点续传 | 已完整分片保留，只重下失败分片（分片级，失败不全量重下） | 二阶段 |
| G. 内容校验 | 若服务端给 `ETag`/`Content-MD5`/`x-checksum`，做内容校验，防 CDN 返回 HTML/错误内容 | 视服务端能力 |

### 9.3 与现有代码的映射

| 现有 | Rust 落点 |
|---|---|
| `github_util.get_proxy_urls/check_proxy_url` | `eui-service::download::mirror`（DNS TXT + fallback + 测速 + 缓存） |
| `github_util.download_release_file/_download_chunk/_download_single` | `eui-service::download::chunked` |
| `github_util.get_api/download_raw_file` | `eui-service::download::api` |
| `async_task.DownloadTask/UpdateTask/InstallCoreTask` | `eui-service::tasks` + `eui-config::tasks` |
| `dns_util.get_dns_txt_records` | `eui-service::net::dns` |
