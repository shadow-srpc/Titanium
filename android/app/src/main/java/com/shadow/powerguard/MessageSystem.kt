package com.shadow.powerguard

import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.os.Build
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Reads message.md or message.txt from the public repository. It is always on:
 * there is no switch. A file may carry these header lines:
 *
 *   at: 20/12/26 18:00       show after this local time (dd/mm/yy hh:mm)
 *   after: 24h               check GitHub again after this wait, then show
 *   recheck: 5m              the same as after: when at: is not given
 *
 * Durations support y (year), mo (month), w (week), d (day), h (hour),
 * m (minute) and s (second), alone or added together. The message shows once
 * for each file text, then OK records it so it does not show again.
 */
object MessageSystem {
    private const val BRANCH = "HEAD"
    private const val PREF = "powerguard"
    private const val KEY_SHOWN = "meta_message_shown_sha"
    private const val KEY_PENDING_TEXT = "meta_pending_message_text"
    private const val KEY_PENDING_SHA = "meta_pending_message_sha"
    private const val KEY_PENDING_FILE = "meta_pending_message_file"
    private const val KEY_PENDING_AT = "meta_pending_message_at"
    private const val KEY_WAIT_SHA = "meta_message_wait_sha"
    private const val KEY_WAIT_UNTIL = "meta_message_wait_until"
    private const val MAX_BYTES = 2 * 1024 * 1024

    @Volatile
    var lastStatus: String = "Not checked yet."

    data class Pending(val file: String, val text: String, val sha: String, val at: Long?)

    data class Parsed(
        val body: String,
        val at: Long?,
        val recheckSeconds: Long?,
        val invalid: String? = null
    )

    data class Outcome(
        val ok: Boolean,
        val status: String,
        val nextCheckMs: Long,
        val present: Boolean
    )

    fun parseDuration(raw: String): Long? {
        val text = raw.trim().lowercase(Locale.US)
        if (text.isEmpty()) return null
        val regex = Regex("(\\d+)\\s*(mo|min|y|w|d|h|m|s)")
        var total = 0L
        var used = 0
        for (m in regex.findAll(text)) {
            val n = m.groupValues[1].toLongOrNull() ?: return null
            val unit = m.groupValues[2]
            val mult = when (unit) {
                "y" -> 365L * 24 * 3600
                "mo" -> 30L * 24 * 3600
                "w" -> 7L * 24 * 3600
                "d" -> 24L * 3600
                "h" -> 3600L
                "min", "m" -> 60L
                "s" -> 1L
                else -> return null
            }
            total += n * mult
            used += m.value.length
        }
        // A single plain number is minutes, a simple shorthand.
        val compact = text.replace(" ", "").replace(",", "")
        if (used == 0) {
            val mins = compact.toLongOrNull() ?: return null
            return if (mins > 0) mins * 60L else null
        }
        val stripped = regex.replace(text, "").replace(" ", "").replace(",", "")
        if (stripped.isNotEmpty()) return null
        return if (total > 0) total else null
    }

    fun formatDuration(seconds: Long): String {
        var left = seconds.coerceAtLeast(0)
        val parts = mutableListOf<String>()
        fun add(unit: Long, label: String) {
            val n = left / unit
            if (n > 0) {
                parts.add("$n$label")
                left %= unit
            }
        }
        add(365L * 24 * 3600, "y")
        add(7L * 24 * 3600, "w")
        add(24L * 3600, "d")
        add(3600L, "h")
        add(60L, "m")
        add(1L, "s")
        return if (parts.isEmpty()) "0s" else parts.joinToString(" ")
    }

    fun parse(text: String, now: Long): Parsed {
        val lines = text.replace("\r\n", "\n").replace('\r', '\n').split('\n').toMutableList()
        var at: Long? = null
        var recheck: Long? = null
        var index = 0
        while (index < lines.size) {
            val line = lines[index].trim()
            if (line.isEmpty()) {
                index += 1
                if (at != null || recheck != null) break else continue
            }
            val lower = line.lowercase(Locale.US)
            when {
                lower.startsWith("at:") || lower.startsWith("time:") -> {
                    val value = line.substringAfter(':').trim()
                    val parsed = parseLocalTime(value)
                    if (parsed == null) {
                        return Parsed("", null, null, "The at: line is not a valid date and time. Use dd/mm/yy hh:mm.")
                    }
                    at = parsed
                    index += 1
                }
                lower.startsWith("recheck:") || lower.startsWith("after:") -> {
                    val key = if (lower.startsWith("after:")) "after" else "recheck"
                    val value = line.substringAfter(':').trim()
                    val parsed = parseDuration(value)
                    if (parsed == null) {
                        return Parsed("", null, null, "The $key: line is not a valid duration.")
                    }
                    recheck = parsed
                    index += 1
                }
                else -> break
            }
        }
        if (at == null && recheck == null) {
            return Parsed("", null, null, "The file needs an at:, after: or recheck: line at the top.")
        }
        while (index < lines.size && lines[index].isBlank()) index += 1
        val body = lines.drop(index).joinToString("\n").trim()
        return Parsed(body, at, recheck)
    }

