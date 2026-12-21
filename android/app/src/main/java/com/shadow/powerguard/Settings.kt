package com.shadow.powerguard

import android.content.Context
import android.content.SharedPreferences
import org.json.JSONArray

/**
 * Every user choice, kept in one place. The service and the windows share this
 * process, so one instance is enough. Each setter writes straight to disk, so a
 * change applies on the next tick of the battery watch.
 *
 * With "Different settings for each profile" on, regular keys live under the
 * active profile's prefix. Profile names and a few app-wide flags stay shared.
 */
class Settings private constructor(context: Context) {
    private val appContext: Context = context.applicationContext
    private val sp: SharedPreferences =
        appContext.getSharedPreferences("powerguard", Context.MODE_PRIVATE)

    private val metaKeys = setOf(
        "profiles_json", "active_profile", "per_profile", "lock_all_profiles",
        "simple_mode", "debug_mode", "update_last_check", "messages_last_check",
        "tamper_protection"
    )

    private fun key(name: String): String =
        if (sp.getBoolean("per_profile", false) && name !in metaKeys) {
            "p${activeProfile}_$name"
        } else {
            name
        }

    private fun putString(name: String, value: String?) =
        sp.edit().putString(key(name), value).apply()

    private fun putBool(name: String, value: Boolean) =
        sp.edit().putBoolean(key(name), value).apply()

    private fun putInt(name: String, value: Int) =
        sp.edit().putInt(key(name), value).apply()

    private fun putFloat(name: String, value: Float) =
        sp.edit().putFloat(key(name), value).apply()

    /** Read a credential, decrypting Keystore-wrapped values and upgrading old plain text. */
    private fun readSecret(name: String): String {
        val stored = sp.getString(key(name), "") ?: ""
        if (stored.startsWith(DeviceKeystore.SECRET_PREFIX)) {
            return DeviceKeystore.openSecret(stored) ?: ""
        }
        if (stored.isNotBlank()) {
            val sealed = DeviceKeystore.sealSecret(stored)
            if (sealed != null) sp.edit().putString(key(name), sealed).apply()
        }
        return stored.trim()
    }

    /** Write a credential through Android Keystore when it is available. */
    private fun writeSecret(name: String, value: String) {
        val clean = value.trim()
        val stored = if (clean.isEmpty()) "" else DeviceKeystore.sealSecret(clean) ?: clean
        sp.edit().putString(key(name), stored).apply()
    }

    // ---- profiles and app-wide flags

    val profiles: List<String>
        get() {
            val raw = sp.getString("profiles_json", null)
            if (!raw.isNullOrBlank()) {
                try {
                    val array = JSONArray(raw)
                    val names = (0 until array.length()).mapNotNull { i ->
                        array.optString(i).takeIf { it.isNotBlank() }
                    }
                    if (names.isNotEmpty()) return names.take(MAX_PROFILES)
                } catch (e: Exception) {
                    // Fall back to one profile.
                }
            }
            return listOf("Default")
        }

    var activeProfile: Int
        get() = sp.getInt("active_profile", 0).coerceIn(0, profiles.size - 1)
        set(value) = sp.edit()
            .putInt("active_profile", value.coerceIn(0, profiles.size - 1))
            .apply()

    var perProfile: Boolean
        get() = sp.getBoolean("per_profile", false)
        set(value) {
            val was = sp.getBoolean("per_profile", false)
            if (value && !was) copyBaseToProfile(activeProfile)
            sp.edit().putBoolean("per_profile", value).apply()
        }

    var lockAllProfiles: Boolean
        get() = sp.getBoolean("lock_all_profiles", false)
        set(value) = sp.edit().putBoolean("lock_all_profiles", value).apply()

    var simpleMode: Boolean
        get() = sp.getBoolean("simple_mode", false)
        set(value) = sp.edit().putBoolean("simple_mode", value).apply()

    /** Show the red DEBUG MODE banner and allow the raw data viewer. */
    var debugMode: Boolean
        get() = sp.getBoolean("debug_mode", false)
        set(value) = sp.edit().putBoolean("debug_mode", value).apply()

    fun addProfile(name: String): Int {
        val clean = name.trim().ifBlank { "Profile" }
        val list = profiles.toMutableList()
        if (list.size >= MAX_PROFILES) return list.size
        var unique = clean
        var n = 2
        while (list.any { it.equals(unique, ignoreCase = true) }) {
            unique = "$clean $n"
            n += 1
        }
        val from = activeProfile
        list.add(unique)
        sp.edit().putString("profiles_json", JSONArray(list).toString()).apply()
        val index = list.lastIndex
        if (perProfile) copyProfile(from, index)
        sp.edit().putInt("active_profile", index).apply()
        return index
    }

