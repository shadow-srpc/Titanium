package com.shadow.powerguard

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Bug reports and ideas go to the project's GitHub issue page. The details are
 * public once sent, so tokens and webhook addresses are hidden before anything
 * leaves the phone. Automatic bug reports are saved first, then sent with the
 * GitHub token when one is set, or opened in the browser when no token is set.
 */
object Report {
    const val BUG_TITLE = "Bug Report"
    const val SUGGESTION_TITLE = "Suggestion"
    private const val DEFAULT_REPO = "shadow-srpc/Titanium"

    fun repository(s: Settings): String {
        var text = s.updateRepo.trim().trimEnd('/')
        for (prefix in listOf(
            "https://github.com/",
            "http://github.com/",
            "https://www.github.com/",
            "www.github.com/",
            "github.com/"
        )) {
            if (text.startsWith(prefix, ignoreCase = true)) {
                text = text.substring(prefix.length)
                break
            }
        }
        text = text.removeSuffix(".git").trim('/')
        val parts = text.split('/')
        return if (parts.size == 2 && parts[0].isNotBlank() && parts[1].isNotBlank() &&
            parts.none { it.any(Char::isWhitespace) }
        ) {
            "${parts[0]}/${parts[1]}"
        } else {
            DEFAULT_REPO
        }
    }

    private fun encode(text: String): String = try {
        URLEncoder.encode(text, "UTF-8").replace("+", "%20")
    } catch (e: Exception) {
        ""
    }

    private fun redact(text: String): String {
        var out = text
        val token = Regex("(github_pat_|ghp_|gho_|ghs_)[A-Za-z0-9_]+")
        out = token.replace(out, "[hidden token]")
        val webhook = Regex("https?://[^\\s\\\"']*(webhook|hooks\\.slack\\.com/services/)[^\\s\\\"']*")
        out = webhook.replace(out, "[webhook removed]")
        return out
    }

    fun reportBody(
        context: Context,
        kindTitle: String,
        userText: String,
        attachLogs: Boolean
    ): String {
        val t = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date())
        val builder = StringBuilder()
        builder.append("Titanium Guard ").append(kindTitle).append("\n\n")
        builder.append("User says:\n\"").append(userText.trim()).append("\"\n\n")
        builder.append("--- diagnostics ---\n")
        builder.append("Version: ").append(Updater.currentVersion(context)).append("\n")
        builder.append("Android: ").append(Build.VERSION.RELEASE).append(" (API ").append(Build.VERSION.SDK_INT).append(")\n")
        builder.append("Device: ").append(Build.MANUFACTURER).append(" ").append(Build.MODEL).append("\n")
        builder.append("Reported: ").append(t).append("\n")
        if (attachLogs) {
            builder.append("\n--- last log lines ---\n")
            builder.append(redact(DebugLog.tail(context, 120))).append("\n")
        }
        return builder.toString()
    }

    fun issueUrl(settings: Settings, title: String, body: String): String {
        val trimmed = if (body.length > 5500) body.take(5500) + "\n\n(Report shortened.)" else body
        return "https://github.com/${repository(settings)}/issues/new?title=${encode(title)}&body=${encode(trimmed)}"
    }

    fun openIssue(context: Context, title: String, body: String): Boolean {
        val s = Settings.get(context)
        if (s.offlineOn) return false
        val url = issueUrl(s, title, body)
        return try {
            context.startActivity(
                Intent(Intent.ACTION_VIEW, Uri.parse(url))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            )
            true
        } catch (e: Exception) {
            false
        }
    }

    private fun savePending(context: Context, body: String): File? {
        return try {
            val dir = File(context.applicationContext.filesDir, "reports")
            if (!dir.isDirectory) dir.mkdirs()
            val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date())
            val file = File(dir, "auto-bug-$stamp.txt")
            file.writeText(body)
            val files = dir.listFiles { f -> f.isFile && f.name.startsWith("auto-bug-") }
                ?.sortedBy { it.name } ?: emptyList()
            val extra = files.size - 10
            for (i in 0 until extra) files[i].delete()
            file
        } catch (e: Exception) {
            null
        }
    }

    private fun createIssue(token: String, repo: String, title: String, body: String): Boolean {
        var connection: HttpURLConnection? = null
        return try {
            val trimmed = if (body.length > 60000) body.take(60000) + "\n\n(Report shortened.)" else body
            val payload = JSONObject()
                .put("title", title.take(120))
                .put("body", trimmed)
                .toString()
            connection = (URL("https://api.github.com/repos/$repo/issues").openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                connectTimeout = 4000
                readTimeout = 6000
                doOutput = true
                setRequestProperty("Accept", "application/vnd.github+json")
                setRequestProperty("User-Agent", "PowerGuard-Android")
                setRequestProperty("Authorization", "Bearer $token")
                setRequestProperty("Content-Type", "application/json")
            }
            connection.outputStream.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            connection.responseCode in 200..299
        } catch (e: Exception) {
            false
        } finally {
            connection?.disconnect()
        }
    }

    /** Called from the crash handler. Never throws. */
    fun autoReport(context: Context, thread: Thread, error: Throwable) {
        try {
            val s = Settings.get(context)
            if (!s.autoReportBugs || s.offlineOn) return
            val summary = "Titanium Guard crashed on ${thread.name}: ${error.javaClass.simpleName}: ${error.message ?: ""}"
            val body = reportBody(context, BUG_TITLE, summary, attachLogs = true)
            savePending(context, body)
            val title = "Titanium Guard Bug Report: ${error.javaClass.simpleName}"
            val token = s.githubToken.trim()
            val repo = repository(s)
            // Send before the crash handler ends the process, with short timeouts.
            val sent = token.isNotBlank() && createIssue(token, repo, title, body)
            if (sent) {
                DebugLog.log(context, "report: automatic bug report sent")
            } else {
                openIssue(context, title, body)
            }
        } catch (e: Exception) {
            // A report failure must never hide the real crash.
        }
    }
}
