# EasyTier-EUI OpenWRT 应用打包详细设计文档

> 版本: 1.1
> 日期: 2026-10-28
> 状态: 历史设计（Python 版）；Rust 版实现以 `rust/17-openwrt-istore-packaging.md` 为准
> 说明：Rust 版已改为 24.10 ipk / 25.12 apk、客户端 JS view、内嵌前端与标准 `openwrt/` 包源，本文中 Python/Lua/旧路径描述仅作历史参考。

---

## 目录

- [1. 目标与范围](#1-目标与范围)
- [2. 总体架构](#2-总体架构)
- [3. 项目现状分析](#3-项目现状分析)
- [4. 包结构设计](#4-包结构设计)
- [5. 依赖处理方案](#5-依赖处理方案)
- [6. 启动与运行设计](#6-启动与运行设计)
- [7. LuCI 壳设计](#7-luci-壳设计)
- [8. UCI 配置设计](#8-uci-配置设计)
- [9. Makefile 设计](#9-makefile-设计)
- [10. 构建流水线设计](#10-构建流水线设计)
- [11. 跨版本兼容策略](#11-跨版本兼容策略)
- [12. 测试验证清单](#12-测试验证清单)
- [13. 发布产物矩阵](#13-发布产物矩阵)

---

## 1. 目标与范围

### 1.1 目标

将 EasyTier-EUI 打包为 OpenWRT 系列系统（OpenWrt / ImmortalWrt / QWRT / iStoreOS）可安装的软件包。

- **包名**: `luci-app-easytier-eui`（遵循 OpenWRT LuCI 命名规范）
- **安装方式**: `opkg install`（23.05 / 24.10）和 `apk add`（25.12+）

### 1.2 总体架构

```
┌─────────────────────────────────────────────────────────┐
│                  luci-app-easytier-eui                   │
│                                                         │
│  ┌──────────────────┐    ┌────────────────────────────┐ │
│  │    LuCI 壳        │    │    EasyTier-EUI 核         │ │
│  │  (Lua ~60行)     │    │                            │ │
│  │                  │    │  Python 3 HTTP 服务         │ │
│  │  · 菜单注册       │    │  监听 0.0.0.0:15666       │ │
│  │  · 状态检测页     │    │                            │ │
│  │  · 一键跳转按钮   │───▶│  Vue 3 SPA 前端            │ │
│  │                  │    │  易组网左侧菜单 + 主体内容  │ │
│  │   用户访问 LuCI   │    │                            │ │
│  │   → 状态页       │    │  EasyTier FFI 适配层       │ │
│  │   → 新标签打开    │    │  ctypes → libeasytier_ffi  │ │
│  │     EasyTier-EUI │    │                            │ │
│  └──────────────────┘    └────────────────────────────┘ │
│                                                         │
│   用户最终使用: http://路由器IP:15666（独立标签页）      │
└─────────────────────────────────────────────────────────┘
```

**设计决策说明**：

| 决策 | 原因 |
|---|---|
| 独立 HTTP 服务（不自起不行） | Python 后端无法嵌入 uhttpd（uhttpd 只支持 Lua/C），必须独立进程 |
| 不嵌入 iframe | EasyTier-EUI 自带左侧菜单栏，套在 LuCI iframe 内显示突兀、体验差 |
| 新标签页打开 | 保持 EasyTier-EUI 原生 UI 体验，不受 LuCI 页面框架约束 |
| LuCI 壳仍保留 | 遵循 `luci-app-*` 生态规范，提供菜单入口 + 服务状态感知 |

### 1.3 运行环境要求

| 项目 | 最低要求 | 推荐 |
|---|---|---|
| 设备 RAM | **256 MB** | 512 MB+ |
| Python 进程内存（空闲） | ~30-50 MB | — |
| EasyTier 核心内存 | ~15-30 MB | — |
| 总内存占用 | ~50-80 MB | — |
| 存储空间 | ~20 MB（含 Python + 前端 + FFI 库） | — |

> ⚠️ **128MB 设备不可行**：Python 解释器 + 业务代码 + EasyTier 核心合计已超 50MB，128MB 设备请使用 EasyTier CLI 模式。

### 1.4 支持架构

| 架构 | OpenWRT target arch | 优先级 |
|---|---|---|
| x86_64 | `x86_64` | P0 |
| aarch64 | `aarch64_cortex-a53` / `aarch64_generic` | P0 |
| armv7 | `arm_cortex-a7_neon-vfpv4` / `arm_cortex-a9_neon-vfpv4` | P1 |
| riscv64 | `riscv64_riscv64` | P2 |

### 1.5 非目标

- 不替换现有的 `luci-app-easytier`（另一个项目，面向 EasyTier 核心 CLI 管理）
- 不支持 < 23.05 的旧版 OpenWRT
- v1 不做 Go 后端重写（Python 先行，Go 留作未来优化）

---

## 3. 项目现状分析

### 3.1 现有架构

```
EasyTier-EUI/
├── backend/                       # Python 3.12 后端（CGI 模式 HTTP 服务）
│   ├── main_noui.py               # 无头模式入口（WRT 使用此入口）
│   ├── main_ui.py                 # GUI 模式入口（依赖 main_noui.py）
│   ├── http_dispatcher/           # HTTP 请求分发 + CGI 处理
│   │   ├── http_server.py         # HTTP 服务器（HTTPServer + CGIProxyHandler）
│   │   └── dispatcher.py          # 请求路由：API → actions.*，静态文件 → FRONTEND_PATH
│   ├── actions/                   # API 业务逻辑
│   │   ├── configs.py, peers.py, settings.py, services.py, stun.py, monitor.py, et_core.py, et_eui.py, et_app.py, windows.py
│   ├── et_adapters/               # EasyTier 核心 FFI 适配层
│   │   ├── ffi_adapter.py, facade.py, core_adapter.py, core_foreground_adapter.py, core_background_adapter.py, interface.py, models.py, et_util.py
│   ├── utils/                     # 工具模块
│   │   ├── run_configs.py         # 运行配置（路径、模式检测）★ 关键修改点
│   │   ├── app_settings.py, log_util.py, permissions_util.py, process_util.py, ...
│   ├── locales/                   # 国际化
│   ├── models/                    # 数据模型
│   └── requirements-base.txt      # 运行时依赖: tomlkit, requests, psutil, dnspython
├── frontend/                      # Vue 3 + Vite + Varlet UI
│   ├── src/views/                 # 页面组件
│   ├── src/components/            # 通用组件
│   ├── dist/                      # 编译产出（npm run build）
│   └── package.json
└── .github/workflows/             # CI/CD 流水线
    ├── build.yml                  # 现有平台构建
    └── build-android.yml          # Android 构建
```

### 3.2 运行时模式检测

`run_configs.py` 的 `setup_env()` 通过以下优先级判断运行模式：

| 检测条件 | 模式 | 说明 |
|---|---|---|
| `ANDROID_ARGUMENT` 或 `ANDROID_ROOT` 环境变量 | Android | Chaquopy 环境 |
| `uname -r` 含 `'trim'` | FnOS (`_run_mode=2`) | 飞牛系统 |
| `sys.frozen == True` | PyInstaller 打包 (`_run_mode=1`) | Windows / Linux 桌面 |
| 其他 | 开发模式 (`_run_mode=0`) | 源码运行 |

### 3.3 关键路径配置（不同模式对比）

| 路径 | 开发模式 | FnOS 模式 | WRT 目标（需新增 _run_mode=3） |
|---|---|---|---|
| `FRONTEND_PATH` | `frontend/dist/` | `$TRIM_APPDEST/frontend` | `/opt/easytier-eui/frontend` |
| `CONFIG_DIR` | `temp/EasyTier-EUI/config` | `$TRIM_SHARE_DIR/configs` | `/etc/easytier-eui/config` |
| `CORE_DIR` | `temp/EasyTier-EUI/core` | `$TRIM_APPDEST/bin` | `/opt/easytier-eui/core` |
| `DATA_DIR` | `temp/EasyTier-EUI/data` | `$TRIM_PKGVAR` | `/var/lib/easytier-eui/data` |
| `LOG_DIR` | `temp/EasyTier-EUI/logs` | `$TRIM_PKGVAR/logs` | `/var/log/easytier-eui` |
| `EUI_CONFIG_FILE` | `temp/EasyTier-EUI/eui.toml` | `$TRIM_PKGVAR/eui.toml` | `/etc/config/easytier-eui` |

---

## 4. 包结构设计

### 4.1 新增文件清单

```
EasyTier-EUI/
└── luci-app-easytier-eui/            ★ 新增目录（包构建根目录）
    ├── Makefile                      # 包构建指令
    ├── luasrc/                       # LuCI 源码（安装到 /usr/lib/lua/luci/）
    │   ├── controller/
    │   │   └── easytier_eui.lua      # LuCI 菜单注册 + 路由
    │   └── view/
    │       └── easytier_eui.htm      # 启动页面（状态检测 + 新标签跳转）
    ├── root/                         # 直接安装到根文件系统的文件
    │   └── etc/
    │       ├── init.d/
    │       │   └── easytier-eui      # procd 服务脚本
    │       ├── config/
    │       │   └── easytier-eui      # UCI 配置文件
    │       └── uci-defaults/
    │           └── 99-easytier-eui   # 首次安装初始化脚本
    ├── backend/                      # 后端 Python 源码（构建时从主项目 backend/ 复制）
    ├── frontend-dist/                # 前端编译产物（构建时从 frontend/dist/ 复制）
    ├── vendor/                       # 内嵌的纯 Python 依赖
    │   ├── tomlkit/                  # tomlkit 源码（从 PyPI 下载）
    │   └── dns/                      # dnspython 源码（从 PyPI 下载）
    └── scripts/
        ├── build-ipk.sh              # 本地构建辅助脚本
        └── docker-build.sh           # Docker 化交叉编译脚本
```

### 4.2 包在目标系统上的安装路径

```
安装后文件系统:
/
├── usr/lib/lua/luci/                 # ← LuCI 壳（控制器 + 视图）
│   ├── controller/
│   │   └── easytier_eui.lua          # 菜单注册
│   └── view/
│       └── easytier_eui.htm          # 启动页面模板
│
├── opt/easytier-eui/                 # ← 应用主目录（EasyTier-EUI 核）
│   ├── backend/                      # Python 后端源码（.py 文件）
│   │   ├── main_noui.py              # ★ 入口脚本
│   │   ├── http_dispatcher/
│   │   ├── actions/
│   │   ├── et_adapters/
│   │   ├── utils/
│   │   ├── locales/
│   │   └── models/
│   ├── frontend/                     # 前端静态文件
│   │   ├── index.html
│   │   └── assets/
│   ├── core/                         # easytier-core + easytier-cli 二进制
│   │   ├── easytier-core
│   │   └── easytier-cli
│   └── vendor/                       # 内嵌 Python 依赖
│       ├── tomlkit/
│       └── dns/
│
├── etc/
│   ├── init.d/easytier-eui           # procd 启动脚本
│   ├── config/easytier-eui           # UCI 配置文件
│   ├── uci-defaults/
│   │   └── 99-easytier-eui           # 首次安装初始化（执行后自动删除）
│   └── easytier-eui/                 # EasyTier 组网配置目录
│       └── config/                   # .toml 组网配置文件
│           └── default.toml
│
├── var/
│   ├── lib/easytier-eui/             # 运行时数据
│   │   └── data/                     # server.pid, et_run.json, setting.json
│   └── log/easytier-eui/             # 日志
│       └── app.log
```

### 4.3 文件与安装指令映射

| 源路径（构建时） | 目标路径（安装后） | 安装权限 |
|---|---|---|
| `luasrc/controller/easytier_eui.lua` | `/usr/lib/lua/luci/controller/easytier_eui.lua` | 0644 |
| `luasrc/view/easytier_eui.htm` | `/usr/lib/lua/luci/view/easytier_eui.htm` | 0644 |
| `root/etc/init.d/easytier-eui` | `/etc/init.d/easytier-eui` | 0755 |
| `root/etc/config/easytier-eui` | `/etc/config/easytier-eui` | 0644 |
| `root/etc/uci-defaults/99-easytier-eui` | `/etc/uci-defaults/99-easytier-eui` | 0755 |
| `backend/*` | `/opt/easytier-eui/backend/` | 0644 (.py), 0755 (main_noui.py) |
| `frontend-dist/*` | `/opt/easytier-eui/frontend/` | 0644 |
| `vendor/tomlkit/` | `/opt/easytier-eui/vendor/tomlkit/` | 0644 |
| `vendor/dns/` | `/opt/easytier-eui/vendor/dns/` | 0644 |

---

## 5. 依赖处理方案

### 5.1 依赖分类与处理策略

```
┌─────────────────────────────────────────────────────────────┐
│                    EasyTier-EUI 依赖                         │
├───────────────┬──────────────────┬──────────────────────────┤
│    依赖        │       类型        │      处理策略             │
├───────────────┼──────────────────┼──────────────────────────┤
│ tomlkit       │ 纯 Python        │ 内嵌到 vendor/            │
│ dnspython     │ 纯 Python        │ 内嵌到 vendor/            │
│ requests      │ 纯 Python(传递链)　│ 声明 DEPENDS 用系统包     │
│ psutil        │ C 扩展 (.so)     │ 声明 DEPENDS 用系统包     │
│ easytier-core │ Rust 二进制       │ 独立 easytier-core 包    │
│ python3 基础  │ 解释器 + 标准库   │ 声明 DEPENDS 用系统包     │
└───────────────┴──────────────────┴──────────────────────────┘
```

### 5.2 内嵌依赖实现

**tomlkit**（纯 Python）

```bash
# 构建时从 PyPI 下载源码
pip download --no-binary=:all: tomlkit==0.12.5 -d /tmp/tomlkit
unzip /tmp/tomlkit/tomlkit-*.tar.gz -d luci-app-easytier-eui/vendor/
mv luci-app-easytier-eui/vendor/tomlkit-*/tomlkit luci-app-easytier-eui/vendor/tomlkit
```

**dnspython**（纯 Python）

```bash
# 构建时从 PyPI 下载源码
pip download --no-binary=:all: dnspython==2.6.1 -d /tmp/dnspython
unzip /tmp/dnspython/dnspython-*.tar.gz -d luci-app-easytier-eui/vendor/
mv luci-app-easytier-eui/vendor/dnspython-*/dns luci-app-easytier-eui/vendor/dns
```

### 5.3 系统包依赖声明

```makefile
DEPENDS:= \
  +python3-light \
  +python3-json \
  +python3-logging \
  +python3-urllib \
  +python3-ctypes \
  +python3-email \
  +python3-openssl \
  +python3-requests \
  +python3-psutil-src \
  +easytier-core
```

| 依赖名 | OpenWRT 包名 | 用途 |
|---|---|---|
| `+python3-light` | python3-light | Python3 基础 |
| `+python3-json` | python3-light 内含 | `import json` |
| `+python3-logging` | python3-light 内含 | `import logging` |
| `+python3-urllib` | python3-light 内含 | `import urllib` |
| `+python3-ctypes` | python3-light 内含 | FFI 调用 libeasytier_ffi.so |
| `+python3-email` | python3-light 内含 | MIME 处理 |
| `+python3-openssl` | python3-openssl | SSL/TLS 支持 |
| `+python3-requests` | python3-requests | HTTP 客户端（含 urllib3 等） |
| `+python3-psutil-src` | python3-psutil-src | 进程/系统监控 |
| `+easytier-core` | easytier-core | EasyTier 核心二进制 |

### 5.4 sys.path 注入

在 `main_noui.py` 启动早期注入 vendor 路径，确保内嵌依赖可被 import：

```python
# 在 run_configs.setup_env() 之前或其中处理
_vendor_path = os.path.join(os.path.dirname(__file__), '..', 'vendor')
if os.path.isdir(_vendor_path) and _vendor_path not in sys.path:
    sys.path.insert(0, _vendor_path)
```

---

## 6. 启动与运行设计

### 6.1 运行模式检测扩展

在 `run_configs.py` 的 `setup_env()` 中新增 **WRT 模式**（`_run_mode=3`）：

```python
def is_openwrt():
    """检测是否为 OpenWRT 系统"""
    return os.path.exists('/etc/openwrt_release')

def setup_env():
    # ... 现有逻辑 ...
    if IS_ANDROID:
        # ... Android 逻辑 ...
    elif is_openwrt():                    # ★ 新增
        _run_mode = 3
        EUI_RUN_HOST = '0.0.0.0'
        EUI_RUN_PORT = 15666
        EUI_CONFIG_FILE = '/etc/config/easytier-eui'
        FRONTEND_PATH = '/opt/easytier-eui/frontend'
        CORE_DIR = '/opt/easytier-eui/core'
        CONFIG_DIR = '/etc/easytier-eui/config'
        DATA_DIR = '/var/lib/easytier-eui/data'
        LOG_DIR = '/var/log/easytier-eui'
        UPGRADE_SCRIPT_PATH = ''
        for d in [CONFIG_DIR, DATA_DIR, LOG_DIR]:
            os.makedirs(d, exist_ok=True)
    elif is_fn_system():
        # ... FnOS 逻辑 ...
    # ...
```

### 6.2 procd 服务脚本

`root/etc/init.d/easytier-eui`（在构建目录 `luci-app-easytier-eui/root/etc/init.d/` 下）：

```bash
#!/bin/sh /etc/rc.common

USE_PROCD=1
START=90
STOP=10

NAME=easytier-eui
PROG=/usr/bin/python3
SCRIPT=/opt/easytier-eui/backend/main_noui.py
CONFIG_FILE=/etc/config/easytier-eui
WORK_DIR=/opt/easytier-eui
DATA_DIR=/var/lib/easytier-eui
LOG_DIR=/var/log/easytier-eui

# 确保 machine-id 存在（EasyTier 核心需要）
ensure_machine_id() {
    if [ ! -f /etc/machine-id ]; then
        cat /proc/sys/kernel/random/uuid | tr -d '-' | cut -c1-32 > /etc/machine-id
        chmod 444 /etc/machine-id
        logger -t $NAME "Created /etc/machine-id"
    fi
}

# 确保数据目录存在
ensure_dirs() {
    mkdir -p "$DATA_DIR/data"
    mkdir -p "$LOG_DIR"
    mkdir -p /etc/easytier-eui/config
}

start_service() {
    ensure_machine_id
    ensure_dirs

    # 读取 UCI 配置（可选：允许用户自定义 host/port）
    local host="0.0.0.0"
    local port=15666
    if command -v uci > /dev/null 2>&1; then
        local uci_host
        local uci_port
        uci_host=$(uci -q get $NAME.settings.host 2>/dev/null)
        uci_port=$(uci -q get $NAME.settings.port 2>/dev/null)
        [ -n "$uci_host" ] && host="$uci_host"
        [ -n "$uci_port" ] && port="$uci_port"
    fi

    procd_open_instance
    procd_set_param command "$PROG" "$SCRIPT" \
        --host "$host" --port "$port" \
        --base-uri /cgi/ThirdParty/EasyTier-EUI/index.cgi
    procd_set_param env PYTHONIOENCODING=utf-8
    procd_set_param env LANG=C.UTF-8
    procd_set_param respawn 3600 5 300
    procd_set_param stdout 1
    procd_set_param stderr 1
    procd_set_param pidfile "$DATA_DIR/data/server.pid"
    procd_close_instance

    logger -t $NAME "EasyTier-EUI started on $host:$port"
}

stop_service() {
    # 优雅关闭：通过 HTTP API 通知后端关闭
    local shutdown_url="http://127.0.0.1:15666/cgi/ThirdParty/EasyTier-EUI/index.cgi/api/settings/shutdown"
    wget -q -O /dev/null --post-data='{}' \
        --header='Content-Type: application/json' \
        --timeout=5 "$shutdown_url" 2>/dev/null || true

    # 等待进程退出
    sleep 2

    service_stop "$PROG"

    logger -t $NAME "EasyTier-EUI stopped"
}

service_triggers() {
    procd_add_reload_trigger $NAME
}

reload_service() {
    stop
    start
}
```

### 6.3 启动流程

```
opkg install luci-app-easytier-eui
    │
    ▼
postinst 脚本:
    ├── 创建 /etc/easytier-eui/config/ 目录
    ├── 创建 /var/lib/easytier-eui/data/ 目录
    ├── 创建 /var/log/easytier-eui/ 目录
    └── 启用服务: /etc/init.d/easytier-eui enable
    │
    ▼
/etc/init.d/easytier-eui start
    │
    ▼
python3 /opt/easytier-eui/backend/main_noui.py \
    --host 0.0.0.0 --port 15666
    │
    ├── sys.path.insert(0, '/opt/easytier-eui/vendor')   # 内嵌依赖
    ├── setup_env() → is_openwrt() → _run_mode=3         # 检测 WRT
    ├── 初始化路径: FRONTEND_PATH, CORE_DIR, CONFIG_DIR...
    ├── 启动 HTTP 服务器 (0.0.0.0:15666)
    │     ├── GET  / → index.html (Vue SPA)
    │     ├── GET  /assets/* → 静态资源
    │     └── POST /cgi/.../api/<module>/<fn> → 业务逻辑
    ├── 启动 EasyTier 核心进程 (FFI 或 子进程)
    └── 等待信号 / HTTP shutdown 请求
```

---

## 7. LuCI 壳设计

### 7.1 设计原则

EasyTier-EUI 自带完整 Vue 3 前端（含左侧菜单栏），不适合嵌入 iframe。LuCI 壳只负责三件事：

1. **菜单注册** — 在 LuCI「服务」菜单下出现「易组网」入口
2. **状态感知** — 展示 EasyTier-EUI 服务运行状态（绿色/红色指示）
3. **一键跳转** — 新标签页打开 EasyTier-EUI 独立界面

### 7.2 LuCI Controller

`luasrc/controller/easytier_eui.lua`：

```lua
module("luci.controller.easytier_eui", package.seeall)

function index()
    entry({"admin", "services", "easytier_eui"},
        template("easytier_eui"),
        _("易组网"), 90)
end
```

### 7.3 LuCI View（启动页面）

`luasrc/view/easytier_eui.htm`：

```html
<%+header%>

<h2 name="content"><%:EasyTier-EUI%></h2>
<p><em><%:Mesh networking made easy.%></em></p>

<div class="cbi-section">
    <h3><%:Service Status%></h3>
    <div id="eui-status">
        <p><em><%:Checking...%></em></p>
    </div>

    <div style="margin-top: 24px;">
        <a id="eui-launch" href="#" target="_blank" rel="noopener"
           style="display:none;
                  padding: 14px 40px;
                  background: #1677ff;
                  color: #fff;
                  border-radius: 8px;
                  text-decoration: none;
                  font-size: 17px;
                  font-weight: 500;
                  box-shadow: 0 2px 8px rgba(22,119,255,0.3);">
            &#128640; <%:Open EasyTier-EUI%> &#8599;
        </a>
    </div>

    <div id="eui-error" style="display:none; margin-top: 24px; padding: 16px 20px;
                background: #fff2f0; border: 1px solid #ffccc7; border-radius: 6px;">
        <p style="margin:0 0 8px 0;">
            <strong style="color:#cf1322;">&#9888; <%:EasyTier-EUI service is not running%></strong>
        </p>
        <p style="margin:0; color:#666;">
            <%:Start it via command line:%>
            <code style="background:#f5f5f5;padding:2px 6px;border-radius:3px;">
                /etc/init.d/easytier-eui start
            </code>
        </p>
        <p style="margin:8px 0 0 0; color:#666;">
            <%:Or enable auto-start:%>
            <code style="background:#f5f5f5;padding:2px 6px;border-radius:3px;">
                /etc/init.d/easytier-eui enable
            </code>
        </p>
    </div>
</div>

<div class="cbi-section" style="margin-top:24px;">
    <h3><%:Information%></h3>
    <table class="cbi-section-table">
        <tr>
            <td style="width:160px;font-weight:bold;"><%:Access URL%></td>
            <td><code id="eui-url">http://ROUTER_IP:15666</code></td>
        </tr>
        <tr>
            <td style="font-weight:bold;"><%:Version%></td>
            <td><%= luci.version %></td>
        </tr>
    </table>
</div>

<script>
(function() {
    var ip = window.location.hostname;
    var port = 15666;
    var url = 'http://' + ip + ':' + port;

    document.getElementById('eui-url').textContent = url;

    var launchBtn = document.getElementById('eui-launch');
    launchBtn.href = url;

    var statusEl = document.getElementById('eui-status');
    var errorEl = document.getElementById('eui-error');

    // 健康检测：尝试加载后端 favicon
    var img = new Image();
    var done = false;

    img.onload = function() {
        if (done) return; done = true;
        statusEl.innerHTML =
            '<span style="color:#52c41a;font-weight:bold;font-size:18px;">&#9679;</span>' +
            ' <span style="font-weight:bold;color:#52c41a;"><%:Running%></span>' +
            ' &mdash; <a href="' + url + '" target="_blank" rel="noopener"><%:Open directly%> &#8599;</a>';
        launchBtn.style.display = 'inline-block';
    };

    img.onerror = function() {
        if (done) return; done = true;
        statusEl.innerHTML =
            '<span style="color:#ff4d4f;font-weight:bold;font-size:18px;">&#9679;</span>' +
            ' <span style="font-weight:bold;color:#ff4d4f;"><%:Not Running%></span>';
        errorEl.style.display = 'block';
        launchBtn.style.display = 'inline-block';
    };

    // 超时 5 秒
    setTimeout(function() {
        if (!done) { done = true;
            statusEl.innerHTML =
                '<span style="color:#faad14;font-weight:bold;font-size:18px;">&#9679;</span>' +
                ' <span style="font-weight:bold;color:#faad14;"><%:Connection Timeout%></span>' +
                ' <br><small><%:Unable to reach EasyTier-EUI service within 5 seconds.%></small>';
            errorEl.style.display = 'block';
            launchBtn.style.display = 'inline-block';
        }
    }, 5000);

    img.src = url + '/favicon.ico?_=' + Date.now();
})();
</script>

<%+footer%>
```

### 7.4 用户体验流程

```
用户登录 LuCI（http://路由器IP/）
    │
    ▼
左侧菜单: 服务 → 易组网
    │
    ▼
┌─────────────────────────────────────────┐
│  EasyTier-EUI                            │
│                                          │
│  Service Status                          │
│  ● Running — Open directly →             │
│                                          │
│  ┌──────────────────────┐                │
│  │ 🚀 Open EasyTier-EUI ↗│  ← 新标签页   │
│  └──────────────────────┘                │
│                                          │
│  Access URL: http://192.168.1.1:15666   │
└─────────────────────────────────────────┘
    │
    ▼ 点击按钮
新标签页: http://192.168.1.1:15666
    │
    ▼
EasyTier-EUI 完整界面（左侧菜单 + 组网管理 + 节点拓扑）
```

---

## 8. UCI 配置设计

### 8.1 配置文件

`root/etc/config/easytier-eui`（在构建目录 `luci-app-easytier-eui/root/etc/config/` 下）：

```uci
config easytier-eui 'settings'
    option host '0.0.0.0'
    option port '15666'
    option enabled '1'
    option log_level 'info'
```

### 8.2 uci-defaults 初始化脚本

`root/etc/uci-defaults/99-easytier-eui`（安装后首次启动时执行一次，执行后自动删除）：

```bash
#!/bin/sh

# 创建运行时目录
mkdir -p /etc/easytier-eui/config
mkdir -p /var/lib/easytier-eui/data
mkdir -p /var/log/easytier-eui

# 确保 python3 存在
if ! command -v python3 > /dev/null 2>&1; then
    echo "Warning: python3 not found, EasyTier-EUI will not start"
    exit 0
fi

# 设置目录权限
chmod 755 /opt/easytier-eui/backend/main_noui.py

exit 0
```

---

## 9. Makefile 设计

### 9.1 完整 Makefile

`luci-app-easytier-eui/Makefile`：

```makefile
include $(TOPDIR)/rules.mk

PKG_NAME:=luci-app-easytier-eui
PKG_VERSION:=2.4.0
PKG_RELEASE:=1

LUCI_TITLE:=EasyTier-EUI - Web management interface for EasyTier
LUCI_DEPENDS:=+python3-light +python3-json +python3-logging \
  +python3-urllib +python3-ctypes +python3-email \
  +python3-openssl +python3-requests +python3-psutil-src \
  +easytier-core
LUCI_PKGARCH:=all

PKG_MAINTAINER:=EasyTier-EUI Contributors
PKG_LICENSE:=MIT

include $(TOPDIR)/feeds/luci/luci.mk

define Package/luci-app-easytier-eui/conffiles
/etc/config/easytier-eui
endef

define Package/luci-app-easytier-eui/postinst
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] && exit 0
# 删除 LuCI 缓存，使菜单生效
rm -f /tmp/luci-indexcache 2>/dev/null || true
# 启用服务（开机自启）
/etc/init.d/easytier-eui enable 2>/dev/null || true
endef

define Package/luci-app-easytier-eui/prerm
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] && exit 0
/etc/init.d/easytier-eui stop 2>/dev/null || true
/etc/init.d/easytier-eui disable 2>/dev/null || true
endef

# i18n → 调用 luci.mk 默认的 Build/Compile
# 但 EasyTier-EUI 本身是纯脚本包，无 C 编译

define Package/luci-app-easytier-eui/install
	# ========== LuCI 壳（控制器 + 视图）==========
	# luci.mk 默认会自动安装 luasrc/ 到 /usr/lib/lua/luci/，
	# 以下为手动安装方式（若不使用 luci.mk 的默认行为）
	$(INSTALL_DIR) $(1)/usr/lib/lua/luci/controller
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/luasrc/controller/easytier_eui.lua \
		$(1)/usr/lib/lua/luci/controller/

	$(INSTALL_DIR) $(1)/usr/lib/lua/luci/view/easytier_eui
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/luasrc/view/easytier_eui.htm \
		$(1)/usr/lib/lua/luci/view/easytier_eui/

	# ========== 后端 Python 源码 ==========
	$(INSTALL_DIR) $(1)/opt/easytier-eui/backend
	$(INSTALL_DIR) $(1)/opt/easytier-eui/backend/http_dispatcher
	$(INSTALL_DIR) $(1)/opt/easytier-eui/backend/actions
	$(INSTALL_DIR) $(1)/opt/easytier-eui/backend/et_adapters
	$(INSTALL_DIR) $(1)/opt/easytier-eui/backend/utils
	$(INSTALL_DIR) $(1)/opt/easytier-eui/backend/locales
	$(INSTALL_DIR) $(1)/opt/easytier-eui/backend/models

	$(INSTALL_DATA) $(PKG_BUILD_DIR)/backend/*.py $(1)/opt/easytier-eui/backend/
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/backend/http_dispatcher/*.py \
		$(1)/opt/easytier-eui/backend/http_dispatcher/
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/backend/actions/*.py \
		$(1)/opt/easytier-eui/backend/actions/
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/backend/et_adapters/*.py \
		$(1)/opt/easytier-eui/backend/et_adapters/
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/backend/utils/*.py \
		$(1)/opt/easytier-eui/backend/utils/
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/backend/locales/*.py \
		$(1)/opt/easytier-eui/backend/locales/
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/backend/models/*.py \
		$(1)/opt/easytier-eui/backend/models/

	$(INSTALL_BIN) $(PKG_BUILD_DIR)/backend/main_noui.py \
		$(1)/opt/easytier-eui/backend/

	# ========== 内嵌 Python 依赖 ==========
	$(INSTALL_DIR) $(1)/opt/easytier-eui/vendor
	$(CP) -r $(PKG_BUILD_DIR)/vendor/tomlkit $(1)/opt/easytier-eui/vendor/
	$(CP) -r $(PKG_BUILD_DIR)/vendor/dns $(1)/opt/easytier-eui/vendor/

	# ========== 前端静态文件 ==========
	$(INSTALL_DIR) $(1)/opt/easytier-eui/frontend
	$(CP) -r $(PKG_BUILD_DIR)/frontend-dist/* $(1)/opt/easytier-eui/frontend/

	# ========== init.d + config + uci-defaults ==========
	$(INSTALL_DIR) $(1)/etc/init.d
	$(INSTALL_BIN) $(PKG_BUILD_DIR)/root/etc/init.d/easytier-eui \
		$(1)/etc/init.d/easytier-eui

	$(INSTALL_DIR) $(1)/etc/config
	$(INSTALL_DATA) $(PKG_BUILD_DIR)/root/etc/config/easytier-eui \
		$(1)/etc/config/easytier-eui

	$(INSTALL_DIR) $(1)/etc/uci-defaults
	$(INSTALL_BIN) $(PKG_BUILD_DIR)/root/etc/uci-defaults/99-easytier-eui \
		$(1)/etc/uci-defaults/99-easytier-eui

	# ========== 运行目录（空目录占位）==========
	$(INSTALL_DIR) $(1)/etc/easytier-eui/config
	$(INSTALL_DIR) $(1)/var/lib/easytier-eui/data
	$(INSTALL_DIR) $(1)/var/log/easytier-eui
endef

$(eval $(call BuildPackage,luci-app-easytier-eui))
```

### 9.2 Makefile 设计要点

| 要点 | 说明 |
|---|---|
| `include luci.mk` | 使用 OpenWRT 官方 LuCI 包构建框架，自动处理 `luasrc/` 安装 |
| `LUCI_TITLE` | LuCI 菜单标题，`luci.mk` 自动注册到「服务」菜单 |
| `LUCI_DEPENDS` | LuCI 框架包依赖声明（替代传统 `DEPENDS`） |
| `LUCI_PKGARCH:=all` | 纯脚本 + 静态资源，不涉及架构相关编译 |
| `rm -f /tmp/luci-indexcache` | postinst 中清除 LuCI 缓存，使菜单立即生效 |
| `$(INSTALL_BIN)` | main_noui.py 和 init.d 脚本需要可执行权限 |

---

## 10. 构建流水线设计

### 10.1 构建流程概览

```
┌─────────────┐    ┌──────────────┐    ┌──────────────────┐
│ 1. 编译前端  │ →  │ 2. 准备源码   │ →  │ 3. OpenWRT SDK   │
│ npm build   │    │ backend +    │    │ 交叉编译 ipk/apk  │
│ → dist/     │    │ vendor/      │    │                  │
└─────────────┘    └──────────────┘    └──────────────────┘
                                              │
                    ┌─────────────────────────┘
                    ▼
┌──────────────────────────────────────────────────┐
│ 4. 产出产物                                       │
│ luci-app-easytier-eui_2.4.0-1_all.ipk  (23.05)   │
│ luci-app-easytier-eui_2.4.0-1_all.ipk  (24.10)   │
│ luci-app-easytier-eui_2.4.0-1_all.apk  (25.12)   │
└──────────────────────────────────────────────────┘
```

### 10.2 本地构建脚本

`luci-app-easytier-eui/scripts/build-ipk.sh`（完整 CI 流程的本地版本）：

```bash
#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
BUILD_DIR="$PROJECT_ROOT/luci-app-easytier-eui"

echo "=== EasyTier-EUI OpenWRT Package Builder ==="

# ---- Step 1: 编译前端 ----
echo "[1/5] Building frontend..."
cd "$PROJECT_ROOT/frontend"
npm ci
npm run build
echo "  Frontend built: $PROJECT_ROOT/frontend/dist"

# ---- Step 2: 下载内嵌依赖 (vendor) ----
echo "[2/5] Preparing vendor dependencies..."
VENDOR_DIR="$BUILD_DIR/vendor"
rm -rf "$VENDOR_DIR"
mkdir -p "$VENDOR_DIR"

# tomlkit (纯 Python)
pip download --no-binary=:all: tomlkit==0.12.5 -d /tmp/eui-vendor
TOMLKIT_ARCHIVE=$(ls /tmp/eui-vendor/tomlkit-*.tar.gz 2>/dev/null | head -1)
if [ -n "$TOMLKIT_ARCHIVE" ]; then
    tar -xzf "$TOMLKIT_ARCHIVE" -C "$VENDOR_DIR/"
    TOMLKIT_DIR=$(ls -d "$VENDOR_DIR"/tomlkit-* 2>/dev/null | head -1)
    mv "$TOMLKIT_DIR/tomlkit" "$VENDOR_DIR/tomlkit"
    rm -rf "$TOMLKIT_DIR"
fi

# dnspython (纯 Python)
pip download --no-binary=:all: dnspython==2.6.1 -d /tmp/eui-vendor
DNS_ARCHIVE=$(ls /tmp/eui-vendor/dnspython-*.tar.gz 2>/dev/null | head -1)
if [ -n "$DNS_ARCHIVE" ]; then
    tar -xzf "$DNS_ARCHIVE" -C "$VENDOR_DIR/"
    DNS_DIR=$(ls -d "$VENDOR_DIR"/dnspython-* 2>/dev/null | head -1)
    mv "$DNS_DIR/dns" "$VENDOR_DIR/dns"
    rm -rf "$DNS_DIR"
fi

rm -rf /tmp/eui-vendor
echo "  Vendor deps prepared: $(ls "$VENDOR_DIR")"

# ---- Step 3: 复制后端源码 ----
echo "[3/5] Copying backend source..."
rm -rf "$BUILD_DIR/backend"
mkdir -p "$BUILD_DIR/backend"

# 复制 Python 文件，排除不需要的
rsync -a \
    --exclude='.venv' \
    --exclude='__pycache__' \
    --exclude='*.pyc' \
    --exclude='build.py' \
    --exclude='build_core.py' \
    --exclude='main_ui.py' \
    --exclude='requirements-gui.txt' \
    --exclude='wheels/' \
    "$PROJECT_ROOT/backend/" "$BUILD_DIR/backend/"
echo "  Backend copied"

# ---- Step 4: 复制前端产物 ----
echo "[4/5] Copying frontend dist..."
rm -rf "$BUILD_DIR/frontend-dist"
mkdir -p "$BUILD_DIR/frontend-dist"
cp -r "$PROJECT_ROOT/frontend/dist/"* "$BUILD_DIR/frontend-dist/"
echo "  Frontend dist copied"

# ---- Step 5: 调用 OpenWRT SDK 编译 ----
echo "[5/5] Building ipk with OpenWRT SDK..."
# 需要先准备好 OpenWRT SDK 环境（参看 docker-build.sh）
echo ""
echo "  ★ 手动构建步骤："
echo "  1. 将 luci-app-easytier-eui/ 目录复制到 OpenWRT SDK 的 package/ 下"
echo "  2. cd OpenWRT-SDK/"
echo "  3. make package/luci-app-easytier-eui/compile V=s"
echo "  4. 产物在 bin/packages/*/base/luci-app-easytier-eui_*.ipk"
echo ""
echo "  或使用 Docker 构建: ./scripts/docker-build.sh"
echo "=== Build preparation completed ==="
```

### 10.3 Docker 交叉编译脚本

`luci-app-easytier-eui/scripts/docker-build.sh`：

```bash
#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
BUILD_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
PROJECT_ROOT="$(cd "$BUILD_DIR/.." && pwd)"
OUTPUT_DIR="$PROJECT_ROOT/dist/openwrt"

TARGET_VERSION="${1:-24.10}"    # 默认 24.10
TARGET_ARCH="${2:-x86_64}"      # 默认 x86_64

echo "=== EasyTier-EUI OpenWRT Docker Builder ==="
echo "  Target: OpenWRT $TARGET_VERSION / $TARGET_ARCH"

# 准备构建目录
PKG_DIR="/tmp/easytier-eui-build"
rm -rf "$PKG_DIR"
mkdir -p "$PKG_DIR"

# 复制 luci-app-easytier-eui 目录到构建目录
cp -r "$BUILD_DIR"/* "$PKG_DIR/"

# 选择 Docker 镜像
case "$TARGET_VERSION" in
    23.05) SDK_IMAGE="openwrt/sdk:x86_64-23.05.5" ;;
    24.10) SDK_IMAGE="openwrt/sdk:x86_64-24.10.1" ;;
    25.12) SDK_IMAGE="openwrt/sdk:x86_64-25.12.6" ;;
    *)
        echo "Error: unsupported version $TARGET_VERSION"
        exit 1
        ;;
esac

mkdir -p "$OUTPUT_DIR"

# 在 Docker 中编译
docker run --rm \
    -v "$PKG_DIR:/home/build/openwrt/package/luci-app-easytier-eui" \
    -v "$OUTPUT_DIR:/home/build/output" \
    "$SDK_IMAGE" \
    bash -c "
        cd /home/build/openwrt
        # 更新 feeds 获取 python3-requests 等依赖
        ./scripts/feeds update -a
        ./scripts/feeds install -a
        # 编译 luci-app-easytier-eui
        make package/luci-app-easytier-eui/compile V=s
        # 复制产物
        cp bin/packages/*/base/luci-app-easytier-eui_*.ipk /home/build/output/ 2>/dev/null || true
        echo 'Build complete'
    "

echo "=== Output: $OUTPUT_DIR ==="
ls -la "$OUTPUT_DIR"/*.ipk 2>/dev/null || echo "  (no ipk found - check build errors above)"
```

### 10.4 GitHub Actions CI 流水线

`.github/workflows/build-openwrt.yml`（新建）：

```yaml
name: Build OpenWRT Package

on:
  workflow_dispatch:
    inputs:
      version:
        description: 'EasyTier-EUI version'
        required: true
        default: '2.4.0'
  push:
    tags:
      - 'v*'

jobs:
  prepare:
    runs-on: ubuntu-latest
    outputs:
      version: ${{ steps.version.outputs.value }}
    steps:
      - uses: actions/checkout@v4
      - id: version
        run: |
          VERSION="${{ github.event.inputs.version || github.ref_name }}"
          VERSION="${VERSION#v}"
          echo "value=$VERSION" >> "$GITHUB_OUTPUT"

  build-wrt:
    needs: prepare
    strategy:
      matrix:
        wrt-version: ['23.05', '24.10', '25.12']
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      # Step 1: 编译前端
      - uses: actions/setup-node@v4
        with: { node-version: '20' }
      - run: |
          cd frontend
          npm ci
          npm run build
          cd ..

      # Step 2: 准备 vendor 依赖
      - uses: actions/setup-python@v5
        with: { python-version: '3.11' }
      - run: |
          bash luci-app-easytier-eui/scripts/prepare-vendor.sh

      # Step 3: 复制源码到 luci-app-easytier-eui/
      - run: |
          rsync -a --exclude='.venv' --exclude='__pycache__' --exclude='*.pyc' \
                --exclude='build.py' --exclude='build_core.py' --exclude='main_ui.py' \
                backend/ luci-app-easytier-eui/backend/
          cp -r frontend/dist/* luci-app-easytier-eui/frontend-dist/

      # Step 4: Docker 编译
      - run: |
          bash luci-app-easytier-eui/scripts/docker-build.sh ${{ matrix.wrt-version }} x86_64

      # Step 5: 上传产物
      - uses: actions/upload-artifact@v4
        with:
          name: luci-app-easytier-eui-owrt${{ matrix.wrt-version }}
          path: dist/openwrt/*.ipk
```

---

## 11. 跨版本兼容策略

### 11.1 版本差异总结

| 特性 | 23.05 | 24.10 | 25.12 |
|---|---|---|---|
| 包管理器 | opkg | opkg | **apk** |
| 包格式 | `.ipk` | `.ipk` | **`.apk`** |
| LuCI 技术 | Lua | Lua + ucode | ucode |
| musl libc 版本 | 1.2.4 | 1.2.5 | 1.2.5+ |
| Linux kernel | 5.15 | 6.6 | 6.6+ |
| Python 版本 | 3.11 | 3.11 / 3.12 | 3.12 |
| init 系统 | procd | procd | procd |

### 11.2 兼容措施

| 风险点 | 措施 | 说明 |
|---|---|---|
| ipk vs apk 格式 | 同时产出两种格式 | Makefile 对 25.12 需调整为 apk 构建 |
| musl libc | 全系 musl 编译 psutil | 通过官方 `python3-psutil-src` 解决 |
| Python 版本 | 最低要求 Python 3.9 | 代码中避免 f-string 以外的高版本语法 |
| 不依赖 LuCI | EasyTier-EUI 是独立 Web 应用 | 完全不受 LuCI 版本变更影响 |
| UCI 兼容 | 使用基础 UCI 命令 | `uci get/set` 全版本一致 |
| procd 兼容 | 标准 procd 脚本 | `USE_PROCD=1` 格式全版本一致 |
| 文件路径 | 使用标准 FHS 路径 | `/opt/`, `/etc/`, `/var/` 各版统一 |

### 11.3 对 iStoreOS / QWRT 等衍生版

| 衍生版 | 基版 | 兼容情况 |
|---|---|---|
| iStoreOS | OpenWRT 21.02 / 23.05 | 使用 23.05 的 ipk |
| QWRT (Lean) | 自有版本 | 可能需要手动测试，理论兼容 23.05+ |
| ImmortalWrt | 跟踪 OpenWRT 主线 | 对应版本号即可 |

---

## 12. 测试验证清单

### 12.1 构建验证

- [ ] `luci-app-easytier-eui/Makefile` 语法正确（`make package/luci-app-easytier-eui/compile V=s` 无错误）
- [ ] `LUCI_PKGARCH:=all` 产出文件名不含架构后缀
- [ ] `.ipk` 包使用 `tar -tzf` 检查目录结构正确
- [ ] `.apk` 包使用 `tar -tzf` 检查目录结构正确
- [ ] 产物体积合理（预计 < 5MB，主要来自前端资源）

### 12.2 安装验证

- [ ] `opkg install luci-app-easytier-eui_*.ipk` 无依赖错误
- [ ] `apk add luci-app-easytier-eui_*.apk` 无依赖错误
- [ ] 安装后 LuCI 菜单中「服务」→「易组网」入口可见
- [ ] 安装后 `/etc/config/easytier-eui` 存在且格式正确
- [ ] 安装后 `/etc/init.d/easytier-eui` 存在且可执行
- [ ] 安装后 `/opt/easytier-eui/` 目录结构完整
- [ ] 安装后 `python3 -c "import tomlkit"` 可正常导入内嵌的 vendor 依赖
- [ ] 安装后 `python3 -c "import dns"` 可正常导入内嵌的 dns 依赖
- [ ] 安装后 `python3 -c "import requests"` 可正常导入系统包
- [ ] 安装后 `python3 -c "import psutil"` 可正常导入系统包

### 12.3 启动验证

- [ ] `/etc/init.d/easytier-eui start` 成功启动
- [ ] `ps | grep python3` 可看到 Python 进程
- [ ] `netstat -tlnp | grep 15666` 可看到监听端口
- [ ] `/etc/init.d/easytier-eui enable` 设置开机自启
- [ ] 重启后服务自动启动

### 12.4 功能验证

- [ ] 浏览器访问 `http://路由器IP:15666` 可看到前端页面
- [ ] 前端页面正常渲染（无 404）
- [ ] LuCI 页面（服务 → 易组网）显示服务运行状态
- [ ] LuCI 页面「Open EasyTier-EUI」按钮在新标签页正确打开
- [ ] API 请求正常返回（节点信息、配置管理等）
- [ ] EasyTier 核心能正常启动组网
- [ ] `/etc/init.d/easytier-eui stop` 正常停止
- [ ] `/etc/init.d/easytier-eui restart` 正常重启

### 12.5 兼容性验证

- [ ] OpenWRT 23.05 x86_64（虚拟机测试）
- [ ] OpenWRT 24.10 x86_64（虚拟机测试）
- [ ] OpenWRT 25.12 x86_64（虚拟机测试）
- [ ] ImmortalWrt 24.10 aarch64（树莓派 / 软路由测试）
- [ ] iStoreOS 23.05 x86_64（软路由测试）
- [ ] OpenWRT 23.05 armv7（`arm_cortex-a7_neon-vfpv4`，如 MT7621 设备）

### 12.6 卸载验证

- [ ] `opkg remove luci-app-easytier-eui` 正常卸载
- [ ] 卸载后 `/opt/easytier-eui` 目录被清理
- [ ] 卸载后 `/etc/config/easytier-eui` 保留（conffiles 行为）
- [ ] 卸载后 LuCI 菜单入口消失
- [ ] 卸载后服务停止且不再开机自启
- [ ] 卸载后 `/var/lib/easytier-eui` 数据目录保留（用户数据不丢失）

---

## 13. 发布产物矩阵

### 13.1 每版本产出文件

| 文件名 | 适用系统 | 格式 |
|---|---|---|
| `luci-app-easytier-eui_2.4.0-1_all.ipk` | OpenWRT 23.05, ImmortalWrt 23.05, iStoreOS | opkg |
| `luci-app-easytier-eui_2.4.0-1_all.ipk` | OpenWRT 24.10, ImmortalWrt 24.10 | opkg |
| `luci-app-easytier-eui_2.4.0-1_all.apk` | OpenWRT 25.12+ | apk |
| `easytier-core_2.7.0_x86_64.ipk` | x86_64 架构路由器 | opkg |
| `easytier-core_2.7.0_aarch64.ipk` | aarch64 架构路由器 | opkg |
| `easytier-core_2.7.0_armv7.ipk` | armv7 架构路由器 | opkg |

### 13.2 GitHub Release 结构

```
EasyTier-EUI v2.4.0
├── EasyTier-EUI-linux-x86_64-2.4.0.zip        # 现有: 桌面 Linux
├── EasyTier-EUI-linux-musl-x86_64-2.4.0.zip   # 现有: musl Linux
├── EasyTier-EUI-fnos-x86_64-2.4.0.fpk         # 现有: 飞牛
├── EasyTier-EUI-android-arm64-v8a-2.4.0.apk   # 现有: Android
│
├── luci-app-easytier-eui_2.4.0-1_all_owrt23.05.ipk     # ★ 新增
├── luci-app-easytier-eui_2.4.0-1_all_owrt24.10.ipk     # ★ 新增
├── luci-app-easytier-eui_2.4.0-1_all_owrt25.12.apk     # ★ 新增
├── easytier-core_2.7.0-1_x86_64_musl.ipk      # ★ 新增（可选，或用官方）
├── easytier-core_2.7.0-1_aarch64_musl.ipk     # ★ 新增（可选，或用官方）
└── easytier-core_2.7.0-1_armv7_musl.ipk       # ★ 新增（可选，或用官方）
```

---

## 附录 A: 实现任务分解

| 序号 | 任务 | 预估工时 | 依赖 | 产出 |
|---|---|---|---|---|
| 1 | 创建 `luci-app-easytier-eui/` 目录骨架 | 0.5h | 无 | 目录结构 |
| 2 | 编写 `Makefile` | 2h | 任务 1 | Makefile |
| 3 | 编写 `root/etc/init.d/easytier-eui` 服务脚本 | 1.5h | 任务 1 | init.d 脚本 |
| 4 | 编写 `root/etc/config/easytier-eui` + uci-defaults | 0.5h | 任务 1 | UCI 配置 |
| 5 | 编写 LuCI 控制器 `luasrc/controller/easytier_eui.lua` | 0.5h | 任务 1 | LuCI 菜单 |
| 6 | 编写 LuCI 视图 `luasrc/view/easytier_eui.htm` | 1h | 任务 5 | 启动页面 |
| 7 | 修改 `run_configs.py` 新增 WRT 模式检测 | 1h | 无 | 代码修改 |
| 8 | 在 `main_noui.py` 中添加 vendor sys.path | 0.5h | 任务 7 | 代码修改 |
| 9 | 编写 vendor 依赖准备脚本 | 1h | 无 | 构建脚本 |
| 10 | 编写 Docker 编译脚本 | 1.5h | 任务 2-6 | docker-build.sh |
| 11 | 编写 CI 流水线 `build-openwrt.yml` | 2h | 任务 2-10 | GitHub Actions |
| 12 | 本地构建测试 (x86_64) | 1h | 任务 2-10 | 验证 |
| 13 | Docker 构建测试 (多架构) | 2h | 任务 10 | 验证 |
| 14 | armv7 实机验证 | 2h | 任务 13 | 验证 |
| 15 | 文档更新（README 安装说明） | 1h | 任务 14 | README |

**总预估**: ~18.5h

## 附录 B: 关键风险与缓解

| 风险 | 概率 | 影响 | 缓解措施 |
|---|---|---|---|
| `easytier-core` 无官方 musl armv7 构建 | 中 | 高 | 需自行交叉编译 easytier-core（项目已有 Rust 源码） |
| OpenWRT SDK Docker 镜像不可用 | 低 | 中 | 备选：使用官方 imagebuilder 或自行构建 SDK |
| 25.12 apk 格式 Makefile 变更 | 中 | 中 | 关注 OpenWRT 主线变更，可能需要两套 Makefile |
| armv7 设备内存不足 | 高 | 低 | EasyTier-EUI 仅启动时占用，建议 >= 256MB RAM 设备 |
| Python 3.9 兼容性问题 | 低 | 低 | 当前代码使用 f-string, type hints，3.9 均支持 |

---

## 附录 C: 关键文件修改清单

### C.1 修改文件

| 文件 | 修改内容 | 行数变化 |
|---|---|---|
| `backend/utils/run_configs.py` | 新增 `is_openwrt()` + WRT 路径配置 | +25 行 |
| `backend/main_noui.py` | 新增 vendor sys.path 注入（在 import run_configs 之前） | +5 行 |
| `.github/workflows/build-openwrt.yml` | 新文件 | ~80 行 |

### C.2 新增文件（全部在 `luci-app-easytier-eui/` 目录下）

| 文件 | 用途 |
|---|---|
| `luci-app-easytier-eui/Makefile` | OpenWRT 包构建指令 |
| `luci-app-easytier-eui/root/etc/init.d/easytier-eui` | procd 服务脚本 |
| `luci-app-easytier-eui/root/etc/config/easytier-eui` | UCI 配置模板 |
| `luci-app-easytier-eui/root/etc/uci-defaults/99-easytier-eui` | 首次安装初始化 |
| `luci-app-easytier-eui/luasrc/controller/easytier_eui.lua` | LuCI 菜单控制器 |
| `luci-app-easytier-eui/luasrc/view/easytier_eui.htm` | LuCI 启动页面视图 |
| `luci-app-easytier-eui/scripts/build-ipk.sh` | 本地构建辅助 |
| `luci-app-easytier-eui/scripts/docker-build.sh` | Docker 编译 |
| `luci-app-easytier-eui/scripts/prepare-vendor.sh` | vendor 依赖准备 |