    fun removeActiveProfile() {
        val list = profiles.toMutableList()
        if (list.size <= 1) return
        val old = activeProfile
        list.removeAt(old)
        if (perProfile) removeProfileKeys(old)
        val next = old.coerceAtMost(list.lastIndex)
        sp.edit()
            .putString("profiles_json", JSONArray(list).toString())
            .putInt("active_profile", next)
            .apply()
        if (perProfile) renumberProfiles(old)
    }

    private fun removeProfileKeys(index: Int) {
        val prefix = "p${index}_"
        val edit = sp.edit()
        sp.all.keys.filter { it.startsWith(prefix) }.forEach { edit.remove(it) }
        edit.apply()
    }

    /** Keep prefixes dense after a profile is removed. */
    private fun renumberProfiles(removed: Int) {
        val entries = sp.all.keys.filter { key ->
            val rest = key.removePrefix("p")
            val digits = rest.substringBefore('_', "")
            rest != key && digits.toIntOrNull() != null && digits.toInt() > removed
        }
        val edit = sp.edit()
        for (oldKey in entries) {
            val value = sp.all[oldKey]
            val rest = oldKey.removePrefix("p")
            val digits = rest.substringBefore('_')
            val suffix = rest.substringAfter('_', "")
            val newKey = "p${digits.toInt() - 1}_$suffix"
            edit.remove(oldKey)
            when (value) {
                is Boolean -> edit.putBoolean(newKey, value)
                is Int -> edit.putInt(newKey, value)
                is Long -> edit.putLong(newKey, value)
                is String -> edit.putString(newKey, value)
                is Float -> edit.putFloat(newKey, value)
            }
        }
        edit.apply()
    }

    /** First time per-profile is switched on: keep the current values as profile 0. */
    private fun copyBaseToProfile(index: Int) {
        val prefix = "p${index}_"
        if (sp.contains(prefix + "warn_on")) return
        val edit = sp.edit()
        for ((entryKey, value) in sp.all) {
            if (entryKey in metaKeys || entryKey.startsWith("meta_")) continue
            if (entryKey.startsWith("p") && entryKey.substringAfter("p").substringBefore("_").toIntOrNull() != null) continue
            val newKey = prefix + entryKey
            when (value) {
                is Boolean -> edit.putBoolean(newKey, value)
                is Int -> edit.putInt(newKey, value)
                is Long -> edit.putLong(newKey, value)
                is String -> edit.putString(newKey, value)
                is Float -> edit.putFloat(newKey, value)
            }
        }
        edit.apply()
    }

    private fun copyProfile(from: Int, to: Int) {
        val edit = sp.edit()
        val sourcePrefix = "p${from}_"
        for ((entryKey, value) in sp.all) {
            if (!entryKey.startsWith(sourcePrefix)) continue
            val newKey = "p${to}_" + entryKey.removePrefix(sourcePrefix)
            when (value) {
                is Boolean -> edit.putBoolean(newKey, value)
                is Int -> edit.putInt(newKey, value)
                is Long -> edit.putLong(newKey, value)
                is String -> edit.putString(newKey, value)
                is Float -> edit.putFloat(newKey, value)
            }
        }
        edit.apply()
    }

    // ---- levels
    var warnOn: Boolean
        get() = sp.getBoolean(key("warn_on"), true)
        set(v) = putBool("warn_on", v)

    var warnLevel: Int
        get() = sp.getInt(key("warn_level"), 20)
        set(v) = putInt("warn_level", v.coerceIn(0, 100))

    var critOn: Boolean
        get() = sp.getBoolean(key("crit_on"), true)
        set(v) = putBool("crit_on", v)

    var critLevel: Int
        get() = sp.getInt(key("crit_level"), 10)
        set(v) = putInt("crit_level", v.coerceIn(0, 100))

    var fullOn: Boolean
        get() = sp.getBoolean(key("full_on"), false)
        set(v) = putBool("full_on", v)

    var fullLevel: Int
        get() = sp.getInt(key("full_level"), 100)
        set(v) = putInt("full_level", v.coerceIn(50, 100))

    // ---- buttons on the alarm
    /** "5,10,20": up to three snooze buttons, in minutes. */
    var snoozeText: String
        get() = sp.getString(key("snooze_text"), "5") ?: "5"
        set(v) = putString("snooze_text", v)

