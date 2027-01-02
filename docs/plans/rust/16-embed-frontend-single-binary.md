# 16 — 前端内嵌与桌面端单可执行文件设计

> 日期：2026-12-25
> 状态：已确认方案，进入实施与验收
> 关联：`05-gui-desktop.md`（桌面壳职责）、`07-fnos-openwrt.md`（平台差异）、`09-testing-ci.md`（测试/CI）、`10-implementation-contract.md`（契约）

## 1. 目标

### 1.1 前端内嵌

除 fnOS 外，所有发行形态把 `frontend/dist` 编译进可执行文件：

| 平台 / 产物 | 前端来源 | 是否保留外置 `data/frontend` | 说明 |
|---|---|---|---|
| Windows 桌面 `eui-desktop.exe` | 内嵌 | 否 | 单可执行文件，不再附带 `eui.exe`；唯一 Windows 产物 |
| macOS 桌面 `.app` | 内嵌 | 否 | 唯一 macOS 产物（`.app.zip`）；不提供 headless 包 |
| Linux 无头 musl `eui` | 内嵌 | 否 | 单一 musl 静态通用包，无 WebKit/GTK 依赖；无界面，浏览器访问 |
| Linux 桌面 `eui-desktop` | 内嵌 | 否 | x86_64/aarch64/riscv64 绿色 tar.gz；固定 Ubuntu 22.04（glibc 2.35）基线，需 GTK3 / WebKitGTK 4.1 / libsoup3 |
| OpenWrt / iStoreOS `eui` | 内嵌 | 否 | ipk/apk 只装二进制与 init/config，不复制前端目录 |
| Android APK | APK assets（现状） | 由 Kotlin 解包到应用私有目录 | 本轮不改动 Android 资源交付方式 |
| fnOS `.fpk` | 内嵌（标准版 `dist` / 用户版 `dist-user` 分别编译） | 否 | 不再打包 `app/frontend`；旧版未启用内嵌 feature 的包仍可回退外置 `app/frontend` |

### 1.2 桌面端单可执行文件

- `eui-desktop` 直接链接共享 `eui` 库，进程内启动 `127.0.0.1` 随机端口的 HTTP 服务。
- 不再 `spawn eui serve`、不再解析 stdout 的 `eui serve listening on ...`。
- WebView 加载进程内服务地址；退出/「停止组网并退出」时直接停止 HTTP 服务并回收资源。
- 保留独立 `eui` headless 二进制给 Linux 服务器/路由器、OpenWrt、fnOS；Android 使用独立 `libeui_android.so`；Windows/macOS 仅提供桌面壳，不提供 headless 包；Linux 同时提供桌面绿色 tar.gz（x86_64）与四架构单一 musl 静态无头包。
- 不把 Tauri 编进 `eui` 主二进制，避免服务端/交叉编译背负 Tauri/WebKit 依赖。
- 桌面端 FFI 模式保留进程隔离：桌面可执行文件支持隐藏子命令 `--core-host`，由桌面壳按设置启动同文件子进程；未启动/端点不可用时仍回退 Process 后端。

## 2. 详细设计

### 2.1 `eui-http` 静态资源模型

新增 `FrontendSource`：

```rust
pub enum FrontendSource {
    Disk(PathBuf),
    Embedded,
}
```

`Dispatcher` 从持有 `frontend_dir: PathBuf` 调整为持有 `FrontendSource`，保留现有 `Dispatcher::new(frontend_dir, base_uri, handler)` 作为磁盘构造器（Android、测试、显式目录兼容），新增：

```rust
Dispatcher::with_frontend(FrontendSource, base_uri, handler)
```

静态响应解析顺序：

1. `FrontendSource::Disk(dir)`：沿用 `resolve_static`（拒绝 `..`、canonicalize 后必须位于目录内、必须为文件）。
2. `FrontendSource::Embedded`：按规范化 resource 在编译期生成的资源表中精确查找；资源表 key 使用 `/` 分隔相对路径，拒绝 `..`。

`Response::Body` 增加字节响应类型：

