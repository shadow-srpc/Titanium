package com.shadow.powerguard

import android.content.Context
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Small on-device debug log with a retention limit set in Settings. */
object DebugLog {
    private const val FILE = "debug.log"
    private const val MAX_LINES = 2000

    fun log(context: Context, text: String) {
        try {
            val app = context.applicationContext
            val file = File(app.filesDir, FILE)
            val line = "${System.currentTimeMillis()}|${stamp()} $text\n"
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
                if (cut > 0) it.substring(cut + 1) else it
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

    private fun stamp(): String =
        SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date())
}