    var maxSnoozes: Int
        get() = sp.getInt(key("max_snoozes"), 0)
        set(v) = putInt("max_snoozes", v.coerceIn(0, 20))

    var shrinkSnooze: Boolean
        get() = sp.getBoolean(key("shrink_snooze"), false)
        set(v) = putBool("shrink_snooze", v)

    var dismissOnly: Boolean
        get() = sp.getBoolean(key("dismiss_only"), false)
        set(v) = putBool("dismiss_only", v)

    /** No button at all on the critical alarm. */
    var noButtonCritical: Boolean
        get() = sp.getBoolean(key("no_button_critical"), false)
        set(v) = putBool("no_button_critical", v)

    /** "fullscreen", "window", "corner" or "notification". */
    var alertMode: String
        get() = sp.getString(key("alert_mode"), "fullscreen") ?: "fullscreen"
        set(v) = putString(
            "alert_mode",
            if (v in listOf("fullscreen", "window", "corner", "notification")) v else "fullscreen"
        )

    /** "top_left", "top_right", "bottom_left" or "bottom_right". */
    var alertCorner: String
        get() = sp.getString(key("alert_corner"), "bottom_right") ?: "bottom_right"
        set(v) = putString(
            "alert_corner",
            if (v in listOf("top_left", "top_right", "bottom_left", "bottom_right")) v else "bottom_right"
        )

    /** Where the big alert window sits on the screen. */
    var alertPosition: String
        get() = sp.getString(key("alert_position"), "center") ?: "center"
        set(v) = putString(
            "alert_position",
            if (v in listOf("center", "top", "bottom", "top_left", "top_right", "middle_left", "middle_right", "bottom_left", "bottom_right")) v else "center"
        )

    /** Width of the corner or big alert window, as a percentage of the screen. */
    var alertWidthPct: Int
        get() = sp.getInt(key("alert_width_pct"), 90)
        set(v) = putInt("alert_width_pct", v.coerceIn(40, 100))

    /** Text size of the alert window, as a percentage. */
    var alertTextPct: Int
        get() = sp.getInt(key("alert_text_pct"), 100)
        set(v) = putInt("alert_text_pct", v.coerceIn(70, 180))

    /** Corner rounding of the alert window, in dp. */
    var alertRadius: Int
        get() = sp.getInt(key("alert_radius"), 12)
        set(v) = putInt("alert_radius", v.coerceIn(0, 40))

    var alertDimBehind: Boolean
        get() = sp.getBoolean(key("alert_dim_behind"), true)
        set(v) = putBool("alert_dim_behind", v)

    var alertShowReading: Boolean
        get() = sp.getBoolean(key("alert_show_reading"), true)
        set(v) = putBool("alert_show_reading", v)

    var alertShowHint: Boolean
        get() = sp.getBoolean(key("alert_show_hint"), true)
        set(v) = putBool("alert_show_hint", v)

    /** Speak the alarm text out loud with the phone's text-to-speech engine. */
    var speakAlerts: Boolean
        get() = sp.getBoolean(key("speak_alerts"), false)
        set(v) = putBool("speak_alerts", v)

    /** Spoken text. {headline} and {percent} are filled in for each alert. */
    var spokenTemplate: String
        get() = sp.getString(key("spoken_template"), "{headline}. Battery is at {percent} percent.")
            ?: "{headline}. Battery is at {percent} percent."
        set(v) = putString("spoken_template", v)

    /** Installed Android text-to-speech voice name, or empty for the default. */
    var alertVoice: String
        get() = sp.getString(key("alert_voice"), "") ?: ""
        set(v) = putString("alert_voice", v.trim())

    /** Built-in voice style: natural, calm, bright, deep, fast or slow. */
    var voiceStyle: String
        get() = sp.getString(key("voice_style"), "natural") ?: "natural"
        set(v) = putString("voice_style", v)

    /** Kept for older code: false means notification only. */
    var fullscreenAlarm: Boolean
        get() = alertMode != "notification"
        set(v) {
            alertMode = if (v) (if (alertMode == "notification") "fullscreen" else alertMode) else "notification"
        }

    // ---- sound and motion
    var soundOn: Boolean
        get() = sp.getBoolean(key("sound_on"), true)
        set(v) = putBool("sound_on", v)

    var vibrateOn: Boolean
        get() = sp.getBoolean(key("vibrate_on"), true)
        set(v) = putBool("vibrate_on", v)

