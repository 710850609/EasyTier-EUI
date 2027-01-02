# 18 桌面版系统级开机自启与 `eui-boot-agent` 设计（Rust 版）

> 日期：2027-01-01
> 状态：已实现，待全平台真机/CI 验证（旧版托盘用户会话级开机自启已移除）
> 关联：`05-gui-desktop.md`、`08-api-contract.md`、`09-testing-ci.md`、`17-openwrt-istore-packaging.md`

## 1. 背景与目标

旧版桌面版托盘“开机自启”实际是用户会话级自启：

- Windows：`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
- macOS：`~/Library/LaunchAgents/com.easytier.eui.desktop.plist`
- Linux：`~/.config/autostart/easytier-eui.desktop`

Rust 4.1 已移除托盘“开机自启动”菜单项及对应注册代码，并在桌面启动时清理上述旧版遗留项；桌面 UI 不再随登录自动启动。这类启动方式只在用户登录桌面会话后执行，如果机器开机后停留在登录界面，桌面程序不会启动，STUN 也不会恢复。

新增目标：

1. 桌面版（Windows / macOS / Linux 桌面）提供一个**系统级开机启动**能力，不依赖用户登录。
2. 该能力只负责 EUI 需要补充管理的开机任务，当前只有 STUN。
3. 后续新增开机任务时，往固定任务配置写开关，由统一启动入口执行；不接受任意命令。
4. STUN 页面增加独立“开机自启”开关，不绑定某个具体 STUN 配置。
5. fnOS / OpenWrt / Docker / Linux 无头版不显示该开关，沿用各自已有系统服务启动行为。
6. 组网配置的开机自启继续由 EasyTier 内核自身提供的系统服务机制负责，`eui-boot-agent` 不介入组网。

## 2. 核心设计决策

### 2.1 轻量一次性 `eui-boot-agent`

新增独立二进制 `eui-boot-agent`：

- 不依赖 Tauri、WebView、HTTP 服务；
- 不常驻，执行完即退出；
- 由系统级开机任务/服务调用；
- 仅读取任务配置并执行固定任务；
- EasyTier core 与 STUN 本身为 detached 进程，不依赖 agent 存活；
- 桌面端用户登录后启动的 UI 与系统级 agent 解耦，UI 仍负责托盘和交互。

平台承载方式：

| 平台 | 系统级注册方式 | 权限 |
|---|---|---|
| Windows | 任务计划程序（`schtasks` 开机任务）或系统服务 | 管理员/UAC |
| macOS | `/Library/LaunchDaemons/com.easytier.eui.bootagent.plist` | 管理员授权 |
| Linux 桌面 | systemd 系统级 oneshot unit | root / pkexec |

> 说明：Windows 第一阶段使用开机任务实现一次性启动，避免为绿色 exe 增加完整 Windows SCM 服务协议复杂度；后续如需改为常驻服务再单独演进。

### 2.2 任务配置只保存功能开关，不保存具体 STUN ID

使用 `<data_dir>/boot_tasks.json`：

```json
{
  "version": 1,
  "tasks": {
    "stun": true
  }
}
```

约束：

- 只保存固定任务开关；
- 不保存具体 STUN 配置 ID，STUN 配置仍只维护在 `stun.json`；
- 不保存任意命令、任意可执行路径或 shell 参数；
- 保留未知任务键以便前向兼容；
- 任务配置读取/写入使用原子写入；
- `eui-boot-agent` 只执行代码内置的固定 handler。

### 2.3 统一 STUN 启动入口

新增统一 boot task 执行入口：

- 读取 `boot_tasks.json`；
- `tasks.stun == true` 时调用 STUN 启动入口；
- STUN 启动入口复用 `StunService::start_enable()`，启动 `stun.json` 中 `status=1` 的配置；
- 不接收 STUN ID 参数；
- 桌面 boot agent 与桌面应用启动恢复逻辑共用该入口；
- 后续新增任务也在同一模块注册固定 handler。

### 2.4 桌面版启动行为与全局开关一致

桌面版 STUN 全局开关打开时：

- `eui-boot-agent` 在开机阶段启动已启用的 STUN；
- 用户登录后桌面 UI 启动时再次执行启动任务是幂等的，不会重复启动。

桌面版 STUN 全局开关关闭时：

- 不注册/不启用系统级 STUN 开机任务；
- 桌面 UI 启动时也不无条件自动恢复 STUN，避免出现“开关关闭但登录后又自动启动”的不一致；
- 每个 STUN 配置的手动“启动/停止”按钮仍然独立可用。

### 2.5 平台显示范围

仅桌面版显示 STUN 页面“开机自启”开关：

- 显示：Windows / macOS / Linux 桌面；
- 隐藏：fnOS（`trim`）、OpenWrt（`openwrt`）、Docker、Linux 无头；
- Android 本来不显示 STUN 页面。

后端 `settings.sys_info` 增加 `is_desktop` 字段（由 `desktop` 编译 feature 决定），前端据此控制显示，不能仅依赖 `platform === 'linux'`。

无头平台的 STUN 启动行为保持不变：

- fnOS：`fn-service start` 启动 STUN；
- OpenWrt：init `start-all` / `eui serve` 启动 STUN；
- Docker：容器启动 `eui serve` 后恢复 STUN；
- Linux 无头：用户配置的 `eui serve` 服务启动时恢复 STUN。

### 2.6 组网开机自启不由 boot agent 负责

EasyTier 组网配置的开机自启继续使用内核提供的服务机制（`easytier-cli service install` 对应的系统服务）。

因此：

- `boot_tasks.json` 不记录网络配置；
- `eui-boot-agent` 不调用 `InstanceService::start_all()`；
- 桌面 UI 启动恢复逻辑不替代内核组网自启；桌面端启动恢复只处理 boot tasks（STUN）。

## 3. 数据流

```text
STUN 页面开关
    │
    ▼
