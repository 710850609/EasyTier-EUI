# 20 OpenWrt 网络集成（netifd / 防火墙 / 访问控制）

> 日期：2027-01-02
> 状态：已实现（本地单测/静态校验/前端构建通过；真实 OpenWrt / iStoreOS 设备与 fw4/fw3 验证待 CI 或真机）
> 范围：仅 OpenWrt / ImmortalWrt / iStoreOS（运行时 `eui_platform::env::is_openwrt()` 为真，前端 `platform === 'openwrt'`）
> 关联：`17-openwrt-istore-packaging.md`、`18-boot-agent-autostart.md`

## 1. 目标与边界

对齐官方 `luci-app-easytier` 的 OpenWrt 集成能力：

- 自动维护每个运行中 profile 的 netifd 接口与防火墙区域；
- 自动放行绑定公网/通配地址的 EasyTier 监听端口；
- 每个 profile 提供四个访问控制开关（默认全部关闭）。

明确不做：

- **不做通断检测**（Connectivity Check / ping 监控 / 失败自动重启）：无 UI、无 API、无配置字段、无后台任务；
- 不强制写官方 `/8`（`255.0.0.0`）接口掩码；接口子网掩码作为后续可选高级项，届时以受控路由 + 网段冲突校验实现；
- 不提供跨 profile 默认互通或共享防火墙 zone；
- 不管理非 OpenWrt 平台的防火墙。

## 2. 所有权与安全约束

- 仅操作自己创建且记录在 manifest 中的 `eui_` 前缀 UCI section；不触碰用户规则、官方 LuCI 插件或系统自动生成的 zone/network。
- IP/路由权威仍归 EasyTier core：netifd 接口只使用 `proto=none` + `device=<dev_name>`，不写 `ipaddr` / `netmask`，DHCP 换网段无需修改 UCI/防火墙。
- 所有配置写入使用原子写（`eui_config::atomic::write_atomic`），保留未知 JSON 字段。
- 修改后仅对发生变化的配置执行 `uci commit` 与对应 `/etc/init.d/{network,firewall} reload`。
- 失败时记录 `last_error` 并回滚本次新建的 section；不中断 `eui serve`，下次 reconcile 幂等重试。

## 3. 配置与 manifest

位置：`<EUI 数据目录>/data/openwrt_integration.json`

```json
{
  "version": 1,
  "enabled": true,
  "profiles": {
    "<profile 文件名，如 a.toml>": {
      "access": {
        "et_to_lan": false,
        "et_to_wan": false,
        "lan_to_et": false,
        "wan_to_et": false
      }
    }
  },
  "managed": {
    "profiles": {
      "<profile>": {
        "id": "eui_ab12cd34",
        "device": "euab12cd34",
        "network_section": "eui_ab12cd34",
        "zone_section": "eui_ab12cd34",
        "zone_name": "euiab12cd34",
        "rules": ["eui_ab12cd34_tcp_11010"],
        "forwards": ["eui_ab12cd34_lan2et"]
      }
    }
  },
  "last_error": null,
  "last_warnings": []
}
```

- `enabled` 缺省为 `true`；`profiles.<name>.access` 缺省全部 `false`。
- 未知顶层/嵌套字段通过 serde `flatten` 保留。
- 状态接口额外返回 `profiles`（各 profile 访问控制）与 `managed_profiles`（含 profile、id、device、interface、zone、running、warnings）。

## 4. profile 标识与 TUN 设备名

