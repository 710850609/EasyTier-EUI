# 06 — Android 设计

> 现状：Kotlin + **Chaquopy（内嵌 Python）**；`MainActivity` 用 `Python.start` 跑 `main_noui.start_server`，`EasyTierManager` 直接 `getFacade()` 调 Python。Rust 化后改为 Kotlin 薄壳 + Rust JNI + 内置 FFI，并保留 `AndroidBridge` JS 桥等既有前端契约。

## 0. 过渡期双工程（灰度）

Rust 版安卓需要与现有 Python 版**并行构建、灰度发布**，因此：

- `android/`：现有 Python(Chaquopy) 工程，过渡期原样保留；
- `android-rust/`：新 Rust 工程（Kotlin 壳 + 内置 `libeui_android.so`），与 `android/` 同时出包；
- Rust 的 JNI cdylib 仍在 `rust/apps/eui-android`，产物由 `packaging/android` 放入 `android-rust/app/src/main/jniLibs/<abi>/`；
- 迁移完成、灰度稳定后：删除 `android/`，`android-rust/` 上位（可重命名 `android/`）。

注：两套 Kotlin 壳高度重叠（MainActivity/EasyTierManager/VpnService/WebView/AndroidBridge），后端胶水（Chaquopy vs JNI）不同。若重复维护成本过高，可后续把公共壳抽成 Gradle 库模块；过渡期以隔离、零风险优先。

## 1. 组件与进程

```text
MainActivity (Kotlin)
  └─ WebView 加载 127.0.0.1 本地 HTTP（页面活跃时监听）
Foreground Service (Kotlin)
  ├─ VpnService / TUN fd
  ├─ Rust 原生库 libeui_android.so（JNI 导出）
  │   ├─ HTTP 控制面（可选启停）
  │   └─ FFI host + 内置 libeasytier_ffi.so
  └─ 通知（轮询快照后更新）
```

- `VpnService` 必须是 Kotlin/Java 组件；Rust 不负责 Android 组件生命周期。
- Rust 原生库与前台服务同进程：FFI 句柄、TUN fd、HTTP 控制面同进程；停 HTTP 监听不等于停前台服务，也不能卸载 FFI 库。
- Activity 退出：可停本地 HTTP 释放资源；前台服务继续组网；重开 Activity 重启 HTTP 并连接已有核心状态。
- 进程被系统杀死后按 Android 策略重启：读持久化激活实例 → 重建 `VpnService` TUN → 重载 FFI host 恢复实例；处理启动竞态与用户撤销 VPN 权限。

## 2. `VpnService` 与 TUN fd（对齐现有批量绑定）

- 现有 facade 是 `set_tun_fd_all(fd)` / `detach_tun_fd_all()`（多实例共享虚拟网卡，`_check_shared_vnic_support` >= 2.7.1 才允许多实例）。Rust 侧保留 `TunFdInjection` 分片（见 `02-et-adapter.md`）。
- 授权：`VpnService.prepare` → `startActivityForResult(VPN_REQUEST_CODE)` → 授权后 `startVpnService(params)`。
- 撤销：`EasyTierVpnService.onRevokeCallback` → `onVpnRevoked` → 停止对应 Python/FFI 网络实例（Rust 侧由前台服务回调触发 stop）。
- fd 所有权/关闭规则写清：Kotlin 建 `ParcelFileDescriptor`，明确复制/转移/借用与谁关闭，避免 Kotlin 提前关闭。

## 3. JNI 边界

- Kotlin → Rust：启动/停止/查询/设置 fd/启动 HTTP。
- Rust → Kotlin：只通过查询接口或受控回调；Kotlin 前台服务线程/主线程轮询快照更新通知。
- 线程规则：不从任意 Rust 后台线程直接操作通知/UI；JNI attach 到 JavaVM、异常清理、局部引用及时释放；控制调用批量、低频。

## 4. `AndroidBridge` JS 桥（必须保留的既有前端契约）

`MainActivity.AndroidBridge`（`@JavascriptInterface`）提供，前端 `download.js`/各视图依赖：

| 方法 | 用途 | Rust 化后归属 |
|---|---|---|
| `getApiBaseUrl()` | 返回本地 HTTP base URL | 前端 `api.js` 已用 `window.location.origin` 推导，桥可保留为冗余 |
| `setThemeMode(mode)` | 保存主题模式（prefs） | Kotlin 桥保留 |
| `downloadFile(url, fileName)` | 交给系统 DownloadManager | Kotlin 桥保留 |
| `installApk(filePath)` | FileProvider 安装 APK | Kotlin 桥保留 |
| `readClipboard()` | 读剪贴板 | Kotlin 桥保留 |
| `vibrate(ms)` / `hapticClick()` / `hapticTick()` | 触感反馈 | Kotlin 桥保留 |

- 这些桥是"终端能力"而非业务逻辑，Rust 化后仍由 Kotlin 提供；Rust 只负责网络实例 + HTTP 控制面。

## 5. 通知 / 磁贴 / 前台服务

- `EasyTierVpnService`：前台服务通知（`startForeground`、connecting/运行文案）、`EasyTierVpnTileService` 磁贴（以"是否有组网配置运行中"为准，而非 VPN 是否建立）。
- 通知文案/VPN 聚合/通知渠道由 Kotlin 负责；Rust 输出结构化快照/状态事件。

## 6. 打包与 FFI

- `android-rust/` APK 按 ABI 内置 `libeui_android.so` + `libeasytier_ffi.so`（版本匹配），标准 jniLibs + 页对齐/压缩配置。
- 必选 ABI：**arm64-v8a** + **x86_64**；`armeabi-v7a` 可选。每 ABI 只一份随包 FFI，无运行时下载/切换。
- 渐进去掉 Chaquopy/Python；WebView 静态资源由 Rust/asset loader 提供（现状 Kotlin 从 assets 拷贝 `frontend/`）。

## 7. APK 自升级（保留）

- 保留应用内自升级：走 `et_eui.update` 下载新 APK + `AndroidBridge.installApk`（FileProvider + DownloadManager）+ `installApk` 权限引导。
- 与"FFI 仅随 APK 内置、不在运行时下载/切换 FFI 库"不冲突：FFI 库随 APK 升级；APK 本身可应用内下载安装（`UpdateService` 打包下载 + 安装桥），不下载/切换单独的 `.so`。

## 8. 验收

- JNI 烟雾、VpnService fd 权限、授权/撤销/磁贴、通知线程检查、进程重启恢复；FFI 仅随 APK 内置、无运行时下载；`AndroidBridge` 各方法回归。
