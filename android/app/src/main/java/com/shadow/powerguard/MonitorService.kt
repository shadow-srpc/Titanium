package com.shadow.powerguard

import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.os.BatteryManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log
import androidx.core.content.ContextCompat
import java.util.Calendar
import java.util.Locale

/**
 * Reads the battery every second and runs the alarm rules. It runs as a
 * foreground service so Android does not stop it while the phone sleeps.
 */
class MonitorService : Service() {
    private val handler = Handler(Looper.getMainLooper())
    private lateinit var settings: Settings

    private var lastSample = 0L
    private var lastPlugged: Boolean? = null
    private var plugSince = 0L
    private var maxPctSincePlug = 0
    private var lastRiseAt = 0L
    private var notChargingFired = false
    private var lastNoticeText = ""
    private var nextUpdateCheck = 0L
    private var nextIntegrityCheck = 0L
    private var nextMessageCheck = 0L
    private var nextCommandCheck = 0L
    private var updateChecking = false
    private var messageChecking = false
    private var commandChecking = false
    private var forceUpdateCheck = false
    private var forceMessageCheck = false
    private var forceCommandCheck = false

    private var chargeGuardFired = false
    private var fastDrainFired = false
    private var updateAlarmedTag = ""
    private val drainWindow = ArrayDeque<Pair<Long, Int>>()

    private var snoozedKind: AlertKind? = null
    private var snoozeUntil = 0L
    private var snoozesUsed = 0
    private var dismissedKind: AlertKind? = null
    private var testPending: AlertKind? = null
    private var noAlertsLast = false
    private var quietScreenLast = false
    private var bedtimeWasActive: Boolean? = null
    private var lastBedtimeAdvanceDay = ""
    private var lastBedtimeStartDay = ""

    private val tick = object : Runnable {
        override fun run() {
            try {
                poll()
            } catch (e: Exception) {
                Log.w(TAG, "battery tick failed: ${e.message}")
                DebugLog.log(this@MonitorService, "watch tick failed: ${e.message}")
            }
            handler.postDelayed(this, if (settings.tickFast) 1000L else 5000L)
        }
    }

    override fun onCreate() {
        super.onCreate()
        if (Integrity.blocked(this)) {
            Integrity.halt(this)
            stopSelf()
            return
        }
        running = true
        settings = Settings.get(this)
        nextUpdateCheck = nextDueUpdateCheck(settings)
        Notifications.ensure(this)
        Palette.refresh(this)
        nextIntegrityCheck = System.currentTimeMillis() + 30_000L
        startForeground(
            Notifications.MONITOR_ID,
            Notifications.monitor(this, getString(R.string.monitor_watching))
        )
        handler.post(tick)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (Integrity.blocked(this)) {
            Integrity.halt(this)
            stopSelf()
            return START_NOT_STICKY
        }
        when (intent?.action) {
            ACTION_STOP_ALARM -> finishAlarm()
            ACTION_SNOOZE -> snooze()
            ACTION_DISMISS -> dismiss()
            ACTION_TEST -> {
                testPending = AlertKind.CRITICAL
                kick()
            }
            ACTION_TEST_WARNING -> {
                testPending = AlertKind.WARNING
                kick()
            }
            ACTION_TEST_FULL -> {
                testPending = AlertKind.FULL
                kick()
            }
            ACTION_TEST_NOT_CHARGING -> {
                testPending = AlertKind.NOT_CHARGING
                kick()
            }
            ACTION_TEST_FAST_DRAIN -> {
                testPending = AlertKind.FAST_DRAIN
                kick()
            }
            ACTION_TEST_CHARGE_GUARD -> {
                testPending = AlertKind.CHARGE_GUARD
                kick()
            }
            ACTION_TEST_UPDATE -> {
                testPending = AlertKind.UPDATE
                kick()
            }
            ACTION_CHECK_UPDATE -> {
                forceUpdateCheck = true
                nextUpdateCheck = 0L
                kick()
            }
            ACTION_CHECK_MESSAGE -> {
                forceMessageCheck = true
                nextMessageCheck = 0L
                kick()
            }
            ACTION_CHECK_COMMANDS -> {
                forceCommandCheck = true
                nextCommandCheck = 0L
                kick()
            }
            ACTION_STOP -> {
                stopSelf()
                return START_NOT_STICKY
            }
        }
        return START_STICKY
    }

