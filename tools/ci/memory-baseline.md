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

## 产物体积记录（2026-12-28，单一产物矩阵 CI run `52214310600`）

完整 SHA256 与告警见各 artifact 的 `checksums.txt` / `artifact-sizes.json`（由 `tools/ci/artifact_size_report.py`
扫描生成）；阈值规则见 `tools/ci/size-baseline.json`（超阈值仅告警，不硬失败）。本轮所有 `artifact-sizes.json`
`warnings=[]`。

| 产物 | 大小 | 验证 |
|---|---:|---|
| Android release `arm64-v8a` APK | 12.08 MB (12,671,285 B) | 分 ABI；CI 产物 `versionName=2.7.020701-957009` |
| Android release `x86_64` APK | 12.72 MB (13,337,123 B) | 同上 |
| Android debug `arm64-v8a` / `x86_64` APK | 18.13 MB / 19.17 MB (19,006,542 / 20,097,650 B) | 本地历史产物（`versionName=2.7.020701-957009`） |
| Windows 桌面发布 `EasyTier-EUI-windows-x86_64-<ver>.zip` | 5.78 MB (6,064,603 B) | 内含 `EasyTier-EUI/{eui-desktop.exe,README.txt,BUILD_INFO.txt}`；`product_variant=desktop`、`signing=unsigned-preview` |
| Linux 发布 `EasyTier-EUI-linux-<glibc\|musl>-<arch>-<ver>.tar.gz`（历史，2026-12-28 矩阵） | 8 包 2.23–2.86 MB（2,341,464–2,997,015 B）：x64 2.79/2.86、arm64 2.69/2.73、armv7 2.34/2.37、riscv64 2.50/2.55 | 四架构 × glibc 2.28/musl 各一包；glibc 符号上限与 musl 静态校验通过；2026-12-30 起重构为无头单一 musl + 桌面 x86_64（见下） |
| macOS 桌面发布 `EasyTier-EUI-macos-<arm64\|x64>-<ver>.zip` | arm64 6.17 MB (6,466,171 B)；x64 6.48 MB (6,794,388 B) | 顶层 `EasyTier-EUI.app`；`ditto` 打包/回环解压验签、可执行位 `0755`、`signing=unsigned-preview` |
| 飞牛标准/用户版 `.fpk` | x86_64 12.33 MB (12,931,747 / 12,932,361 B)；aarch64 10.44 MB (10,944,209 / 10,944,467 B) | 签名 + `smoke-fnos-fpk.sh` 通过 |
| OpenWrt `eui` 24.10 ipk（x86_64 / aarch64_generic） | 2.87 / 2.73 MB (3,006,226 / 2,865,182 B) | `max_glibc`/musl 静态由 `package-openwrt.py` 校验；`smoke-openwrt-ipk.sh` 通过 |
| OpenWrt `eui` 25.12 apk（x86_64 / aarch64_generic） | 2.86 / 2.73 MB (2,996,940 / 2,860,666 B) | SDK 构建；同 artifact 含 LuCI/meta apk |
| OpenWrt `eui` MIPS ipk（mips_24kc / mipsel_24kc） | 3.11 / 3.07 MB (3,259,898 / 3,217,770 B) | `rust-mips.yml` build-std；含 LuCI ipk |
| OpenWrt LuCI / iStore meta | LuCI 2.3–2.5 KB；meta 12.6–12.9 KB | 24.10 ipk 与 25.12 apk 均含三类包（`eui` + LuCI + `app-meta-easytier-eui`） |

尚未录入的 target：OpenWrt a53/a7/riscv64/loongarch64/其余架构，需后续交叉工具链或 CI 矩阵产出后回填；
正式签名/公证产物（Apple 与 Windows 证书）需外部凭据后单独记录。

## Linux 打包重构后的体积阈值（2026-12-30）

- Linux 无头：四架构各一个单一 musl 静态包 `EasyTier-EUI-linux-headless-<arch>-<ver>.tar.gz`（`size-baseline.json` 阈值 20MB），无头包约 2.3–2.9 MB 量级（历史无头包口径）。
- Linux 桌面：`x86_64`/`aarch64`/`riscv64` 绿色 `tar.gz` `EasyTier-EUI-linux-<x86_64|aarch64|riscv64>-<ver>.tar.gz`（阈值 30MB，含内嵌前端 `eui-desktop` 与内置 core）。CI run `52799197456`（commit `ddc640d`）`EasyTier-EUI-linux-riscv64` success：`EasyTier-EUI-linux-riscv64-3.0.020701-977509.tar.gz` 22,840,532 B（21.78 MB），`artifact-sizes.json` `warnings=[]`；同 run `EasyTier-EUI-linux-x86_64` / `EasyTier-EUI-linux-aarch64` 亦 success（该矩阵其他架构体积仍待逐项回填）。
- 旧 8 包矩阵与阈值已归档为历史记录；新矩阵的 `artifact-sizes.json` 由 `rust-build.yml` 上传后回填本表。

