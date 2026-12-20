package com.shadow.powerguard

import java.util.Calendar

/**
 * A week of on/off days. The list is Monday first, because the settings show
 * Monday first. Quiet and bedtime store seven "0" or "1" values in one string.
 */
object Days {
    val labels = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")

    /** Missing or malformed values mean every day, which keeps old installs working. */
    fun parse(raw: String?): List<Boolean> {
        val parts = raw?.split(',')?.map { it.trim() } ?: return List(7) { true }
        if (parts.size != 7) return List(7) { true }
        return parts.map { it == "1" || it.equals("true", ignoreCase = true) }
    }

    fun text(days: List<Boolean>): String =
        (0 until 7).joinToString(",") { if (days.getOrElse(it) { true }) "1" else "0" }

    /** Monday is 0 and Sunday is 6, in the phone's local time zone. */
    fun today(now: Long = System.currentTimeMillis()): Int {
        val cal = Calendar.getInstance().apply { timeInMillis = now }
        return (cal.get(Calendar.DAY_OF_WEEK) + 5) % 7
    }

    /** A short name for the selected days, used on the settings row. */
    fun label(days: List<Boolean>): String {
        val picked = (0 until 7).map { days.getOrElse(it) { true } }
        if (picked.all { it }) return "Every day"
        if (picked.take(5).all { it } && picked.drop(5).none { it }) return "Monday to Friday"
        if (picked.take(5).none { it } && picked.drop(5).all { it }) return "Saturday and Sunday"
        val names = picked.mapIndexedNotNull { i, on -> if (on) labels[i] else null }
        return if (names.isEmpty()) "No days" else names.joinToString(", ")
    }
}
