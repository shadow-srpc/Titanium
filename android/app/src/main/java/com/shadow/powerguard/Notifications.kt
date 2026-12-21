package com.shadow.powerguard

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.app.NotificationCompat

/** The channels and the notifications they carry. */
object Notifications {
    const val MONITOR_CHANNEL = "monitor"
    const val ALARM_CHANNEL = "alarm"
    const val EVENT_CHANNEL = "events"
    const val EVENT_QUIET_CHANNEL = "events-quiet"
    const val UPDATE_CHANNEL = "updates"
    const val BEDTIME_CHANNEL = "bedtime"
    const val MESSAGE_CHANNEL = "messages"
    const val INTEGRITY_CHANNEL = "integrity"
    const val MONITOR_ID = 1
    const val ALARM_ID = 2
    const val UPDATE_ID = 3
    const val BEDTIME_ID = 4
    const val MESSAGE_ID = 5
    const val UPDATE_DOWNLOAD_ID = 6
    const val INTEGRITY_ID = 10

    fun ensure(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        nm.createNotificationChannel(
            NotificationChannel(
                MONITOR_CHANNEL,
                context.getString(R.string.monitor_channel),
                NotificationManager.IMPORTANCE_LOW
            ).apply { setShowBadge(false) }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                ALARM_CHANNEL,
                context.getString(R.string.alarm_channel),
                NotificationManager.IMPORTANCE_HIGH
            ).apply {
                setSound(null, null)
                enableVibration(false)
                try {
                    if (PhoneState.canReadDnd(context)) setBypassDnd(true)
                } catch (e: Exception) {
                    // The alarm still plays through the alarm stream.
                }
                lockscreenVisibility = Notification.VISIBILITY_PUBLIC
            }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                EVENT_CHANNEL,
                "Events",
                NotificationManager.IMPORTANCE_HIGH
            ).apply { lockscreenVisibility = Notification.VISIBILITY_PUBLIC }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                EVENT_QUIET_CHANNEL,
                "Events (quiet hours)",
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                setSound(null, null)
                enableVibration(false)
                setShowBadge(false)
                lockscreenVisibility = Notification.VISIBILITY_PUBLIC
            }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                UPDATE_CHANNEL,
                "Updates",
                NotificationManager.IMPORTANCE_LOW
            ).apply { setShowBadge(false) }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                BEDTIME_CHANNEL,
                "Bedtime",
                NotificationManager.IMPORTANCE_DEFAULT
            ).apply { lockscreenVisibility = Notification.VISIBILITY_PUBLIC }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                MESSAGE_CHANNEL,
                "Messages",
                NotificationManager.IMPORTANCE_HIGH
            ).apply {
                setSound(null, null)
                enableVibration(false)
                lockscreenVisibility = Notification.VISIBILITY_PUBLIC
            }
        )
        nm.createNotificationChannel(
            NotificationChannel(
                INTEGRITY_CHANNEL,
                "Security warnings",
                NotificationManager.IMPORTANCE_HIGH
            ).apply { lockscreenVisibility = Notification.VISIBILITY_PUBLIC }
        )
    }

    /** Warning shown when the startup integrity check halts the app. */
    fun integrityWarning(context: Context, detail: String): Notification {
        val open = PendingIntent.getActivity(
            context, 10,
            Intent(context, IntegrityActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        return NotificationCompat.Builder(context, INTEGRITY_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle("Titanium Guard stopped for your safety")
            .setContentText(detail)
            .setStyle(NotificationCompat.BigTextStyle().bigText(detail))
            .setContentIntent(open)
            .setOngoing(true)
            .setAutoCancel(false)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .build()
    }

    fun monitor(context: Context, text: String): Notification {
        val open = PendingIntent.getActivity(
            context, 0,
            Intent(context, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        return NotificationCompat.Builder(context, MONITOR_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle(context.getString(R.string.app_name))
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(open)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .build()
    }

    fun alarm(context: Context, kind: AlertKind, sound: Boolean): Notification {
        val open = PendingIntent.getActivity(
            context, 1,
            Intent(context, AlarmActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val say = if (sound) "Press to open the alarm." else "Quiet alarm, no sound."
        return NotificationCompat.Builder(context, ALARM_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle(kind.headline)
            .setContentText(say)
            .setDefaults(0)
            .setOngoing(true)
            .setContentIntent(open)
            .setCategory(NotificationCompat.CATEGORY_ALARM)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setFullScreenIntent(open, true)
            .build()
    }

    fun reminder(
        context: Context,
        reminder: Reminder,
        whenText: String,
        silent: Boolean = false
    ): Notification {
        val open = PendingIntent.getActivity(
            context, 12,
            Intent(context, RemindersActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        return NotificationCompat.Builder(
            context,
            if (silent) EVENT_QUIET_CHANNEL else EVENT_CHANNEL
        )
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle(reminder.name)
            .setContentText("Starts at $whenText")
            .setContentIntent(open)
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_EVENT)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setSilent(silent)
            .setPriority(
                if (silent) NotificationCompat.PRIORITY_LOW else NotificationCompat.PRIORITY_HIGH
            )
            .build()
    }

    fun bedtime(context: Context, until: String, leadMinutes: Int = 0): Notification {
        val open = PendingIntent.getActivity(
            context, 7,
            Intent(context, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val text = if (leadMinutes > 0) {
            "Bedtime starts in $leadMinutes min. Alerts stop until $until."
        } else {
            "Alerts are off until $until."
        }
        return NotificationCompat.Builder(context, BEDTIME_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle(if (leadMinutes > 0) "Bedtime soon" else "Bedtime mode")
            .setContentText(text)
            .setContentIntent(open)
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .build()
    }

    fun updateReady(context: Context, release: Updater.Release, version: String): Notification {
        val url = release.apk.ifBlank { release.page }
        val page = if (url.isBlank()) {
            PendingIntent.getActivity(
                context, 6,
                Intent(context, MainActivity::class.java),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
        } else {
            PendingIntent.getActivity(
                context, 6,
                Intent(Intent.ACTION_VIEW, Uri.parse(url)),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
        }
        val builder = NotificationCompat.Builder(context, UPDATE_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle(Updater.title(release))
            .setContentText("You have $version. Tap to download the new APK.")
            .setContentIntent(page)
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
        if (url.isNotBlank()) builder.addAction(0, "Download", page)
        return builder.build()
    }

    /** An update APK is downloaded. Tapping it opens Android's installer. */
    fun updateDownloaded(context: Context, release: Updater.Release, file: java.io.File): Notification {
        val install = PendingIntent.getActivity(
            context, 8,
            Intent(context, MainActivity::class.java)
                .putExtra("install_update", file.absolutePath),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        return NotificationCompat.Builder(context, UPDATE_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle("Update downloaded: ${Updater.title(release)}")
            .setContentText("Tap to install the downloaded APK.")
            .setContentIntent(install)
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .build()
    }

    /** Full-screen repository message with an OK action. */
    fun messageReady(context: Context, file: String, text: String): Notification {
        val open = PendingIntent.getActivity(
            context, 9,
            Intent(context, MessageActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        return NotificationCompat.Builder(context, MESSAGE_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_battery)
            .setContentTitle("Titanium Guard message")
            .setContentText(text.lineSequence().firstOrNull()?.take(120) ?: file)
            .setStyle(NotificationCompat.BigTextStyle().bigText(text.take(800)))
            .setDefaults(0)
            .setOngoing(true)
            .setContentIntent(open)
            .setFullScreenIntent(open, true)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .build()
    }
}
