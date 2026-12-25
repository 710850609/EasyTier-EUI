# 破坏性操作与数据安全约束（强制）

> 本文件由 2026-12-24 误删 `C:\Users\linbo` 事故复盘产生，是仓库内**最高优先级**的安全约束。
> 任何 AI Agent、自动化脚本、CI 任务或开发者在本项目/本机执行命令、脚本、清理、恢复操作前，必须阅读并遵守本文件。
> 违反以下任一条，视为严重事故。

## 一、事故复盘（2026-12-24）

### 1.1 直接原因

清理临时目录的 PowerShell 脚本把 `$home` 当成普通变量使用：

```powershell
# 错误示例（禁止照抄）
$home = Join-Path $env:TEMP "some-cleanup-dir"
# ...后续逻辑...
Remove-Item $home -Recurse -Force -ErrorAction SilentlyContinue
```

- PowerShell 变量名**不区分大小写**，`$home` / `$HOME` 是**只读自动变量**，值恒为当前用户主目录（`C:\Users\linbo`）。
- `$home = ...` 赋值失败（对只读变量赋值会报错）；在没有设置 `$ErrorActionPreference = 'Stop'` 的情况下脚本继续执行。
- 随后的 `Remove-Item $home -Recurse -Force` 实际等价于递归删除整个 `C:\Users\linbo`。
- 该脚本在历史会话中触发了两次（2026-12-24 00:12:51 与 09:40:09），第二次彻底删除了用户配置目录。
- `-ErrorAction SilentlyContinue` 掩盖了删除过程中的异常，使问题未能及时暴露。

### 1.2 放大因素

1. **未校验删除目标**：没有把目标解析为绝对路径，没有限制必须位于专用临时子目录内，没有 dry-run / 确认步骤。
2. **`-Recurse -Force` 直接递归删除**：`Remove-Item` 不进回收站，直接标记删除并释放簇；SSD 已开启 TRIM（`fsutil behavior query DisableDeleteNotify = 0`），释放空间会被系统/程序逐步复用。
3. **无备份与快照**：无卷影副本（`vssadmin list shadows` 为空）、无文件历史、无还原点。
4. **关键数据存放在用户目录**：WSL2 发行版 `Ubuntu-26.04` 的虚拟磁盘 `ext4.vhdx` 位于 `C:\Users\linbo\AppData\Local\wsl\{62a476a8-281e-4c79-9385-ca74ca76cd62}\ext4.vhdx`，与 `.cargo`、`.rustup`、`.gradle`、`.android`、`.ssh`、Documents、Desktop、AppData 等一起被一并删除；且从未做过 `wsl --export` 备份。
5. **恢复窗口有限**：USN Journal 只保留了约 09:48:40 之后的事件；更早删除的 WSL 虚拟磁盘、`.cargo`、`.rustup`、`.gradle`、`.android`、`.ssh`、OneDrive、Desktop 等无法通过 USN 匹配；其 MFT 记录已被后续系统活动复用/清零。

### 1.3 影响

- `C:\Users\linbo` 整个用户配置目录被删。
- 通过只读解析 NTFS MFT + USN Journal，在 D 盘恢复出 **116,596 个文件 / 10.28 GB**；其中 **116,551 个**已回拷到 `C:\Users\linbo`，45 个因目标已存在跳过，0 个失败。
- **WSL2 `Ubuntu-26.04` 的 `ext4.vhdx` 丢失且无法恢复**：现有 MFT 扫描缓存中 `ext4.vhdx` 删除记录 `size=0`、`runs=[]`，无数据簇可还原；恢复清单中无任何 `vhdx`/`wsl` 文件。WSL 注册表项仍指向不存在的路径，导致 `wsl list` 报 `ERROR_PATH_NOT_FOUND`。
- `.ssh`、OneDrive、Videos、Desktop、`.wslconfig`、旧 `.cargo/.rustup/.gradle/.android` 缓存等也因同样的时间窗口原因未能恢复。
- 9 个 NTFS 压缩/加密文件与 1 个无数据属性文件无法恢复；约 3.6 万条更早的删除记录（缓存、node_modules 等）因 MFT 记录被复用未恢复。
- 事后重建了 rustup/cargo 1.100.1、rustfmt/clippy、Android targets、cargo-ndk、Gradle 8.14.3 等工具链。

