# 02 — ET 调用层与实现（Process / FFI / 系统服务）

> 参照现有 `backend/et_adapters/` 的「调用层 + 实现」两层设计，Rust 复刻这一结构，避免把 CLI / FFI 硬拆成互不相关实现、让调用层复杂化。

## 1. 目标

- `eui-service` 与 HTTP 层只依赖 `eui-et`（`EtAdapter` trait + facade），不感知 process/ffi/system-service 具体实现。
- 统一数据模型与快照映射集中在 `eui-et`，process/ffi 只产出原始输出。
- `check_peers` 在 Process 与 FFI 两条路径上签名与返回结构一致。

## 2. 与现有代码的对应关系

| 现有文件 | Rust 落点 |
|---|---|
| `et_adapters/interface.py`（`IEasyTierAdapter`） | `eui-et::adapter::EtAdapter` trait（+ 分片 trait） |
| `et_adapters/facade.py`（`EasyTierFacade`） | `eui-et::facade::EtFacade` + `backend::BackendResolver` |
| `et_adapters/models.py` | `eui-et::models`（`NetworkInstanceInfo`/`PeerInfo`/`Route`/`StunInfo`/…） |
| `et_adapters/et_util.py` | `eui-et::mapping`（版本归一、addr→ipv4、字节/延迟/NAT 类型/成本格式化等） |
| `et_adapters/core_adapter.py` | `eui-et-process` 的分流入口（foreground/background 按 `use_system_service`） |
| `et_adapters/core_foreground_adapter.py` | `eui-et-process::cli`（子进程 + `easytier-cli` 查询） |
| `et_adapters/core_background_adapter.py` | `eui-et-process::service`（`easytier-cli service` 系统服务） |
| `et_adapters/ffi_adapter.py` | `eui-et-ffi`（C ABI、actor、符号能力探测） |

## 3. 调用层：`eui-et`

### 3.1 `EtAdapter` trait（对齐 `IEasyTierAdapter`）

```rust
#[async_trait] // 或同步 + 内部阻塞，按最终并发模型定
pub trait EtAdapter: Send + Sync {
    fn backend(&self) -> CoreBackend;
    fn get_version(&self) -> Result<String>;
    fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<()>;
    fn stop_network(&self, instance: &InstanceId) -> Result<()>;
    fn status(&self, instance: &InstanceId) -> Result<bool>;
    fn get_peers(&self, instance: &InstanceId, opts: PeerQuery) -> Result<Vec<PeerView>>;
    fn check_peers(&self, uris: Vec<String>, max_wait: Duration) -> Result<PeerCheckResult>;
    fn change_log_level(&self, level: LogLevel, scope: LogScope) -> Result<()>;
    fn get_logs(&self, query: LogQuery) -> Result<LogPage>;
}
```

- `get_peers` 返回 `PeerView`（统一快照行），不是 FFI 原始 `NetworkInstanceRunningInfo` 或 CLI 原始 JSON。
- `check_peers` 返回 `PeerCheckResult { success: BTreeMap<Uri, PeerReach>, fail: Vec<Uri> }`，`PeerReach { latency_ms, hostname, relay }`，与前端 `api.peers.checkPeers` 消费结构一致。

### 3.2 trait 分片（避免强迫所有实现）

现有 `facade.py` 用 `supports_multi_instance()` / `get_service_adapter()` 表达"能力不齐"。Rust 用独立 trait 分片：

```rust
pub trait TunFdInjection {
    fn set_tun_fd_all(&self, fd: RawFd) -> Result<()>;   // Android 多实例共享虚拟网卡
    fn detach_tun_fd_all(&self) -> Result<()>;
}

pub trait SystemServiceControl {
    fn install(&self, profiles: &[InstanceId], log_level: LogLevel) -> Result<()>;
    fn uninstall(&self) -> Result<()>;
    fn service_status(&self) -> Result<ServiceStatus>;   // NotInstalled/Stopped/Running
    fn start_service(&self) -> Result<()>;
    fn stop_service(&self) -> Result<()>;
}
```

- `EtFacade` 提供 `fn tun(&self) -> Option<&dyn TunFdInjection>`、`fn system_service(&self) -> Option<&dyn SystemServiceControl>`、`fn supports_multi_instance(&self) -> bool`。
- 调用方按能力分支，而非 `if backend == Ffi` 散落判断。

### 3.3 统一模型（对齐 `models.py`）

- `NetworkInstanceInfo`：`dev_name / my_node_info / events / routes / peers / peer_route_pairs / running / error_msg / foreign_network_summary`。
- `NodeInfo`（`virtual_ipv4/hostname/version/ips/stun_info/listeners/vpn_portal_cfg`）、`StunInfo`、`Route`、`PeerInfo`（`peer_id/conns`）、`PeerConnInfo`（`tunnel/stats/loss_rate`）、`PeerRoutePair`、`RouteForeignNetworkSummary`。
- 用 `serde` 反序列化 FFI `collect_network_infos` 的 protobuf JSON 与 CLI `-o json` 输出；业务层只见这些类型。