    /** "alarm", "ringtone" or "notification": which phone sound to loop. */
    var alarmTone: String
        get() = sp.getString(key("alarm_tone"), "alarm") ?: "alarm"
        set(v) = putString("alarm_tone", v)

    var reduceMotion: Boolean
        get() = sp.getBoolean(key("reduce_motion"), false)
        set(v) = putBool("reduce_motion", v)

    // ---- quiet hours
    var quietOn: Boolean
        get() = sp.getBoolean(key("quiet_on"), false)
        set(v) = putBool("quiet_on", v)

    var quietStart: Int
        get() = sp.getInt(key("quiet_start"), 23)
        set(v) = putInt("quiet_start", v.coerceIn(0, 23))

    var quietStartMinute: Int
        get() = sp.getInt(key("quiet_start_minute"), 0)
        set(v) = putInt("quiet_start_minute", v.coerceIn(0, 59))

    var quietEnd: Int
        get() = sp.getInt(key("quiet_end"), 7)
        set(v) = putInt("quiet_end", v.coerceIn(0, 23))

    var quietEndMinute: Int
        get() = sp.getInt(key("quiet_end_minute"), 0)
        set(v) = putInt("quiet_end_minute", v.coerceIn(0, 59))

    var quietAllDay: Boolean
        get() = sp.getBoolean(key("quiet_all_day"), false)
        set(v) = putBool("quiet_all_day", v)

    var quietDays: List<Boolean>
        get() = Days.parse(sp.getString(key("quiet_days"), null))
        set(v) = putString("quiet_days", Days.text(v))

    var quietNoAlerts: Boolean
        get() = sp.getBoolean(key("quiet_no_alerts"), false)
        set(v) = putBool("quiet_no_alerts", v)

    var criticalIgnoresQuiet: Boolean
        get() = sp.getBoolean(key("critical_ignores_quiet"), true)
        set(v) = putBool("critical_ignores_quiet", v)

    // ---- bedtime
    var bedtimeOn: Boolean
        get() = sp.getBoolean(key("bedtime_on"), false)
        set(v) = putBool("bedtime_on", v)

    var bedtimeStart: Int
        get() = sp.getInt(key("bedtime_start"), 23)
        set(v) = putInt("bedtime_start", v.coerceIn(0, 23))

    var bedtimeStartMinute: Int
        get() = sp.getInt(key("bedtime_start_minute"), 0)
        set(v) = putInt("bedtime_start_minute", v.coerceIn(0, 59))

    var bedtimeEnd: Int
        get() = sp.getInt(key("bedtime_end"), 7)
        set(v) = putInt("bedtime_end", v.coerceIn(0, 23))

    var bedtimeEndMinute: Int
        get() = sp.getInt(key("bedtime_end_minute"), 0)
        set(v) = putInt("bedtime_end_minute", v.coerceIn(0, 59))

    var bedtimeDays: List<Boolean>
        get() = Days.parse(sp.getString(key("bedtime_days"), null))
        set(v) = putString("bedtime_days", Days.text(v))

    var bedtimeAlertAtStart: Boolean
        get() = sp.getBoolean(key("bedtime_alert_at_start"), false)
        set(v) = putBool("bedtime_alert_at_start", v)

    /** 0 is off. Otherwise a notice this many minutes before bedtime starts. */
    var bedtimeAdvanceMinutes: Int
        get() = sp.getInt(key("bedtime_advance_minutes"), 0)
        set(v) = putInt("bedtime_advance_minutes", v.coerceIn(0, 240))

    // ---- the phone's own silence
    var skipDnd: Boolean
        get() = sp.getBoolean(key("skip_dnd"), false)
        set(v) = putBool("skip_dnd", v)

    var skipSilent: Boolean
        get() = sp.getBoolean(key("skip_silent"), false)
        set(v) = putBool("skip_silent", v)

    // ---- charging and battery notices
    var notChargingOn: Boolean
        get() = sp.getBoolean(key("not_charging_on"), true)
        set(v) = putBool("not_charging_on", v)

    var notChargingMinutes: Int
        get() = sp.getInt(key("not_charging_minutes"), 10)
        set(v) = putInt("not_charging_minutes", v.coerceIn(2, 120))

    var fastDrainOn: Boolean
        get() = sp.getBoolean(key("fast_drain_on"), false)
        set(v) = putBool("fast_drain_on", v)

