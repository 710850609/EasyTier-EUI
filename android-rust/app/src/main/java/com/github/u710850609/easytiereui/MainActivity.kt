package com.github.u710850609.easytiereui

import com.github.u710850609.easytiereui.BuildConfig
import android.Manifest
import android.animation.ObjectAnimator
import android.annotation.SuppressLint
import android.app.DownloadManager
import android.content.Context
import android.content.ClipboardManager
import android.content.Intent
import android.content.SharedPreferences
import android.content.res.Configuration
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.PermissionRequest
import android.webkit.WebResourceRequest
import android.os.Build
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import android.view.View
import android.view.animation.AccelerateDecelerateInterpolator
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.core.splashscreen.SplashScreenViewProvider
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.ViewCompat
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import com.easytier.eui.NativeBridge
import kotlinx.coroutines.*
import java.io.File
import java.io.PrintWriter
import java.io.StringWriter
import org.json.JSONObject
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.lifecycle.Lifecycle

class MainActivity : AppCompatActivity() {

    companion object {
        private const val TAG = "EasyTier"
        @JvmStatic
        var easyTierManager: EasyTierManager? = null
        @JvmStatic
        var appConfig = AppConfig()

        /** 当前 HTTP 控制面是否启用 HTTPS（Rust 侧通过 AndroidHooks.setHttpsEnabled 同步）。 */
        @Volatile
        @JvmStatic
        var httpsEnabled: Boolean = false
            private set

        @JvmStatic
        fun setHttpsEnabledRuntime(enabled: Boolean) {
            httpsEnabled = enabled
            AppLogger.info(TAG, "setHttpsEnabled: $enabled")
        }

        @JvmStatic
        fun setWebviewDebug(enabled: Boolean) {
            appConfig = appConfig.copy(webviewDebug = enabled)
            WebView.setWebContentsDebuggingEnabled(enabled)
            AppLogger.info(TAG, "setWebviewDebug: $enabled")
        }

        @JvmStatic
        fun setIgnoreSslErrors(enabled: Boolean) {
            appConfig = appConfig.copy(ignoreSslErrors = enabled)
            AppLogger.info(TAG, "setIgnoreSslErrors: $enabled")
        }

        data class AppConfig(
            val logLevel: String = "warn",
            val webviewDebug: Boolean = false,
            val ignoreSslErrors: Boolean = false
        )
    }

    private lateinit var webView: WebView
    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    private var httpServerPort = 0
    private var h5ThemeOverride: Boolean? = null // null = follow system, true = dark, false = light
    private val prefs: SharedPreferences by lazy { getSharedPreferences("easytier_prefs", MODE_PRIVATE) }
    private var splashContentLoaded = false
    private var pendingPermissionRequest: android.webkit.PermissionRequest? = null
    private var splashScreenView: SplashScreenViewProvider? = null
    private var splashIconView: View? = null
    private var splashFadeStarted = false

    private fun loadAppConfig() {
        try {
            val settingFile = File(filesDir, "data/setting.json")
            if (!settingFile.exists()) {
                AppLogger.info(TAG, "loadAppConfig: setting.json not found, using defaults")
                applyConfig()
                return
            }
            val json = settingFile.readText()
            val root = JSONObject(json)

            val levelStr = root.optString("log_level", "warn").lowercase()
            val webviewDebug = root.optBoolean("webview_debug", false)
            val ignoreSslErrors = root.optBoolean("ignore_ssl_errors", false)

            appConfig = AppConfig(
                logLevel = levelStr,
                webviewDebug = webviewDebug,
                ignoreSslErrors = ignoreSslErrors
            )
            AppLogger.info(TAG, "loadAppConfig: logLevel=$levelStr, webviewDebug=$webviewDebug, ignoreSslErrors=$ignoreSslErrors")
            applyConfig()
        } catch (e: Exception) {
            AppLogger.error(TAG, "loadAppConfig: failed to read setting.json: ${e.message}")
            applyConfig()
        }
    }

