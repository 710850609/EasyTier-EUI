# 13 — 编码实施步骤（M0–M9 逐条可执行）

> 把 `12-implementation-plan.md` 的里程碑落成**具体命令 + 文件 + 验证**。签名/模型以 `10-implementation-contract.md` 为准，验收以 `11-acceptance-checklist.md` 为准。
> 本机开发用 GNU 工具链起步（见步骤 0）；交叉编译/签名走 CI。

## 步骤 0：装工具链（一次性）

```powershell
rustup default stable-x86_64-pc-windows-gnu   # 本地开发（无需 VS Build Tools）
# 或 MSVC：rustup default stable-x86_64-pc-windows-msvc（需先装 VS Build Tools）
cargo --version && rustc --version             # 验证
```

## 步骤 1（M0）：`rust/` workspace 骨架

```powershell
mkdir rust; cd rust
# 手动写根 Cargo.toml（workspace members），再逐 crate 建：
cargo new --lib crates/foundation/eui-domain
cargo new --lib crates/foundation/eui-platform
cargo new --lib crates/foundation/eui-config
cargo new --lib crates/foundation/eui-process
cargo new --lib crates/et/eui-et
cargo new --lib crates/et/eui-et-process
cargo new --lib crates/et/eui-et-ffi
cargo new --lib crates/et/eui-core-host
cargo new --lib crates/control/eui-http
cargo new --lib crates/control/eui-service
cargo new --bin crates/../apps/eui          # 手动建 apps/eui（含 Cargo.toml + src/main.rs）
cargo new --lib apps/eui-android            # cdylib
# eui-desktop：Tauri 脚手架，步骤 8 再 `cargo tauri init`
```

- 根 `Cargo.toml`：`[workspace] members = [...]`，`resolver = "2"`，统一 `[workspace.dependencies]`（serde/toml_edit/thiserror/…）。
- `rust-toolchain.toml`：`channel = "stable"`（后续 pin 具体版本）。
- `.gitignore`：`/target`。
- **验证**：`cargo build --workspace && cargo clippy --workspace && cargo fmt --check`。

## 步骤 2（M1）：`eui-domain` + `eui-config`

- `eui-domain`：
  - `InstanceId`（newtype + `validate`：字符集/路径穿越/`.toml` 后缀，对齐 `security.py`）；
  - `CoreError`（`thiserror`，§10 §1 枚举）；
  - 纯校验规则（`validate_profile`/`sanitize_filename`）。
- `eui-config`：
  - `layout.rs`：路径常量（§10 §7，对齐 `run_configs.py`）；
  - `settings.rs`/`et_run.rs`/`tasks.rs`：`AppSettings`/`EtRunInfo`/`TaskState`（serde + `#[serde(flatten)]` 保留未知字段）；
  - `toml.rs`：`toml_edit` 读写（保留注释/未知字段）；
  - `atomic.rs`：临时文件 + rename + fsync。
- **测试**：脱敏夹具 `tests/fixtures/legacy-data`（`setting.json`/`et_run.json`/`config/*.toml`）双读；写回后字段不变。
- **验证**：`cargo test -p eui-domain -p eui-config` → 打勾 `11` C 项。

## 步骤 3（M2）：`eui-platform` + `eui-process`

- `eui-platform`：`env.rs`（is_fn/is_docker/is_android/is_musl）、`paths.rs`、`privilege.rs`（is_admin/elevate UAC/pkexec/osascript）、`single_instance.rs`、`autostart.rs`、`net.rs`（LAN IP/网关）、`logging.rs`（tracing + 滚动 5MB×5 + 调级）、`alloc.rs`（glibc `mallopt(M_ARENA_MAX=2)`）、`fs.rs`。
- `eui-process`：`spawn.rs`（detached/进程组/Job Object）、`pid.rs`（pid+启动时间+exe 校验）、`status.rs`、`stop.rs`（TERM→KILL/进程树）、`lock.rs`（文件锁）、`command.rs`（argv 直传不 shell）。
- **测试**：假进程桩（启动/退出/stale pid/崩溃清理/端口分配）。
- **验证**：`cargo test -p eui-process` → `11` B（进程）。

## 步骤 4（M3）：`eui-et` 调用层（senior 定签名，初级填实现）

