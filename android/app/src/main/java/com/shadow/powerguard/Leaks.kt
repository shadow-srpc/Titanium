package com.shadow.powerguard

import android.content.Context
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * A private check of one password against the Pwned Passwords list.
 *
 * Only the first five characters of the SHA-1 hash leave the phone. The list
 * answers with every hash that starts with those characters and the number of
 * times each one appeared in a leak; the rest of the match happens here. The
 * password itself is never sent, and no account or key is needed.
 */
object Leaks {
    private const val RANGE = "https://api.pwnedpasswords.com/range/"

    data class Result(
        /** True when the password appears in a known leak. */
        val found: Boolean,
        /** How many times it appears. 0 means it was not found. */
        val count: Int,
        /** A sentence for the screen, or null when the check worked. */
        val error: String? = null
    )

    fun check(context: Context, password: String): Result {
        if (password.isEmpty()) {
            return Result(false, 0, "This entry has no password to check.")
        }
        if (Settings.get(context).offlineOn) {
            return Result(false, 0, "Offline mode is on, so the leak check is paused.")
        }
        val hex = sha1Hex(password).uppercase()
        val prefix = hex.take(5)
        val suffix = hex.drop(5)
        var connection: HttpURLConnection? = null
        return try {
            connection = (URL(RANGE + prefix).openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 10_000
                readTimeout = 10_000
                setRequestProperty("Add-Padding", "true")
                setRequestProperty("User-Agent", "PowerGuard-Android")
            }
            when (val code = connection.responseCode) {
                200 -> {
                    var count = 0
                    connection.inputStream.bufferedReader().useLines { lines ->
                        lines.forEach { line ->
                            val at = line.indexOf(':')
                            if (at <= 0) return@forEach
                            if (line.substring(0, at).equals(suffix, ignoreCase = true)) {
                                count = line.substring(at + 1).trim().toIntOrNull() ?: 0
                            }
                        }
                    }
                    Result(found = count > 0, count = count)
                }
                429 -> Result(false, 0, "The leak list asked for a pause. Try again in a minute.")
                else -> Result(false, 0, "The leak list answered with HTTP $code.")
            }
        } catch (e: Exception) {
            Result(false, 0, "The phone could not reach the leak list. Check the connection.")
        } finally {
            connection?.disconnect()
        }
    }

    private fun sha1Hex(text: String): String {
        val digest = MessageDigest.getInstance("SHA-1").digest(text.toByteArray(Charsets.UTF_8))
        val out = StringBuilder(digest.size * 2)
        for (b in digest) out.append(String.format("%02X", b.toInt() and 0xFF))
        return out.toString()
    }
}