    private fun applyConfig() {
        AppLogger.setLogLevel(appConfig.logLevel)
        AppLogger.info(TAG, "applyConfig: minLevel=${AppLogger.minLevel}, webviewDebug=${appConfig.webviewDebug}, ignoreSslErrors=${appConfig.ignoreSslErrors}")
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        val splashScreen = installSplashScreen()

        splashScreen.setOnExitAnimationListener { provider ->
            splashScreenView = provider
            splashIconView = try { provider.iconView } catch (_: Exception) { null }
            if (splashIconView == null) {
                provider.remove()
                applySavedTheme()
                return@setOnExitAnimationListener
            }

            val moveDuration = 300L
            val slideUp = ObjectAnimator.ofFloat(
                splashIconView!!,
                View.TRANSLATION_Y,
                0f,
                -resources.displayMetrics.heightPixels * 0.25f
            ).apply {
                duration = moveDuration
                interpolator = AccelerateDecelerateInterpolator()
            }
            val scaleDownX = ObjectAnimator.ofFloat(splashIconView!!, View.SCALE_X, 1f, 0.7f).apply {
                duration = moveDuration
                interpolator = AccelerateDecelerateInterpolator()
            }
            val scaleDownY = ObjectAnimator.ofFloat(splashIconView!!, View.SCALE_Y, 1f, 0.7f).apply {
                duration = moveDuration
                interpolator = AccelerateDecelerateInterpolator()
            }

            slideUp.start()
            scaleDownX.start()
            scaleDownY.start()

            Handler(Looper.getMainLooper()).postDelayed({
                tryStartFade()
            }, 150)
        }

        Handler(Looper.getMainLooper()).postDelayed({
            splashContentLoaded = true
            tryStartFade()
        }, 4000)

        super.onCreate(savedInstanceState)
        loadAppConfig()

        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            val sw = StringWriter()
            throwable.printStackTrace(PrintWriter(sw))
            AppLogger.fatal(TAG, "Uncaught exception in thread ${thread.name}: ${sw}")
            throwable.printStackTrace()
        }

        AppLogger.info(TAG, "=== App started === version=${BuildConfig.VERSION_NAME}")
        AppLogger.info(TAG, "Log dir: ${AppLogger.logDir?.absolutePath}")
        AppLogger.info(TAG, "FilesDir: ${filesDir.absolutePath}")
        AppLogger.info(TAG, "ExternalFilesDir: ${getExternalFilesDir(null)?.absolutePath}")

        AppLogger.info(TAG, "Binding Activity to EasyTierManager...")
        easyTierManager?.bindActivity(this)
        AppLogger.info(TAG, "Activity bound to EasyTierManager")

        try {
            AppLogger.info(TAG, "onCreate: setting up UI")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                try {
                    // WebView.setDataDirectorySuffix() 必须在对 任何 WebView 实例化之前调用
                    // 否则会报 IllegalStateException: WebView already initialized。
                    WebView.setDataDirectorySuffix(applicationContext.packageName)
                    AppLogger.info(TAG, "WebView.setDataDirectorySuffix ok")
                } catch (e: IllegalStateException) {
                    AppLogger.warn(TAG, "WebView.setDataDirectorySuffix failed (already initialized): ${e.message}")
                }
            }
            if (appConfig.webviewDebug) {
                // 调试地址 chrome://inspect
                WebView.setWebContentsDebuggingEnabled(true)
                AppLogger.info(TAG, "WebView remote debugging enabled")
            }
            // enableEdgeToEdge(
            //    statusBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT),
            //    navigationBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT)
            // )
            setContentView(R.layout.activity_main)
            AppLogger.info(TAG, "setContentView done, finding WebView")
            webView = findViewById(R.id.webview)
            AppLogger.info(TAG, "WebView found, calling setupWebView")
            setupWebView()
            AppLogger.info(TAG, "setupWebView done, calling applySavedTheme")
            applySavedTheme()
            AppLogger.info(TAG, "applySavedTheme done, calling setupBackPress")
            setupBackPress()
            requestNotificationPermission()