### 3.4 统一映射助手（对齐 `et_util.py`，上移消除重复）

现有 `core_foreground_adapter._get_peers_by_route` 与 `ffi_adapter._get_route_info_dict` 各自拼一份相同的 `{cidr,ipv4,hostname,cost,lat_ms,loss_rate,rx_bytes,tx_bytes,tunnel_proto,nat_type,id,version,relay_path,proxy_cidrs,proxy_info,peer_uri}`。Rust 收敛到 `eui-et::mapping`：

- `normalize_version`、`addr_to_ipv4`、`inet_to_str`、`uuid_to_str`、`is_ipv6_url/tunnel`、`humanize_bytes`、`latency_to_ms`、`format_nat_type`、`format_cost`、`get_latency_ms/loss_rate/rx_bytes/tx_bytes/conn_protos/remote_addrs`。
- process/ffi 只负责取回原始 JSON，统一映射成 `PeerView`（含 relay_path 回溯、proxy_info 匹配 CIDR 等）。
- 单测以脱敏的原始 CLI/FFI 样本为夹具，保证两路径输出一致（见 `09-testing-ci.md`）。

### 3.5 facade 与组合根

```rust
pub struct EtFacade { inner: Box<dyn EtAdapter> }
impl EtFacade {
    pub fn resolve(input: &BackendInput) -> Result<Self>; // 等价 facade.get_facade()
}
```

- `rust/apps/eui`、`eui-desktop`、`eui-android` 作为组合根，按 `BackendInput`（平台 + PC 高级配置 + 能力）构造具体 `eui-et-process::ProcessAdapter` 或 `eui-et-ffi::FfiAdapter`，注入 `EtFacade`。
- PC 可选 FFI 跨进程：`eui-service` 拿到的仍是 `EtFacade`，但其 `EtAdapter` 实现是 `RpcFfiClient`（IPC transport，见 6）。

## 4. Process 实现：`eui-et-process`

### 4.1 子进程（对齐 `core_foreground_adapter`）

- 启动：`easytier-core -c <toml> -r 127.0.0.1:<port> --file-log-dir <log_dir> --file-log-level <level> --file-log-size 20`。
- 端口：从 `eui-process` 的原子空闲端口分配器取 loopback 端口（默认起始 16888），写回 `et_run.json` 的 `rpc_portal`；避免并发竞态与端口复用。
- 查询：`easytier-cli --rpc-portal <portal> -o json peer / route list / proxy`；`-v` 时取 `route list`（含 relay_path）；失败时区分"进程不存在/未就绪/配置错误"。
- 状态：PID + 启动时间 + 可执行路径校验（防 PID 复用误杀）；stale 元数据清理后视为停止。
- 日志：读 `logs/easytier.log`（tail/增量 offset，复用 `eui-service::logs` 的 reader）。
- 变更日志级别：`easytier-cli --rpc-portal <portal> logger set <level>`（`off→disabled`、`warn→warning`）。

### 4.2 系统服务（对齐 `core_background_adapter`）

- 多 profile 合并为**单个系统服务**，共用单一 `rpc_portal`（默认起始 16999）。
- 注册：`easytier-cli service install --display-name EasyTier-EUI --description ... --core-path <core> --service-work-dir <data_dir> [--core-args] --rpc-portal ... --file-log-dir ... --file-log-level ... -c <profile>...`。
  - 2.7.0 起必须把 core 参数放 `--core-args` 之后（现有代码有版本分支，Rust 按 `get_version()` 判断）。
- 状态：`easytier-cli service status`（`running/stopped/not installed`）。
- **分流**（对齐 `core_adapter.py`）：`start/stop/status` 按 `et_run.json` 的 `use_system_service` 走 foreground 或 background；`get_peers/get_logs` 始终走 foreground（CLI 查询）。
- `change_log_level` 对系统服务：stop → uninstall → install(新 log_level) → start 重建；普通 profile 直接 `logger set`。
- 双 owner 防护：系统服务由系统服务管理器持有，适配器只调 CLI，不再手动 spawn。

### 4.3 `check_peers`（Process 路径）

复刻 `core_foreground_adapter.check_peers`：

```text
分配临时 RPC 端口 + 随机 network-name/secret
  → 启动临时 easytier-core：--console-log-level ERROR --no-listener --private-mode true
       --rpc-portal 127.0.0.1:<port> --network-name <rand> --network-secret <rand> -p <uri>...
  → TCP 探测 RPC 就绪（超时 10s）
  → 循环(最多 max_wait)：sleep 3s → easytier-cli -v -p 127.0.0.1:<port> -o json peer
       比对 conns[0].tunnel.remote_addr.url，命中则填 latency/hostname/relay
  → 结束临时进程（pm.stop）
```

- 返回 `PeerCheckResult`；中途进程退出/超时按"全部 fail"或已成功集合返回。
- 低内存设备（OpenWrt）需评估临时 core 进程开销，必要时放文档明确预算。

