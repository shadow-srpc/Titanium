package com.shadow.powerguard

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

/**
 * One calendar event. It keeps the same shape as the PC app: a name, a clock
 * time, and a repeat, so the two apps read alike. [days] is Sunday first, and
 * it is used only by "Custom".
 */
data class Reminder(
    val id: Long,
    var name: String,
    var enabled: Boolean,
    var hour: Int,
    var minute: Int,
    var repeat: String,
    var days: List<Boolean>
) {
    fun repeatText(): String = when (repeat) {
        "Daily" -> "Every day"
        "Custom" -> {
            val names = listOf("Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat")
            val picked = names.filterIndexed { i, _ -> days.getOrElse(i) { false } }
            if (picked.isEmpty()) "No day picked" else picked.joinToString(" ")
        }
        else -> "Once"
    }

    fun timeText(): String = String.format(Locale.US, "%02d:%02d", hour, minute)
}

/**
 * The reminders, kept in `reminders.json`. With the app lock on, the file is
 * encrypted by [Vault]. The list of events already announced is kept too, so a
 * notification cannot repeat after the phone restarts.
 */
object Reminders {
    private const val FILE = "reminders.json"

    fun all(context: Context): MutableList<Reminder> {
        val text = Vault.read(context, File(context.filesDir, FILE)) ?: return mutableListOf()
        return try {
            val array = JSONArray(text)
            (0 until array.length()).mapNotNull { i ->
                val o = array.optJSONObject(i) ?: return@mapNotNull null
                val days = o.optJSONArray("days")
                Reminder(
                    id = o.optLong("id"),
                    name = o.optString("name", "Event"),
                    enabled = o.optBoolean("enabled", true),
                    hour = o.optInt("hour", 9).coerceIn(0, 23),
                    minute = o.optInt("minute", 0).coerceIn(0, 59),
                    repeat = o.optString("repeat", "Once"),
                    days = (0 until 7).map { d -> days?.optBoolean(d, false) ?: false }
                )
            }.toMutableList()
        } catch (e: Exception) {
            mutableListOf()
        }
    }

    fun save(context: Context, list: List<Reminder>) {
        val array = JSONArray()
        list.forEach { r ->
            array.put(
                JSONObject()
                    .put("id", r.id)
                    .put("name", r.name)
                    .put("enabled", r.enabled)
                    .put("hour", r.hour)
                    .put("minute", r.minute)
                    .put("repeat", r.repeat)
                    .put("days", JSONArray(r.days))
            )
        }
        Vault.write(context, File(context.filesDir, FILE), array.toString())
    }

    fun newId(list: List<Reminder>): Long =
        (list.maxOfOrNull { it.id } ?: 0L) + 1L

    /** The next time this event rings, in milliseconds, or null. */
    fun nextAt(r: Reminder, nowMs: Long): Long? {
        val cal = Calendar.getInstance().apply { timeInMillis = nowMs }
        val nowMinute = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
        val at = r.hour * 60 + r.minute
        for (offset in 0..400) {
            val day = Calendar.getInstance().apply {
                timeInMillis = nowMs
                add(Calendar.DAY_OF_YEAR, offset)
            }
            if (!occursOn(r, day)) continue
            if (offset == 0 && at < nowMinute) continue
            val when0 = Calendar.getInstance().apply {
                timeInMillis = nowMs
                add(Calendar.DAY_OF_YEAR, offset)
                set(Calendar.HOUR_OF_DAY, r.hour)
                set(Calendar.MINUTE, r.minute)
                set(Calendar.SECOND, 0)
                set(Calendar.MILLISECOND, 0)
            }
            return when0.timeInMillis
        }
        return null
    }

    private fun occursOn(r: Reminder, day: Calendar): Boolean = when (r.repeat) {
        "Daily" -> true
        "Custom" -> r.days.getOrElse(day.get(Calendar.DAY_OF_WEEK) - 1) { false }
        else -> {
            // "Once" rings on the day it was made, which is today.
            day.get(Calendar.DAY_OF_YEAR) == Calendar.getInstance().get(Calendar.DAY_OF_YEAR) &&
                day.get(Calendar.YEAR) == Calendar.getInstance().get(Calendar.YEAR)
        }
    }

    /** The soonest enabled events: (event, time in ms), soonest first. */
    fun next(context: Context, count: Int): List<Pair<Reminder, Long>> {
        val now = System.currentTimeMillis()
        return all(context)
            .filter { it.enabled }
            .mapNotNull { r -> nextAt(r, now)?.let { r to it } }
            .sortedBy { it.second }
            .take(count)
    }

    /** "22:30" for a time today, "Fri 22:30" for another day. */
    fun whenText(at: Long): String {
        val time = SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(at))
        val day = Calendar.getInstance().apply { timeInMillis = at }
        val today = Calendar.getInstance()
        val same = day.get(Calendar.DAY_OF_YEAR) == today.get(Calendar.DAY_OF_YEAR) &&
            day.get(Calendar.YEAR) == today.get(Calendar.YEAR)
        if (same) return time
        val name = SimpleDateFormat("EEE", Locale.getDefault()).format(Date(at))
        return "$name $time"
    }

    /** The event that is due now, or within its lead time, and has not fired. */
    fun dueNow(context: Context, leadMinutes: Int = 0): Reminder? {
        val now = System.currentTimeMillis()
        val lead = leadMinutes.coerceIn(0, 240) * 60_000L
        val stored = fired(context)
        for (r in all(context)) {
            if (!r.enabled) continue
            val at = nextAt(r, now) ?: continue
            if (now < at - lead || now - at >= 60_000L) continue
            val key = "${r.id}@$at"
            if (stored.contains(key)) continue
            markFired(context, key)
            return r
        }
        return null
    }

    private fun fired(context: Context): Set<String> {
        val text = context.getSharedPreferences("powerguard", Context.MODE_PRIVATE)
            .getString("reminder_fired", "") ?: ""
        if (text.isBlank()) return emptySet()
        return try {
            val array = JSONArray(text)
            (0 until array.length()).map { array.getString(it) }.toSet()
        } catch (e: Exception) {
            emptySet()
        }
    }

    private fun markFired(context: Context, key: String) {
        val kept = (fired(context) + key).toList().takeLast(200)
        context.getSharedPreferences("powerguard", Context.MODE_PRIVATE)
            .edit()
            .putString("reminder_fired", JSONArray(kept).toString())
            .apply()
    }
}
