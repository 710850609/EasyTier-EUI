# eui-desktop（Tauri 2 桌面壳）

> 薄壳：窗口 + 托盘 + 进程内 `eui` HTTP 服务；单个 `eui-desktop` 可执行文件即包含前端与后端（见 `docs/plans/rust/16-embed-frontend-single-binary.md`）。

## 职责（`docs/plans/rust/05-gui-desktop.md` §3）

- 托盘、单实例、自启动；
- 启动时直接链接 `eui` 库，在进程内启动 `127.0.0.1` 随机端口 HTTP 服务（内嵌前端），窗口加载该地址；不再派生 `eui serve` 子进程、不解析 stdout；
- 关闭窗口仅隐藏到托盘；「停止组网并退出」先 `POST /api/services/stop_all` 再停止 HTTP 并退出；
- base 目录显式解析不依赖 CWD：`EUI_HOME`/`EUI_BASE_DIR` > macOS Application Support > 可执行文件所在目录；`core/` 仍在外部 `<base>/core`；
- `setting.json` 的 `et_mode=ffi` 时以当前可执行文件启动隐藏子命令 `--core-host` 做进程隔离，等待端点就绪后启动 HTTP；不可用由 `compose_auto` 回退 Process；
- `window_open(url)` 桥（替换 pywebview `window.pywebview.api.window_open`，前端 `download.js` 依赖）。

## 单可执行文件打包

`tools/package/package-windows.py` 生成的桌面 zip 只包含 `eui-desktop.exe` + `README.txt` + `BUILD_INFO.txt`，
不再附带 `eui.exe` 与 `data/frontend`。`eui-desktop` 编译时启用 `eui` 的 `serve,core-host,embed-frontend` feature。

## 结构

```text
src-tauri/
  Cargo.toml        # 独立 workspace（不并入 rust/ 主线门禁）
  tauri.conf.json
  build.rs
  src/main.rs
  src/lib.rs        # run() + window_open 命令 + 单实例
  icons/            # 应用图标（ico 9 尺寸 / icns 11 chunks / png）+ macOS tray_icon.png 模板图标
```

## 构建（需工具链）

```bash
cargo install tauri-cli --locked          # 或 npm i -D @tauri-apps/cli
cd rust/apps/eui-desktop/src-tauri
cargo tauri build                          # 产出安装器（bundler 目标在 tauri.conf.json）
```

- Windows：需 WebView2 Runtime（Win10/11 自带或引导安装）。
- macOS：需 Xcode Command Line Tools；签名/公证见 `09-testing-ci.md` §5.3 secret 清单。
- Linux：本方案不提供桌面壳（默认「托盘+浏览器」或「仅浏览器」，见 `05-gui-desktop.md` §0）。

## 已完成

- [x] 进程内 `eui` HTTP 服务（`eui::serve::start_http_server`，127.0.0.1 随机端口、内嵌前端）；WebView 加载进程内地址；`RunEvent::Exit` 停止服务并回收资源。
- [x] 关闭窗口隐藏到托盘；托盘菜单（显示窗口 / 停止组网并退出 / 开机自启动 / 退出 UI）+ 左键显示窗口。
- [x] 开机自启动（Windows `HKCU\...\Run` 注册表 / macOS LaunchAgent / Linux `.desktop`）。
- [x] `window.pywebview.api.window_open(url)` 桥通过 WebView 初始化脚本注入（校验 http/https 后打开系统浏览器）。
- [x] 图标：`icon.ico`（16–256 9 尺寸）、`icon.icns`（16–1024 含 Retina/icp4-6/ic07-14）、PNG 与 macOS 单色模板托盘图标；生成脚本 `assets/generate_icons.py`。
- [x] base 目录解析不依赖 CWD 的单元测试（Windows/Linux 可执行文件目录、macOS Application Support、环境变量优先）。
- [x] `--core-host` 同文件隐藏子命令与 FFI 子进程隔离/回退 Process；单测 `cargo test --lib` 通过。
- [ ] 打包：bundler 目标（Windows NSIS/MSI、macOS `.app`/`.dmg`）、签名/公证（需证书与 CI 环境）。
- [ ] Windows 10/11 与 macOS 实机托盘/WebView 交互回归。
