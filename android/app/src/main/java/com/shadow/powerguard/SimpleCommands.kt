package com.shadow.powerguard

import android.content.Context
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * Safe internal commands from execute_simple_command.txt in the repository.
 * It never runs a shell command. Supported lines:
 *
 *   check-update
 *   check-update: 6h
 *   recheck-update: 30m
 *   show-message
 *   recheck-message: 24h
 *   speak: Battery check complete
 *
 * Unknown lines are ignored. The file runs once for each text.
 */
object SimpleCommands {
    private const val BRANCH = "HEAD"
    private const val FILE = "execute_simple_command.txt"
    private const val PREF = "powerguard"
    private const val KEY_SHA = "meta_simple_command_sha"

    data class Command(val name: String, val arg: String)

    data class Fetch(val commands: List<Command>, val sha: String, val status: String, val ok: Boolean)

    @Volatile
    var lastStatus: String = "Not checked yet."

    fun lastSha(context: Context): String =
        context.applicationContext.getSharedPreferences(PREF, Context.MODE_PRIVATE)
            .getString(KEY_SHA, "") ?: ""

    fun markRun(context: Context, sha: String) {
        context.applicationContext.getSharedPreferences(PREF, Context.MODE_PRIVATE)
            .edit().putString(KEY_SHA, sha).apply()
    }

    fun parseDuration(raw: String): Long? = MessageSystem.parseDuration(raw)

    fun parse(text: String): List<Command> {
        val out = mutableListOf<Command>()
        for (raw in text.replace("\r\n", "\n").replace('\r', '\n').split('\n')) {
            val line = raw.trim()
            if (line.isEmpty() || line.startsWith("#")) continue
            val head = line.substringBefore(':').trim().lowercase()
            val arg = if (line.contains(':')) line.substringAfter(':').trim() else ""
            when (head) {
                "check-update", "recheck-update", "show-message", "check-message",
                "recheck-message", "speak" -> out.add(Command(head, arg))
                else -> DebugLogIgnored.add(head)
            }
        }
        return out
    }

    /** Fetch and parse the file. Runs network calls, so keep it off the main thread. */
    fun fetch(context: Context, token: String): Fetch {
        val repository = Updater.repo(Settings.get(context))
        val url = "https://raw.githubusercontent.com/$repository/$BRANCH/$FILE"
        var connection: HttpURLConnection? = null
        return try {
            connection = (URL(url).openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 8000
                readTimeout = 8000
                instanceFollowRedirects = false
                setRequestProperty("User-Agent", "PowerGuard-Android")
                if (token.isNotBlank()) setRequestProperty("Authorization", "Bearer $token")
            }
            when (val code = connection.responseCode) {
                200 -> {
                    val text = connection.inputStream.bufferedReader().use { it.readText() }
                    val sha = sha256(text)
                    Fetch(parse(text), sha, "Read $FILE.", true)
                }
                404 -> Fetch(emptyList(), "", "No $FILE in the repository.", true)
                else -> {
                    val msg = "Command check failed: GitHub answered HTTP $code."
                    lastStatus = msg
                    Fetch(emptyList(), "", msg, false)
                }
            }
        } catch (e: Exception) {
            val msg = "The phone could not reach GitHub for the command file."
            lastStatus = msg
            Fetch(emptyList(), "", msg, false)
        } finally {
            connection?.disconnect()
        }
    }

    private fun sha256(text: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }
}

/** Collects counts of ignored lines without keeping any user text. */
private object DebugLogIgnored {
    fun add(name: String) {
        // Unknown command names are only ignored; no side effects.
    }
}
