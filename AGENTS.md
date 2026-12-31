# AGENTS.md

本仓库的 AI / 自动化约束入口，**开始任何操作前必须先阅读**：

1. [项目 AI 约束](./docs/rules/project_rules.md) — 工具使用、规范文档索引与最高优先级安全红线。
2. [破坏性操作与数据安全约束（强制）](./docs/rules/shell-safety.md) — 2026-12-24 `$home` 误删 `C:\Users\linbo` 事故复盘与永久规范。

## 必须遵守的安全红线（摘要）

- 禁止把 `$home` / `$HOME` / `$env:USERPROFILE` 等自动变量名当作自定义变量；临时目录变量用 `$taskTempRoot` 等显式命名。
- 任何删除/覆盖/移动/清理/格式化/注销操作前必须：设置 `Set-StrictMode -Version Latest` 和 `$ErrorActionPreference = 'Stop'` → 解析绝对路径 → 校验严格位于脚本自建专用临时根目录（如 `%TEMP%\eui-task-<guid>\`）→ 反向拒绝盘符根、`C:\Users\*`、AppData、`C:\Windows`、工作区、关键数据目录 → 打印目标并确认。
- 禁止对用户配置目录、仓库/工作区、系统目录执行递归删除、清空、覆盖或 `robocopy /MIR`。
- 禁止用 `-ErrorAction SilentlyContinue` 掩盖删除/赋值异常；禁止未备份确认执行 `wsl --unregister`、`Format-Volume`、`Clear-Disk`、`git clean -fdx` 等不可逆操作。
- 数据恢复时源盘只读、产物只写隔离目录、禁止覆盖已有文件。
- 完整条款见 [docs/rules/shell-safety.md](./docs/rules/shell-safety.md)，违反视为严重事故。
