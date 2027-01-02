# 17 — OpenWrt / ImmortalWrt / iStoreOS 打包设计（Rust 版）

> 日期：2026-12-25
> 状态：包源码、本地 ipk 脚本与静态校验已落地；24.10/25.12 SDK 实跑与真机验证待 CI/外部环境
> 关联：`openwrt-packaging-design.md`（早期 Python 版设计）、`07-fnos-openwrt.md`、`16-embed-frontend-single-binary.md`

## 1. 版本与支持矩阵（截至 2026-12）

| 发行版 | 当前稳定 | 仍在维护的旧稳定 | 包格式 | 本仓库定位 |
|---|---|---|---|---|
| OpenWrt | 25.12.7（2026-12-20） | 24.10.8（2026-07-24，有限维护） | 25.12 = apk；24.10 = ipk | 主线必测/必发 24.10 ipk + 25.12 apk |
| ImmortalWrt | 25.12.2 | 24.10.7 | 25.12 = apk；24.10 = ipk | 复用同一份源码与 Makefile，按 SDK 产两种包 |
| iStoreOS | 固件覆盖 21.02～25.12.6 | 24.10 存量较大 | 24.10 及以前 ipk；25.12 切 apk | 24.10 ipk / 25.12 apk 走标准包；iStore app-hub 提交源码 + meta |
| 历史版本 | 23.05 / 22.03 / 21.02 已归档/EOL | — | ipk | 代码保持 JS 兼容；最低兼容承诺 **22.03**，21.02 及以下不列入正式支持矩阵 |

- 主线必测/必发：**24.10（ipk）** 与 **25.12（apk）**。
- 架构：至少 `x86_64`、`aarch64`；沿用既有扩展架构表（armv7/riscv64/loongarch64/mips/mipsel），MIPS 继续作为一等编译目标。
- 同一份 `openwrt/` 源码通过对应版本 SDK 分别产出 `.ipk` / `.apk`，不维护两套源码。
- 不内置 FFI：OpenWrt 固定 Process 后端，`eui` 调用 `easytier-core` / `easytier-cli`。
- 默认打包内置 `easytier-core` / `easytier-cli` 到 `/opt/easytier-eui/core/`（版本跟随 `EUI_ET_VERSION`）；仍保留 `--skip-et-core` / `EUI_BUNDLE_CORE=0` 生成依赖外部 `easytier-core` 包的精简变体。

## 2. 包拆分与归属

### 2.1 三个标准包目录

```text
openwrt/
├── eui/                              # 服务/后端包（每架构）
│   ├── Makefile
│   └── files/
│       ├── easytier-eui.init         # procd 启动脚本
│       └── easytier-eui.config       # UCI 默认配置（唯一归属）
├── luci-app-easytier-eui/            # LuCI 客户端 JS view 包（LUCI_PKGARCH:=all）
│   ├── Makefile
│   ├── htdocs/luci-static/resources/view/easytier-eui.js
│   └── root/
│       ├── usr/share/luci/menu.d/luci-app-easytier-eui.json
│       └── usr/share/rpcd/acl.d/luci-app-easytier-eui.json
├── easytier-core/                    # 可选：从源码构建 core/cli 的 feed 包（见 §4）
│   └── Makefile
├── meta.mk                           # 随仓库携带的 iStore meta.mk（供本地/SDK 构建元包）
└── istore/
    └── app-meta-easytier-eui/        # iStore 软件中心元包（不装应用清单/注册链接）
        ├── Makefile                  # META_* + include ../../meta.mk
        ├── config.sh                 # iStore 自动配置钩子
        └── logo.png                  # 软件中心图标
```

iStore app-hub 聚合结构（提交到 `istoreos/istoreos-app-hub` 时）：

```text
apps/easytier-eui/
├── eui/
├── luci-app-easytier-eui/
└── app-meta-easytier-eui/
```

### 2.2 包职责与依赖

