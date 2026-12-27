package com.hghub.huangguo

import android.app.Activity
import android.content.pm.ActivityInfo
import android.os.Handler
import android.os.Looper
import android.view.View
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@TauriPlugin
class AndroidHostPlugin(private val host: Activity) : Plugin(host) {
    override fun load(webView: WebView) {
        val window = host.window
        WindowCompat.setDecorFitsSystemWindows(window, false)
        val content = host.findViewById<View>(android.R.id.content)
        // Consume insets here so WebView does not reserve the same space a second time.
        ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
            val types = WindowInsetsCompat.Type.systemBars() or
                WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()
            val safe = insets.getInsets(types)
            view.setPadding(safe.left, safe.top, safe.right, safe.bottom)
            WindowInsetsCompat.CONSUMED
        }
        ViewCompat.requestApplyInsets(content)
    }

    @Command
    fun account(invoke: Invoke) {
        host.runOnUiThread { AccountPage(host, invoke).start() }
    }

    @Command
    fun setMode(invoke: Invoke) {
        val args = invoke.getArgs()
        val fullscreen = args.getBoolean("fullscreen")
        val landscape = args.getBoolean("landscape")
        host.runOnUiThread {
            val window = host.window
            val controller = WindowInsetsControllerCompat(window, window.decorView)
            val bars = WindowInsetsCompat.Type.systemBars()
            if (fullscreen) {
                controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                controller.hide(bars)
            } else {
                controller.show(bars)
            }
            host.requestedOrientation = if (fullscreen && landscape) {
                ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            } else {
                ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
            invoke.resolve()
        }
    }
}

// This separate WebView only exposes a reply channel to the selected HTTPS origin.
private class AccountPage(host: Activity, private val invoke: Invoke) : WebViewClient() {
    private val page = WebView(host)
    private val request = invoke.getArgs().getJSONObject("request")
    private val origin = request.getString("origin")
    private val handler = Handler(Looper.getMainLooper())
    private var submitted = false
    private var done = false

    fun start() {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            return finish(error = "请更新 Android 系统 WebView 后再登录")
        }
        WebViewCompat.addWebMessageListener(page, "accountReply", setOf(origin)) { view, message, source, mainFrame, _ ->
            if (submitted && mainFrame && source.toString() == origin && view.url == "$origin/") {
                finish(reply = message.data)
            }
        }
        page.webViewClient = this
        page.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
        }
        handler.postDelayed({ finish(error = "账号请求超时，请检查网络或切换固定线路") }, 30000)
        page.loadUrl("$origin/")
    }

    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = request.isForMainFrame

    override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
        if (!request.isForMainFrame) return
        finish(error = if (error.errorCode == ERROR_FAILED_SSL_HANDSHAKE)
            "当前网络无法验证黄果官网的 HTTPS 证书，请更换网络或检查代理后再试。"
        else "账号服务未就绪，请检查网络或切换固定线路")
    }

    override fun onPageFinished(view: WebView, url: String) {
        if (done || submitted) return
        if (url != "$origin/" || view.url != url) return finish(error = "账号页面已变化，请重新登录")
        view.evaluateJavascript("Boolean(window.EdgeSession && window.accountReply)") { ready ->
            if (done || submitted) return@evaluateJavascript
            if (ready != "true" || view.url != url) {
                finish(error = "账号服务未就绪，请检查网络或切换固定线路")
                return@evaluateJavascript
            }
            submitted = true
            val script = invoke.getArgs().getString("submit")
            view.evaluateJavascript("($script)($request, value => window.accountReply.postMessage(value))", null)
        }
    }

    private fun finish(reply: String? = null, error: String? = null) {
        if (done) return
        done = true
        handler.removeCallbacksAndMessages(null)
        page.stopLoading()
        page.destroy()
        if (reply == null) invoke.reject(error ?: "账号服务没有返回有效结果")
        else invoke.resolve(JSObject().apply { put("reply", reply) })
    }
}
