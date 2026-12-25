# EasyTier-EUI 项目 AI 约束

## ⚠️ 最高优先级：破坏性操作红线

> 2026-12-24 曾因 PowerShell 脚本把只读自动变量 `$home` 当作普通变量使用（`$home` 恒等于用户目录 `C:\Users\linbo`），配合 `Remove-Item $home -Recurse -Force -ErrorAction SilentlyContinue` 误删整个用户配置目录，导致 WSL2 `ext4.vhdx` 等数据永久丢失。
>
> **完整事故复盘与强制约束见 [破坏性操作与数据安全约束](./shell-safety.md)，执行任何含删除/覆盖/移动/清理/格式化/注销的命令或脚本前必须阅读并逐条遵守。**

硬性红线（摘要，完整条款以 `shell-safety.md` 为准）：

- **禁止**使用 `$home`/`$HOME`/`$env:USERPROFILE` 等自动变量或环境变量名作为自定义变量名；临时目录变量使用 `$taskTempRoot` 等显式命名。
- 脚本开头必须 `Set-StrictMode -Version Latest` 与 `$ErrorActionPreference = 'Stop'`，禁止用 `-ErrorAction SilentlyContinue` 掩盖删除/赋值异常。
- 递归删除前必须：`[IO.Path]::GetFullPath()` 解析绝对路径 → 校验严格位于脚本自建的专用临时根目录（如 `%TEMP%\eui-task-<guid>\`）内 → 反向拒绝盘符根/`C:\Users\*`/`AppData`/`C:\Windows`/工作区/关键数据目录 → 打印目标并确认；优先移动隔离而非删除。
- **禁止**对用户配置目录（`C:\Users\*`、AppData、`.ssh`、`.cargo`、`.rustup`、`.gradle`、`.android`、WSL 目录）、仓库/工作区、系统目录做任何递归删除、清空、覆盖或 `robocopy /MIR`。
- **禁止**未经备份与确认执行 `wsl --unregister`、删除 WSL 虚拟磁盘/注册表、`Format-Volume`、`Clear-Disk`、`git clean -fdx` 等不可逆操作。
- AI Agent 执行任何破坏性命令前必须先 dry-run 打印实际目标、校验安全根并取得用户明确确认；数据恢复时源盘只读、产物只写隔离目录、禁止覆盖已有文件。
- WSL `ext4.vhdx`、数据库、密钥、证书等重要数据不得只存在用户目录；WSL 需迁移到非用户目录或定期 `wsl --export` 到独立盘备份。

## 工具使用约束

### 禁止使用命令行操作
- **禁止** 使用 `RunCommand` 工具执行任何 shell/PowerShell 命令（包括 `git`、`gradlew`、`npm`、`python` 等）
- **禁止** 使用 `CheckCommandStatus`、`StopCommand` 工具
- 所有操作必须通过工具函数完成：`Read`、`Edit`、`Write`、`Glob`、`Grep`、`SearchCodebase`、`LS` 等
- 原因：PyCharm IDE下，是没法得到执行结果

### 文件读写换行符
- 当前项目运行在 **Windows** 系统，读写文件须使用 `\r\n`（CRLF）换行符
- 使用 `Write` 工具时，确保内容换行符为 `\r\n`，否则可能导致写入失败

## 技术栈关键信息

- **Kotlin 版本**: 2.0.0（`String.format()` 已移除，需用字符串插值替代）
- **Python 版本**: 3.12（通过 Chaquopy 17.0.0 嵌入）
- **前端**: Vue 3 + Varlet UI
- **FFI**: Python `ctypes` 调用 `libeasytier_ffi.so`（纯 Python FFI，无 JNI 层）

## 规范文档索引

- [破坏性操作与数据安全约束（强制）](./shell-safety.md) — **执行任何删除/覆盖/移动/清理/格式化/注销操作前必须阅读**。含 2026-12-24 `$home` 误删事故复盘、递归删除前后置校验、禁止清单与安全删除模板。
- [前端布局开发规范（移动 Web App Shell）](./frontend-layout-standard.md) — **修改任何页面布局 / 滚动 / 工具栏 / 底部导航前必须阅读**。核心约束：单一高度源 `--app-height`、全链路 `min-height: 0`、单屏单滚动容器、固定元素靠 flex 而非 `sticky`、滚动模式用 `data-scroll` 显式声明。