```rust
pub struct BytesBody {
    pub data: Cow<'static, [u8]>,
    pub mime_type: Option<String>,
    pub download_name: Option<String>,
    pub cache_control: Option<String>,
}
```

- `http_wire::write_response`：`Content-Type` 缺省按 resource/扩展名走 `mime_for`，写入 `Content-Disposition`（如需）、`Cache-Control`、`Content-Length`，正文直接写出字节。
- `cgi::finalize_headers` / `write_cgi`：同步支持 `Body::Bytes`，保证 HTTP 与 CGI（含飞牛外置模式）语义一致。
- 缓存策略沿用 `static_files::cache_header`：`html` → `no-cache`；`js/css/图片/字体` → `public, max-age=31536000, immutable`；其余无缓存头。

### 2.2 编译期内嵌实现

`eui-http` 新增 feature `embed-frontend` 与 `build.rs`：

1. 定位前端目录：`EUI_FRONTEND_DIST`（打包脚本显式传入）优先，否则默认仓库根 `frontend/dist`。
2. 递归扫描目录，按 POSIX 相对路径排序，生成 `$OUT_DIR/embedded_frontend.rs`：
   - `pub static EMBEDDED_FRONTEND: &[(&str, &[u8])] = &[ ... include_bytes!(r#"..."#) ... ];`
   - `pub fn lookup(resource: &str) -> Option<&'static [u8]>`（拒绝空路径/`..`/反斜杠）。
   - `pub const EMBEDDED_FRONTEND_FILE_COUNT: usize`，便于测试断言。
3. 缺少 `frontend/dist/index.html` 时：
   - 普通开发/CI 构建（未设置 `EUI_REQUIRE_FRONTEND_EMBED=1`）：生成空表并输出 `cargo:warning=...`，允许 workspace 全 feature 编译；
   - 发行打包（`EUI_REQUIRE_FRONTEND_EMBED=1`）：`build.rs` 直接失败，避免发布“空内嵌”二进制。
4. 输出 `cargo:rerun-if-changed=frontend/dist` 与 `cargo:rerun-if-env-changed=...`，前端重新构建后可正确重编。

### 2.3 前端来源选择（运行时）

在 `eui` 共享库中集中实现：

```rust
pub fn resolve_frontend_source(layout: &Layout) -> FrontendSource
```

规则（按优先级）：

1. 显式设置且非空的 `EUI_FRONTEND_DIR` → `Disk(该目录)`（浏览器/排障/临时替换资源）。
2. 编译启用 `embed-frontend` 且内嵌表非空 → `Embedded`（fnOS 新包同样内嵌）。
3. `eui_platform::env::is_fn_system()` → `Disk(layout.frontend_dir())`（旧版 fnOS 外置包兼容）。
4. 其他（未启用内嵌 feature 的开发/旧包）→ `Disk(layout.frontend_dir())`。

这样旧版本残留的 `data/frontend` 不会覆盖新版内嵌资源；只有用户显式指定 `EUI_FRONTEND_DIR` 或旧版 fnOS 包才读磁盘。

### 2.4 共享 `eui` serve 库

将 `rust/apps/eui/src/main.rs` 中的启动逻辑抽到 `rust/apps/eui/src/serve.rs`（feature `serve`）与 `rust/apps/eui/src/core_host.rs`（feature `core-host`）：

- `pub fn layout_from_env() -> Layout`
  - fnOS/Android 走 `PlatformPaths::from_current_env()`；
  - 其他：`resolve_base_dir()` 优先级 `EUI_HOME` > `EUI_BASE_DIR` > 可执行文件所在目录 > `.`。
- `pub fn build_dispatcher(layout: &Layout, base_uri: &str) -> Result<Dispatcher, CoreError>`
  - 组合 `compose_auto` + `ActionRouter` + `resolve_frontend_source`。