## 二、永久硬约束（禁止违反）

### 2.1 变量命名与 PowerShell 规范

- **禁止**将任何 PowerShell 自动变量/环境变量名用作自定义变量或对其重新赋值，包括但不限于：
  `$home`、`$HOME`、`$env:USERPROFILE`、`$env:LOCALAPPDATA`、`$env:APPDATA`、`$env:TEMP`、`$env:TMP`、`$PID`、`$PWD`、`$PROFILE`、`$Host`、`$args`、`$input`、`$error`、`$Matches`、`$null`、`$true`、`$false`。
- 临时目录/工作目录必须使用语义明确的非保留名称，例如 `$taskTempRoot`、`$scriptWorkDir`、`$cleanupDir`。
- 所有涉及文件操作的脚本开头必须写：
  ```powershell
  Set-StrictMode -Version Latest
  $ErrorActionPreference = 'Stop'
  ```
- **禁止**在删除、赋值、路径解析等关键步骤使用 `-ErrorAction SilentlyContinue`、`2>$null`、`| Out-Null` 掩盖错误。
- 临时目录必须由程序生成唯一路径并显式创建，例如：
  ```powershell
  $taskTempRoot = Join-Path ([IO.Path]::GetTempPath()) ('eui-task-' + [guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Path $taskTempRoot -Force | Out-Null
  ```
  不得把环境变量本身或用户输入直接当作递归删除根路径。

### 2.2 递归删除 / 覆盖 / 移动的前置条件（缺一不可）

任何递归删除（`Remove-Item -Recurse`、`rm -rf`、`del /s`、`rmdir /s`、`robocopy /MIR`、`git clean -fdx` 等）、覆盖或移动操作，执行前必须同时满足：

