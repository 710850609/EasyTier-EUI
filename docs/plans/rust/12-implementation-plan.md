# 12 — 实现计划与编码步骤（难度分级 / 分工 / 里程碑 / 操作手册）

> 回答「一个初级 Rust 工程师能否实现」：可开工，但不能独立交付全平台。本文把 13 个 crate 按难度分级、分工，排成 M0–M9 里程碑，并在每个里程碑下给出**具体命令 + 文件 + 验证**。
> 签名/模型以 `10-implementation-contract.md` 为准，验收以 `11-acceptance-checklist.md` 为准。

## 1. 难度分级

| 级别 | 说明 | crate |
|---|---|---|
| 🟢 初级可做 | 纯逻辑、无 unsafe、契约已给足 | `eui-domain`、`eui-config`、`eui-http`、`eui-service` |
| 🟡 初级+复核 | 边界多/安全敏感，需 senior 结对或复核 | `eui-platform`、`eui-process`、`eui-et`、`eui-et-process` |
| 🔴 senior 主导 | unsafe / 工具链 / 平台 | `eui-et-ffi`、`eui-core-host`、`eui-android`、`eui-desktop`（签名/公证）、交叉编译 CI |

## 2. 分工建议

| 角色 | 负责 |
|---|---|
| 初级 | 🟢 全部 + 🟡 主体实现（在骨架/senior 定好的接口内填实现） |
| senior | 🔴 unsafe 核心（`eui-et-ffi` actor、`eui-android` JNI 薄层）、🟡 接口定稿与复核、交叉编译/签名、Tauri 打包 |

关键原则：**senior 先写「安全接口 + 骨架」，初级只在安全边界内填实现**，不碰 unsafe 和工具链。

## 3. 里程碑与编码步骤

### 步骤 0：装工具链（一次性）

```powershell
rustup default stable-x86_64-pc-windows-gnu   # 本地开发（无需 VS Build Tools）
# 或 MSVC：rustup default stable-x86_64-pc-windows-msvc（需先装 VS Build Tools）
cargo --version && rustc --version             # 验证
```

### M0 骨架（senior）

**步骤**：
```powershell
mkdir rust; cd rust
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
# apps/eui（bin，含 Cargo.toml + src/main.rs）、apps/eui-android（lib/cdylib）手工建
# eui-desktop：Tauri 脚手架，M8 再 `cargo tauri init`
```

- 根 `Cargo.toml`：`[workspace] members = [...]`、`resolver = "2"`、统一 `[workspace.dependencies]`（serde/toml_edit/thiserror/…）。
- `rust-toolchain.toml`：`channel = "stable"`；`.gitignore`：`/target`。

**验证**：`cargo build --workspace && cargo clippy --workspace && cargo fmt --check`。

### M1 基础层：`eui-domain` + `eui-config`（初级）

- `eui-domain`：`InstanceId`（newtype + 校验：字符集/路径穿越/`.toml` 后缀，对齐 `security.py`）、`CoreError`（`thiserror`，§10 §1）、纯校验（`validate_profile`/`sanitize_filename`）。
- `eui-config`：`layout.rs`（路径常量，§10 §7）、`settings.rs`/`et_run.rs`/`tasks.rs`（`AppSettings`/`EtRunInfo`/`TaskState`，serde + `#[serde(flatten)]` 保未知字段）、`toml.rs`（`toml_edit` 保注释）、`atomic.rs`（临时文件 + rename + fsync）。

**验证**：`cargo test -p eui-domain -p eui-config`；脱敏夹具 `tests/fixtures/legacy-data` 双读 + 写回字段不变 → `11` C。

### M2 平台/进程：`eui-platform` + `eui-process`（初级+复核）

- `eui-platform`：`env.rs`（is_fn/is_docker/is_android/is_musl）、`paths.rs`、`privilege.rs`（is_admin/elevate UAC/pkexec/osascript）、`single_instance.rs`、`autostart.rs`、`net.rs`（LAN IP/网关）、`logging.rs`（tracing + 滚动 5MB×5 + 调级）、`alloc.rs`（glibc `mallopt(M_ARENA_MAX=2)`）、`fs.rs`。
- `eui-process`：`spawn.rs`（detached/进程组/Job Object）、`pid.rs`（pid+启动时间+exe 校验）、`status.rs`、`stop.rs`（TERM→KILL/进程树）、`lock.rs`（文件锁）、`command.rs`（argv 直传不 shell）。

**验证**：`cargo test -p eui-process`；假进程桩（启动/退出/stale pid/崩溃清理/端口分配）→ `11` B（进程）。

### M3 ET 调用层：`eui-et`（senior 定签名，初级填实现）

- `adapter.rs`（`EtAdapter` + `TunFdInjection`/`SystemServiceControl` 分片）、`facade.rs`、`backend.rs`（`BackendResolver`）、`models.rs`（§10 §2.4 serde）、`mapping.rs`（§10 §2.5 助手）、`state.rs`、`ipc.rs`。

**验证**：`cargo test -p eui-et`；`mapping` 用 CLI `route list` 与 `collect_network_infos` 两份样本映射为同一 `PeerView` → `11` B（mapping）。

### M4 Process 实现：`eui-et-process`（初级+复核）

- `cli.rs`（启动命令模板/查询解析）、`service.rs`（`service install/status/start/stop`，2.7.0 `--core-args`）、`check_peers.rs`（临时 core + RPC 就绪探测 + 轮询）、`port.rs`（原子端口）。