    /** Warn when the drain is this many times the usual rate. */
    var fastDrainMult: Float
        get() = sp.getFloat(key("fast_drain_mult"), 1.5f)
        set(v) = putFloat("fast_drain_mult", v.coerceIn(1.1f, 4.0f))

    var chargeGuardOn: Boolean
        get() = sp.getBoolean(key("charge_guard_on"), true)
        set(v) = putBool("charge_guard_on", v)

    var chargeGuardPct: Int
        get() = sp.getInt(key("charge_guard_pct"), 80)
        set(v) = putInt("charge_guard_pct", v.coerceIn(40, 100))

    // ---- the small alert that stays on top
    var overlayOn: Boolean
        get() = sp.getBoolean(key("overlay_on"), false)
        set(v) = putBool("overlay_on", v)

    var overlaySeconds: Int
        get() = sp.getInt(key("overlay_seconds"), 0)
        set(v) = putInt("overlay_seconds", v.coerceIn(0, 600))

    var overlayBottom: Boolean
        get() = sp.getBoolean(key("overlay_bottom"), true)
        set(v) = putBool("overlay_bottom", v)

    var overlayCriticalOnly: Boolean
        get() = sp.getBoolean(key("overlay_critical_only"), false)
        set(v) = putBool("overlay_critical_only", v)

    // ---- watching
    var tickFast: Boolean
        get() = sp.getBoolean(key("tick_fast"), true)
        set(v) = putBool("tick_fast", v)

    var startOnBoot: Boolean
        get() = sp.getBoolean(key("start_on_boot"), true)
        set(v) = putBool("start_on_boot", v)

    /** Check the app files and signing certificate again while it runs. */
    var tamperProtection: Boolean
        get() = sp.getBoolean("tamper_protection", true)
        set(v) = sp.edit().putBoolean("tamper_protection", v).apply()

    // ---- app usage
    var usageOn: Boolean
        get() = sp.getBoolean(key("usage_on"), false)
        set(v) = putBool("usage_on", v)

    // ---- network
    var offlineOn: Boolean
        get() = sp.getBoolean(key("offline_on"), false)
        set(v) = putBool("offline_on", v)

    var alarmSoundUri: String
        get() = sp.getString(key("alarm_sound_uri"), "") ?: ""
        set(v) = putString("alarm_sound_uri", v)

    var alarmSoundName: String
        get() = sp.getString(key("alarm_sound_name"), "") ?: ""
        set(v) = putString("alarm_sound_name", v)

    // ---- webhooks
    var webhookOn: Boolean
        get() = sp.getBoolean(key("webhook_on"), false)
        set(v) = putBool("webhook_on", v)

    var webhookUrls: String
        get() = readSecret("webhook_urls")
        set(v) = writeSecret("webhook_urls", v)

    // ---- look
    /** "blue" (default), "dark", "light", "black" or "custom". */
    var themePreset: String
        get() = sp.getString(key("theme_preset"), "blue") ?: "blue"
        set(v) = putString(
            "theme_preset",
            if (v in listOf("blue", "dark", "light", "black", "custom")) v else "blue"
        )

    /** "blue", "green", "violet", "amber", "rose" or "custom". */
    var accent: String
        get() = sp.getString(key("accent"), "blue") ?: "blue"
        set(v) = putString("accent", v)

    /** Held for older installs. "black" is the same as themePreset black. */
    var blackBg: Boolean
        get() = themePreset == "black"
        set(v) {
            if (v) themePreset = "black" else if (themePreset == "black") themePreset = "blue"
        }

    var customBg: String
        get() = sp.getString(key("custom_bg"), "#0D1826") ?: "#0D1826"
        set(v) = putString("custom_bg", v)

    var customCard: String
        get() = sp.getString(key("custom_card"), "#162232") ?: "#162232"
        set(v) = putString("custom_card", v)

    var customAccent: String
        get() = sp.getString(key("custom_accent"), "#60CDFF") ?: "#60CDFF"
        set(v) = putString("custom_accent", v)

    var highContrast: Boolean
        get() = sp.getBoolean(key("high_contrast"), false)
        set(v) = putBool("high_contrast", v)

    var dyslexicFont: Boolean
        get() = sp.getBoolean(key("dyslexic_font"), false)
        set(v) = putBool("dyslexic_font", v)

    /** "system", "ubuntu", "opendyslexic", "serif" or "mono". */
    var fontChoice: String
        get() = sp.getString(key("font_choice"), "system") ?: "system"
        set(v) = putString("font_choice", v)