- `adapter.rs`（`EtAdapter` + `TunFdInjection`/`SystemServiceControl` 分片）、`facade.rs`、`backend.rs`（`BackendResolver`）、`models.rs`（§10 §2.4 serde）、`mapping.rs`（§10 §2.5 助手）、`state.rs`、`ipc.rs`。
- **测试**：`mapping` 用 CLI `route list` 与 `collect_network_infos` 两份样本，映射为同一 `PeerView`。
- **验证**：`cargo test -p eui-et` → `11` B（mapping）。

## 步骤 5（M4）：`eui-et-process`

- `cli.rs`（启动命令模板/查询解析）、`service.rs`（`service install/status/start/stop`，2.7.0 `--core-args`）、`check_peers.rs`（临时 core + RPC 就绪探测 + 轮询）、`port.rs`（原子端口）。
- **测试**：假 `easytier-core`/`easytier-cli` 桩 + `check_peers` Process 路径。
- **验证**：`cargo test -p eui-et-process` → `11` B（check_peers）。

## 步骤 6（M5，senior）：`eui-et-ffi` + `eui-core-host`

- `symbols.rs`（§10 §4 符号表 + 能力位）、`abi.rs`（`KeyValuePair`）、`actor.rs`（单线程 actor + 缓存 TTL 1s）、`tun.rs`（`set_tun_fd` 循环 = `set_tun_fd_all`/`detach`）、`check_peers.rs`（临时实例 + `retain_instances` 清理）、`metadata.rs`。
- `eui-core-host`：`host.rs` + `ipc.rs`（长度前缀 JSON，§10 §5）。
- **测试**：mock cdylib（符号缺失/能力位/panic 捕获/`free_string`/`check_peers` FFI 路径）。
- **验证**：`cargo test -p eui-et-ffi` → `11` B（FFI）。

## 步骤 7（M6）：`eui-http` + `eui-service`

- `eui-http`：`request/response/router/auth/static_files/download.rs` + `server/`(feature) + `cgi/`(feature)。鉴权按 §10 §6（PBKDF2/HMAC/限流/一次性 token/Secure Cookie/CSRF）。
- `eui-service`：按 `08-api-contract.md` §2 全量表逐服务移植（config/service/monitor/auth/settings/version/peers/stun/update/windows/tasks/download/logs/lifecycle/tls/share）。
- **测试**：HTTP/CGI/socket 三 transport 同响应 + 鉴权用例 + 前端字段契约。
- **验证**：`cargo test -p eui-http -p eui-service` → `11` B/C。

## 步骤 8（M7）：`apps/eui` 组合根

- `Cargo.toml` features：`serve`/`cgi`/`core-host`/`embed-frontend`/`desktop`；`src/main.rs` 子命令分发 + 注入具体 `EtAdapter`。
- **验证**：各 feature 独立 `cargo build -p eui --no-default-features --features serve|cgi|core-host`，确认无多余依赖 → `11` B（feature）。

## 步骤 9（M8，senior）：`eui-desktop` + `eui-android`

- `eui-desktop`：`cargo tauri init`；窗口加载 `eui serve` 本地 HTTP、托盘/单实例/自启、注入 `window_open` 桥（§05 文档）。
- `eui-android`：JNI cdylib（`src/lib.rs` 导出）；`android-rust/` Gradle 工程引用其产物。
- **验证**：桌面托盘/下载桥回归；JNI 烟雾 + VpnService fd → `11` D/F。

## 步骤 10（M9）：交叉编译 + CI

- `rust-ci.yml`（fmt/clippy/test/audit/deny）+ `rust-build.yml`（各 target + Tauri 签名）+ `rust-android.yml` + `rust-fnos.yml` + `rust-mips.yml`（`-Z build-std`）。
- **验证**：各 target 产物 + QEMU/真机 + 内存（`tools/ci/mem_baseline.py` ≤17MB）+ 体积记录 → `11` D/E + `09` §5。

---

> 建议顺序：**0→1→2 先跑通**（工具链 + 骨架 + domain/config + 夹具双读），这一步能立刻验证"契约是否可落地"；发现 §10 签名/模型有出入，回头改契约再继续，避免后期返工。
