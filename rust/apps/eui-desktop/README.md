# eui-desktop（Tauri 2 桌面壳）

> 薄壳：窗口 + 托盘 + 进程内 `eui` HTTP 服务；单个 `eui-desktop` 可执行文件即包含前端与后端（见 `docs/plans/rust/16-embed-frontend-single-binary.md`）。

## 职责（`docs/plans/rust/05-gui-desktop.md` §3）

- 托盘、单实例；
- 启动时直接链接 `eui` 库，在进程内启动 `127.0.0.1:5666` HTTP 服务（内嵌前端；可用 `EUI_DESKTOP_HTTP_PORT` 覆写，固定端口被占用时自动回退随机端口），窗口加载该地址；不再派生 `eui serve` 子进程、不解析 stdout；
- 关闭窗口仅隐藏到托盘；「停止组网并退出」先 `POST /api/services/stop_all` 再停止 HTTP 并退出；
- base 目录显式解析不依赖 CWD：`EUI_HOME`/`EUI_BASE_DIR` > macOS Application Support > 可执行文件所在目录；
  `<base>/core` 仍为用户可写/可切换的 core 目录；macOS 桌面端在 `<base>/core` 缺失时回退读取 `.app/Contents/Resources/core` 内随包内置的 core；
- `setting.json` 的 `et_mode=ffi` 时以当前可执行文件启动隐藏子命令 `--core-host` 做进程隔离，等待端点就绪后启动 HTTP；不可用由 `compose_auto` 回退 Process；
- `window_open(url)` 桥（替换 pywebview `window.pywebview.api.window_open`，前端 `download.js` 依赖）。

## 访问地址与终端二维码

- 启动时默认监听 `127.0.0.1:5666`；日志会输出实际访问地址，并在终端打印二维码（使用第 1 个地址生成）。
- 默认端口被占用时自动回退到系统分配的随机端口，保证桌面界面可正常启动。
- 可选环境变量：
  - `EUI_DESKTOP_HTTP_PORT=5666`：覆盖固定端口（设为 `0` 表示始终随机端口；非法值会记警告并回退默认 `5666`）；
  - `EUI_DESKTOP_HTTP_HOST=0.0.0.0`：开放局域网访问，移动设备可扫描二维码访问；注意设置访问密码并放行防火墙。
- 无头 `eui serve` 同样会在日志输出访问地址和二维码，使用 `eui.toml [server]` 或 `EUI_HOST` / `EUI_PORT` 配置监听地址和端口。
  无图形界面/SSH 终端中扫描二维码时，手机需要与运行设备处于同一局域网，且监听地址不能是 `127.0.0.1`。

## 单可执行文件打包

正式桌面产物由 `tools/package/package-desktop.py` 生成：

- Windows x64：`EasyTier-EUI-windows-x86_64-<ver>.zip`，内含 `EasyTier-EUI/eui-desktop.exe` +
  `EasyTier-EUI/core/`（按 `EUI_ET_VERSION` 下载的 `easytier-core.exe` / `easytier-cli.exe` 及 Packet/wintun/WinDivert 运行依赖）+
  `README.txt` + `BUILD_INFO.txt`，不附带 `eui.exe` 与 `data/frontend`（不再发布 NSIS/MSI）；`BUILD_INFO` 标注
  `product_variant=desktop`、`eui_core=bundled`。
- macOS arm64/x64：`EasyTier-EUI-macos-<arm64|x64>-<ver>.zip`，顶层 `EasyTier-EUI.app` + `README.txt`（含 Gatekeeper 手动允许说明），内置 core 通过 Tauri
  `bundle.resources` 放入 `Contents/Resources/core/`；使用 `ditto -c -k --keepParent --sequesterRsrc` 打包并回环解压校验
  可执行位、内置 core 与 `codesign --verify --deep --strict`（不再发布 DMG）。无 Apple 签名凭据时自动 ad-hoc 签名
  （`signing=unsigned-preview`）。
- Linux x86_64 / aarch64 / riscv64：`EasyTier-EUI-linux-<arch>-<ver>.tar.gz`，顶层 `EasyTier-EUI/`，内含
  `eui-desktop` + `core/` + `README.txt` + `BUILD_INFO.txt`；固定在 `ubuntu:22.04`（glibc 2.35）基线构建
  （x86_64/aarch64 原生架构构建，aarch64 需 arm64 主机/runner；riscv64 用固定 Ubuntu 22.04 riscv64 sysroot
  在 x86_64 交叉编译），
  二进制最高只引用 `GLIBC_2.35`（打包脚本强制校验，构建环境 glibc 不是 2.35 时拒绝构建），不再发布 deb/rpm/AppImage。
  目标系统需已有 GTK3、WebKitGTK 4.1（>= 2.40）、libsoup3（如 Ubuntu 22.04+、Debian 12+）；Debian 10（glibc 2.28）
  请使用 Linux 无头 musl 静态包 + 浏览器。详见 `tools/package/README.md`。
