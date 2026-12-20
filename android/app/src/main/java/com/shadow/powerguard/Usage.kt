package com.shadow.powerguard

import android.app.AppOpsManager
import android.app.usage.UsageStats
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Process
import android.provider.Settings
import java.util.Calendar

/**
 * The apps in front, read from Android's own usage record. The system keeps
 * the record; this app only reads it, and only while the setting is on.
 */
object Usage {
    data class AppUse(val name: String, val seconds: Long)

    /** True when the user allowed PowerGuard to read the usage record. */
    @Suppress("DEPRECATION")
    fun canRead(context: Context): Boolean {
        val ops = context.getSystemService(Context.APP_OPS_SERVICE) as? AppOpsManager
            ?: return false
        val mode = try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                ops.unsafeCheckOpNoThrow(
                    AppOpsManager.OPSTR_GET_USAGE_STATS,
                    Process.myUid(),
                    context.packageName
                )
            } else {
                ops.checkOpNoThrow(
                    AppOpsManager.OPSTR_GET_USAGE_STATS,
                    Process.myUid(),
                    context.packageName
                )
            }
        } catch (e: Exception) {
            return false
        }
        return mode == AppOpsManager.MODE_ALLOWED
    }

    /** Open the Android page where the user grants usage access. */
    fun openSettings(context: Context) {
        try {
            context.startActivity(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
        } catch (e: Exception) {
            // Some phones hide the page. The settings note explains the way.
        }
    }

    /** The apps in front longest today. */
    fun today(context: Context, top: Int = 5): List<AppUse> {
        val start = Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
        }.timeInMillis
        return between(context, start, System.currentTimeMillis(), top)
    }

    /** The apps in front longest over the last seven days. */
    fun week(context: Context, top: Int = 5): List<AppUse> {
        val now = System.currentTimeMillis()
        return between(context, now - 7L * 24 * 60 * 60 * 1000, now, top)
    }

    @Suppress("DEPRECATION")
    private fun between(context: Context, from: Long, to: Long, top: Int): List<AppUse> {
        if (!canRead(context)) return emptyList()
        val manager = context.getSystemService(Context.USAGE_STATS_SERVICE) as? UsageStatsManager
            ?: return emptyList()
        val stats = try {
            manager.queryAndAggregateUsageStats(from, to)
        } catch (e: Exception) {
            return emptyList()
        }
        val pm = context.packageManager
        val home = try {
            pm.resolveActivity(
                Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME),
                0
            )?.activityInfo?.packageName
        } catch (e: Exception) {
            null
        }
        val rows = ArrayList<AppUse>()
        for (stat in stats.values) {
            if (stat.totalTimeInForeground <= 0) continue
            if (stat.packageName == context.packageName) continue
            if (stat.packageName == home) continue
            if (stat.packageName == "com.android.systemui") continue
            rows.add(AppUse(label(pm, stat), stat.totalTimeInForeground / 1000))
        }
        return rows.sortedByDescending { it.seconds }.take(top)
    }

    @Suppress("DEPRECATION")
    private fun label(pm: PackageManager, stat: UsageStats): String {
        return try {
            pm.getApplicationLabel(pm.getApplicationInfo(stat.packageName, 0)).toString()
        } catch (e: Exception) {
            stat.packageName
        }
    }

    /** "1 h 5 m", "12 m" or "30 s". */
    fun timeText(seconds: Long): String {
        val mins = seconds / 60
        return when {
            mins >= 60 -> "${mins / 60} h ${mins % 60} m"
            mins > 0 -> "$mins m"
            else -> "${seconds.coerceAtLeast(1)} s"
        }
    }
}