1. **显式解析绝对路径**：`$full = [IO.Path]::GetFullPath($target)`；拒绝空字符串、`.`、`..` 与含通配符 `* ? [ ] < > |` 的路径。
2. **安全根白名单校验**：目标必须**严格位于**脚本自己创建的专用临时根目录内（例如 `%TEMP%\eui-task-<guid>\...`），且路径前缀比较使用 `StartsWith(..., OrdinalIgnoreCase)` 并带结尾反斜杠；不满足立即 abort/throw。
3. **反向保护校验**：目标不得等于或包含以下任一受保护路径（含其父级/子级）：
   - 盘符根目录（`C:\`、`D:\` 等）
   - `C:\Windows`、`C:\Program Files`、`C:\Program Files (x86)`、`C:\ProgramData`
   - `C:\Users`、`C:\Users\<当前用户>`（含其整个子树）
   - `%APPDATA%`、`%LOCALAPPDATA%`、`%USERPROFILE%`、`%TEMP%` 根目录本身
   - 当前仓库工作区/子模块根目录
   - `AppData\Local\wsl` 等关键虚拟磁盘/配置目录
   - 任何符号链接/联接点指向的上述位置（不得跟随 reparse point 递归删除）
4. **先打印、后确认**：实际删除前必须输出解析后的绝对路径和将删除的对象；优先使用 `-WhatIf` / `SupportsShouldProcess`；面向用户/生产环境的删除必须经用户明确确认。
5. **优先非破坏方式**：能用移动隔离（移入回收站/隔离目录）、保留文件或显式覆盖单个文件解决的，禁止递归删除。
6. **可审计**：记录删除目标、数量与结果到日志。

### 2.3 绝对禁止清单

- 禁止对用户配置目录（`C:\Users\*`、`AppData`、`.ssh`、`.cargo`、`.rustup`、`.gradle`、`.android`、`.config`、WSL 目录、浏览器资料、IDE 配置）执行任何递归删除、清空、覆盖或 `robocopy /MIR`。
- 禁止对仓库根目录、工作区、系统目录、盘符根目录、磁盘分区、以及任何未经白名单校验的变量/环境变量路径执行递归删除。
- 禁止在未备份、未导出、未确认的情况下执行：
  `wsl --unregister`、`wsl --uninstall`、删除 `HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss`、`Format-Volume`、`Clear-Disk`、`Remove-Partition`、`diskpart clean`、`vssadmin delete shadows`、`git clean -fdx`、`Remove-Item -Recurse -Force` 于未知路径。
- 禁止编写/运行“清理临时目录”类脚本时把根目录指向 `%TEMP%`、`C:\Users\<user>`、项目目录或任何共享目录。
- 禁止未经审阅直接执行包含变量拼接路径的破坏性脚本；禁止用 `-ErrorAction SilentlyContinue` 或 `try {} catch {}` 静默吞掉删除失败/赋值失败。
- 禁止用 `$home`、`$HOME`、`$profile` 等保留变量名保存任何自定义值（含函数参数名、循环变量名、`param($home)`）。

### 2.4 数据保护要求

- 关键数据（WSL 虚拟磁盘、数据库、密钥、证书、`.env`、备份、文档）不得只存放在用户主目录单一位置。
- WSL 发行版：`ext4.vhdx` 应迁移/创建到非用户配置目录（如 `D:\wsl\...`）或定期执行 `wsl --export <distro> <独立盘路径>.tar` 备份；升级、注销、重装前必须先导出备份并验证可导入。
- 对重要数据目录执行清理/重构前，先做独立盘备份并验证可恢复。

### 2.5 AI Agent / 自动化执行约束

- 执行任何包含删除/覆盖/移动/格式化/注销/清理的命令或脚本前，必须先：
  1. 说明将影响的目标路径与范围；
  2. 检查/打印实际解析后的绝对路径（dry-run）；
  3. 对照本文件做安全根与禁止清单校验；
  4. 涉及用户数据或不可逆操作时，先获得用户明确确认再执行。
- 不得凭猜测直接执行具有破坏性的单行命令（尤其是 `Remove-Item`、`rm`、`del`、`rd`、`rmdir`、`Format-*`、`Clear-*`、`wsl --unregister` 等）。
- 数据恢复场景：源盘只读访问；恢复产物只写隔离输出目录（如 `D:\eui-recovery\...`）；未经用户确认不得回写源盘；回拷时禁止覆盖已存在文件（冲突记录并跳过）。
- 出现命令执行失败/异常时立即中止并报告，禁止用 `SilentlyContinue`、`|| true`、空 `catch` 继续执行后续破坏性步骤。

## 三、安全删除参考模板

```powershell
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$taskTempRoot = Join-Path ([IO.Path]::GetTempPath()) ('eui-task-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $taskTempRoot -Force | Out-Null

function Remove-SafeTaskRoot {
    param([Parameter(Mandatory)][string]$TaskRoot)

    $tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    $full = [IO.Path]::GetFullPath($TaskRoot).TrimEnd('\')

    if ($full -match '[*?<>|]') { throw "refuse: invalid char in path: $full" }
    if (-not $full.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase)) {
        throw "refuse: not under system TEMP: $full"
    }
    $leaf = Split-Path -Leaf $full
    if ($leaf -notmatch '^eui-task-[0-9a-f]{32}$') {
        throw "refuse: task root name must match eui-task-<guid>: $full"
    }
    Write-Output "DELETE task temp root: $full"
    if (Test-Path -LiteralPath $full) {
        Remove-Item -LiteralPath $full -Recurse -Force
    }
}

# 只允许删除本脚本创建的 eui-task-<guid> 临时根目录
# 删除其中单个生成文件时同样必须先校验其绝对路径位于 $taskTempRoot 内
# Remove-SafeTaskRoot -TaskRoot $taskTempRoot
```

## 四、禁止示例（反面教材）

```powershell
# ❌ 绝对禁止：$home 是只读自动变量（= 用户目录），赋值失败后 Remove-Item 会删除整个用户目录
$home = Join-Path $env:TEMP "cleanup"
Remove-Item $home -Recurse -Force -ErrorAction SilentlyContinue

# ❌ 禁止：直接对 TEMP / 用户目录 / 未知变量做递归删除
Remove-Item $env:TEMP -Recurse -Force
Remove-Item $env:USERPROFILE -Recurse -Force

# ❌ 禁止：没有前置校验与确认就递归删除
Remove-Item $someDir -Recurse -Force
```
