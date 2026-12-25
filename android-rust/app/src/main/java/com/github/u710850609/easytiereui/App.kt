package com.github.u710850609.easytiereui

import android.app.Application
import com.easytier.eui.NativeBridge
import java.io.File
import java.io.PrintWriter
import java.io.StringWriter
import kotlin.concurrent.thread

class App : Application() {

    companion object {
        private const val TAG = "App"

        @JvmStatic
        var easyTierManager: EasyTierManager? = null
            private set

        @JvmStatic
        var instance: App? = null
            private set

        @Volatile
        @JvmStatic
        var nativeReady: Boolean = false
            private set
    }

    override fun onCreate() {
        super.onCreate()
        instance = this

        AppLogger.initialize(applicationContext)
        AppLogger.info(TAG, "App.onCreate: initializing")

        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            val sw = StringWriter()
            throwable.printStackTrace(PrintWriter(sw))
            AppLogger.fatal(TAG, "Uncaught exception in thread ${thread.name}: ${sw}")
            throwable.printStackTrace()
        }

        easyTierManager = EasyTierManager(applicationContext, null)
        MainActivity.easyTierManager = easyTierManager
        AppLogger.info(TAG, "App.onCreate: EasyTierManager created (no Activity yet)")

        thread(name = "native-init") {
            try {
                initNative()
            } catch (e: Exception) {
                AppLogger.error(TAG, "Native init failed: ${e.message}")
            }
        }
    }

    private fun initNative() {
        try {
            AppLogger.info(TAG, "initNative: copying frontend assets...")
            copyAssetDir("frontend", File(filesDir, "frontend"))
            AppLogger.info(TAG, "initNative: frontend assets copied")

            val nativeLibDir = applicationInfo.nativeLibraryDir
            AppLogger.info(TAG, "initNative: nativeLibDir=$nativeLibDir")
            val externalDir = getExternalFilesDir(null)?.absolutePath ?: filesDir.absolutePath
            val pathErr = NativeBridge.configurePaths(filesDir.absolutePath, externalDir)
            if (pathErr.isNotEmpty()) {
                throw RuntimeException("NativeBridge.configurePaths failed: $pathErr")
            }
            val ok = NativeBridge.init(nativeLibDir)
            if (!ok) {
                throw RuntimeException("NativeBridge.init failed (FFI lib load error)")
            }
            AppLogger.info(TAG, "initNative: setup complete, nativeReady=true")
            nativeReady = true
        } catch (e: Exception) {
            AppLogger.error(TAG, "initNative failed: ${e.message}")
            throw e
        }
    }

    private fun copyAssetDir(assetPath: String, targetDir: File) {
        try {
            val list = try { assets.list(assetPath) } catch (_: Exception) { null }
            if (list == null || list.isEmpty()) {
                try {
                    targetDir.parentFile?.mkdirs()
                    assets.open(assetPath).use { input ->
                        targetDir.outputStream().use { output -> input.copyTo(output) }
                    }
                } catch (e: Exception) {
                    AppLogger.warn(TAG, "copyAssetDir: failed to copy $assetPath: ${e.message}")
                }
                return
            }
            targetDir.mkdirs()
            for (name in list) {
                copyAssetDir("$assetPath/$name", File(targetDir, name))
            }
        } catch (e: Exception) {
            AppLogger.warn(TAG, "copyAssetDir: failed for $assetPath: ${e.message}")
        }
    }
}
