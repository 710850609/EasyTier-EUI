# Rust 后端改造文档索引

> 编号说明：**01 = 总纲**，位于本目录 `01-overview.md`（承载决策、边界、架构总览、文档地图、阶段、风险、验收）；细分文档从 **02** 连续编号。

| 编号 | 文件 | 内容 |
|---|---|---|
| 01 | `01-overview.md` | 总纲：目标/约束、架构分层、发布产物、后端选择、workspace/crate 划分、文档地图、阶段、决策、风险、验收 |
| 02 | `02-et-adapter.md` | ET 调用层（`EtAdapter` trait + facade + 统一模型 + 统一映射）+ Process/FFI/系统服务实现 + `check_peers` 双路径 + 版本/多库 |
| 03 | `03-control-plane.md` | HTTP/CGI/Unix-Socket 网关、base_uri 契约、路由、鉴权/限流、静态/下载 |
| 04 | `04-config-storage.md` | 目录布局、TOML/JSON/任务、legacy 兼容、迁移、`backend/utils` 映射 |
| 05 | `05-gui-desktop.md` | 桌面 GUI（已定 Tauri 2）、托盘、JS 桥、Windows/macOS 打包与自更新 |
| 06 | `06-android.md` | Kotlin + JNI + FFI、VpnService、AndroidBridge、通知/磁贴、APK 自升级 |
| 07 | `07-fnos-openwrt.md` | fnOS CGI（+ 可选网关）、OpenWrt mips/mipsel 一等目标、libc 基线 |
| 08 | `08-api-contract.md` | 完整 API/功能映射、前后端契约、i18n、JS 桥 |
| 09 | `09-testing-ci.md` | 测试矩阵、CI / GitHub Actions 工作流、内存/体积验收门禁 |
| 10 | `10-implementation-contract.md` | 实现契约：trait 签名、serde 模型、FFI ABI、IPC 协议、错误码、选型 |
| 11 | `11-acceptance-checklist.md` | 验收清单：行为等价/契约/兼容/平台/性能/灰度逐项勾选 |
| 12 | `12-implementation-plan.md` | 实现计划：难度分级、分工、里程碑顺序、初级落地支撑 |
| 13 | `13-coding-steps.md` | 编码实施步骤：M0–M9 逐条可执行命令、文件与验证 |
| 14 | `14-progress-report.md` | 进度汇总：开发进度（M0–M9）、测试进度、验收范围结果、风险与下一步 |
| 18 | `18-boot-agent-autostart.md` | 桌面版系统级开机自启与 `eui-boot-agent` 设计、STUN 全局开关、平台注册与安全约束 |
| 19 | `19-stun-script-vs-rust-runner.md` | STUN 脚本包装与 Rust + natmap runner 的性能/内存/可靠性分析 |
| 20 | `20-openwrt-network-integration.md` | OpenWrt / iStoreOS netifd 接口、防火墙区域、WAN 放行与四类访问控制集成（不做通断检测） |