- profile 名可含中文/空格/特殊字符：`id` 为确定性 FNV-1a 哈希生成的 `eui_<8hex>`，碰撞时追加短后缀；用作 netifd 接口 section 与防火墙 zone section 名。
- 防火墙 zone `option name` 使用独立的 `eui<8hex>`（3 字母 + 8 位十六进制，共 11 字节；碰撞时保持 ≤ 11 字节并稳定去重），并记录在 manifest 的 `zone_name` 中。原因是 fw3（OpenWrt 21.02 及更早的 fw3）受 iptables 链名长度限制，要求 zone name ≤ 11 字节；fw4（22.03+）可接受更长名称，但统一使用短名可同时兼容 fw3/fw4。forwarding 的 `src`/`dest` 引用 zone name，规则/section 名仍使用 `id`。
- 兼容范围：OpenWrt 22.03+（fw4，正式支持矩阵）与 iStoreOS 21.02+（fw3 或 fw4）；netifd `option device` 自 OpenWrt 21.02 起支持，19.07 及更早（仅 `ifname`）不在支持范围。UCI 写入使用 fw3/fw4 共用语法（`list network`、`zone`/`rule`/`forwarding`），reload 均通过 `/etc/init.d/network reload` 与 `/etc/init.d/firewall reload`，不直接调用 `fw3`/`fw4` 命令；删除不存在的 section 视为幂等成功，兼容各版本 `uci delete` 对缺失 section 返回非零的行为。
- `dev_name`：
  - 有效（长度 ≤ 15、合法字符集）且当前无冲突的自定义值保留；
  - 空、重复、非法或过长时生成确定性的 `eu<8hex>`（必要时加后缀），并原子写回 profile TOML 的 `flags.dev_name`；
  - 写入失败或冲突时跳过该 profile 并记录 warning，不猜测绑定；
  - `no_tun=true` 的 profile 跳过接口/zone 配置并给出 warning。
- 启动 profile 前（`InstanceService::start` / `try_start_profile`）以及 reconcile 时会确保 `dev_name` 已准备。

## 5. UCI 生成规则

### 5.1 网络接口（`network`）

```text
config interface 'eui_<8hex>'
    option proto 'none'
    option device '<dev_name>'
```

### 5.2 防火墙区域（`firewall`）

```text
config zone 'eui_<8hex>'
    option name 'eui<8hex>'
    list network 'eui_<8hex>'
    option input 'ACCEPT'
    option output 'ACCEPT'
    option forward 'ACCEPT'
    option masq '1'
    option mtu_fix '1'
```

### 5.3 WAN 监听端口放行

- 仅解析 profile TOML 中显式配置的 `listeners`（EasyTier core 在 `listeners` 缺省/为空时不会生成默认监听，故不臆造默认端口）。
- 仅处理公网/通配绑定（`0.0.0.0`、`[::]`、`*` 或空主机）：
  - 支持 `tcp` / `udp` / `ws` / `wss` / `wg` / `quic`；
  - `ws` / `wss` 映射为 `tcp`，`wg` / `quic` 映射为 `udp`；
  - 跳过回环、私网、链路本地、组播、非通配主机名，以及 SOCKS / Web / RPC 等其他协议。
- 规则为命名 section `eui_<id>_<proto>_<port>`（`proto` 为 `tcp` 或 `udp`），`src=wan`、`target=ACCEPT`、`enabled=1`。
- 同 profile 内及跨 profile 按（协议, 端口）去重，归属按排序后的 profile 确定性分配。
- 仅在检测到 `wan` 区域时创建；缺少 `wan` 时记录 warning 并跳过，不生成无效引用。

### 5.4 访问控制转发（默认全部关闭）

| 开关 | forwarding | 说明 |
|---|---|---|
| `lan_to_et` | `src=lan`, `dest=<zone_name>` | 局域网 → EasyTier |
| `et_to_lan` | `src=<zone_name>`, `dest=lan` | EasyTier → 局域网 |
| `et_to_wan` | `src=<zone_name>`, `dest=wan` | EasyTier → 广域网 |
| `wan_to_et` | `src=wan`, `dest=<zone_name>` | 广域网 → EasyTier（UI 带风险提示） |

- section 名为 `eui_<id>_<suffix>`；依赖的 `lan`/`wan` 区域缺失时记录 warning 并跳过。
- profile 之间默认隔离，不生成跨 profile 转发。

## 6. reconcile 触发与清理

