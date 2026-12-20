package com.shadow.powerguard

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** A line in the activity list. */
data class Event(val ts: Long, val label: String, val pct: Int?)

/**
 * The last 24 hours of battery readings, one a minute, and the last 400 events.
 * Both are small JSON files in the app's own folder, so nothing leaves the
 * phone unless a webhook asks for it.
 */
object History {
    private const val SAMPLES = "history.json"
    private const val EVENTS = "events.json"
    private const val DAY = 24L * 60L * 60L * 1000L
    private const val KEEP_SAMPLES = 2000
    private const val KEEP_EVENTS = 400

    fun samples(context: Context): List<Sample> {
        val file = File(context.filesDir, SAMPLES)
        // Vault returns null while the app lock is on and the app is locked, so
        // an encrypted file is never read as plain text.
        val text = Vault.read(context, file) ?: return emptyList()
        val cutoff = System.currentTimeMillis() - DAY
        return try {
            val arr = JSONArray(text)
            (0 until arr.length()).mapNotNull { i ->
                val o = arr.getJSONObject(i)
                val sample = Sample(o.getLong("ts"), o.getInt("pct"), o.getBoolean("plugged"))
                if (sample.ts >= cutoff) sample else null
            }
        } catch (e: Exception) {
            emptyList()
        }
    }

    @Synchronized
    fun addSample(context: Context, sample: Sample) {
        val list = (samples(context) + sample).takeLast(KEEP_SAMPLES)
        save(context, SAMPLES, list.map {
            JSONObject()
                .put("ts", it.ts)
                .put("pct", it.pct)
                .put("plugged", it.plugged)
        })
    }

    fun events(context: Context): List<Event> {
        val file = File(context.filesDir, EVENTS)
        val text = Vault.read(context, file) ?: return emptyList()
        return try {
            val arr = JSONArray(text)
            (0 until arr.length()).mapNotNull { i ->
                val o = arr.getJSONObject(i)
                Event(o.getLong("ts"), o.getString("label"), o.optInt("pct", -1).takeIf { it >= 0 })
            }
        } catch (e: Exception) {
            emptyList()
        }
    }

    @Synchronized
    fun addEvent(context: Context, label: String, pct: Int?) {
        val list = (events(context) + Event(System.currentTimeMillis(), label, pct))
            .takeLast(KEEP_EVENTS)
        save(context, EVENTS, list.map {
            JSONObject()
                .put("ts", it.ts)
                .put("label", it.label)
                .apply { if (it.pct != null) put("pct", it.pct) }
        })
    }

    private fun save(context: Context, name: String, list: List<JSONObject>) {
        val arr = JSONArray()
        list.forEach { arr.put(it) }
        // Vault encrypts the file when the app lock is on, and writes nothing
        // while the app is locked, so a full disk or a lock cannot stop an alarm.
        Vault.write(context, File(context.filesDir, name), arr.toString())
    }
}