    /** Read dd/mm/yy hh:mm, dd/mm/yyyy hh:mm, hh/mm, or the older ISO form. */
    private fun parseLocalTime(value: String): Long? {
        val words = value.trim().replace('T', ' ').replace('t', ' ')
            .split(Regex("\\s+")).filter { it.isNotBlank() }
        if (words.size < 2) return null
        val date = words[0].split('/', '-', '.')
        val time = words[1].split(':', '/')
        if (date.size != 3 || time.isEmpty() || time.size > 3) return null
        val year: Int
        val month: Int
        val day: Int
        if (date[0].length == 4) {
            year = date[0].toIntOrNull() ?: return null
            month = date[1].toIntOrNull() ?: return null
            day = date[2].toIntOrNull() ?: return null
        } else {
            day = date[0].toIntOrNull() ?: return null
            month = date[1].toIntOrNull() ?: return null
            val raw = date[2].toIntOrNull() ?: return null
            year = if (date[2].length <= 2) (if (raw < 70) 2000 + raw else 1900 + raw) else raw
        }
        val hour = time[0].toIntOrNull() ?: return null
        val minute = time.getOrNull(1)?.toIntOrNull() ?: 0
        val second = time.getOrNull(2)?.toIntOrNull() ?: 0
        if (month !in 1..12 || hour !in 0..23 || minute !in 0..59 || second !in 0..59) return null
        return try {
            val cal = java.util.Calendar.getInstance().apply {
                isLenient = false
                set(year, month - 1, day, hour, minute, second)
                set(java.util.Calendar.MILLISECOND, 0)
            }
            if (cal.get(java.util.Calendar.YEAR) != year || cal.get(java.util.Calendar.DAY_OF_MONTH) != day) {
                null
            } else {
                cal.timeInMillis
            }
        } catch (e: Exception) {
            null
        }
    }

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREF, Context.MODE_PRIVATE)

    fun pending(context: Context): Pending? {
        val p = prefs(context)
        val text = p.getString(KEY_PENDING_TEXT, "") ?: ""
        if (text.isBlank()) return null
        return Pending(
            file = p.getString(KEY_PENDING_FILE, "message.md") ?: "message.md",
            text = text,
            sha = p.getString(KEY_PENDING_SHA, "") ?: "",
            at = p.getLong(KEY_PENDING_AT, 0L).takeIf { it > 0L }
        )
    }

    fun ack(context: Context) {
        val p = prefs(context)
        val sha = p.getString(KEY_PENDING_SHA, "") ?: ""
        p.edit()
            .putString(KEY_SHOWN, sha)
            .remove(KEY_PENDING_TEXT)
            .remove(KEY_PENDING_SHA)
            .remove(KEY_PENDING_FILE)
            .remove(KEY_PENDING_AT)
            .remove(KEY_WAIT_SHA)
            .remove(KEY_WAIT_UNTIL)
            .apply()
        try {
            context.getSystemService(NotificationManager::class.java)
                ?.cancel(Notifications.MESSAGE_ID)
        } catch (e: Exception) {
            // Ignore.
        }
        DebugLog.log(context, "message: closed and recorded")
    }

    fun present(context: Context) {
        val pending = pending(context) ?: return
        Palette.refresh(context)
        Notifications.ensure(context)
        try {
            context.getSystemService(NotificationManager::class.java)
                ?.notify(
                    Notifications.MESSAGE_ID,
                    Notifications.messageReady(context, pending.file, pending.text)
                )
        } catch (e: Exception) {
            DebugLog.log(context, "message: notification failed: ${e.message}")
        }
        try {
            context.startActivity(
                Intent(context, MessageActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            )
        } catch (e: Exception) {
            DebugLog.log(context, "message: window waited for the notification: ${e.message}")
        }
    }

    private data class Fetched(val code: Int, val body: String)

    private fun rawGet(url: String, token: String): Fetched {
        val connection = URL(url).openConnection() as HttpURLConnection
        return try {
            connection.requestMethod = "GET"
            connection.connectTimeout = 8000
            connection.readTimeout = 8000
            connection.instanceFollowRedirects = false
            connection.setRequestProperty("User-Agent", "PowerGuard-Android")
            if (token.isNotBlank()) {
                connection.setRequestProperty("Authorization", "Bearer $token")
            }
            val code = connection.responseCode
            val stream = if (code in 200..299) connection.inputStream else connection.errorStream
            val body = stream?.bufferedReader()?.use { it.readText() } ?: ""
            Fetched(code, body)
        } finally {
            connection.disconnect()
        }
    }

    /** Ask GitHub for the message. Runs network calls, so keep it off the main thread. */
    fun check(context: Context, force: Boolean = false): Outcome {
        val settings = Settings.get(context)
        val fallbackMs = settings.messageCheckMinutes * 60_000L
        if (settings.offlineOn) {
            val status = "Offline mode is on, so no message is checked."
            lastStatus = status
            return Outcome(false, status, fallbackMs, false)
        }
        val token = settings.githubToken.trim()
        val repository = Updater.repo(settings)
        val names = listOf("message.md", "message.txt")
        var chosenFile: String? = null
        var text: String? = null
        var lastError = ""
        for (name in names) {
            val url = "https://raw.githubusercontent.com/$repository/$BRANCH/$name"
            try {
                val got = rawGet(url, token)
                if (got.code == 200) {
                    if (got.body.toByteArray(Charsets.UTF_8).size > MAX_BYTES) {
                        val status = "$name is larger than 2 MB, so nothing shows."
                        lastStatus = status
                        return Outcome(false, status, fallbackMs, false)
                    }
                    chosenFile = name
                    text = got.body
                    break
                }
                if (got.code != 404) lastError = "GitHub answered HTTP ${got.code}."
            } catch (e: Exception) {
                lastError = "The phone could not reach GitHub."
            }
        }
        if (chosenFile == null || text == null) {
            val status = if (lastError.isNotBlank()) {
                "Message check failed: $lastError"
            } else {
                "No message.md or message.txt in the repository."
            }
            lastStatus = status
            return Outcome(false, status, fallbackMs, false)
        }
        val now = System.currentTimeMillis()
        val parsed = parse(text, now)
        if (parsed.invalid != null) {
            val status = "$chosenFile was not shown: ${parsed.invalid}"
            lastStatus = status
            DebugLog.log(context, "message: $status")
            return Outcome(false, status, fallbackMs, false)
        }
        val nextSeconds = parsed.recheckSeconds
        val nextMs = ((nextSeconds ?: settings.messageCheckMinutes * 60L) * 1000L)
            .coerceAtLeast(30_000L)
        val sha = sha256(text)
        val prefs = prefs(context)
        val shown = prefs.getString(KEY_SHOWN, "") ?: ""
        if (sha == shown) {
            val status = "$chosenFile was already shown. Next check in ${formatDuration(nextMs / 1000)}."
            lastStatus = status
            return Outcome(true, status, nextMs, false)
        }
        if (parsed.at != null && now < parsed.at) {
            val dueText = SimpleDateFormat("dd/MM/yy HH:mm", Locale.US).format(Date(parsed.at))
            val wait = (parsed.at - now).coerceAtLeast(1_000L)
            val status = "$chosenFile is scheduled for $dueText."
            lastStatus = status
            return Outcome(true, status, minOf(nextMs, wait), false)
        }
        if (parsed.at == null) {
            val delaySecs = parsed.recheckSeconds ?: 0L
            if (delaySecs <= 0L) {
                val status = "$chosenFile needs an at:, after: or recheck: line."
                lastStatus = status
                return Outcome(false, status, fallbackMs, false)
            }
            var waitUntil = prefs.getLong(KEY_WAIT_UNTIL, 0L)
            val waitSha = prefs.getString(KEY_WAIT_SHA, "") ?: ""
            if (waitSha != sha || waitUntil <= 0L) {
                waitUntil = now + delaySecs * 1000L
                prefs.edit()
                    .putString(KEY_WAIT_SHA, sha)
                    .putLong(KEY_WAIT_UNTIL, waitUntil)
                    .apply()
            }
            if (now < waitUntil) {
                val dueText = SimpleDateFormat("dd/MM/yy HH:mm", Locale.US).format(Date(waitUntil))
                val wait = (waitUntil - now).coerceAtLeast(1_000L)
                val status = "$chosenFile will be checked again at $dueText."
                lastStatus = status
                DebugLog.log(context, "message: $status")
                return Outcome(true, status, wait, false)
            }
        }
        if (parsed.body.isBlank()) {
            val status = "$chosenFile has no message text, so nothing shows."
            lastStatus = status
            return Outcome(false, status, nextMs, false)
        }
        prefs.edit()
            .putString(KEY_PENDING_TEXT, parsed.body)
            .putString(KEY_PENDING_SHA, sha)
            .putString(KEY_PENDING_FILE, chosenFile)
            .putLong(KEY_PENDING_AT, parsed.at ?: 0L)
            .apply()
        val status = "Showing $chosenFile."
        lastStatus = status
        DebugLog.log(context, "message: $status")
        return Outcome(true, status, nextMs, true)
    }

    private fun sha256(text: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }
}
