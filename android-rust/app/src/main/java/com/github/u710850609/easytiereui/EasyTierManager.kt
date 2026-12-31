package com.github.u710850609.easytiereui

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.VpnService
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import com.easytier.eui.NativeBridge
import java.io.PrintWriter
import java.io.StringWriter

class EasyTierManager(
    private val context: Context,
    private var activity: Activity? = null,
) {
    companion object {
        private const val TAG = "EasyTierManager"
        const val VPN_REQUEST_CODE = 1001
    }

    private var currentInstanceNames: MutableList<String> = mutableListOf()
    private var pendingVpnParams: VpnParams? = null

    @Volatile
    private var activeNetworkInstance: String? = null

    /** 停止所有网络期间为 true，用于拦截 Python 层逐实例 stop 时触发的中间态 VPN 重建。 */
    @Volatile
    private var stoppingAll = false

    init {
        EasyTierVpnService.onRevokeCallback = {
            onVpnRevoked()
        }
    }

    fun bindActivity(activity: Activity) {
        AppLogger.info(TAG, "bindActivity")
        this.activity = activity
    }

    fun unbindActivity() {
        AppLogger.info(TAG, "unbindActivity")
        this.activity = null
    }

    // ── Python 回调 ──────────────────────────────────────────

    fun startVpn(ipv4s: Array<String>, ipv6s: Array<String>, proxyCidrs: Array<String>, dnsServers: Array<String>, notificationTitle: String, notificationText: String, mtu: Int, instanceNames: Array<String>) {
        AppLogger.info(TAG, "startVpn: ipv4s=${ipv4s.contentToString()}, ipv6s=${ipv6s.contentToString()}, cidrs=${proxyCidrs.size}, dns=${dnsServers.size}, mtu=$mtu, instanceNames=${instanceNames.contentToString()}")
        if (stoppingAll) {
            AppLogger.info(TAG, "startVpn: ignored during stop-all, instanceNames=${instanceNames.contentToString()}")
            return
        }
        val names = instanceNames.toList()
        currentInstanceNames = names.toMutableList()
        activeNetworkInstance = names.firstOrNull()
        stopVpnService()
        val params = VpnParams(names, ipv4s.toList(), ipv6s.toList(), proxyCidrs.toList(), dnsServers.toList(), notificationTitle, notificationText, mtu)
        val prepareIntent = VpnService.prepare(activity ?: context)
        if (prepareIntent != null) {
            val act = activity
            if (act != null) {
                AppLogger.info(TAG, "startVpn: VPN not authorized, showing dialog")
                pendingVpnParams = params
                act.startActivityForResult(prepareIntent, VPN_REQUEST_CODE)
            } else {
                AppLogger.warn(TAG, "startVpn: VPN not authorized and no Activity to show dialog")
            }
            return
        }
        startVpnService(params)
    }

    fun stopVpn(stopPythonNetwork: Boolean = false) {
        AppLogger.info(TAG, "stopVpn: stopPythonNetwork=$stopPythonNetwork, instances=$currentInstanceNames, active=$activeNetworkInstance")
        val instances = currentInstanceNames.toList()
        stopVpnService()
        currentInstanceNames.clear()
        val active = activeNetworkInstance
        activeNetworkInstance = null
        if (stopPythonNetwork) {
            val targets = if (instances.isNotEmpty()) instances else listOfNotNull(active)
            stoppingAll = true
            try {
                for (target in targets) {
                    try {
                        val err = NativeBridge.stopNetwork(target)
                        if (err.isEmpty()) {
                            AppLogger.info(TAG, "stopVpn: stop_network called for $target")
                        } else {
                            AppLogger.error(TAG, "stopVpn: stop_network failed for $target: $err")
                        }
                    } catch (e: Exception) {
                        AppLogger.error(TAG, "stopVpn: stop_network failed for $target: ${e.message}")
                    }
                }
            } finally {
                stoppingAll = false
            }
        }
    }

    fun startAutoNetworks(): Boolean {
        if (!App.nativeReady) {
            AppLogger.warn(TAG, "startAutoNetworks: native not ready")
            return false
        }
        return try {
            val started = NativeBridge.startAutoNetworks()
            AppLogger.info(TAG, "startAutoNetworks: started=$started")
            started
        } catch (e: Exception) {
            AppLogger.error(TAG, "startAutoNetworks failed: ${e.message}")
            false
        }
    }

    fun stopAllNetworks() {
        if (!App.nativeReady) {
            AppLogger.warn(TAG, "stopAllNetworks: native not ready")
            return
        }
        try {
            val err = NativeBridge.stopAllNetworks()
            if (err.isEmpty()) {
                AppLogger.info(TAG, "stopAllNetworks: ok")
            } else {
                AppLogger.error(TAG, "stopAllNetworks failed: $err")
            }
        } catch (e: Exception) {
            AppLogger.error(TAG, "stopAllNetworks failed: ${e.message}")
        }
    }

    fun triggerAutoStart(): Boolean = startAutoNetworks()

    fun stopVpnInterface() {
        AppLogger.info(TAG, "stopVpnInterface: stopping VPN interface while keeping notification")
        EasyTierVpnService.requestStopInterface()
        currentInstanceNames.clear()
    }

    /**
     * 统一的组网通知入口：由 Py 层各入口调用。
     * 若前台服务尚未创建则先创建（透传 title/text）；已创建则更新文案。
     * title/text 为 null 时使用默认的"启动配置中..."文案。
     */
    fun showNotification(instanceName: String, title: String? = null, text: String? = null) {
        AppLogger.info(TAG, "showNotification: $instanceName, serviceAlive=${EasyTierVpnService.instance != null}")
        activeNetworkInstance = instanceName
        val service = EasyTierVpnService.instance
        if (service == null) {
            EasyTierVpnService.postConnectingNotification(context, title, text)
        } else {
            service.updateNotification(title ?: EasyTierVpnService.defaultAppName(), text ?: EasyTierVpnService.defaultStartText())
        }
    }

    /**
     * 磁贴状态以「是否有组网配置运行中」为准，而非以 VPN 服务是否已建立为准。
     * 初始节点连不上时配置仍在运行（一直等待重试），磁贴也应显示为已开启。
     */
    fun isNetworkRunning(): Boolean {
        if (App.nativeReady) {
            return try {
                NativeBridge.isAnyNetworkRunning()
            } catch (e: Exception) {
                AppLogger.error(TAG, "isNetworkRunning(native) failed: ${e.message}")
                false
            }
        }
        val names = currentInstanceNames.toList()
        if (names.isNotEmpty()) return names.any { safeStatus(it) }
        val instance = activeNetworkInstance ?: return false
        return safeStatus(instance)
    }

    private fun safeStatus(instance: String): Boolean {
        return try {
            NativeBridge.status(instance)
        } catch (e: Exception) {
            AppLogger.error(TAG, "safeStatus failed for $instance: ${e.message}")
            false
        }
    }

    // ── 授权回调 ─────────────────────────────────────────────

    fun onVpnAuthorizationResult(resultCode: Int) {
        if (resultCode == Activity.RESULT_OK) {
            AppLogger.info(TAG, "VPN authorization granted")
            pendingVpnParams?.let {
                pendingVpnParams = null
                startVpnService(it)
            }
        } else {
            AppLogger.warn(TAG, "VPN authorization denied")
            pendingVpnParams = null
        }
    }

    // ── VPN 控制 ─────────────────────────────────────────────

    private fun startVpnService(params: VpnParams) {
        try {
            activity?.let { act ->
                if (act.isFinishing) {
                    AppLogger.error(TAG, "Activity is finishing, cannot start VPN")
                    return
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.JELLY_BEAN_MR1 && act.isDestroyed) {
                    AppLogger.error(TAG, "Activity is destroyed, cannot start VPN")
                    return
                }
            }

            val intent = Intent(context, EasyTierVpnService::class.java)
            intent.putExtra("vpn_params", params)

            AppLogger.info(TAG, "startVpnService: calling startService, instanceNames=${params.instanceNames}")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }

            AppLogger.info(TAG, "VPN started: ${params.ipv4s}, CIDRs=${params.proxyCidrs.size}, DNS=${params.dnsServers.size}")
        } catch (e: Exception) {
            val sw = StringWriter()
            e.printStackTrace(PrintWriter(sw))
            AppLogger.error(TAG, "Start VPN error: ${sw}")
        }
    }

    private fun stopVpnService() {
        try {
            EasyTierVpnService.requestStop()
            AppLogger.info(TAG, "Called EasyTierVpnService.requestStop()")
            val intent = Intent(context, EasyTierVpnService::class.java)
            val stopped = context.stopService(intent)
            AppLogger.info(TAG, "stopService result=$stopped")
        } catch (e: Exception) {
            val sw = StringWriter()
            e.printStackTrace(PrintWriter(sw))
            AppLogger.error(TAG, "Stop VPN error: ${sw}")
        }
    }

    // ── 工具方法 ─────────────────────────────────────────────

    fun setLogLevel(level: String) {
        if (AppLogger.setLogLevel(level)) {
            AppLogger.info(TAG, "setLogLevel: changed to ${AppLogger.minLevel}")
        } else {
            AppLogger.warn(TAG, "setLogLevel: unknown level '$level'")
        }
    }

    fun getDeviceName(): String {
        try {
            val name = Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)
            if (!name.isNullOrEmpty()) {
                AppLogger.debug(TAG, "getDeviceName from Settings.Global: $name")
                return name
            }
        } catch (e: Exception) {
            AppLogger.debug(TAG, "getDeviceName from Settings.Global failed: ${e.message}")
        }
        try {
            val name = Settings.System.getString(context.contentResolver, "device_name")
            if (!name.isNullOrEmpty()) {
                AppLogger.debug(TAG, "getDeviceName from Settings.System: $name")
                return name
            }
        } catch (e: Exception) {
            AppLogger.debug(TAG, "getDeviceName from Settings.System failed: ${e.message}")
        }
        val model = Build.MODEL ?: "Unknown"
        AppLogger.debug(TAG, "getDeviceName fallback to Build.MODEL: $model")
        return model
    }

    fun installApk(filePath: String) {
        AppLogger.info(TAG, "installApk: $filePath")
        try {
            val apkFile = File(filePath)
            if (!apkFile.exists()) {
                AppLogger.error(TAG, "installApk: file not found: $filePath")
                return
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
                AppLogger.warn(TAG, "installApk: no REQUEST_INSTALL_PACKAGES permission, opening settings")
                val intent = Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                    data = Uri.parse("package:${context.packageName}")
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                context.startActivity(intent)
                return
            }
            val intent = Intent(Intent.ACTION_VIEW).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                    val uri = FileProvider.getUriForFile(
                        context,
                        "${context.packageName}.fileprovider",
                        apkFile
                    )
                    setDataAndType(uri, "application/vnd.android.package-archive")
                } else {
                    val uri = Uri.fromFile(apkFile)
                    setDataAndType(uri, "application/vnd.android.package-archive")
                }
            }
            context.startActivity(intent)
            AppLogger.info(TAG, "installApk: intent started")
        } catch (e: Exception) {
            AppLogger.error(TAG, "installApk: failed", e)
        }
    }

    private fun onVpnRevoked() {
        AppLogger.info(TAG, "onVpnRevoked: VPN was revoked by another app")
        currentInstanceNames.clear()
        activeNetworkInstance = null
        Thread {
            stoppingAll = true
            try {
                AppLogger.info(TAG, "onVpnRevoked: stopping all network instances")
                NativeBridge.stopAllNetworks()
            } catch (e: Exception) {
                AppLogger.error(TAG, "onVpnRevoked: stopAllNetworks failed: ${e.message}")
            } finally {
                stoppingAll = false
            }
        }.start()
    }
}