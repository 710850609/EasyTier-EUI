# 07 — 飞牛 fnOS 与 OpenWrt

## 1. 飞牛 fnOS：默认 CGI，可选统一网关

现有代码里飞牛有两种形态，Rust 以 **CGI 为默认/必选入口**，Unix Socket 网关为**可选**：

| 形态 | 现有实现 | 特征 | Rust 落点 | 是否必选 |
|---|---|---|---|---|
| **CGI**（默认） | `app/ui/index.cgi` 激活 venv 后 `dispatcher.http_handle(cgi_module=True)` | 请求级进程、无跨请求内存状态、无后台线程 | `eui-http` feature `cgi`（`eui cgi`） | ✅ 必选 |
| **Unix-Socket 常驻网关**（可选） | `main_fn.py` 监听 `${TRIM_APPDEST}/app.sock`，飞牛网关校验登录态后转发 `/app/{appname}` 前缀 | 常驻进程、不占 TCP 端口、可持有状态（建议仍落盘） | `eui-http` feature `server` 的 unix 监听变体 | ⬜ 可选 |

- 关键差异：
  - CGI：严格无状态、无后台线程，长任务交独立 worker；这是默认形态，必须支持。
  - 常驻网关：可选启用；后台线程/内存缓存技术上可用，但为一致性与重启恢复，状态仍建议落盘；SSE/WebSocket 可选（前端仍以轮询为主）。
- 后端固定 `Process`，飞牛不部署 `eui core-host`、不提供 FFI。
- 配置路径/数据目录从飞牛环境变量（`TRIM_APPDEST/TRIM_PKGVAR/TRIM_SHARE_DIR/CONFIG_DIR/CORE_DIR/DATA_DIR/LOG_DIR`）解析，不在 CGI 中依赖 CWD。
- 访问层鉴权由飞牛网关处理；应用侧仍校验关键请求上下文（反代头、`X-Real-IP` 等）。
- `fn_service.py` 的开机恢复（`/proc/sys/kernel/random/boot_id` 指纹 + `fn_check.txt`）与自启/守护由飞牛生命周期脚本/服务机制启动核心。
- 可选网关的启用与打包由 `packaging/fnos` 决定；默认发布物以 CGI 为准。
- **双版本应用包**：fnOS 有两个 `.fpk`——标准版 `EasyTier-EUI` 与用户版 `EasyTier-EUI.User`（根目录 `EasyTier-EUI.User/`），二者均为**桌面 iframe CGI 应用**（`manifest` 的 `desktop_uidir`/`desktop_applaunchname` + `app/ui/config` 的 `.url` `type=iframe` + `url=/cgi/ThirdParty/.../index.cgi`），**共享同一套后端**，区别仅在：
  - `appname`：`EasyTier-EUI` vs `EasyTier-EUI.User`；
  - base_uri：`/cgi/ThirdParty/EasyTier-EUI/index.cgi` vs `/cgi/ThirdParty/EasyTier-EUI.User/index.cgi`；
  - 运行身份：用户版 `config/privilege` 的 `run-as: package`、用户名/组名 `EasyTier-EUI.User`，以及独立的 `config/resource` data-share。
  - Rust 版：`eui cgi` 的 base_uri **可配置**；两个 `.fpk` 由同一 `eui` 二进制 + 不同 `manifest`/`app/ui/config`/`base_uri` 打包产出。

## 2. OpenWrt：`mips_24kc` / `mipsel_24kc` 为一等目标

- `eui serve` 静态 musl 二进制（`eui` 最小 feature 构建）；后端固定 `Process`，不含 FFI/`core-host`，不依赖 GUI/WebKit。
- `procd` init 脚本/文件布局；配置、日志、PID 放可写数据目录；HTTP 可按需运行，`easytier-core` 由 procd/启动脚本保持。

### 2.1 包结构（含 LuCI 壳）

沿用现有 `docs/plans/openwrt-packaging-design.md` 的 `luci-app-easytier-eui` 设计，后端由 Python 换成 Rust `eui`：

```text
luci-app-easytier-eui/           # 包构建根（PKG_NAME=luci-app-easytier-eui，LUCI_PKGARCH:=all）
├─ Makefile                      # DEPENDS 去掉 python3-*，改依赖 eui + easytier-core
├─ luasrc/                       # LuCI 壳（薄壳：菜单 + 状态 + 新标签跳转）
│  ├─ controller/easytier_eui.lua
│  └─ view/easytier_eui.htm
├─ root/etc/
│  ├─ init.d/easytier-eui        # procd：启动 eui serve（0.0.0.0:15666）
│  ├─ config/easytier-eui        # UCI：host/port/enabled/log_level
│  └─ uci-defaults/99-easytier-eui
└─ frontend-dist/                # 构建时从 frontend/dist 复制
```

