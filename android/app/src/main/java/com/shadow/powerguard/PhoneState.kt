package com.shadow.powerguard

import android.app.NotificationManager
import android.content.Context
import android.media.AudioManager

/**
 * The phone's own silence state. Do Not Disturb needs policy access for the app
 * to read it; the settings page offers that Android access page. The silent
 * check is only the Silent ringer mode, not Vibrate.
 */
object PhoneState {
    fun canReadDnd(context: Context): Boolean {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return false
        return try {
            nm.isNotificationPolicyAccessGranted
        } catch (e: Exception) {
            false
        }
    }

    /** True for Priority, Alarms-only or Total silence. False for All and Unknown. */
    fun dndOn(context: Context): Boolean {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return false
        if (!canReadDnd(context)) return false
        return try {
            when (nm.currentInterruptionFilter) {
                NotificationManager.INTERRUPTION_FILTER_PRIORITY,
                NotificationManager.INTERRUPTION_FILTER_ALARMS,
                NotificationManager.INTERRUPTION_FILTER_NONE -> true
                else -> false
            }
        } catch (e: Exception) {
            false
        }
    }

    fun silent(context: Context): Boolean {
        val am = context.getSystemService(AudioManager::class.java) ?: return false
        return am.ringerMode == AudioManager.RINGER_MODE_SILENT
    }

    /** True when the user asked the app to stand down for the phone's state. */
    fun blocksAlerts(context: Context, settings: Settings): Boolean =
        (settings.skipDnd && dndOn(context)) || (settings.skipSilent && silent(context))
}
