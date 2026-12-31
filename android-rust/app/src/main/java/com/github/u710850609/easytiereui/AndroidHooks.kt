package com.github.u710850609.easytiereui

import android.os.Handler
import android.os.Looper
import org.json.JSONObject
import java.util.Locale

/**
 * Rust → Kotlin 回调入口（`rust/apps/eui-android/src/jni_bridge.rs` 通过 JNI 调用）。
 *
 * 所有 UI/服务相关操作统一 post 到主线程执行，避免 FFI 监控线程跨线程操作 Activity。
 */
object AndroidHooks {
    private const val TAG = "AndroidHooks"

    private val mainHandler by lazy { Handler(Looper.getMainLooper()) }

    @JvmStatic
    fun isChineseLocale(): Boolean = Locale.getDefault().language == "zh"

    /** 配置 hostname 为空时供 Rust FFI 启动前覆盖（对齐 Python `manager.getDeviceName()`）。 */
    @JvmStatic
    fun getDeviceName(): String {
        return try {
            (App.easyTierManager ?: MainActivity.easyTierManager)?.getDeviceName() ?: ""
        } catch (e: Exception) {
            AppLogger.warn(TAG, "getDeviceName failed: ${e.message}")
            ""
        }
    }

    @JvmStatic
    fun startVpn(payloadJson: String) {
        try {
            val obj = JSONObject(payloadJson)
            fun arr(key: String): Array<String> {
                val array = obj.optJSONArray(key) ?: return emptyArray()
                val out = ArrayList<String>(array.length())
                for (i in 0 until array.length()) {
                    out.add(array.optString(i, ""))
                }
                return out.toTypedArray()
            }
            val ipv4s = arr("ipv4s")
            val ipv6s = arr("ipv6s")
            val proxyCidrs = arr("proxyCidrs")
            val dnsServers = arr("dnsServers")
            val title = obj.optString("notificationTitle", "")
            val text = obj.optString("notificationText", "")
            val mtu = obj.optInt("mtu", 1400)
            val instanceNames = arr("instanceNames")
            mainHandler.post {
                try {
                    App.easyTierManager?.startVpn(
                        ipv4s, ipv6s, proxyCidrs, dnsServers,
                        title, text, mtu, instanceNames
                    )
                } catch (e: Exception) {
                    AppLogger.error(TAG, "startVpn failed: ${e.message}", e)
                }
            }
        } catch (e: Exception) {
            AppLogger.error(TAG, "startVpn payload parse failed: ${e.message}", e)
        }
    }

    @JvmStatic
    fun stopVpn(stopNetwork: Boolean) {
        mainHandler.post {
            try {
                App.easyTierManager?.stopVpn(stopNetwork)
            } catch (e: Exception) {
                AppLogger.error(TAG, "stopVpn failed: ${e.message}", e)
            }
        }
    }

    @JvmStatic
    fun stopVpnInterface() {
        mainHandler.post {
            try {
                App.easyTierManager?.stopVpnInterface()
            } catch (e: Exception) {
                AppLogger.error(TAG, "stopVpnInterface failed: ${e.message}", e)
            }
        }
    }

    @JvmStatic
    fun showNotification(instanceName: String, title: String, text: String) {
        mainHandler.post {
            try {
                App.easyTierManager?.showNotification(instanceName, title, text)
            } catch (e: Exception) {
                AppLogger.error(TAG, "showNotification failed: ${e.message}", e)
            }
        }
    }

    @JvmStatic
    fun setLogLevel(level: String) {
        mainHandler.post {
            try {
                App.easyTierManager?.setLogLevel(level)
            } catch (e: Exception) {
                AppLogger.error(TAG, "setLogLevel failed: ${e.message}", e)
            }
        }
    }

    @JvmStatic
    fun setWebviewDebug(enabled: Boolean) {
        mainHandler.post {
            try {
                MainActivity.setWebviewDebug(enabled)
            } catch (e: Exception) {
                AppLogger.error(TAG, "setWebviewDebug failed: ${e.message}", e)
            }
        }
    }

    @JvmStatic
    fun setIgnoreSslErrors(enabled: Boolean) {
        mainHandler.post {
            try {
                MainActivity.setIgnoreSslErrors(enabled)
            } catch (e: Exception) {
                AppLogger.error(TAG, "setIgnoreSslErrors failed: ${e.message}", e)
            }
        }
    }

    @JvmStatic
    fun setHttpsEnabled(enabled: Boolean) {
        mainHandler.post {
            try {
                MainActivity.setHttpsEnabledRuntime(enabled)
            } catch (e: Exception) {
                AppLogger.error(TAG, "setHttpsEnabled failed: ${e.message}", e)
            }
        }
    }
}
