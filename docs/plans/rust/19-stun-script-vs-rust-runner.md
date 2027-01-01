# 19 STUN 运行方式：脚本包装 vs Rust + natmap 分析

> 日期：2027-01-01
> 状态：分析结论，暂不改变现有 STUN 运行实现
> 关联：`rust/crates/control/eui-service/src/stun.rs`、`18-boot-agent-autostart.md`

## 1. 当前实现

目前 Rust 只负责 STUN 配置与生命周期，真正的 NAT 穿透由外部 `natmap` 二进制完成。Rust 为每个 STUN 配置生成两层脚本：

1. `launcher.sh` / `launcher.bat`
   - 循环运行 `natmap`；
   - 捕获 natmap 输出并维护最近 4 行错误日志；
   - Windows 通过 `cmd.exe` 管道到 `powershell.exe` 处理 UTF-8 日志；
   - Unix 通过 `sh` 循环 + `tail`/`mv` 每次输出重写日志文件。

2. `callback.sh` / `callback.bat`
   - natmap 公网映射变化时执行；
   - 写入 `mapping.json`；
   - 调用 `update_dns_dynv6.sh/.bat` 更新 DNS TXT；
   - 再更新 `mapping.json` / 日志；
   - Windows 回调中多次启动 PowerShell 处理时间、JSON 和日志截断。

进程关系：

```text
eui / eui-desktop
    └── detached launcher (cmd/sh)
            ├── natmap
            └── PowerShell / shell pipeline
```

## 2. 当前脚本实现的问题

### 2.1 内存

- **Windows 是主要问题**：
  - 每个 STUN 配置除了 `natmap.exe` 和 `cmd.exe`，还会额外常驻一个 `powershell.exe` 作为输出处理管道；
  - PowerShell 进程典型工作集约 30–80 MB（不同 Windows 版本和环境差异较大）；
  - 如果同时启用多个 STUN 配置，内存开销按配置数线性增加；
  - 回调触发时还会临时启动 PowerShell，产生额外峰值内存和启动延迟。
- **Unix/macOS**：
  - `sh` 常驻进程通常只有约 1–2 MB 级别；
  - 但 `tail`/`mv`、`date`、`sed` 等外部命令会频繁 fork/exec，增加 CPU 与磁盘 I/O。

### 2.2 CPU / 启动延迟

- Windows 每次 STUN 启动都启动 PowerShell 管道，初始化和 UTF-8 处理延迟明显；
- 回调触发时 Windows 批处理多次调用 PowerShell，单次回调延迟可达数百毫秒到数秒；
- Unix 每条 natmap 输出都执行 `date`、`echo >>`、`tail`、`mv`，输出频繁时开销明显；
- 日志每次重写整个文件，存在无谓 I/O。

### 2.3 可靠性与安全

- 配置字段拼接进 shell/batch 脚本，存在引号/特殊字符处理风险；
- Windows 依赖 `cmd.exe`、PowerShell、ping 等系统组件，路径/编码/权限差异多；
- 进程停止依赖 launcher PID，需要跨平台杀进程树；
- callback 脚本中 JSON/DNS 处理可读性差，错误路径不容易统一；
- `natmap` 的 PID 不是直接可管理的子进程，stderr 日志和退出码会被脚本层吞掉或延迟。

## 3. Rust + natmap 方案

保留 `natmap` 二进制，不重新实现 NAT 穿透协议；把脚本层替换为轻量 Rust **STUN runner / supervisor** 或由 `eui` 的 Rust 进程直接管理：

```text
eui / eui-boot-agent
    ├── 读取 stun.json
    ├── 直接 spawn natmap（无 shell）
    ├── Rust 读取 stdout/stderr → 内存环形缓冲 → 按需落盘
    ├── 直接解析回调参数 / 调用 DNS HTTP API（Rust JSON + HTTP）
    └── 直接管理 natmap PID / 停止进程树
```

需要解决的实现点：

1. `natmap` 的 callback 机制：当前通过 `-e callback_script` 让 natmap 调用脚本并传 6 个参数；
   - 可以让 `-e` 指向 `eui` 自身的隐藏子命令，但 natmap 只传固定 6 个参数，需要把配置 ID 编码到每个配置的轻量入口（或保留一个极小的参数转发 shim，或确认 natmap 是否支持带参数 callback）；
   - 若保留 `eui` 隐藏子命令，最好由 Rust 直接写一个很小的 callback 入口，而不是完整 bat/sh 逻辑。
2. DNS dynv6 更新脚本目前是外部资产；Rust 可以直接发 HTTP 请求，但要保持与脚本一致的接口行为和错误日志。
3. 进程停止、natmap 自动重试循环、`status` 检查、错误文本格式要保持兼容。
4. 需要为 stdout/stderr 环形缓冲、natmap 退出重试、跨平台进程清理补测试。

## 4. 性能/内存对比（估算）

> 以下为架构量级估算，不是实机基准；真实验证需 Windows/Linux/macOS 各跑 1 / 3 / 5 个 STUN 配置并记录 WorkingSet/VmRSS、CPU、启动耗时。

| 指标 | 当前脚本实现 | Rust runner + natmap | 结论 |
|---|---|---|---|
| Windows 单配置内存 | natmap + cmd + PowerShell，幂等常驻约 +30–80 MB | natmap + 轻量 Rust 进程，运行体估计数 MB 级 | Windows 显著改善 |
| Linux/macOS 单配置内存 | natmap + sh，约 MB 级 | natmap + Rust，约 MB 级 | 差距小，主要收益是减少 fork |
| 回调延迟 | 启动 shell / PowerShell / DNS 脚本 | Rust 直接处理 HTTP（或启动小 helper） | Rust 明显更快 |
| natmap 日志处理 | 每行 fork tail/mv 或 PowerShell 管道 | 内存环形缓冲 + 批量写盘 | Rust CPU/I/O 更低 |
| 启动延迟 | Windows PowerShell 初始化明显 | Rust runner + natmap 启动 | Rust 更快 |
| 可维护性/安全 | shell 拼接、跨平台分支多 | 统一 Rust 逻辑、无 shell 注入面 | Rust 更好 |
| 实现风险 | 现有已工作 | 需重做回调、DNS、日志、重试、进程管理 | 中等偏高 |

## 5. 结论与建议

1. **没有必要用 Rust 重写 natmap 本身**：natmap 是成熟的 NAT 穿透实现，重写风险大、收益低。
2. **建议保留 natmap，先继续使用当前脚本实现**，除非满足以下任一条件：
   - Windows 用户同时启用多个 STUN，观察到 PowerShell 内存占用明显（>50 MB/配置）；
   - 需要把 STUN 纳入 `eui-boot-agent` 并减少启动延迟/进程数；
   - 需要提升安全性，消除配置字段进入 shell/bat 脚本的注入风险；
   - 需要更稳定的回调/DNS/日志行为。
3. **推荐分阶段**：
   - 第一阶段保持现有脚本实现不变，先完成 `eui-boot-agent` 和 STUN 开机自启开关；
   - 第二阶段增加 Windows/Linux/macOS 基准采集；如果 Windows 内存或启动延迟问题明显，再实现 **Rust runner + natmap**（优先从 launcher 进程管理开始，再迁移 callback/DNS 到 Rust）；
   - 如果改成 Rust runner，必须先在 CLI/API 层校验所有 STUN 字段，禁止 shell 拼接，并保留 natmap 外部二进制和配置兼容。