后端 stun.set_boot_autostart(enabled)
    ├── 关闭：写 boot_tasks.json stun=false；卸载系统级任务
    └── 开启：注册系统级任务（管理员授权）；写 stun=true
            │
            ▼
系统开机
    │
    ▼
eui-boot-agent --home <绝对数据目录>
    ├── 读取 <data_dir>/boot_tasks.json
    ├── tasks.stun=true → StunService::start_enable()
    └── 退出
            │
            ▼
natmap detached 进程运行
```

## 4. 平台注册细节

### 4.1 Windows

- 任务名：`EasyTier-EUI Boot Agent`（固定名称）；
- 命令：`"<agent.exe>" --home "<data_dir>"`；
- 触发：开机启动（`/SC ONSTART`），运行账户 `SYSTEM`；
- 创建/删除通过 UAC 提权执行；
- 绿色版路径要求：agent 与桌面可执行文件同目录；程序目录移动后需重新注册；
- 卸载/关闭时删除任务。

### 4.2 macOS

- plist：`/Library/LaunchDaemons/com.easytier.eui.bootagent.plist`；
- `ProgramArguments = [<agent>, "--home", <data_dir>]`；
- `RunAtLoad = true`；
- 安装后执行 `launchctl bootstrap system ...`；
- 通过系统管理员授权写入/删除。

> 注意：桌面端当前数据目录为 `~/Library/Application Support/EasyTier-EUI`；注册时把解析后的绝对路径写入 plist 的 `--home`，避免 root 用户 `~` 解析到 `/var/root`。多用户/移动数据目录的限制需在后续版本明确。

### 4.3 Linux 桌面

- unit：`/etc/systemd/system/easytier-eui-boot-agent.service`；
- `Type=oneshot`；
- `ExecStart=<agent> --home <data_dir>`；
- 安装后 `systemctl daemon-reload` + `systemctl enable easytier-eui-boot-agent.service`；
- 通过 `pkexec` 提权；无 systemd 环境返回清晰错误；
- 关闭时 `systemctl disable` 并删除 unit 文件。

## 5. API 与 UI

### 5.1 后端 API

新增：

- `GET /api/stun/get_boot_autostart`
  - 返回 `{ "supported": bool, "enabled": bool, "service_installed": bool }`
- `POST /api/stun/set_boot_autostart`，参数 `{ "enabled": bool }`
  - 桌面版执行安装/卸载并写配置；
  - 非桌面版返回不支持错误（前端已隐藏入口）。

`settings.sys_info` 增加 `is_desktop`。

### 5.2 STUN 页面 UI

- 仅 `is_desktop == true` 时显示开关；
- 文案：
  - 标题：`开机自启`
  - 提示：`开启后由系统服务在开机时运行，无需登录，自动恢复已启用的 STUN 配置；需要管理员权限`
- 和具体 STUN 配置的启动/停止按钮互相独立；
- 开启失败（用户取消 UAC/授权、路径找不到 agent、系统不支持）时提示错误并保持关闭；
- 关闭时清理任务配置与系统注册。

## 6. 打包与更新

- 桌面版产物中同时包含 `eui-boot-agent`：
  - Windows zip：`EasyTier-EUI/eui-boot-agent.exe`
  - Linux tar.gz：`EasyTier-EUI/eui-boot-agent`
  - macOS app：`EasyTier-EUI.app/Contents/MacOS/eui-boot-agent`
- `package-desktop.py` 负责构建并打包 agent；
- 桌面自更新替换文件时 agent 与主程序一并更新；系统任务路径不变时无需重新注册；
- 更新后若主程序/agent 路径变化，需提示重新开启开机自启；
- README 和安装说明说明绿色版路径要求与权限要求。

## 7. 安全约束

- 系统级任务只执行固定 agent 和固定参数 `--home`；
- `boot_tasks.json` 只接受固定任务布尔开关，不接受任意命令行；
- 安装/卸载必须经过管理员授权，失败时不得假装已启用；
- 当前 STUN 由脚本启动 natmap；如需后续改为 Rust supervisor，必须先检查参数校验/注入风险，详见 `19-stun-script-vs-rust-runner.md`。

## 8. 测试与验收

- `eui-config` / `eui-service`：
  - `BootTasks` 默认值、未知键保留、原子写入；
  - `run_boot_tasks` 在 `stun=false` 不启动、`stun=true` 调用 STUN 入口；
- `eui-boot-agent`：
  - 无配置/关闭任务时成功退出；
  - `--home` 与默认布局解析；
- `eui-service` API 契约：
  - `get_boot_autostart` 字段契约；
  - 非桌面/桌面 behavior 单测；
- 前端：
  - 非桌面不渲染开关；
  - 桌面开关加载状态、权限失败提示；
- 打包校验：
  - 三个桌面平台产物包含 `eui-boot-agent`；
- 真机验收（待外部环境）：
  - Windows 未登录开机任务启动 STUN；
  - macOS LaunchDaemon 重启后启动 STUN；
  - Linux systemd oneshot 启动 STUN；
  - 关闭开关后重启不再启动 STUN；
  - 卸载/移动目录后的任务清理提示。