- 安装后：`/usr/lib/lua/luci/{controller,view}/easytier_eui.*`（LuCI 菜单「服务→易组网」+ 状态 + 新标签跳转）；`/opt/easytier-eui/{eui,frontend/}`；`/etc/init.d/easytier-eui`、`/etc/config/easytier-eui`、`/etc/easytier-eui/config/*.toml`；`/var/lib/easytier-eui/data`、`/var/log/easytier-eui`。
- Rust 版差异：procd 的 `command` 改为 `eui serve --host --port`（musl 静态），替代 `python3 main_noui.py`；OpenWrt 固定 Process 后端，`eui` 子进程调用 `easytier-core`（独立 `.ipk`，`+easytier-core`）。
- 包拆分：`EasyTier-EUI_<ver>_<arch>.ipk`（每架构 musl）+ `EasyTier-EUI-luci-app-easytier-eui_<ver>-<rev>_all.ipk`（壳 + 前端 + UCI，全架构）。
- 安装 UX：用户只需 **`opkg install luci-app-easytier-eui`**，`eui` 与 `easytier-core` 通过 `DEPENDS` **自动安装**（`+eui +easytier-core`）；单独装 `eui` 可手动 `eui serve` 运行但无 LuCI 菜单/UCI/自启；强制单独装壳（`--nodeps`）则菜单可用但后端缺失、状态显示"未运行"。
- 版本矩阵：主线支持 **24.10 ipk** 与 **25.12 apk**，最低兼容承诺 22.03；LuCI 统一使用新版客户端 JS view（不再依赖 Lua/`luci-compat`）。完整方案见 `17-openwrt-istore-packaging.md`。
- 前端资源：所有发行形态均内嵌到 `eui` 可执行文件（fnOS 标准版/用户版分别内嵌 `dist`/`dist-user`），包内不包含外置 `frontend`；详见 `16-embed-frontend-single-binary.md`。

### 2.2 已确认决策

1. LuCI 壳**保留**（薄壳：菜单 + 状态 + 新标签跳转，不嵌入 Vue UI）。
2. **拆两个包**：`EasyTier-EUI_<ver>_<arch>.ipk`（每架构 musl）+ `EasyTier-EUI-luci-app-easytier-eui_<ver>_all.ipk`（壳 + 前端 + UCI，全架构）。
3. `easytier-core` **以官方 release 支持为准，不自己构建**；OpenWrt **不内置 FFI**（固定 Process 后端，`eui` 子进程调用官方 `easytier-core`）。
4. **内存结论更新**：Rust `eui` ~17MB + 官方 `easytier-core` ~15-30MB ≈ 35-50MB，**128MB 设备可行**（Python 版 ~50-80MB 不可行）。
5. 端口 15666，UCI 可配 host/port/log_level（沿用现有设计）。
6. `mips_24kc`/`mipsel_24kc`：`eui` 仍为一等构建目标；但完整应用（含 core）以官方 core 覆盖的架构为准。

- 架构矩阵：`x86_64`、`aarch64_cortex-a53`、`arm_cortex-a7_neon-vfpv4`、`riscv64`、`loongarch64`，以及**一等目标 `mips_24kc`、`mipsel_24kc`**（正式包、发布门禁，非实验项）。
- MIPS Rust 构建：
  - 固定 nightly + `RUSTC_BOOTSTRAP=1` + `-Z build-std=std,panic_abort`；
  - musl-cross soft-float 工具链 + `libctz`，固定链接器/SDK 版本，独立 `mips` 工具链镜像；
  - 依赖尽量纯 Rust、少 C/汇编；HTTP/TLS 客户端依赖逐一验证，不兼容则替换/裁剪，不以放弃 MIPS 为解决方式。
- 发布门禁：每个发布构建 `mips_24kc`/`mipsel_24kc` 包；CI 专用 MIPS 镜像编译/打包 + QEMU 冒烟（启动、配置读写、HTTP API、静态资源、启动/停止核心桩）；发布前至少一个真实 MIPS 设备验证核心/TUN/组网与 HTTP 管理，失败阻塞发布。

## 3. Linux 打包基线与运行要求（x86_64 / aarch64 / armv7 / riscv64）

- 无头版：单一 musl（`-unknown-linux-musl`，静态）通用包，**x86_64、aarch64、armv7(armhf)、riscv64(riscv64gc)**，推荐 **musl 1.2.6+**；`EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`，`eui serve` + 浏览器，无 WebKitGTK/GTK 依赖，不依赖构建机 glibc。
- 桌面版：**x86_64、aarch64、riscv64**，`EasyTier-EUI-linux-<arch>-<ver>.tar.gz`（`eui-desktop` + `core/`），固定 `ubuntu:22.04`（glibc 2.35）基线并强制校验最高 `GLIBC_* <= 2.35`：x86_64/aarch64 在对应架构镜像内原生构建，riscv64 在 x86_64 镜像内使用固定 Ubuntu 22.04 riscv64 sysroot 交叉编译；不发布 deb/rpm/AppImage；运行系统需已有 GTK3 / WebKitGTK 4.1（>=2.40）/ libsoup3（Ubuntu 22.04+、Debian 12+ 等）。Debian 10（glibc 2.28，无 WebKitGTK 4.1）仅使用无头 musl 包 + 浏览器。
- 资产键：Linux 桌面 `linux-<arch>`，无头 `linux-headless-<arch>`（兼容旧 `linux-musl-<arch>`）；详见 `tools/package/README.md`。

## 4. 验收

- 飞牛：CGI（默认）+ 可选网关同请求集响应一致；`index.cgi` 必选 + `app.sock` 可选冒烟；开机恢复。
- OpenWrt：mips/mipsel QEMU + 真机；Linux 无头 musl 静态产物无 glibc/GTK 动态依赖；Linux 桌面在固定 Ubuntu 22.04 镜像校验符号 <= 2.35 并回环解压校验 tar.gz。