- 入口：`eui_service::openwrt::reconcile`（Mutex 串行化；测试可注入 `OpenWrtBackend` fake 后端）。
- 触发时机：
  - `eui start-all` / `stop-all`（含 `serve` 启动后的 `spawn_start_all`）；
  - 配置保存/TOML 保存/删除/重命名（`ActionRouter`）；
  - 服务 `start` / `stop` / `restart` / `auto_start` / `start_all` / `stop_all` / `rename_profile`；
  - OpenWrt 总开关与单 profile 访问控制保存。
- desired 集合 = 总开关开启 + 当前运行中的 profile（`InstanceService::running_profiles()`）+ 有效 TUN 设备。
- 停止/删除/改名/关闭总开关时清理不再需要的托管 section，并在有变更时 commit + reload。
- `eui openwrt-cleanup`：读取 manifest 删除全部托管 section、reload 并清空 manifest，幂等，用于卸载与异常恢复；OpenWrt init `stop_service` 与 `Makefile` / `package-openwrt.py` `prerm` 均调用。
- 若 `stop-all` 触发 reconcile 关闭全部 profile 对应的托管项，init/prerm 仍额外显式调用 `openwrt-cleanup` 兜底。

## 7. API 与前端

后端 `openwrt` 模块：

- GET `openwrt.get_status`：`{supported, enabled, managed_profiles[], warnings[], last_error, profiles}`；非 OpenWrt 返回 `supported=false`。
- POST `openwrt.set_enabled`：`{enabled: bool}`；非 OpenWrt 或参数非法返回业务错误；执行保存 + reconcile，失败回滚配置并返回错误。
- POST `openwrt.set_profile`：`{profile, access:{et_to_lan,et_to_wan,lan_to_et,wan_to_et}}`；校验 profile 存在与布尔类型，保存 + reconcile，失败回滚。

前端（仅在 `platform === 'openwrt'` 时发起请求）：

- 设置页新增仅 OpenWrt 显示的「OpenWrt 网络集成」面板：总开关（默认开）、保存/错误/警告、托管 profile 状态。
- 配置页高级设置新增仅 OpenWrt 且总开关开启时显示的区块：四个访问控制开关（默认关，`wan_to_et` 带风险标识与提示）、TUN 设备名分配说明与当前托管设备；不显示通断检测与子网掩码字段。
- 开关失败回滚并提示后端错误。
- 五语言（zh-CN / zh-TW / en-US / de-DE / fr-FR）文案完整。

## 8. 测试与校验

- Rust 单元测试（`eui-service/src/openwrt.rs`）：
  - 默认值/未知字段保留/原子写；
  - `dev_name` 稳定、唯一、长度 ≤ 15、非 ASCII profile 名、`no_tun` 跳过；
  - profile `id` 与 zone name 稳定、唯一，zone name ≤ 11 字节（兼容 fw3），forwarding 引用 zone name；
  - 删除不存在 section 幂等；device/zone 变化或旧 manifest 升级时重建规则与转发；
  - listener 解析与过滤（公网/通配/私网/回环/管理协议/非法端口）；
  - reconcile 新增 interface/zone/rule/forward、跨 profile 规则去重、幂等（无变化不 commit/reload）；
  - 缺少 lan/wan 不生成无效引用；
  - 失败回滚新建 section 并记录 `last_error`、manifest 保持干净；
  - cleanup 删除全部托管 section 并 commit/reload。
- API 契约测试：fixtures 覆盖新增 3 个端点（总数 77 → 80）。
- 静态检查：`tools/ci/check-openwrt-sources.py` 验证 init/prerm/Makefile 清理调用。
- 真实设备验收待办：DHCP 换网段、多 profile 独立 zone、WAN 放行端口生效与停止清理、四个访问控制逐项验证、卸载/停止无残留、fw4（24.10/25.12）与 fw3（iStoreOS 旧版）兼容、无通断检测进程/配置。

## 9. 后续可选

- 固定 IP profile 的接口子网掩码：仅作为受控路由实现，应用前校验与 LAN/WAN/其他 profile 网段不重叠；默认不生成 `/8`。