            scope.launch(Dispatchers.IO) {
                try {
                    startNativeBackend()
                } catch (e: Exception) {
                    AppLogger.error(TAG,"Native backend failed", e)
                    withContext(Dispatchers.Main) {
                        webView.loadData(
                            "<h2>Startup Error</h2><pre>${e.message}\n\n${e.stackTraceToString()}</pre>",
                            "text/html", "UTF-8"
                        )
                    }
                }
            }
            AppLogger.info(TAG, "onCreate: done")
        } catch (e: Exception) {
            AppLogger.error(TAG,"onCreate failed", e)
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun setupWebView() {
        try {
            AppLogger.info(TAG, "setupWebView: configuring WebView")
            webView.apply {
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                settings.allowFileAccess = true
                settings.allowContentAccess = true
                settings.cacheMode = android.webkit.WebSettings.LOAD_NO_CACHE
                settings.mixedContentMode = android.webkit.WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
                settings.useWideViewPort = true
                settings.loadWithOverviewMode = true

                if (WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)) {
                    WebSettingsCompat.setAlgorithmicDarkeningAllowed(settings, false)
                }
                setBackgroundColor(Color.TRANSPARENT)
                overScrollMode = android.view.View.OVER_SCROLL_NEVER

                webChromeClient = object : WebChromeClient() {
                    override fun onPermissionRequest(request: PermissionRequest?) {
                        request?.let {
                            val resources = it.resources
                            for (resource in resources) {
                                if (resource == PermissionRequest.RESOURCE_VIDEO_CAPTURE) {
                                    if (checkSelfPermission(Manifest.permission.CAMERA) ==
                                        android.content.pm.PackageManager.PERMISSION_GRANTED) {
                                        it.grant(resources)
                                        return
                                    } else {
                                        pendingPermissionRequest?.deny()
                                        pendingPermissionRequest = it
                                        requestCameraPermission()
                                        return
                                    }
                                }
                            }
                            it.deny()
                        }
                    }

                    override fun onCreateWindow(
                        view: WebView?,
                        isDialog: Boolean,
                        isUserGesture: Boolean,
                        resultMsg: android.os.Message?
                    ): Boolean {
                        val url = view?.hitTestResult?.extra
                        if (!url.isNullOrEmpty()) {
                            val host = Uri.parse(url).host ?: ""
                            if (host != "127.0.0.1" && host != "localhost") {
                                openInSystemBrowser(url)
                            } else {
                                view?.loadUrl(url)
                            }
                        }
                        return true
                    }
                }
                webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                        val url = request?.url?.toString() ?: return false
                        val host = request.url?.host ?: return false
                        val isDebug = request.url?.getQueryParameter("debug") == "true"
                        if (host == "127.0.0.1" || host == "localhost"
                            || host.startsWith("192.168.") || host.startsWith("10.")
                            || isDebug) {
                            return false
                        }
                        openInSystemBrowser(url)
                        return true
                    }
                    override fun onPageStarted(view: WebView?, url: String?, favicon: android.graphics.Bitmap?) {
                        super.onPageStarted(view, url, favicon)
                        injectSafeArea()
                    }
                    override fun onPageFinished(view: WebView?, url: String?) {
                        super.onPageFinished(view, url)
                        AppLogger.info(TAG, "WebView page finished: $url")
                        splashContentLoaded = true
                        tryStartFade()
                        injectSafeArea()
                    }
                    override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: android.webkit.WebResourceError?) {
                        AppLogger.error(TAG, "WebView error: ${error?.description} for ${request?.url}")
                        splashContentLoaded = true
                        tryStartFade()
                    }
                    override fun onReceivedSslError(view: WebView?, handler: android.webkit.SslErrorHandler?, error: android.net.http.SslError?) {
                        // val host = Uri.parse(error?.url).host ?: ""
                        // val isLocal = host == "127.0.0.1" || host == "localhost"
                        //     || host.startsWith("192.168.") || host.startsWith("10.")
                        // AppLogger.info(TAG, "onReceivedSslError: url=${error?.url}, host=$host, isLocal=$isLocal, ignoreSslErrors=${appConfig.ignoreSslErrors}, error=${error?.primaryError}")
                        // if (appConfig.ignoreSslErrors || isLocal) {
                        if (appConfig.ignoreSslErrors || httpsEnabled) {
                            handler?.proceed()
                        } else {
                            handler?.cancel()
                        }
                    }
                }

                addJavascriptInterface(AndroidBridge(), "AndroidBridge")
            }
            AppLogger.info(TAG, "setupWebView: done")
        } catch (e: Exception) {
            AppLogger.error(TAG,"setupWebView failed", e)
        }
    }

    private fun requestNotificationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
                android.content.pm.PackageManager.PERMISSION_GRANTED) {
                requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
            }
        }
    }

    private fun requestCameraPermission() {
        if (checkSelfPermission(Manifest.permission.CAMERA) !=
            android.content.pm.PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.CAMERA), 1)
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == 1) {
            if (grantResults.isNotEmpty() && grantResults[0] == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                AppLogger.info(TAG, "Camera permission granted")
                pendingPermissionRequest?.grant(pendingPermissionRequest?.resources ?: emptyArray())
                pendingPermissionRequest = null
            } else {
                AppLogger.warn(TAG, "Camera permission denied by user")
                pendingPermissionRequest?.deny()
                pendingPermissionRequest = null
                Toast.makeText(this, R.string.camera_permission_denied, Toast.LENGTH_SHORT).show()
            }
        }
    }

    private fun setupBackPress() {
        AppLogger.info(TAG, "setupBackPress: registering callback")
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (webView.canGoBack()) {
                    webView.goBack()
                } else {
                    moveTaskToBack(true)
                }
            }
        })
    }

    private fun injectSafeArea() {
        try {
            val insets = ViewCompat.getRootWindowInsets(window.decorView)
            val sat = insets?.getInsetsIgnoringVisibility(WindowInsetsCompat.Type.statusBars())?.top ?: 0
            val sab = insets?.getInsets(WindowInsetsCompat.Type.navigationBars())?.bottom ?: 0
            val sar = insets?.getInsets(WindowInsetsCompat.Type.systemBars())?.right ?: 0
            val sal = insets?.getInsets(WindowInsetsCompat.Type.systemBars())?.left ?: 0

            if (sat == 0 && sab == 0) {
                return
            }

            // 前端需要的是 CSS 像素（逻辑像素）。需要物理像素 除以 DPR
            val density = resources.displayMetrics.density
            val satDp = sat / density
            val sabDp = sab / density
            val sarDp = sar / density
            val salDp = sal / density
            AppLogger.debug(TAG, "injectSafeArea: sat=$sat, sab=$sab, density=$density, satDp=${satDp}px, sabDp=${sabDp}px, sarDp=${sarDp}px, salDp=${salDp}px")

            val js = """
                (function() {
                    if (!document.documentElement) return;
                    document.documentElement.style.setProperty('--safe-area-inset-top', '${satDp}px');
                    document.documentElement.style.setProperty('--safe-area-inset-bottom', '${sabDp}px');
                    document.documentElement.style.setProperty('--safe-area-inset-right', '${sarDp}px');
                    document.documentElement.style.setProperty('--safe-area-inset-left', '${salDp}px');
                    console.log('[SafeArea] --safe-area-inset-top=${satDp}px, --safe-area-inset-bottom=${sabDp}px, --safe-area-inset-right=${sarDp}px, --safe-area-inset-left=${salDp}px');
                })();
            """.trimIndent()
            webView.evaluateJavascript(js, null)
        } catch (e: Exception) {
            AppLogger.error(TAG,"injectSafeArea failed", e)
        }
    }

    private fun openInSystemBrowser(url: String) {
        try {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (e: Exception) {
            AppLogger.error(TAG,"openInSystemBrowser failed", e)
        }
    }

    private fun downloadUsingSystemManager(url: String, fileName: String?) {
        try {
            val downloadManager = getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
            val request = DownloadManager.Request(Uri.parse(url))
            val destName = when {
                !fileName.isNullOrEmpty() -> fileName
                else -> extractFileNameFromUrl(url)
            }
            if (!destName.isNullOrEmpty()) {
                request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, destName)
                request.setTitle(destName)
            }
            request.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
            downloadManager.enqueue(request)
            AppLogger.info(TAG, "DownloadManager: enqueued $url, fileName=$destName")
        } catch (e: Exception) {
            AppLogger.error(TAG,"downloadUsingSystemManager failed", e)
            Toast.makeText(this, getString(com.github.u710850609.easytiereui.R.string.download_failed), Toast.LENGTH_SHORT).show()
        }
    }

    private fun extractFileNameFromUrl(url: String): String? {
        try {
            val path = Uri.parse(url).lastPathSegment ?: return null
            if (path.contains('.') && !path.endsWith('.') && path.length > 1) {
                return path.substringAfterLast('/')
            }
        } catch (e: Exception) {
            AppLogger.warn(TAG, "extractFileNameFromUrl failed: ${e.message}")
        }
        return null
    }

    private suspend fun startNativeBackend() {
        AppLogger.info(TAG, "Starting native backend...")

        val copyDone = withContext(Dispatchers.IO) {
            AppLogger.info(TAG, "Copying frontend assets...")
            copyAssetDir("frontend", File(filesDir, "frontend"))
            AppLogger.info(TAG, "Frontend assets copied")
            true
        }
        AppLogger.info(TAG, "startNativeBackend: copyDone=$copyDone")

        val dataDir = filesDir.absolutePath
        val nativeLibDir = applicationInfo.nativeLibraryDir
        AppLogger.info(TAG, "dataDir=$dataDir, nativeLibDir=$nativeLibDir")

        // Android 路径注入（filesDir + externalFilesDir；幂等）。
        val externalDir = getExternalFilesDir(null)?.absolutePath ?: filesDir.absolutePath
        val pathErr = NativeBridge.configurePaths(filesDir.absolutePath, externalDir)
        if (pathErr.isNotEmpty()) {
            throw RuntimeException("configurePaths failed: $pathErr")
        }
        AppLogger.info(TAG, "configurePaths ok (data=$dataDir, external=$externalDir)")

        // FFI 后端初始化（幂等；App.initNative 可能已调用，失败抛 RuntimeException 由上层捕获）。
        NativeBridge.init(nativeLibDir)
        AppLogger.info(TAG, "NativeBridge.init ok")

        AppLogger.info(TAG, "Calling startHttpServer...")
        val frontendDir = File(filesDir, "frontend").absolutePath
        val baseUri = "/cgi/ThirdParty/EasyTier-EUI/index.cgi"
        // 对齐旧 Python Android 运行参数：监听 0.0.0.0:15666（Rust 侧固定端口 15666）。
        val port = NativeBridge.startHttpServer(frontendDir, baseUri, "0.0.0.0")
        httpServerPort = port
        httpsEnabled = port > 0 && NativeBridge.isHttpsEnabled()
        AppLogger.info(TAG, "HTTP server port: $httpServerPort, httpsEnabled=$httpsEnabled")

        if (port <= 0) {
            throw RuntimeException("startHttpServer failed (port=$port)")
        }

        withContext(Dispatchers.Main) {
            AppLogger.info(TAG, "Loading WebView...")
            loadWebView()
        }
    }

    private fun loadWebView() {
        try {
            // 固定使用 http 加载，服务端开启 HTTPS 时会自动 301 重定向到 https
            val url = "http://127.0.0.1:$httpServerPort/cgi/ThirdParty/EasyTier-EUI/index.cgi"
            AppLogger.info(TAG, "Loading WebView from $url")
            webView.loadUrl(url)
        } catch (e: Exception) {
            AppLogger.error(TAG,"loadWebView failed", e)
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

    override fun finish() {
        val sw = StringWriter()
        Thread.currentThread().stackTrace.forEach { sw.write("  $it\r\n") }
        AppLogger.warn(TAG, "finish() called! Stack trace:\r\n${sw}")
        super.finish()
    }

    override fun onDestroy() {
        AppLogger.info(TAG, "onDestroy: unbinding Activity, stopping HTTP server, VPN, and cancelling scope")
        easyTierManager?.unbindActivity()
        pendingPermissionRequest?.deny()
        pendingPermissionRequest = null
        try {
            easyTierManager?.stopVpn()
        } catch (e: Exception) {
            AppLogger.error(TAG,"onDestroy: stop failed", e)
        }
        scope.cancel()
        super.onDestroy()
        AppLogger.info(TAG, "onDestroy: done")
    }

    override fun onPause() {
        super.onPause()
        AppLogger.info(TAG, "onPause: isFinishing=$isFinishing")
    }

    override fun onResume() {
        super.onResume()
        if (h5ThemeOverride == null) {
            applySavedTheme()
        }
        AppLogger.info(TAG, "onResume")
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        AppLogger.info(TAG, "onNewIntent: received new intent, action=${intent.action}")
    }

    override fun onStop() {
        super.onStop()
        AppLogger.info(TAG, "onStop: isFinishing=$isFinishing")
    }

    override fun onStart() {
        super.onStart()
        AppLogger.info(TAG, "onStart")
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        AppLogger.info(TAG, "onActivityResult: requestCode=$requestCode, resultCode=$resultCode")
        if (requestCode == EasyTierManager.VPN_REQUEST_CODE) {
            AppLogger.info(TAG, "VPN authorization result: $resultCode")
            easyTierManager?.onVpnAuthorizationResult(resultCode)
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        if (!lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) return
        try {
            if (h5ThemeOverride == null) {
                enableEdgeToEdge(
                    statusBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT),
                    navigationBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT)
                )
                webView.setBackgroundColor(Color.TRANSPARENT)
            }
            injectSafeArea()
        } catch (e: Exception) {
            AppLogger.error(TAG,"onConfigurationChanged failed", e)
        }
    }

    private fun tryStartFade() {
        val iconView = splashIconView ?: return
        val provider = splashScreenView ?: return
        if (!splashContentLoaded || splashFadeStarted) return
        splashFadeStarted = true

        val fadeDuration = 300L
        val fadeOut = ObjectAnimator.ofFloat(iconView, View.ALPHA, 1f, 0f).apply {
            duration = fadeDuration
            interpolator = AccelerateDecelerateInterpolator()
        }
        fadeOut.start()

        Handler(Looper.getMainLooper()).postDelayed({
            splashScreenView?.remove()
            applySavedTheme()
        }, fadeDuration)
    }

    private fun applySavedTheme() {
        val savedMode = prefs.getString("theme_mode", "system") ?: "system"
        when (savedMode) {
            "dark" -> {
                h5ThemeOverride = true
                enableEdgeToEdge(
                    statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
                    navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT)
                )
            }
            "light" -> {
                h5ThemeOverride = false
                enableEdgeToEdge(
                    statusBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
                    navigationBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                )
            }
            else -> {
                h5ThemeOverride = null
                enableEdgeToEdge(
                    statusBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT),
                    navigationBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT)
                )
            }
        }
        AppLogger.debug(TAG, "applySavedTheme: mode=$savedMode, override=$h5ThemeOverride")
    }

    inner class AndroidBridge {
        @JavascriptInterface
        fun getApiBaseUrl(): String {
            // 固定使用 http，服务端开启 HTTPS 时会自动 301 重定向到 https
            val url = "http://127.0.0.1:$httpServerPort"
            AppLogger.debug(TAG, "AndroidBridge.getApiBaseUrl: $url")
            return url
        }

        @JavascriptInterface
        fun setThemeMode(mode: String) {
            AppLogger.debug(TAG, "AndroidBridge.setThemeMode: $mode")
            runOnUiThread {
                prefs.edit().putString("theme_mode", mode).apply()
                applySavedTheme()
            }
        }

        @JavascriptInterface
        fun downloadFile(url: String, fileName: String?) {
            AppLogger.debug(TAG, "AndroidBridge.downloadFile: url=$url, fileName=$fileName")
            runOnUiThread {
                downloadUsingSystemManager(url, fileName)
            }
        }

        @JavascriptInterface
        fun installApk(filePath: String) {
            AppLogger.debug(TAG, "AndroidBridge.installApk: $filePath")
            runOnUiThread {
                easyTierManager?.installApk(filePath)
            }
        }

        @JavascriptInterface
        fun readClipboard(): String {
            AppLogger.debug(TAG, "AndroidBridge.readClipboard")
            val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            val clip = clipboard.primaryClip
            if (clip != null && clip.itemCount > 0) {
                return clip.getItemAt(0).text?.toString() ?: ""
            }
            return ""
        }

        @JavascriptInterface
        fun vibrate(durationMs: Long) {
            AppLogger.debug(TAG, "AndroidBridge.vibrate: $durationMs")
            runOnUiThread {
                val vibrator = getVibrator()
                if (vibrator.hasVibrator()) {
                    vibrator.vibrate(
                        VibrationEffect.createOneShot(
                            durationMs,
                            VibrationEffect.DEFAULT_AMPLITUDE
                        )
                    )
                }
            }
        }

        @JavascriptInterface
        fun hapticClick() {
            AppLogger.debug(TAG, "AndroidBridge.hapticClick")
            runOnUiThread {
                val vibrator = getVibrator()
                if (!vibrator.hasVibrator()) return@runOnUiThread
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    // Android 10+：系统预定义点击触感，短促自然，跟随系统触感强度设置
                    vibrator.vibrate(VibrationEffect.createPredefined(VibrationEffect.EFFECT_CLICK))
                } else {
                    // 兼容 Android 8/9：回退到短促点击震动
                    vibrator.vibrate(VibrationEffect.createOneShot(10, VibrationEffect.DEFAULT_AMPLITUDE))
                }
            }
        }

        /**
         * 轻微刻度触感（用于滚动到顶部/底部边界）
         *
         * 与 hapticClick 的区别：
         *  - EFFECT_TICK 是系统为「轻微刻度感」设计的效果，比 EFFECT_CLICK 弱一档。
         *  - 边界震动是高频事件（用户每次滚到尽头都会触发），用更轻的效果可以
         *    避免打扰，同时保留「到边了」的确认感。
         *  - 两者都走系统预定义触感，因此都清脆短促、无尾音，只是强度不同。
         */
        @JavascriptInterface
        fun hapticTick() {
            AppLogger.debug(TAG, "AndroidBridge.hapticTick")
            runOnUiThread {
                val vibrator = getVibrator()
                if (!vibrator.hasVibrator()) return@runOnUiThread
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    vibrator.vibrate(VibrationEffect.createPredefined(VibrationEffect.EFFECT_TICK))
                } else {
                    // 兼容 Android 8/9：EFFECT_TICK 不可用，回退到更短的 6ms 单次震动
                    vibrator.vibrate(VibrationEffect.createOneShot(6, VibrationEffect.DEFAULT_AMPLITUDE))
                }
            }
        }

        private fun getVibrator(): Vibrator {
            return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                val manager = getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as VibratorManager
                manager.defaultVibrator
            } else {
                @Suppress("DEPRECATION")
                getSystemService(Context.VIBRATOR_SERVICE) as Vibrator
            }
        }
    }
}