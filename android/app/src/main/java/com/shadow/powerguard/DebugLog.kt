package com.shadow.powerguard

import android.content.Context
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Small on-device debug log with retention and secret redaction. */
object DebugLog {
    private const val FILE = "debug.log"
    private const val MAX_LINES = 2000
    private const val MAX_ENTRY = 600

    fun log(context: Context, text: String) {
        try {
            val app = context.applicationContext
            val file = File(app.filesDir, FILE)
            val line = "${System.currentTimeMillis()}|${stamp()} ${redact(text).take(MAX_ENTRY)}\n"
            file.appendText(line)
            prune(app, file)
        } catch (e: Exception) {
            // A log failure must never stop an alarm or a check.
        }
    }

    fun prune(context: Context, file: File = File(context.applicationContext.filesDir, FILE)) {
        try {
            if (!file.isFile) return
            val settings = Settings.get(context)
            val cutoff = System.currentTimeMillis() - settings.logKeepHours.coerceIn(1, 8760) * 3_600_000L
            val kept = file.readLines().filter { line ->
                val cut = line.indexOf('|')
                val ts = if (cut > 0) line.substring(0, cut).toLongOrNull() else null
                ts == null || ts >= cutoff
            }.takeLast(MAX_LINES)
            file.writeText(kept.joinToString("\n"))
        } catch (e: Exception) {
            // Ignore a damaged log.
        }
    }

    fun tail(context: Context, count: Int = 120): String {
        return try {
            val file = File(context.applicationContext.filesDir, FILE)
            if (!file.isFile) return "No debug log yet."
            file.readLines().takeLast(count).joinToString("\n") {
                val cut = it.indexOf('|')
                val line = if (cut > 0) it.substring(cut + 1) else it
                redact(line)
            }.ifBlank { "No debug log yet." }
        } catch (e: Exception) {
            "The debug log could not be read."
        }
    }

    fun clear(context: Context) {
        try {
            File(context.applicationContext.filesDir, FILE).writeText("")
        } catch (e: Exception) {
            // Ignore.
        }
    }

    /** Remove credentials, tokens and webhook links before text is stored or sent. */
    fun redact(text: String): String {
        var out = text
        out = out.replace(
            Regex("(?i)(bearer\\s+)[A-Za-z0-9._~+/=-]+"),
            "$1[hidden]"
        )
        out = out.replace(
            Regex("(github_pat_|ghp_|gho_|ghs_|ghu_|ghr_)[A-Za-z0-9_]+"),
            "[hidden token]"
        )
        out = out.replace(
            Regex("(?i)https?://[^\\s\"'<>]*(webhook|hooks\\.slack\\.com/services/|discord(?:app)?\\.com/api/webhooks/)[^\\s\"'<>]*"),
            "[webhook removed]"
        )
        out = out.replace(
            Regex("(?i)(token|password|passcode|pin|secret|authorization|api[_-]?key)=([^&\\s\"'<>]+)"),
            "$1=[hidden]"
        )
        return out.replace('\n', ' ').replace('\r', ' ')
    }

    private fun stamp(): String =
        SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date())
}