    /** Run a poll now, so a test or a button answers without waiting for the tick. */
    private fun kick() {
        handler.removeCallbacks(tick)
        handler.post(tick)
    }

    override fun onDestroy() {
        running = false
        handler.removeCallbacks(tick)
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    // ---- the watch

    private fun battery(): Battery? {
        val i = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)) ?: return null
        if (!i.getBooleanExtra(BatteryManager.EXTRA_PRESENT, true)) return null
        val level = i.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = i.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
        if (level < 0 || scale <= 0) return null
        val pct = level * 100 / scale
        val plugged = i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0
        return Battery(pct.coerceIn(0, 100), plugged)
    }

    private fun poll() {
        val now = System.currentTimeMillis()
        val s = settings
        // Tamper protection: check the signed app files again while running.
        if (s.tamperProtection && now >= nextIntegrityCheck) {
            nextIntegrityCheck = now + 30_000L
            if (Integrity.recheck(this) != null) {
                DebugLog.log(this, "integrity: tamper protection stopped the app")
                finishAlarm()
                Integrity.halt(this)
                stopSelf()
                return
            }
        }
        val b = battery() ?: return
        Palette.refresh(this)
        val quiet = QuietHours.isActive(s, now)
        val bedtime = QuietHours.isBedtime(s, now)
        val phoneBlocked = PhoneState.blocksAlerts(this, s)
        val quietAbsolute = quiet && s.quietNoAlerts
        val quietAll = quietAbsolute || bedtime || phoneBlocked
        val quietScreen = quiet && !s.quietNoAlerts && !bedtime && !phoneBlocked

        // ---- bedtime notices
        val today = dayStamp(now)
        val minutesToBed = minutesUntilBedtime(s, now)
        if (s.bedtimeOn && s.bedtimeAdvanceMinutes > 0 && minutesToBed != null &&
            minutesToBed in 1..s.bedtimeAdvanceMinutes.toLong() &&
            !bedtime && !quietAbsolute && !phoneBlocked && lastBedtimeAdvanceDay != today
        ) {
            lastBedtimeAdvanceDay = today
            try {
                getSystemService(NotificationManager::class.java)?.notify(
                    Notifications.BEDTIME_ID,
                    Notifications.bedtime(this, QuietHours.bedtimeEndText(s), minutesToBed.toInt())
                )
            } catch (e: Exception) {
                Log.w(TAG, "bedtime advance notice failed: ${e.message}")
            }
        }
        if (bedtime && bedtimeWasActive == false && s.bedtimeAlertAtStart &&
            !phoneBlocked && !quietAbsolute && lastBedtimeStartDay != today
        ) {
            lastBedtimeStartDay = today
            try {
                getSystemService(NotificationManager::class.java)?.notify(
                    Notifications.BEDTIME_ID,
                    Notifications.bedtime(this, QuietHours.bedtimeEndText(s))
                )
            } catch (e: Exception) {
                Log.w(TAG, "the bedtime notice failed: ${e.message}")
            }
        }
        if (!bedtime && bedtimeWasActive == true) {
            getSystemService(NotificationManager::class.java)?.cancel(Notifications.BEDTIME_ID)
        }
        bedtimeWasActive = bedtime

        // Stop a real alert when an absolute window starts. A manual test is
        // always allowed and keeps running.
        if (quietAll && !noAlertsLast && AlarmBus.kind != null && !AlarmBus.test) finishAlarm()
        noAlertsLast = quietAll

        // ---- charger in or out
        if (lastPlugged != b.plugged) {
            val prev = lastPlugged
            lastPlugged = b.plugged
            if (prev != null) {
                History.addEvent(this, if (b.plugged) "Plugged in" else "Unplugged", b.pct)
                val up = AlarmBus.kind
                if (up != null && !up.level && !AlarmBus.test) finishAlarm()
                notChargingFired = false
            }
            if (b.plugged) {
                plugSince = now
                maxPctSincePlug = b.pct
                lastRiseAt = now
                fastDrainFired = false
                drainWindow.clear()
                chargeGuardFired = false
            } else {
                plugSince = 0L
                chargeGuardFired = false
            }
        }

        if (b.plugged && b.pct > maxPctSincePlug) {
            maxPctSincePlug = b.pct
            lastRiseAt = now
        }

        // ---- one history point a minute
        if (now - lastSample >= 60_000L) {
            lastSample = now
            History.addSample(this, Sample(now, b.pct, b.plugged))
        }

        // ---- fast drain window: the last hour
        drainWindow.addLast(now to b.pct)
        while (drainWindow.isNotEmpty() && now - drainWindow.first().first > 3_600_000L) {
            drainWindow.removeFirst()
        }
        val hourHigh = drainWindow.maxOfOrNull { it.second } ?: b.pct

        showReading(b)
        checkEvents(quietAll, quietScreen)
        checkForUpdate(now, quietAll, s)
        checkMessages(now, s)
        checkSimpleCommands(now, s)

        if (testPending != null) {
            val kind = testPending!!
            testPending = null
            startAlarm(kind, test = true, silent = false, pct = b.pct)
            return
        }

        val raw = when {
            s.critOn && !b.plugged && b.pct <= s.critLevel -> AlertKind.CRITICAL
            s.warnOn && !b.plugged && b.pct <= s.warnLevel -> AlertKind.WARNING
            s.fullOn && b.plugged && b.pct >= s.fullLevel -> AlertKind.FULL
            else -> null
        }

        var desired = raw
        val dk = dismissedKind
        if (dk != null) {
            if (raw == dk || (dk.level && stillAtLevel(dk, b))) {
                desired = null
            } else {
                dismissedKind = null
            }
        }

        val sk = snoozedKind
        if (sk != null) {
            val left = raw != sk && !(sk.level && stillAtLevel(sk, b))
            if (left) {
                snoozedKind = null
                snoozesUsed = 0
                AlarmBus.snoozesUsed = 0
            } else if (now >= snoozeUntil) {
                snoozedKind = null
            } else {
                desired = null
            }
        }

        val exempt = !s.quietNoAlerts && desired == AlertKind.CRITICAL && s.criticalIgnoresQuiet
        if (quietAll) desired = null
        val silent = quietScreen && !exempt

        var mutedKind: AlertKind? = null
        if (quietScreen && !quietScreenLast && AlarmBus.kind != null && !AlarmBus.test) {
            val up = AlarmBus.kind
            val upExempt = up == AlertKind.CRITICAL && s.criticalIgnoresQuiet
            if (!upExempt) {
                mutedKind = up
                finishAlarm()
            }
        }
        quietScreenLast = quietScreen

        val active = AlarmBus.kind
        if (active != null && !AlarmBus.test) {
            if (active.level) {
                val ends = levelEnds(active, b.plugged, desired)
                val still = desired == active || stillAtLevel(active, b)
                if (ends || !still) finishAlarm()
            } else if (desired != null) {
                finishAlarm()
            }
        }

        if (AlarmBus.kind == null && desired != null) {
            startAlarm(
                desired,
                test = false,
                silent = silent,
                pct = b.pct,
                record = mutedKind != desired
            )
        }

        // ---- charging guard: one notice when the chosen level is reached
        if (AlarmBus.kind == null && b.plugged && s.chargeGuardOn &&
            !chargeGuardFired && b.pct >= s.chargeGuardPct && !quietAll
        ) {
            chargeGuardFired = true
            startAlarm(AlertKind.CHARGE_GUARD, test = false, silent = silent, pct = b.pct)
        }

        // ---- fast drain: faster than the learned usual rate, while on battery
        if (AlarmBus.kind == null && !b.plugged && s.fastDrainOn && !fastDrainFired &&
            drainWindow.size >= 2 && !quietAll
        ) {
            val spanMs = now - drainWindow.first().first
            if (spanMs >= 10 * 60_000L) {
                val spanHours = spanMs / 3_600_000.0
                val drop = hourHigh - b.pct
                val usual = usualDrainPerHour()
                val threshold = maxOf(usual * s.fastDrainMult, 8.0)
                if (drop >= 2 && drop / spanHours >= threshold) {
                    fastDrainFired = true
                    startAlarm(AlertKind.FAST_DRAIN, test = false, silent = silent, pct = b.pct)
                }
            }
        }

        // ---- plugged in but the level is not rising
        if (AlarmBus.kind == null && b.plugged && s.notChargingOn && !notChargingFired &&
            plugSince > 0 && b.pct < 98 && !quietAll
        ) {
            val stableSince = maxOf(plugSince, lastRiseAt)
            if (now - stableSince >= s.notChargingMinutes * 60_000L) {
                notChargingFired = true
                startAlarm(AlertKind.NOT_CHARGING, test = false, silent = silent, pct = b.pct)
            }
        }
    }

    /** The usual drain in percent an hour, learned from the last day on battery. */
    private fun usualDrainPerHour(): Double {
        val samples = History.samples(this)
        var hours = 0.0
        var drop = 0.0
        for (i in 1 until samples.size) {
            val before = samples[i - 1]
            val after = samples[i]
            if (before.plugged || after.plugged) continue
            val gap = (after.ts - before.ts) / 3_600_000.0
            if (gap <= 0.0 || gap > 0.5) continue
            hours += gap
            if (after.pct < before.pct) drop += (before.pct - after.pct)
        }
        return if (hours >= 0.25) (drop / hours).coerceAtLeast(0.5) else 8.0
    }

    private fun stillAtLevel(kind: AlertKind, b: Battery): Boolean {
        val s = settings
        return when (kind) {
            AlertKind.CRITICAL -> s.critOn && !b.plugged && b.pct <= s.critLevel + 1
            AlertKind.WARNING -> s.warnOn && !b.plugged && b.pct <= s.warnLevel + 1
            AlertKind.FULL -> s.fullOn && b.plugged && b.pct + 1 >= s.fullLevel
            else -> false
        }
    }

    private fun dayStamp(now: Long): String =
        java.text.SimpleDateFormat("yyyy-MM-dd", Locale.US).format(java.util.Date(now))

    /** Minutes until the next bedtime window starts, or null. */
    private fun minutesUntilBedtime(s: Settings, now: Long): Long? {
        if (!s.bedtimeOn) return null
        val base = Calendar.getInstance().apply { timeInMillis = now }
        for (offset in 0..7) {
            val day = Calendar.getInstance().apply {
                timeInMillis = base.timeInMillis
                add(Calendar.DAY_OF_YEAR, offset)
                set(Calendar.HOUR_OF_DAY, s.bedtimeStart)
                set(Calendar.MINUTE, s.bedtimeStartMinute)
                set(Calendar.SECOND, 0)
                set(Calendar.MILLISECOND, 0)
            }
            if (day.timeInMillis <= now) continue
            val index = (day.get(Calendar.DAY_OF_WEEK) + 5) % 7
            if (!s.bedtimeDays.getOrElse(index) { true }) continue
            return (day.timeInMillis - now) / 60_000L
        }
        return null
    }

    private fun startAlarm(
        kind: AlertKind,
        test: Boolean,
        silent: Boolean,
        pct: Int,
        record: Boolean = true,
        soundOverride: Boolean? = null,
        vibrateOverride: Boolean? = null,
        speakOverride: Boolean? = null
    ) {
        val s = settings
        // A manual test bypasses every quiet, bedtime, DND and silent restriction.
        val sound = if (test) true else !silent && (soundOverride ?: s.soundOn)
        val vibrate = if (test) true else !silent && (vibrateOverride ?: s.vibrateOn)
        val speak = if (test) true else (speakOverride ?: (s.speakAlerts && !silent))
        AlarmBus.start(kind, test, sound)
        Palette.refresh(this)
        if (s.overlayOn && (!s.overlayCriticalOnly || kind == AlertKind.CRITICAL)) {
            Overlay.show(
                this,
                kind,
                pct,
                if (s.overlaySeconds > 0) s.overlaySeconds else -1,
                s.overlayBottom,
                s.alertCorner
            )
        }
        if (!test) {
            if (record) History.addEvent(this, kind.headline, pct)
            if (!silent && record) Webhook.send(this, "${kind.headline} (${pct}%)")
        }
        ContextCompat.startForegroundService(
            this,
            Intent(this, AlarmService::class.java).apply {
                action = AlarmService.ACTION_START
                putExtra(AlarmService.EXTRA_KIND, kind.name)
                putExtra(AlarmService.EXTRA_SOUND, sound)
                putExtra(AlarmService.EXTRA_VIBRATE, vibrate)
                putExtra(AlarmService.EXTRA_SPEAK, speak)
            }
        )
        // A test always opens the alarm screen, even in notification-only mode.
        if (test || s.alertMode != "notification") {
            try {
                startActivity(
                    Intent(this, AlarmActivity::class.java)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
                )
            } catch (e: Exception) {
                Log.i(TAG, "the alarm window waited for the notification: ${e.message}")
            }
        }
        DebugLog.log(this, "alert: ${kind.headline}${if (test) " (test)" else ""}")
    }

    private fun finishAlarm() {
        if (AlarmBus.kind != null) AlarmBus.stop()
        Speech.stop()
        Overlay.hide()
        stopService(Intent(this, AlarmService::class.java))
        getSystemService(NotificationManager::class.java)?.cancel(Notifications.ALARM_ID)
    }

    private fun snooze() {
        val kind = AlarmBus.kind ?: return
        val s = settings
        if (s.maxSnoozes > 0 && snoozesUsed >= s.maxSnoozes) {
            finishAlarm()
            return
        }
        val base = s.snoozes().first()
        val mins = if (s.shrinkSnooze) (base - snoozesUsed).coerceAtLeast(1) else base
        snoozedKind = kind
        snoozeUntil = System.currentTimeMillis() + mins * 60_000L
        snoozesUsed += 1
        AlarmBus.snoozesUsed = snoozesUsed
        History.addEvent(this, "Snoozed ${kind.headline} for $mins min", null)
        finishAlarm()
    }

    private fun dismiss() {
        val kind = AlarmBus.kind ?: return
        dismissedKind = kind
        snoozesUsed = 0
        AlarmBus.snoozesUsed = 0
        History.addEvent(this, "Dismissed ${kind.headline}", null)
        finishAlarm()
    }

    private fun checkEvents(quietAll: Boolean, quietScreen: Boolean) {
        if (quietAll) return
        val lead = settings.reminderLeadMinutes
        val due = Reminders.dueNow(this, lead) ?: return
        History.addEvent(this, "Event: ${due.name}", null)
        try {
            getSystemService(NotificationManager::class.java)?.notify(
                100 + (due.id % 900).toInt(),
                Notifications.reminder(this, due, due.timeText(), silent = quietScreen)
            )
        } catch (e: Exception) {
            Log.w(TAG, "the event notification failed: ${e.message}")
        }
    }

    // ---- updates

    private fun checkForUpdate(now: Long, quietAll: Boolean, s: Settings) {
        if (s.offlineOn) return
        if (!s.updateAuto && !forceUpdateCheck) return
        if (updateChecking) return
        if (!forceUpdateCheck && now < nextUpdateCheck) return
        val force = forceUpdateCheck
        forceUpdateCheck = false
        updateChecking = true
        // Record every attempt, so a restart or a dashboard open keeps the wait.
        s.updateLastCheck = now
        nextUpdateCheck = now + s.updateIntervalMinutes * 60_000L
        Thread {
            val release = Updater.check(this)
            handler.post {
                updateChecking = false
                if (release == null) {
                    DebugLog.log(this, "update: ${Updater.lastError.ifBlank { "nothing newer" }}")
                    return@post
                }
                onUpdateFound(release, force)
            }
        }.apply { isDaemon = true }.start()
    }

    private fun onUpdateFound(release: Updater.Release, force: Boolean) {
        val s = settings
        val quietNow = QuietHours.blocksAll(s) || PhoneState.blocksAlerts(this, s)
        if (quietNow && !force) {
            // Try again shortly after the quiet window, without using the full wait.
            nextUpdateCheck = System.currentTimeMillis() + 15 * 60_000L
            return
        }
        DebugLog.log(this, "update: found ${release.tag}")
        val betaFix = release.prerelease || release.tag.contains("-beta", ignoreCase = true)
        val devTag = release.draft || Updater.isDevTag(release.tag, release.name)
        val quietFix = s.silentFixUpdates && when {
            devTag -> s.silentFixDev && s.updateDevBeta
            betaFix -> s.silentFixBetas
            else -> s.silentFixBugs
        }
        if (!quietFix) {
            val showAlarm = s.updateAlarm && updateAlarmedTag != release.tag &&
                (AlarmBus.kind == null || AlarmBus.kind == AlertKind.UPDATE)
            if (showAlarm) {
                updateAlarmedTag = release.tag
                startAlarm(
                    AlertKind.UPDATE,
                    test = false,
                    silent = false,
                    pct = battery()?.pct ?: -1,
                    record = false,
                    soundOverride = s.updateAlarmSound,
                    vibrateOverride = false,
                    speakOverride = s.updateSpeak
                )
            } else {
                if (s.updateAlarmSound) playUpdateTone()
                if (s.updateSpeak) {
                    Speech.speak(this, "Titanium Guard update available. ${Updater.title(release)}")
                }
            }
        }
        if ((s.updateAutoDownload || quietFix) && release.apk.isNotBlank()) {
            Thread {
                val file = Updater.downloadApk(this, release)
                handler.post {
                    if (file != null) {
                        try {
                            getSystemService(NotificationManager::class.java)?.notify(
                                Notifications.UPDATE_DOWNLOAD_ID,
                                Notifications.updateDownloaded(this, release, file)
                            )
                        } catch (e: Exception) {
                            Log.w(TAG, "downloaded update notice failed: ${e.message}")
                        }
                    } else if (s.updateAnnounce && !quietFix) {
                        showUpdateReady(release)
                    }
                }
            }.apply { isDaemon = true }.start()
        } else if (s.updateAnnounce && !quietFix) {
            showUpdateReady(release)
        }
    }

    private fun showUpdateReady(release: Updater.Release) {
        try {
            getSystemService(NotificationManager::class.java)?.notify(
                Notifications.UPDATE_ID,
                Notifications.updateReady(this, release, Updater.currentVersion(this))
            )
        } catch (e: Exception) {
            Log.w(TAG, "the update notification failed: ${e.message}")
        }
    }

    /** One short alarm tone for an update notice. Manual update tests use it too. */
    private fun playUpdateTone() {
        try {
            val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM)
                ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION)
                ?: return
            val player = MediaPlayer()
            player.setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build()
            )
            player.setDataSource(this, uri)
            player.isLooping = false
            player.setOnCompletionListener { it.release() }
            player.prepare()
            player.start()
        } catch (e: Exception) {
            Log.w(TAG, "the update sound failed: ${e.message}")
        }
    }

    // ---- repository messages and simple commands

    private fun checkMessages(now: Long, s: Settings) {
        if (s.offlineOn || messageChecking) return
        if (!forceMessageCheck && now < nextMessageCheck) return
        forceMessageCheck = false
        messageChecking = true
        Thread {
            val outcome = MessageSystem.check(this)
            handler.post {
                messageChecking = false
                nextMessageCheck = System.currentTimeMillis() + outcome.nextCheckMs
                if (outcome.present) MessageSystem.present(this)
            }
        }.apply { isDaemon = true }.start()
    }

    private fun checkSimpleCommands(now: Long, s: Settings) {
        if (s.offlineOn || commandChecking) return
        if (!forceCommandCheck && now < nextCommandCheck) return
        forceCommandCheck = false
        commandChecking = true
        nextCommandCheck = now + 60 * 60_000L
        val token = if (s.updateDevBeta) s.githubToken.trim() else ""
        Thread {
            val fetch = SimpleCommands.fetch(this, token)
            handler.post {
                commandChecking = false
                if (!fetch.ok) {
                    DebugLog.log(this, "commands: ${fetch.status}")
                    return@post
                }
                if (fetch.sha.isBlank()) {
                    SimpleCommands.lastStatus = fetch.status
                    return@post
                }
                if (fetch.sha == SimpleCommands.lastSha(this)) {
                    SimpleCommands.lastStatus = "No new execute_simple_command.txt."
                    return@post
                }
                applySimpleCommands(fetch.commands)
                SimpleCommands.markRun(this, fetch.sha)
                val done = "Ran ${fetch.commands.size} command(s) from execute_simple_command.txt."
                SimpleCommands.lastStatus = done
                DebugLog.log(this, "commands: $done")
            }
        }.apply { isDaemon = true }.start()
    }

    private fun applySimpleCommands(commands: List<SimpleCommands.Command>) {
        val s = settings
        for (cmd in commands) {
            when (cmd.name) {
                "check-update" -> {
                    if (cmd.arg.isNotBlank()) {
                        SimpleCommands.parseDuration(cmd.arg)?.let { secs ->
                            s.updateIntervalMinutes = (secs / 60L).toInt().coerceIn(60, 1440)
                        }
                    }
                    forceUpdateCheck = true
                    nextUpdateCheck = 0L
                }
                "recheck-update" -> {
                    SimpleCommands.parseDuration(cmd.arg)?.let { secs ->
                        s.updateIntervalMinutes = (secs / 60L).toInt().coerceIn(60, 1440)
                    }
                    forceUpdateCheck = true
                    nextUpdateCheck = 0L
                }
                "show-message", "check-message" -> {
                    forceMessageCheck = true
                    nextMessageCheck = 0L
                }
                "recheck-message" -> {
                    SimpleCommands.parseDuration(cmd.arg)?.let { secs ->
                        s.messageCheckMinutes = (secs / 60L).toInt().coerceIn(5, 10080)
                    }
                    forceMessageCheck = true
                    nextMessageCheck = 0L
                }
                "speak" -> Speech.speak(this, cmd.arg.ifBlank { "Titanium Guard command" })
            }
        }
        kick()
    }

    /** When the next automatic check is due, from the saved last attempt. */
    private fun nextDueUpdateCheck(s: Settings): Long {
        val last = s.updateLastCheck
        if (last <= 0L) return 0L
        return last + s.updateIntervalMinutes * 60_000L
    }

    private fun showReading(b: Battery) {
        val text = "${b.pct}% battery" + if (b.plugged) ", charging" else ", on battery"
        if (text == lastNoticeText) return
        lastNoticeText = text
        if (Overlay.showing()) Overlay.update(b.pct, b.plugged)
        getSystemService(NotificationManager::class.java)
            ?.notify(Notifications.MONITOR_ID, Notifications.monitor(this, text))
    }

    companion object {
        private const val TAG = "PowerGuard"
        const val ACTION_STOP_ALARM = "com.shadow.powerguard.STOP_ALARM"
        const val ACTION_SNOOZE = "com.shadow.powerguard.SNOOZE"
        const val ACTION_DISMISS = "com.shadow.powerguard.DISMISS"
        const val ACTION_TEST = "com.shadow.powerguard.TEST_CRITICAL"
        const val ACTION_TEST_WARNING = "com.shadow.powerguard.TEST_WARNING"
        const val ACTION_TEST_FULL = "com.shadow.powerguard.TEST_FULL"
        const val ACTION_TEST_NOT_CHARGING = "com.shadow.powerguard.TEST_NOT_CHARGING"
        const val ACTION_TEST_FAST_DRAIN = "com.shadow.powerguard.TEST_FAST_DRAIN"
        const val ACTION_TEST_CHARGE_GUARD = "com.shadow.powerguard.TEST_CHARGE_GUARD"
        const val ACTION_TEST_UPDATE = "com.shadow.powerguard.TEST_UPDATE"
        const val ACTION_CHECK_UPDATE = "com.shadow.powerguard.CHECK_UPDATE"
        const val ACTION_CHECK_MESSAGE = "com.shadow.powerguard.CHECK_MESSAGE"
        const val ACTION_CHECK_COMMANDS = "com.shadow.powerguard.CHECK_COMMANDS"
        const val ACTION_STOP = "com.shadow.powerguard.STOP"

        @Volatile
        var running: Boolean = false

        fun start(context: Context) {
            ContextCompat.startForegroundService(
                context,
                Intent(context, MonitorService::class.java)
            )
        }

        fun send(context: Context, action: String) {
            ContextCompat.startForegroundService(
                context,
                Intent(context, MonitorService::class.java).setAction(action)
            )
        }
    }
}

/** True when a new reading must end this alarm. */
fun levelEnds(kind: AlertKind, plugged: Boolean, desired: AlertKind?): Boolean {
    if (kind == AlertKind.FULL) return false
    return plugged || (kind == AlertKind.WARNING && desired == AlertKind.CRITICAL)
}