| 包 | 内容 | 依赖 | 说明 |
|---|---|---|---|
| `eui` | `/opt/easytier-eui/eui`（内嵌前端）、`/opt/easytier-eui/core/{easytier-core,easytier-cli}`（默认内置）、`/etc/init.d/easytier-eui`、`/etc/config/easytier-eui` | `+libc`；`EUI_BUNDLE_CORE=0` 时 `+easytier-core` | 唯一拥有 init/config；`conffiles` 只在此包声明；内置文件存在时优先于系统 `/usr/bin` |
| `luci-app-easytier-eui` | `menu.d`、`acl.d`、JS view | `luci-base`、`eui` | `LUCI_PKGARCH:=all`；不再依赖 `luci-compat`，无 Lua 文件 |
| `easytier-core` | `/usr/bin/easytier-core`、`/usr/bin/easytier-cli` | 标准 OpenWrt 工具链 | 外部模式可选包；来源为本 feed 构建或上游已有同名包；`eui` init 在 `/opt/easytier-eui/core/` 不存在真实文件时建立软链接到系统二进制 |
| `app-meta-easytier-eui` | `META_*` 元数据、软件中心图标、`config.sh` | `+eui +luci-app-easytier-eui` | 不安装应用清单、不注册链接、不复制运行包资产 |

- 修复早期脚本在 `eui` 与 `luci-app-easytier-eui` 两个包中重复声明 `/etc/config/easytier-eui` 的问题：**仅 `eui` 拥有 init/config**。
- LuCI 包提供菜单、全屏内嵌展示（iframe `/cgi-bin/easytier-eui/`）；`eui` 包安装 `/www/cgi-bin/easytier-eui` CGI 入口（无 `.cgi` 后缀），exec `eui cgi-proxy` 将请求轻量转发到 UDS，并由 postinst 通过 uhttpd Basic Auth 保护该路径。
- 安装 UX：`opkg install luci-app-easytier-eui` 或 `apk add luci-app-easytier-eui` 自动带入 `eui`；默认内置核心包安装后即可使用。外部精简包（`--skip-et-core` / `EUI_BUNDLE_CORE=0`）依赖 `easytier-core`，`eui` 启动时若 `/opt/easytier-eui/core/` 无真实文件则链接 `/usr/bin/easytier-core` 与 `/usr/bin/easytier-cli`。

### 2.3 安装后文件布局

```text
/opt/easytier-eui/eui              # 内嵌前端，No data/frontend
/opt/easytier-eui/core/            # 外部 core/cli（打包内置或指向 /usr/bin 的链接）
/opt/easytier-eui/data/            # 运行数据
/opt/easytier-eui/logs/
/opt/easytier-eui/config/
/etc/init.d/easytier-eui            # 0755
/etc/config/easytier-eui            # 0644, conffiles
/usr/lib/lua/luci/...               # 旧版 Lua 目录不再写入
/usr/share/luci/menu.d/luci-app-easytier-eui.json
/usr/share/rpcd/acl.d/luci-app-easytier-eui.json
/www/luci-static/resources/view/easytier-eui.js
```

## 3. LuCI 客户端 JS view

- 使用新版客户端 JS view（OpenWrt 22.03–25.12 通用），只依赖稳定 API：
  - `view.extend({ load, render, handleSaveApply, handleSave, handleReset })`
  - `require ui`、`require view`、`require fs`、`require poll`
- 不再使用 `luci-compat`、Lua controller/view、`template(...)`、ucode 或主题私有内部接口。
- 页面行为：
  1. `load()` 读取 `/etc/config/easytier-eui` 解析 `enabled`、`port`、`host`，并调用 `fs.exec('/etc/init.d/easytier-eui', ['running'])` 获取运行状态；
  2. `render()` 展示服务状态、访问地址与「打开管理界面」按钮（`window.open('http://' + hostname + ':' + port + '/', '_blank')`），提示可在 UCI 中修改端口；
  3. `poll.add()` 周期刷新运行状态；
  4. 不通过 LuCI 写入组网配置，组网配置仍在 EasyTier-EUI 自己的 Web 界面完成。
- `menu.d` 注册 `admin/services/easytier-eui`，`acl.d` 仅开放 `/etc/config/easytier-eui` 读取、`/etc/init.d/easytier-eui` 执行与必要 ubus 只读权限。
- Makefile：`LUCI_DEPENDS:=+luci-base +eui`、`LUCI_PKGARCH:=all`，`Build/Compile` 为空（纯资源包）。

## 4. 依赖与 core 来源规划

### 4.1 `eui` 二进制