- `pub struct RunningServer { pub addr: SocketAddr, shutdown: ServerShutdown, _lock: Option<SingleInstanceGuard> }`
- `pub struct ServeOptions { host, port, https, acquire_lock, recover_tasks, ... }`
- `pub fn start_http_server(layout: Layout, options: ServeOptions) -> Result<RunningServer, String>`
  - 创建 data 目录、日志初始化（由调用方控制）、恢复中断任务；
  - 按 options 获取单实例锁（CLI `serve` 启用；桌面壳由 Tauri 单实例插件负责，不抢 headless 锁）；
  - 按需生成/加载 HTTPS 证书；
  - `HttpServer::start_managed` 返回实际监听地址与 `ServerShutdown`；
  - `RunningServer` Drop 时停止 accept 线程并释放端口。
- `pub fn run_serve_cli() -> ExitCode`：保持原 `eui serve` 行为（含 Unix Socket 网关、信号等待、stdout 打印 `eui serve listening on <addr>`）。
- `pub fn run_core_host(...) -> Result<(), String>`：供 `eui core-host` 与 `eui-desktop --core-host` 共用。
- `eui` 新增 feature：`embed-frontend = ["eui-http?/embed-frontend"]`。
- `main.rs` 只做参数分发与退出码转换，不再承载业务启动细节。

### 2.5 桌面端改造

`rust/apps/eui-desktop/src-tauri/Cargo.toml` 增加 path 依赖：

```toml
eui = { path = "../eui", default-features = false, features = ["serve", "core-host", "embed-frontend", "desktop"] }
```

其中 `desktop` feature 由 `eui-service` 定义并透传，在编译期内嵌 `product_variant=desktop`，自更新据此选择桌面资产。

桌面壳改动：

1. **base 目录显式解析**（不依赖 CWD）：
   - `EUI_HOME` / `EUI_BASE_DIR` 显式设置时优先；
   - macOS：`$HOME/Library/Application Support/EasyTier-EUI`；
   - Windows/Linux 便携模式：当前可执行文件所在目录；
   - `core/` 默认位于 `<base>/core`；桌面打包按 `EUI_ET_VERSION` 随包内置 `easytier-core` / `easytier-cli`
     （Windows/Linux 位于包内 `core/`，macOS 位于 `.app/Contents/Resources/core/`，当 `<base>/core` 无 core 时回退读取）。
2. **进程内 HTTP**：
   - 使用 `eui::serve::start_http_server`，固定 `127.0.0.1:0`（随机端口）、纯 HTTP（WebView 本地环回）、不获取 headless 单实例锁；
   - 拿到实际 `SocketAddr` 后构造 `http://<addr>/` 作为 WebView 初始 URL；
   - 启动失败时记录错误并回退旧地址提示（不再伪造成功子进程）。
3. **生命周期**：
   - `ServerState` 持有 `Mutex<Option<RunningServer>>` 与可选的 core-host 子进程；
   - 关闭窗口仅隐藏；「退出 UI」停止 HTTP 并退出；「停止组网并退出」先 POST `/api/services/stop_all`，再停止 HTTP，再退出；
   - `RunEvent::Exit` 兜底停止服务与子进程。
4. **FFI 隔离**：
   - `eui_desktop_lib::run()` 最前检测隐藏参数 `--core-host`：构造桌面 base 布局并调用 `eui::core_host::run_core_host`，不初始化 Tauri；
   - 正常启动时若 `setting.json.et_mode == "ffi"`，以当前可执行文件启动 `--core-host` 子进程（继承 `EUI_BASE_DIR` / `EUI_HOME`），等待端点可用（短超时），再启动进程内 HTTP；宿主不可用由 `compose_auto` 回退 Process；
   - 退出时回收 core-host 子进程。
5. 移除 `spawn_eui_serve`、`find_eui_binary`、`parse_listen_addr` 等子进程/stdout 逻辑；保留 `window_open` 桥与托盘逻辑（旧版用户会话级自启动已移除）。

### 2.6 打包脚本与 CI

- 各脚本 features 默认值：
  - `package-desktop.py`（Windows/macOS/Linux 桌面唯一产物）：`serve,core-host,embed-frontend,desktop`
  - `package-linux.py`：`serve,embed-frontend`
  - `package-openwrt.py`：`serve,embed-frontend`
  - `package-fnos.py`：保持 `cgi`（不内嵌前端，继续外置）
