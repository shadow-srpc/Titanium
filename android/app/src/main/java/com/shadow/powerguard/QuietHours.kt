package com.shadow.powerguard

import java.util.Calendar
import java.util.Locale

/**
 * The quiet and bedtime windows. They use the phone's local time zone, so a
 * change of zone moves the window with the phone. [blocksAll] is the absolute
 * mode: no alert of any kind may start, and an alert that is already up must
 * stop. Bedtime mode is always absolute.
 */
object QuietHours {
    /**
     * A window on selected days. A window that crosses midnight belongs to the
     * day it starts: Monday 23:00 to Tuesday 07:00 uses Monday's switch for the
     * early Tuesday hours.
     */
    fun inWindow(
        now: Long,
        startHour: Int,
        startMinute: Int,
        endHour: Int,
        endMinute: Int,
        days: List<Boolean> = List(7) { true }
    ): Boolean {
        val cal = Calendar.getInstance().apply { timeInMillis = now }
        val minute = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
        val start = startHour * 60 + startMinute
        val end = endHour * 60 + endMinute
        if (start == end) return false
        val today = (cal.get(Calendar.DAY_OF_WEEK) + 5) % 7
        val previous = (today + 6) % 7
        fun on(day: Int) = days.getOrElse(day) { true }
        return if (start < end) {
            minute in start until end && on(today)
        } else if (minute >= start) {
            on(today)
        } else if (minute < end) {
            on(previous)
        } else {
            false
        }
    }

    fun isActive(settings: Settings, now: Long = System.currentTimeMillis()): Boolean {
        if (!settings.quietOn) return false
        if (settings.quietAllDay) {
            return settings.quietDays.getOrElse(Days.today(now)) { true }
        }
        return inWindow(
            now,
            settings.quietStart,
            settings.quietStartMinute,
            settings.quietEnd,
            settings.quietEndMinute,
            settings.quietDays
        )
    }

    fun isBedtime(settings: Settings, now: Long = System.currentTimeMillis()): Boolean {
        if (!settings.bedtimeOn) return false
        return inWindow(
            now,
            settings.bedtimeStart,
            settings.bedtimeStartMinute,
            settings.bedtimeEnd,
            settings.bedtimeEndMinute,
            settings.bedtimeDays
        )
    }

    /** True when quiet hours are on and set to stop every alert. */
    fun quietIsAbsolute(settings: Settings, now: Long = System.currentTimeMillis()): Boolean =
        isActive(settings, now) && settings.quietNoAlerts

    /** True when no alert may start: absolute quiet or bedtime. */
    fun blocksAll(settings: Settings, now: Long = System.currentTimeMillis()): Boolean =
        quietIsAbsolute(settings, now) || isBedtime(settings, now)

    /** The end of the bedtime window, for the start notice. */
    fun bedtimeEndText(settings: Settings): String =
        String.format(Locale.US, "%02d:%02d", settings.bedtimeEnd, settings.bedtimeEndMinute)
}
