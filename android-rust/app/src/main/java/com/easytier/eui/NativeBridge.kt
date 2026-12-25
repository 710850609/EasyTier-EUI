package com.easytier.eui

import org.json.JSONArray

/**
 * JNI 契约（对应 `rust/apps/eui-android/src/lib.rs` 的 `#[no_mangle]` 导出）。
 *
 * 包名 / 类名 / 方法名必须与 Rust 侧一致：
 *   `Java_com_easytier_eui_NativeBridge_<method>`
 *
 * 规则（对齐 `docs/plans/rust/06-android.md` §3）：
 * - init 必须先于其它方法调用一次；
 * - 变更类方法（startNetwork/stopNetwork/setTunFdAll/detachTunFdAll）返回空串表示成功，否则为错误消息；
 * - 查询类方法（getPeers/checkPeers/getLogs/getVersion）返回 JSON / 文本，失败时 getPeers 等返回 `{"error":...}`。
 */
object NativeBridge {
    init {
        System.loadLibrary("eui_android")
    }

    /** 初始化：加载 `nativeLibDir/libeasytier_ffi.so` 并构造 FFI 后端。 */
    external fun init(nativeLibDir: String): Boolean

    /**
     * 注入 Android 布局根目录（幂等，须在 `startHttpServer` 前调用）：
     * `dataDir` = `filesDir`（`data/setting.json`、`libs/`、`frontend/`），
     * `externalDir` = `getExternalFilesDir(null)`（`config/`、`logs/`）。
     * 返回空串表示成功，否则错误消息。
     */
    external fun configurePaths(dataDir: String, externalDir: String): String

    /** 启动网络实例。返回空串=成功，否则错误消息。 */
    external fun startNetwork(tomlPath: String, instanceName: String): String

    /** 停止网络实例。 */
    external fun stopNetwork(instanceName: String): String

    /** 查询实例是否运行中。 */
    external fun status(instanceName: String): Boolean

    /** 查询节点列表，返回 JSON 数组字符串。 */
    external fun getPeers(instanceName: String, relayPath: Boolean, proxyInfo: Boolean): String

    /** 公开节点连通性检测，`urisJson` 为 JSON 字符串数组。返回 JSON 对象。 */
    external fun checkPeers(urisJson: String, maxWaitSecond: Long): String

    /** 查询日志，返回 JSON 对象。 */
    external fun getLogs(lines: Int, offset: Long): String

    /** 内核版本号。 */
    external fun getVersion(): String

    /**
     * 启动本地 HTTP 控制面（frontend 静态 + API），固定监听 15666，返回监听端口；0 表示失败。
     * 服务在进程内后台线程运行，进程退出即释放。
     */
    external fun startHttpServer(frontendDir: String, baseUri: String, host: String): Int

    /** 当前 HTTP 控制面是否已启用 HTTPS。 */
    external fun isHttpsEnabled(): Boolean

    /** 把同一 TUN fd 绑定到所有运行实例（安卓共享虚拟网卡）。 */
    external fun setTunFdAll(fd: Int): String

    /** 解绑所有运行实例的 TUN fd。 */
    external fun detachTunFdAll(): String

    /** 启动所有开启「启动重连/autostart」的配置（磁贴/设置入口共用）。 */
    external fun startAutoNetworks(): Boolean

    /** 是否有组网配置正在运行（磁贴状态以配置运行态为准）。 */
    external fun isAnyNetworkRunning(): Boolean

    /** 停止全部运行中的组网实例。返回空串=成功，否则错误消息。 */
    external fun stopAllNetworks(): String
}

/**
 * 薄封装：把 JNI 字符串/布尔映射为业务友好的 API，对齐旧 Python `getFacade()` 的调用点。
 */
class NativeFacade(private val nativeLibDir: String) {
    fun init(): Boolean = NativeBridge.init(nativeLibDir)

    fun startNetwork(tomlPath: String, instanceName: String): String =
        NativeBridge.startNetwork(tomlPath, instanceName)

    fun stopNetwork(instanceName: String): String =
        NativeBridge.stopNetwork(instanceName)

    fun status(instanceName: String): Boolean =
        NativeBridge.status(instanceName)

    fun getPeers(instanceName: String, relayPath: Boolean = false, proxyInfo: Boolean = true): JSONArray =
        JSONArray(NativeBridge.getPeers(instanceName, relayPath, proxyInfo))

    fun setTunFdAll(fd: Int): String = NativeBridge.setTunFdAll(fd)
    fun detachTunFdAll(): String = NativeBridge.detachTunFdAll()
    fun getVersion(): String = NativeBridge.getVersion()
    fun isHttpsEnabled(): Boolean = NativeBridge.isHttpsEnabled()
    fun startAutoNetworks(): Boolean = NativeBridge.startAutoNetworks()
    fun isAnyNetworkRunning(): Boolean = NativeBridge.isAnyNetworkRunning()
    fun stopAllNetworks(): String = NativeBridge.stopAllNetworks()
}