- `eui` 以 `--no-default-features --features serve,cgi-proxy,embed-frontend` 构建；musl 静态或按 SDK 工具链链接，无 GTK/WebKit 依赖。
- 前端在仓库前端构建阶段生成并通过 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1` 编译进二进制；包内不复制 `data/frontend`。
- 版本由根目录 `version.env` 驱动，打包脚本/CI 注入由 `version.env` 生成的最终版本号（Rust/Gradle 构建期环境变量 `EUI_BUILD_VERSION`）。

### 4.2 `easytier-core` 来源

- 默认：本地/CI 打包按统一 `EUI_ET_VERSION` 下载并内置 `easytier-core` / `easytier-cli` 到 `/opt/easytier-eui/core/`（`package-openwrt.py --et-core-dir/--et-zip` 可复用本地缓存；SDK 构建通过 `EUI_ET_CORE_DIR` 传入）。
- 外部模式（精简包）：`package-openwrt.py --skip-et-core` 或 SDK 构建 `EUI_BUNDLE_CORE=0`，包声明依赖 `easytier-core`，不复制 core/cli；init 保留 `/usr/bin` 软链接回退。若目标 feed 没有兼容版本，可用本仓库 `openwrt/easytier-core/Makefile` 从 EasyTier 上游源码构建 `easytier-core` / `easytier-cli`。

- 不内置 FFI 动态库；不把 `easytier-core` 编进 `eui` 二进制。
- 默认内置场景优先覆盖 iStore/自有包开箱即用；OpenWrt 官方 feed 若要求源码拆分依赖，使用外部模式或独立 feed 源码包。
- 架构覆盖以 EasyTier 官方/源码可编译目标为准；MIPS 由 `easytier-linux-mips` / `mipsel` 发布包或源码包提供。

### 4.3 UCI 与 init 脚本

- `/etc/config/easytier-eui` 默认：
  ```uci
  config easytier-eui 'main'
      option enabled '1'
      option host '0.0.0.0'
      option port '15666'
      option log_level 'warn'
  ```
- `init.d/easytier-eui` 使用 procd，`EUI_HOME=/opt/easytier-eui`，不设置 `EUI_FRONTEND_DIR`（使用内嵌前端）；不设置 `EUI_HOST`/`EUI_PORT`，通过 `EUI_SOCKET=/var/run/easytier-eui.sock` 以 UDS-only 模式运行（不再监听 TCP 15666）；启动前准备数据/日志/配置目录，内置 core 直接使用，外部模式或文件缺失时链接 `/usr/bin` 的 core/cli。
- `eui` 包安装 `/www/cgi-bin/easytier-eui` CGI 入口（无 `.cgi` 后缀），exec `eui cgi-proxy` 将请求轻量转发到 UDS；LuCI 页面通过同源 iframe `/cgi-bin/easytier-eui/` 全屏展示。postinst 自动配置 uhttpd `httpauth` 模块保护 `/cgi-bin/easytier-eui`（系统 root 密码），卸载时清理；若用户自定义 `/etc/config/uhttpd` 的 `option config`，则仅打印手工配置提示。
- **注意**：`procd_set_param env` 每次调用都会重建 env 表，必须一次传入全部变量（`procd_set_param env EUI_HOME=... EUI_HOST="$host" EUI_PORT="$port" EUI_LOG_LEVEL="$log_level"`）；分成多行调用只会保留最后一个，导致 `EUI_HOST`/`EUI_PORT`/`EUI_HOME` 丢失并回退 `127.0.0.1:5666`。`check-openwrt-sources.py` 与 `smoke-openwrt-ipk.sh` 已加入单次调用校验。
- `eui` 包由 opkg/apk 管理；应用内自更新会提示“OpenWrt 请通过 opkg/apk 更新”，不会下载通用 Linux musl 包覆盖包管理文件。
- 不依赖 CWD；`procd_set_param respawn`，日志输出到系统日志；`start_service` 调用 `eui start-all` 恢复自启组网与已启用 STUN，`stop_service` 调用 `eui stop-all` 停止全部组网与 STUN 并调用 `eui openwrt-cleanup` 清理托管 UCI，随后由 procd 回收 `eui serve`。
- **OpenWrt 网络集成**（详见 `20-openwrt-network-integration.md`）：运行中 profile 自动维护 `eui_` 前缀的 netifd 接口（`proto=none` + `device=<dev_name>`）、独立防火墙 zone、WAN 监听端口放行及四个默认关闭的访问控制 forwarding；自有配置与托管清单位于 `/opt/easytier-eui/data/openwrt_integration.json`。仅操作 manifest 记录的 section，不触碰用户规则或官方 LuCI 插件；不做通断检测。`Makefile` 与 `tools/package/package-openwrt.py` 的 `prerm` 在停止服务后调用 `/opt/easytier-eui/eui openwrt-cleanup`，确保卸载后无残留 UCI/firewall 配置；`check-openwrt-sources.py` 与 smoke 脚本校验该清理入口。

## 5. 构建与发布流水线

### 5.1 SDK 构建（24.10 ipk / 25.12 apk）

同一份 `openwrt/` 源码由对应 SDK 构建：

| SDK | 产出 | 说明 |
|---|---|---|
| OpenWrt 24.10.x SDK（x86_64 / aarch64） | `.ipk` | opkg 格式；`eui` 每架构、LuCI `all`、meta `all` |
| OpenWrt 25.12.x SDK（x86_64 / aarch64） | `.apk` | apk 格式；同一 Makefile，由 SDK 的 package.mk 生成 |

CI 已落地：

- `.github/workflows/rust-openwrt.yml`：按 `24.10.8`（ipk）/ `25.12.7`（apk）× `x86_64`/`aarch64_generic` 矩阵下载 OpenWrt SDK，更新 packages/luci feeds，预下载对应 `EUI_ET_VERSION` 的 core 并通过 `EUI_ET_CORE_DIR`/`EUI_BUNDLE_CORE=1` 默认内置，构建 `eui`、`luci-app-easytier-eui`、`app-meta-easytier-eui` 并上传包产物；
- `.github/workflows/rust-ci.yml`：`openwrt-static` 执行 `tools/ci/check-openwrt-sources.py` 静态校验；`openwrt-package-smoke` 用真实内嵌前端 `eui` 二进制，调用 `package-openwrt.py --include-meta`（默认内置 core）生成三类 ipk 并执行 `smoke-openwrt-ipk.sh`（结构/init/CGI 入口与 UDS 代理/嵌入前端 API/LuCI JS view/meta/内置 core 断言）；
- `.github/workflows/rust-mips.yml`：MIPS build-std 构建启用 `serve,embed-frontend`，前端先构建再内嵌，打包继续调用 `package-openwrt.sh`。

> 本地 `package-openwrt.py` 继续支持无 SDK 的 `.ipk` 快速打包（x86_64/aarch64 等），用于本机验证与归档；apk 正式构建以 SDK 为主。本地脚本直接复用 `openwrt/` 包源码（init/config/LuCI JS view/meta 文件），不复制 `data/frontend`，默认 `--features serve,embed-frontend` 并内置当前 `EUI_ET_VERSION` 的 core/cli；`--skip-et-core` 生成外部依赖精简包，`--include-meta` 可额外生成 `app-meta-easytier-eui_<version>-1_all.ipk`。

### 5.2 `package-openwrt.py` 本地 ipk 结构

- `EasyTier-EUI_<version>_<arch>.ipk`：
  - `/opt/easytier-eui/eui`（0755，内嵌前端）
  - `/opt/easytier-eui/{core,data,logs,config}/` 目录
  - `/etc/init.d/easytier-eui`（0755）
  - `/etc/config/easytier-eui`（0644，`conffiles`）
  - `/opt/easytier-eui/core/`：默认内置 `easytier-core` / `easytier-cli`；`--skip-et-core` 时不包含 core 文件并依赖外部 `easytier-core`
- `luci-app-easytier-eui_<version>-1_all.ipk`：
  - `menu.d` JSON、`acl.d` JSON、JS view
  - 不含 `/etc/config/easytier-eui`、不含 init、不含 Lua、不依赖 `luci-compat`
- `app-meta-easytier-eui_<version>-1_all.ipk`（可选由同一脚本或 SDK 产出）：
  - 仅元数据/图标/config.sh。

### 5.3 iStore 与 ImmortalWrt 发布

- iStoreOS：维护者手动向 `istoreos/istoreos-app-hub` 提交 `apps/easytier-eui/{eui,luci-app-easytier-eui,app-meta-easytier-eui}` 源码与 `syncapps.yaml` 映射，先在仓库执行 `DRY=1` 预演；不使用付费账号/企业资质门槛，不自动提 PR/回复。
- iStore 仓库只收架构/包名要求：
  - ipk 架构：`x86_64`、`aarch64_cortex-a53`；apk 架构：`x86_64`、`aarch64_generic`；
  - 文件名必须带版本且不可重名；同时支持 opkg/apk 时两种格式都提供；
  - 不能提交 OpenWrt 官方仓库已有同名包。
- ImmortalWrt：向 `immortalwrt/packages` / `immortalwrt/luci` 提交流程需真实维护者信息、标准 OpenWrt 源码包、`Signed-off-by` 提交、LLM 使用披露；包必须能在对应 feed 的 `packages-24.10`/`packages-25.12` 构建。
- 元包 `app-meta-easytier-eui`：作为真实 OpenWrt 元包，只负责 `META_*` 元数据、依赖与 `config.sh`，不得安装应用清单或注册链接。
- 免费分发与下载统计继续以 GitHub Releases 为全量归档与统计口径，CNB 为主镜像，Gitee 备用并滚动保留最近 3–5 个版本。

## 6. 测试计划

### 6.1 自动化

- Python 脚本 `py_compile`；shell `bash -n`；workflow YAML 解析；文档无行尾空白。
- `openwrt/luci-app-easytier-eui/.../view/easytier-eui.js`：Node 语法校验（`node --check`），静态断言不含 `luci-compat`/`luci.dispatcher`/模板标签。
- `menu.d`/`acl.d` JSON 解析校验；JS 只使用 `view.extend`/`ui`/`fs`/`poll`。
- `openwrt/*/Makefile` 静态检查：无重复 `/etc/config/easytier-eui` 归属、`LUCI_DEPENDS` 含 `+luci-base +eui` 且不含 `luci-compat`、`LUCI_PKGARCH:=all`。
- 本地 `package-openwrt.py` 产物结构校验：
  - `eui` ipk 不含 `opt/easytier-eui/data/frontend`、含 init/config（init 不设置 `EUI_FRONTEND_DIR`），默认校验内置 core 可执行，`--skip-et-core` 时校验外部依赖声明与 init `/usr/bin` 软链接回退；
  - LuCI ipk 含 JS/menu/acl，不含 Lua 与 config/init，不依赖 `luci-compat`；
  - `--include-meta` 生成的 meta ipk 仅含 meta JSON/图标/config.sh，不含应用清单/注册链接；
  - `smoke-openwrt-ipk.sh <eui-ipk> [luci-ipk] [meta-ipk]` 更新后通过（脚本语法、嵌入前端 `eui serve` API、结构检查）。
- `tools/ci/check-openwrt-sources.py`：CI 与本地共用的 `openwrt/` 源码静态校验（Makefile 归属/依赖、init/config、JS view + `node --check`、JSON、meta、easytier-core、打包脚本默认内嵌前端），已接入 `rust-ci.yml` 的 `openwrt-static` job。

### 6.2 SDK / 真机验证（外部环境）

- OpenWrt 24.10 ipk 与 25.12 apk 在 x86_64（及 aarch64）SDK 实际构建，并在 x86_64 容器/QEMU 安装冒烟；
- LuCI 22.03/23.05/24.10/25.12 页面加载、菜单显示、状态轮询、打开管理界面（至少 24.10/25.12 实测）；
- OpenWrt 真机：`easytier-core` 安装/启动/TUN 组网、UCI 改端口重启、卸载清理；
- iStoreOS 真机/模拟：iStore 安装/更新/卸载与元数据展示；
- ImmortalWrt feed 构建兼容；
- 非 x86_64 架构交叉编译与体积记录；MIPS QEMU 冒烟保持门禁项。

## 7. 实施步骤

1. 落地本文档与 `16-embed-frontend-single-binary.md`。
2. 新增 `openwrt/` 标准包源码：`eui`、`luci-app-easytier-eui`（JS view + menu/acl）、`easytier-core`、`istore/app-meta-easytier-eui`。
3. 更新 `tools/package/package-openwrt.py`：内嵌前端、JS view、包归属修复、可选 meta 包。
4. 更新 `tools/ci/smoke-openwrt-ipk.sh` 与相关文档/README。
5. 接入 CI 工作流（24.10 ipk / 25.12 apk SDK 矩阵；未具备 SDK 下载条件时至少保留脚本与静态校验）。
6. 按 §6 逐项验证并回填 `11-acceptance-checklist.md` / `14-progress-report.md`。