## 5. FFI 实现：`eui-et-ffi`

### 5.1 动态库加载与符号（对齐 `ffi_adapter.py`）

- 必需符号：`parse_config / run_network_instance / retain_network_instance / collect_network_infos / set_tun_fd / get_error_msg / free_string`。
- 可选符号：`call_json_rpc / start_config_server_client / stop_config_server_client / is_config_server_client_connected`。
- 缺必需符号直接报错；缺可选符号记能力位，对应接口返回"版本不支持"。
- 路径顺序：非 Android「手动安装目录 → 内置目录」；Android 只从 APK `nativeLibraryDir` 加载（不读可写目录）。
- `KeyValuePair` 只在 `eui-et-ffi` 内出现；`collect_network_infos` 固定数组容量对齐 `_MAX_INSTANCE_COUNT`（20，按新版本确认）。

### 5.2 FFI actor

- 单线程 actor 独占库句柄 + 实例集合 + 缓存（`_ffi_cache` TTL 1s），避免 `Send`/线程安全扩散。
- 状态机：`Stopped → Starting → Running → Stopping → Stopped`，失败进 `Failed`。
- 缓存与手动刷新：查询走缓存、`retain_network_instance`/版本切换后失效缓存。

### 5.3 实例与 TUN fd

- `set_tun_fd_all(fd)` / `detach_tun_fd_all()`（对齐 facade 的批量接口）：Android 多实例共享虚拟网卡。
- `_check_shared_vnic_support()`（>= 2.7.1）决定是否允许 Android 多实例并存；能力位进入 `Capabilities`。
- fd 所有权/关闭规则写清：Kotlin 建 `ParcelFileDescriptor`，谁负责 close 必须明确，避免提前关闭。

### 5.4 `check_peers`（FFI 路径）

复刻 `ffi_adapter.check_peers`：

```text
生成随机 instance_name
  → 组临时 TOML：instance_name/network_name/network_secret=随机、no_listener=true、private_mode=true、
       [[peer]] uri=...（逐条）
  → parse_config → run_network_instance
  → 失效缓存 → 循环(最多 max_wait)：sleep 3s → collect_network_infos
       取 peer_route_pairs，命中 conns[0].tunnel.remote_addr.url 则填 latency/hostname/relay
  → finally：retain_instances(排除临时实例) + 失效缓存
```

- 必须保证不影响正在运行的实例：清理时 `_list_all_instance_names` 排除临时名再 `retain_instances`。
- `get_logs`（FFI）：从 `collect_network_infos` 的 events 拼 `{lines,offset,appending}`；`change_log_level`（FFI）为 no-op 并返回"不支持"。

### 5.5 版本与多库

- 非 Android：`core/<version>/<target-triple>/libeasytier_ffi.*`，元数据记录版本/来源/校验和/ABI 能力。
- 版本切换：停实例 → 停 host → 换 `.so` → 重启 host → 恢复实例，禁止在线卸载仍在使用的库。
- Android：每 ABI 随 APK 打包一份匹配版本；不提供运行时下载/切换；升级随 APK 发版。

## 6. PC 可选 FFI 的跨进程调用：`eui-core-host` + `RpcFfiClient`

- `eui core-host` 是常驻进程，内部持有 `eui-et-ffi` 的 actor，对外只暴露本地 IPC（Unix socket / Windows named pipe）。
- `RpcFfiClient` 实现 `EtAdapter`，把 `start/stop/status/snapshot/check_peers/shutdown` 转成 JSON 请求（长度前缀分帧或单行），不提供公网监听。
- IPC 协议 schema 与版本兼容定义在 `eui-core-host`（或共享 `eui-et::ipc` 类型），`eui-service` 不直接依赖。
- `RpcFfiClient` 是传输层，不是第二套业务接口——`eui-service` 仍只面对 `EtAdapter`。

## 7. 后端配置修改与激活

- PC 高级配置写 `data/setting.json` 的 `et_mode`（`process`/`ffi`）；固定平台不暴露该配置。
- 保存与生效分离：保存 → 返回"需重启核心/应用"；显式"应用并重启核心/应用"按：
  预检 → 记录运行 profile → 停实例 → 停旧后端宿主 → 启新后端 + 健康检查 → 恢复实例 → 写已生效配置；任一步失败回滚旧后端与配置并尽量恢复实例。
- 请求 `ffi` 但 host/库不可用时在预检阶段拒绝，不停实例、不留半启动态。

## 8. 边界与验收

- `eui-service` 不 import `eui-et-process`/`eui-et-ffi`；用能力查询取代 `if backend == Ffi` 分支。
- 快照映射统一在 `eui-et`；process/ffi 的原始样本映射为同一 `PeerView`（契约测试）。
- `check_peers` 双路径单测：用 mock core/CLI 桩 + mock cdylib，验证同输入同 `PeerCheckResult` 结构。
