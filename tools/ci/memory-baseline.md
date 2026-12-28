# 内存基线（memory-baseline）

记录 `eui serve` 控制面空闲内存基线，作为 Rust 重写验收的参照。测量脚本：`tools/ci/mem_baseline.py` + `tools/ci/mem_baseline_server.py`。

## 测量方法

- 环境：WSL Ubuntu 26.04.1 LTS、glibc 2.43、Python 3.14.4（`backend/.venv-linux`）
- 方式：子进程启动 `main_noui.start_server('127.0.0.1', <port>)`（以 root 运行避免提权），空闲 30s 后读 `/proc/<pid>/status` 的 VmRSS / VmHWM，再等 10s 确认稳定
- 注意：Python 版已在启动早期执行 `mallopt(M_ARENA_MAX=2)`（`mem_util.py`），故该基线是「已调优」后的数值

## 结果（2026-12-23）

| 项 | 值 |
|---|---|
| Python `eui serve` 空闲 VmRSS | **34.0 MB**（34776 kB） |
| Python `eui serve` 空闲 VmHWM | 34.0 MB（34776 kB） |
| 稳定性 | +10s 后仍 34.0 MB |
| 环境 | glibc 2.43 / Python 3.14.4 / WSL Ubuntu 26.04 |

## 派生验收目标

- Rust `eui serve` 空闲 RSS ≤ **17 MB**（基线的 50%）。
- 绝对上限（软门禁）：**20 MB**。
- 体积：各 target 产物逐 release 记录，超阈值告警（基线稳定后收紧为硬门禁）。

## 待补

- ~~Rust `eui serve` 实测值（Phase 0/1 完成后回填）~~ → 已回填（Windows 本机，见下）。
- `easytier-core` 单实例、FFI host、系统服务增量（需相应二进制）。
- 若 Rust glibc 下实测 arena 膨胀，同样在启动早期 `mallopt` 或换 mimalloc/jemalloc。

## Rust 实测（2026-12-23，glibc Linux 权威 VmRSS + Windows 冒烟）

### glibc Linux（权威 VmRSS，与 Python 基线同口径）

> 环境：WSL Ubuntu 26.04 / glibc 2.43 / Rust 1.100.1（与 Python 基线同环境）。
> 方式：`eui serve`（`--no-default-features --features serve`）后台运行，读 `/proc/<pid>/status`。

| 项 | 值 |
|---|---|
| Rust `eui serve` 空闲 VmRSS | **2.7 MB**（2728 kB） |
| Rust `eui serve` 空闲 VmHWM | 2.7 MB（2728 kB） |
| 稳定性 | +5s 后仍 2.7 MB |
| 环境 | glibc 2.43 / Rust 1.100.1 / WSL Ubuntu 26.04 |

结论：Rust 版空闲 VmRSS **2.7 MB**，仅为 Python 基线（34.0 MB）的 **~8%**，远低于 **17 MB** 目标与 20 MB 软门禁。✅ 内存验收达标。

### Windows 冒烟（WorkingSet，供趋势参考）

| 项 | 值 |
|---|---|
| Rust `eui serve`（release）空闲 WorkingSet | 5.41 MB |
| Rust `eui serve`（release）空闲 PrivateBytes | 1.04 MB |
| 二进制体积（`eui.exe`，strip+lto+z） | 422 KB（0.41 MB） |
| 环境 | Windows 11 / MSVC / release（`opt-level=z` + `lto=thin`） |

## 产物体积记录（2026-12-25，各 target 当前产物）

完整 SHA256 与告警见 `artifacts/SIZE_REPORT.md`（由 `tools/ci/artifact_size_report.py` 扫描生成）；
阈值规则见 `tools/ci/size-baseline.json`，各打包脚本同时写入 `checksums.txt` 与
`artifact-sizes.json`（超阈值仅告警，不硬失败）。

| 产物 | 大小 | 验证 |
|---|---:|---|
| Android release `arm64-v8a` APK | 11.90 MB (12,474,545 B) | 双 ABI 分包；`versionName=2.7.020701-957009` |
| Android release `x86_64` APK | 12.52 MB (13,130,119 B) | 同上 |
| Android debug `arm64-v8a` / `x86_64` APK | 18.13 MB / 19.17 MB (19,006,542 / 20,097,650 B) | 同上 |
| Windows 桌面发布 `EasyTier-EUI-windows-x86_64-<ver>.zip` | 待新矩阵 CI 回填 | 内含 `EasyTier-EUI/eui-desktop.exe`（单一桌面产物；原 NSIS/MSI 与 `eui-desktop-windows-x64.zip` 已移除） |
| Windows headless 本地开发 `eui-windows-x64.zip` | 不参与发布 | `eui.exe + frontend + start-eui.bat`，`release=false` |
| Linux 发布 `eui-linux-<arch>-<glibc\|musl>.tar.gz` | 2.67 MB（musl x64 历史值）；其余待 CI 回填 | 四架构 × glibc/musl 共 8 包 |
| macOS 桌面发布 `EasyTier-EUI-macos-<arm64\|x64>-<ver>.zip` | 待新矩阵 CI 回填 | 顶层 `EasyTier-EUI.app`（`ditto` 打包，原 DMG / headless tar.gz 已移出发布） |
| 飞牛标准/用户版 `.fpk` | 12.13 MB / 12.13 MB (12,717,749 / 12,718,297 B) | 签名 + `smoke-fnos-fpk.sh` 通过 |
| OpenWrt `eui` ipk | 12.09 MB (12,681,262 B) | `smoke-openwrt-ipk.sh` 通过 |
| OpenWrt LuCI ipk | 1.5 KB (1,512 B) | 结构校验通过 |

尚未记录的 target：Windows 桌面 zip/macOS `.app.zip` 新命名产物、Linux arm64/armv7/riscv64、glibc 2.28 基线、
OpenWrt mips/mipsel/a53/a7/riscv64/loongarch64，需 CI 矩阵或对应交叉工具链产出后回填。