- 打包脚本在 cargo 构建前调用 `ensure_frontend` 并注入 `EUI_FRONTEND_DIST` 与 `EUI_REQUIRE_FRONTEND_EMBED=1`。
- 产物布局去掉外置 `data/frontend`：
  - Windows 桌面绿化 zip（`EasyTier-EUI-windows-x86_64-<ver>.zip`，唯一 Windows 发布产物）：`EasyTier-EUI/eui-desktop.exe` + `EasyTier-EUI/core/`（`easytier-core.exe` / `easytier-cli.exe` 及运行依赖）+ `README.txt` + `BUILD_INFO.txt`（不再带 `eui.exe` 与 `data/frontend`）；
  - macOS 桌面 zip（`EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`，唯一 macOS 发布产物）：顶层 `EasyTier-EUI.app`，内置 `Contents/Resources/core/`（`ditto` 打包，保留可执行位/符号链接/签名）；
  - Linux 无头 tar.gz（4 架构单一 musl 静态包）：`EasyTier-EUI-linux-headless-<x86_64|aarch64|armv7|riscv64>-<ver>.tar.gz`，内含 `eui` + `core/`（`easytier-core` / `easytier-cli`）+ `eui.toml.example` + `README.txt` + `BUILD_INFO.txt`；
  - Linux 桌面 tar.gz（x86_64 / aarch64 / riscv64）：`EasyTier-EUI-linux-<arch>-<ver>.tar.gz`，顶层 `EasyTier-EUI/`，内含 `eui-desktop` + `core/` + `README.txt` + `BUILD_INFO.txt`（固定 Ubuntu 22.04 / glibc 2.35 基线，需 GTK3 / WebKitGTK 4.1 / libsoup3；riscv64 使用固定 riscv64 sysroot 在 x86_64 交叉编译）；
  - OpenWrt ipk：`/opt/easytier-eui/eui` + init/config/core 目录，无前端目录；默认按 `EUI_ET_VERSION` 内置 `core/easytier-core` / `core/easytier-cli`，`--skip-et-core` / `EUI_BUNDLE_CORE=0` 保留外部 `easytier-core` 依赖模式。
- `rust-build.yml` 各作业先下载 `frontend-dist` 再执行打包脚本；`rust-ci.yml` quick-gate 构建前端后跑 `cargo test --workspace --all-features`，使内嵌单测覆盖真实 `frontend/dist`。
- `rust-mips.yml` 在 `cargo build` 前构建前端，并传 `EUI_FRONTEND_DIST`、`EUI_REQUIRE_FRONTEND_EMBED=1` 与 `--features serve,embed-frontend`。

## 3. 实施步骤

1. 文档先行：落地本文件并通过评审口径确认。
2. `eui-http`：新增 `BytesBody` / `FrontendSource` / `embed-frontend` / `build.rs` / 静态与 transport 支持及单测。
3. `eui`：新增 `serve.rs`、`core_host.rs`，`main.rs` 改为薄入口；补齐 `resolve_base_dir` 与前端来源选择测试。
4. `eui-desktop`：接入 `eui` path 依赖，改为进程内服务、显式 base 目录、`--core-host` 隔离与生命周期清理；更新 README。
5. 打包脚本：更新 `package_common.py`、`package-desktop.py`、`package-linux.py`、`package-openwrt.py` 与 README/模板；Windows/macOS 已移除本地 headless 开发包脚本，仅保留 `package-desktop.py`；Linux 桌面由 `package-desktop.py` 产出，无头由 `package-linux.py` 产出；fnOS 已改为内嵌前端。
6. Workflows：更新 `rust-ci.yml`、`rust-build.yml`、`rust-mips.yml`；确保前端覆盖全部 embedding 构建。
7. 本地验证、重打产物与文档回填。

## 4. 测试计划

### 4.1 自动化单测

