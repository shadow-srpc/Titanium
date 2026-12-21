package com.shadow.powerguard

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * Starts the battery watch after a restart or an app update, when the user
 * asked for that. Android 12 and later can refuse a foreground service from
 * the background, so a refusal is logged and the watch starts when the app is
 * next opened.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (action != Intent.ACTION_BOOT_COMPLETED && action != Intent.ACTION_MY_PACKAGE_REPLACED) {
            return
        }
        if (Integrity.blocked(context)) {
            Integrity.halt(context)
            return
        }
        if (!Settings.get(context).startOnBoot) return
        try {
            MonitorService.start(context)
        } catch (e: Exception) {
            // Android said no. Nothing else to do here.
        }
    }
}