**验证**：`cargo test -p eui-et-process`；假 `easytier-core`/`easytier-cli` 桩 + `check_peers` Process 路径 → `11` B（check_peers）。

### M5 FFI 实现：`eui-et-ffi` + `eui-core-host`（senior）

- `symbols.rs`（§10 §4 符号表 + 能力位）、`abi.rs`（`KeyValuePair`）、`actor.rs`（单线程 actor + 缓存 TTL 1s）、`tun.rs`（`set_tun_fd` 循环 = `set_tun_fd_all`/`detach`）、`check_peers.rs`（临时实例 + `retain_instances` 清理）、`metadata.rs`。
- `eui-core-host`：`host.rs` + `ipc.rs`（长度前缀 JSON，§10 §5）。

**验证**：`cargo test -p eui-et-ffi`；mock cdylib（符号缺失/能力位/panic 捕获/`free_string`/`check_peers` FFI 路径）→ `11` B（FFI）。

### M6 控制面：`eui-http` + `eui-service`（初级+复核）

- `eui-http`：`request/response/router/auth/static_files/download.rs` + `server/`(feature) + `cgi/`(feature)；鉴权按 §10 §6（PBKDF2/HMAC/限流/一次性 token/Secure Cookie/CSRF）。
- `eui-service`：按 `08-api-contract.md` §2 全量表逐服务移植（config/service/monitor/auth/settings/version/peers/stun/update/windows/tasks/download/logs/lifecycle/tls/share）。

**验证**：`cargo test -p eui-http -p eui-service`；HTTP/CGI/socket 三 transport 同响应 + 鉴权用例 + 前端字段契约 → `11` B/C。

### M7 组合根：`apps/eui`（初级）

- `Cargo.toml` features：`serve`/`cgi`/`core-host`/`embed-frontend`/`desktop`；`src/main.rs` 子命令分发 + 注入具体 `EtAdapter`。

**验证**：各 feature 独立 `cargo build -p eui --no-default-features --features serve|cgi|core-host`，确认无多余依赖 → `11` B（feature）。

### M8 桌面/Android：`eui-desktop` + `eui-android`（senior）

- `eui-desktop`：`cargo tauri init`；窗口加载 `eui serve` 本地 HTTP、托盘/单实例/自启、注入 `window_open` 桥（§05）。
- `eui-android`：JNI cdylib（`src/lib.rs` 导出）；`android-rust/` Gradle 工程引用其产物。

**验证**：桌面托盘/下载桥回归；JNI 烟雾 + VpnService fd → `11` D/F。

### M9 交叉编译 + CI（senior/infra）

- `rust-ci.yml`（fmt/clippy/test/audit/deny）+ `rust-build.yml`（各 target + Tauri 签名）+ `rust-android.yml` + `rust-fnos.yml` + `rust-mips.yml`（`-Z build-std`）。

**验证**：各 target 产物 + QEMU/真机 + 内存（`tools/ci/mem_baseline.py` ≤17MB）+ 体积记录 → `11` D/E + `09` §5。

---

> 建议顺序：**0→M0→M1 先跑通**（工具链 + 骨架 + domain/config + 夹具双读），这一步能立刻验证「契约是否可落地」；发现 §10 签名/模型有出入，回头改契约再继续，避免后期返工。

## 4. 让初级落地的支撑（先备好）

1. **代码骨架**：按 `10-implementation-contract.md` 生成 13 crate + trait/struct 签名，函数体 `todo!()`，初级只填实现。
2. **senior 先写 unsafe 核心**：`eui-et-ffi` actor + 安全 trait、`eui-android` JNI 薄层，暴露成初级可调用的安全接口。
3. **交叉编译全部走 CI**：MIPS/glibc 基线交给 `rust-*.yml` + Docker 镜像，初级只保证本机 `cargo build`。
4. **黄金夹具先行**：脱敏 legacy 数据（`tests/fixtures/legacy-data`）+ CLI `route list`/`peer`/`collect_network_infos` 的 JSON 样本，让「行为等价双跑」自动判分。

## 5. 关键风险 crate 与缓解

| crate | 风险 | 缓解 |
|---|---|---|
| `eui-et-ffi` | unsafe UB / 崩溃 / 内存泄漏 | senior 写 actor + 安全 trait；`catch_unwind`；字符串复制后立即 `free_string`；mock cdylib 全覆盖 |
| `eui-android` | JNI attach / fd / VpnService 生命周期 | senior 写 JNI 薄层；批量低频调用；fd 所有权文档化 |
| `eui-et-process` | PID 复用 / 进程树 kill / 端口竞态 | 启动时间+可执行路径校验；文件锁；原子端口分配；假进程桩测试 |
| 交叉编译 | MIPS build-std / glibc 符号 / macOS `.app.zip` 元数据 | 固定工具链+镜像；CI 自动化；macOS 必须用 `ditto` 与 `codesign` 在 macOS runner 验证 |
| `eui-service` | 量大、边界多 | 按 `08-api-contract.md` 全量表逐函数移植；每服务一测 |

## 6. 一句话结论

文档是给「团队 + 里程碑 + 复核 + CI 自动化」用的；初级从 🟢/🟡 起步安全，🔴（FFI/JNI/交叉编译/签名）必须 senior。
