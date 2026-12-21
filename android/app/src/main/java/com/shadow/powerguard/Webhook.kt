package com.shadow.powerguard

import android.content.Context
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Sends one line to every address the user listed, in the background. The body
 * carries both "content" (Discord) and "text" (Slack), so either kind of hook
 * reads it. A failure is ignored: an alarm must never wait for the network.
 */
object Webhook {
    fun send(context: Context, text: String) {
        val s = Settings.get(context)
        if (s.offlineOn || !s.webhookOn) return
        val urls = s.webhookUrls
            .split('\n', ',', ' ')
            .map { it.trim() }
            .filter { it.startsWith("https://", ignoreCase = true) }
        if (urls.isEmpty()) return
        val body = JSONObject()
            .put("content", text)
            .put("text", text)
            .toString()
        Thread {
            for (url in urls) {
                var conn: HttpURLConnection? = null
                try {
                    conn = (URL(url).openConnection() as HttpURLConnection).apply {
                        requestMethod = "POST"
                        connectTimeout = 8000
                        readTimeout = 8000
                        doOutput = true
                        instanceFollowRedirects = false
                        setRequestProperty("Content-Type", "application/json")
                        setRequestProperty("User-Agent", "PowerGuard-Android")
                    }
                    conn.outputStream.use { it.write(body.toByteArray()) }
                    conn.responseCode
                } catch (e: Exception) {
                    // Offline, or the hook is gone. Nothing to do here.
                } finally {
                    conn?.disconnect()
                }
            }
        }.apply { isDaemon = true }.start()
    }
}