- 打包默认按 `et_version` 下载对应平台 core；`--et-core-dir` / `--et-zip` 可复用本地缓存，`--skip-et-core` 可显式关闭内置。
  Windows/Linux 自更新替换主程序时会同步内置 `core/`；macOS 整包替换 `.app` 自动更新包内 core。

`eui-desktop` 编译时启用 `eui` 的 `serve,core-host,embed-frontend,desktop` feature（`desktop` 编译期内嵌
`product_variant=desktop`，自更新据此选择桌面资产 `linux-<arch>` / `windows-<arch>` / `macos-<arch>`）。
Windows/macOS/Linux 均只通过桌面脚本产出桌面产物；Linux 无头版由 `package-linux.py` 单独产出。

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

- Windows：需 WebView2 Runtime（Win10/11 自带或引导安装）；若 WebView2 缺失或 WebView 创建失败，桌面壳会自动保留托盘并改用系统默认浏览器打开界面（也可设置 `EUI_DESKTOP_BROWSER_FALLBACK=1` 强制使用浏览器模式）。
- macOS：需 Xcode Command Line Tools；签名/公证见 `09-testing-ci.md` §5.3 secret 清单。
- Linux：需 GTK3、WebKitGTK 4.1（>= 2.40）、libsoup3；本地桌面构建请在固定 Ubuntu 22.04（glibc 2.35）镜像中执行：
  `bash tools/ci/run-linux-desktop-2204.sh --target x86_64-unknown-linux-gnu ...`、
  `--target aarch64-unknown-linux-gnu`（需 arm64 主机/runner）或
  `--target riscv64gc-unknown-linux-gnu`（x86_64 交叉编译，自动使用 riscv64 sysroot 镜像，见 `tools/package/README.md`）。

## 已完成

- [x] 进程内 `eui` HTTP 服务（`eui::serve::start_http_server`，默认 127.0.0.1:5666、固定端口冲突回退随机端口、内嵌前端）；WebView 加载进程内地址；`RunEvent::Exit` 停止服务并回收资源。
- [x] 关闭窗口隐藏到托盘；托盘菜单（打开界面 / 停止组网并退出 / 退出 UI）+ 左键打开界面。
- [x] WebView2 缺失或 WebView 窗口创建失败时自动回退为系统托盘 + 默认浏览器模式，托盘“打开界面”会重新打开浏览器；支持 `EUI_DESKTOP_BROWSER_FALLBACK=1` 强制浏览器模式。
- [x] 已移除旧版托盘/用户会话级开机自启动菜单与注册代码，启动时清理旧版遗留项；桌面端仅在 STUN 页提供系统级开机自启（`eui-boot-agent`，见 `docs/plans/rust/18-boot-agent-autostart.md`），不再自动启动桌面 UI。
- [x] `window.pywebview.api.window_open(url)` 桥通过 WebView 初始化脚本注入（校验 http/https 后打开系统浏览器）。
- [x] 图标：`icon.ico`（16–256 9 尺寸）、`icon.icns`（16–1024 含 Retina/icp4-6/ic07-14）、PNG 与 macOS 单色模板托盘图标；生成脚本 `assets/generate_icons.py`。
- [x] base 目录解析不依赖 CWD 的单元测试（Windows/Linux 可执行文件目录、macOS Application Support、环境变量优先）。
- [x] `--core-host` 同文件隐藏子命令与 FFI 子进程隔离/回退 Process；单测 `cargo test --lib` 通过。
- [x] 打包：`package-desktop.py` 产出 Windows 桌面绿化 zip、macOS `.app.zip`（`ditto` 打包/回验、自更新整包替换）与 Linux x86_64/aarch64/riscv64 绿色 `tar.gz`（glibc 2.35 基线校验 + 回环校验）。
- [ ] 签名/公证正式凭据（`APPLE_*` / `TAURI_WINDOWS_CERTIFICATE_THUMBPRINT`）与 Windows 10/11、macOS 实机托盘/WebView 交互回归（含 macOS 自更新整包替换）。