    // ---- updates
    var updateAuto: Boolean
        get() = sp.getBoolean(key("update_auto"), true)
        set(v) = putBool("update_auto", v)

    var updatePrerelease: Boolean
        get() = sp.getBoolean(key("update_prerelease"), false)
        set(v) = putBool("update_prerelease", v)

    /** Dev beta releases, including draft or private ones when a token is set. */
    var updateDevBeta: Boolean
        get() = sp.getBoolean(key("update_dev_beta"), false)
        set(v) = putBool("update_dev_beta", v)

    /** Client-side GitHub token for dev beta releases. Never built into the app. */
    var githubToken: String
        get() = readSecret("github_token")
        set(v) = writeSecret("github_token", v.trim())

    /** GitHub repository for updates, as owner/repo or a full GitHub link. */
    var updateRepo: String
        get() = sp.getString(key("update_repo"), "shadow-srpc/Titanium") ?: "shadow-srpc/Titanium"
        set(v) = putString("update_repo", v.trim())

    var silentFixUpdates: Boolean
        get() = sp.getBoolean(key("silent_fix_updates"), true)
        set(v) = putBool("silent_fix_updates", v)

    var silentFixBugs: Boolean
        get() = sp.getBoolean(key("silent_fix_bugs"), true)
        set(v) = putBool("silent_fix_bugs", v)

    var silentFixBetas: Boolean
        get() = sp.getBoolean(key("silent_fix_betas"), true)
        set(v) = putBool("silent_fix_betas", v)

    var silentFixDev: Boolean
        get() = sp.getBoolean(key("silent_fix_dev"), true)
        set(v) = putBool("silent_fix_dev", v)

    var updateAutoDownload: Boolean
        get() = sp.getBoolean(key("update_auto_download"), false)
        set(v) = putBool("update_auto_download", v)

    var updateAnnounce: Boolean
        get() = sp.getBoolean(key("update_announce"), true)
        set(v) = putBool("update_announce", v)

    var updateAlarmSound: Boolean
        get() = sp.getBoolean(key("update_alarm_sound"), false)
        set(v) = putBool("update_alarm_sound", v)

    var updateSpeak: Boolean
        get() = sp.getBoolean(key("update_speak"), false)
        set(v) = putBool("update_speak", v)

    var updateAlarm: Boolean
        get() = sp.getBoolean(key("update_alarm"), true)
        set(v) = putBool("update_alarm", v)

    var updateIntervalMinutes: Int
        get() = sp.getInt(key("update_interval_minutes"), 60).coerceIn(60, 1440)
        set(v) = putInt("update_interval_minutes", v.coerceIn(60, 1440))

    /** Send a bug report automatically when the app crashes. */
    var autoReportBugs: Boolean
        get() = sp.getBoolean(key("auto_report_bugs"), false)
        set(v) = putBool("auto_report_bugs", v)

    var updateLastCheck: Long
        get() = sp.getLong("update_last_check", 0L)
        set(v) = sp.edit().putLong("update_last_check", v).apply()

    var updateLastCheckSuccess: Long
        get() = sp.getLong("update_last_check", 0L)
        set(v) = sp.edit().putLong("update_last_check", v).apply()

    // ---- messages, commands, logs
    var messageCheckMinutes: Int
        get() = sp.getInt("meta_message_check_minutes", 60)
        set(v) = sp.edit().putInt("meta_message_check_minutes", v.coerceIn(5, 10080)).apply()

    var logKeepHours: Int
        get() = sp.getInt(key("log_keep_hours"), 48)
        set(v) = putInt("log_keep_hours", v.coerceIn(1, 8760))

    var reminderLeadMinutes: Int
        get() = sp.getInt(key("reminder_lead_minutes"), 0)
        set(v) = putInt("reminder_lead_minutes", v.coerceIn(0, 240))

    /** The snooze buttons, cleaned up and capped at three. */
    fun snoozes(): List<Int> {
        val list = snoozeText
            .split(',', ' ')
            .mapNotNull { it.trim().toIntOrNull() }
            .filter { it in 1..240 }
            .distinct()
            .take(3)
        return if (list.isEmpty()) listOf(5) else list
    }

    companion object {
        private const val MAX_PROFILES = 8

        @Volatile
        private var instance: Settings? = null

        fun get(context: Context): Settings {
            val held = instance
            if (held != null) return held
            synchronized(this) {
                val again = instance
                if (again != null) return again
                val made = Settings(context)
                instance = made
                return made
            }
        }
    }
}