| 范围 | 用例 | 断言 |
|---|---|---|
| `eui-http` 静态字节响应 | `embedded_frontend_serves_index_without_disk` | 启用 `embed-frontend` 且前端存在时，`FrontendSource::Embedded` 返回 `index.html`，`Content-Type: text/html; charset=utf-8`、`Cache-Control: no-cache`、`Content-Length` 正确 |
| `eui-http` 资源查找 | `embedded_lookup_rejects_traversal_and_backslash` | `..`、`\`、不存在资源返回 None/404 |
| `eui-http` CGI | `bytes_body_headers_and_payload` | `write_cgi` 输出字节正文、Content-Type/缓存头/长度 |
| `eui-http` HTTP wire | `serves_embedded_bytes_over_wire` | 内存流响应与磁盘响应头/正文一致 |
| `eui` 前端源 | `frontend_source_prefers_explicit_env` / `embedded_default` / `fnos_disk` | 优先级与规则 1–4 一致（可用纯函数参数化测试避免改全局环境） |
| `eui` serve 库 | `start_http_server_binds_random_port_and_stops` | 进程内启动随机端口、请求 `/` 返回内嵌首页、`RunningServer` 释放后可重新绑定端口 |
| `eui-desktop` | `resolves_portable_base_dir_without_cwd` | 纯函数解析 base 目录：环境变量优先、Windows/Linux 可执行文件目录、macOS Application Support |
| `eui-desktop` | `validates_external_urls` / `launch_url` | 保留原有 URL 安全断言 |
| 打包脚本 | `py_compile` + 产物清单断言 | 各 zip/tar/ipk 不含 `data/frontend`（fnOS 除外），桌面 zip 仅一个 exe |

### 4.2 构建与二进制检查

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`
- `cargo test --workspace --all-features --offline`
- `eui` 各 feature 独立 `cargo check`：`serve`、`cgi`、`core-host`、`desktop`、`serve,embed-frontend`（`win7` feature 已移除）
- 如环境允许：`eui-desktop` `cargo test --lib` / `cargo check`（离线）
- 生成的 `eui` / `eui-desktop` 可执行文件包含前端标记字符串（如 `index.html` 内容片段）或去掉 `data/frontend` 后能正常提供 `/` 与静态资源。

### 4.3 冒烟

- Linux musl `eui serve`：目录中只有 `eui`，请求 `/`、JS/CSS 资源返回 200；设置 `EUI_FRONTEND_DIR` 指向覆盖目录时返回覆盖内容。
- Windows desktop：确认 zip 中不再含 `eui.exe` 与 `data/frontend`；本地具备 Tauri 构建环境时验证 `eui-desktop.exe` 启动、WebView 加载随机端口、托盘退出释放监听。
- macOS desktop：在 macOS runner 上验证 `EasyTier-EUI.app` 顶层结构、可执行位、符号链接、`codesign --verify --deep --strict` 与 `ditto` 回环解压。
- fnOS `.fpk`：仍保留 `app/frontend`，`smoke-fnos-fpk.sh` 通过。

## 5. 验收标准

- [ ] `eui-http` `embed-frontend` 在 debug/release 均可编译，缺少前端且未要求内嵌时给出明确 warning，打包时缺前端直接失败。
- [ ] 除 fnOS、Android 外，发行产物中不再包含外置 `data/frontend`；对应可执行文件在空目录启动仍能提供完整前端。
- [ ] 显式 `EUI_FRONTEND_DIR` 覆盖内嵌；fnOS 固定读取外置 `app/frontend`；旧 `data/frontend` 不覆盖新版内嵌资源。
- [ ] Windows 桌面 zip 仅包含单个 `eui-desktop.exe`（加说明/构建信息），不依赖同目录 `eui.exe`。
- [ ] 桌面端进程内 HTTP 可用 `ServerShutdown` 干净退出，端口可立即重新绑定；无子进程 stdout 解析路径。
- [ ] 桌面端 base 目录不依赖 CWD；Windows/Linux 为可执行文件目录，macOS 为应用数据目录；`core/` 外部目录。
- [ ] 桌面端 FFI 模式具备 `--core-host` 同文件子进程隔离路径并能回退 Process。
- [ ] workspace fmt/clippy/test 全绿；打包脚本语法检查与生成产物结构校验通过；文档与验收清单已同步。
