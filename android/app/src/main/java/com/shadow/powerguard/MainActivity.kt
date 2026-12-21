package com.shadow.powerguard

import android.Manifest
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import com.google.android.material.bottomnavigation.BottomNavigationView
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * The dashboard: the gauge, the battery detail, the 24 hour line, the last
 * events, an update card and the test buttons. The battery watch starts here
 * and keeps running after the app is closed.
 */
class MainActivity : AppCompatActivity() {
    private val handler = Handler(Looper.getMainLooper())

    private lateinit var root: View
    private lateinit var pillWatch: TextView
    private lateinit var gauge: GaugeView
    private lateinit var statusLine: TextView
    private lateinit var watchText: TextView
    private lateinit var statVoltage: TextView
    private lateinit var statTemp: TextView
    private lateinit var statHealth: TextView
    private lateinit var statTech: TextView
    private lateinit var statPlug: TextView
    private lateinit var statState: TextView
    private lateinit var chartView: ChartView
    private lateinit var historyText: TextView
    private lateinit var eventsBox: LinearLayout
    private lateinit var nextEventsBox: LinearLayout
    private lateinit var updateCard: View
    private lateinit var updateTitle: TextView
    private lateinit var updateText: TextView
    private lateinit var btnUpdate: Button
    private lateinit var usageCard: View
    private lateinit var usageNote: TextView
    private lateinit var usageToday: LinearLayout
    private lateinit var usageWeek: LinearLayout
    private lateinit var debugCard: View

    private var lastChart = 0L

    private val refresh = object : Runnable {
        override fun run() {
            update()
            handler.postDelayed(this, 1000L)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Stop before any screen if the protected files or signing data changed.
        if (!Integrity.allowed(this)) return
        // With the app lock on, the PIN comes first, before anything is drawn.
        if (!LockActivity.allowed(this)) return
        setContentView(R.layout.activity_main)
        handleIntent(intent)

        root = findViewById(R.id.root)
        pillWatch = findViewById(R.id.pillWatch)
        gauge = findViewById(R.id.gauge)
        statusLine = findViewById(R.id.statusLine)
        watchText = findViewById(R.id.watchText)
        statVoltage = findViewById(R.id.statVoltage)
        statTemp = findViewById(R.id.statTemp)
        statHealth = findViewById(R.id.statHealth)
        statTech = findViewById(R.id.statTech)
        statPlug = findViewById(R.id.statPlug)
        statState = findViewById(R.id.statState)
        chartView = findViewById(R.id.chartView)
        historyText = findViewById(R.id.historyText)
        eventsBox = findViewById(R.id.eventsBox)
        nextEventsBox = findViewById(R.id.nextEventsBox)
        updateCard = findViewById(R.id.updateCard)
        updateTitle = findViewById(R.id.updateTitle)
        updateText = findViewById(R.id.updateText)
        btnUpdate = findViewById(R.id.btnUpdate)
        usageCard = findViewById(R.id.usageCard)
        usageNote = findViewById(R.id.usageNote)
        usageToday = findViewById(R.id.usageToday)
        usageWeek = findViewById(R.id.usageWeek)
        debugCard = findViewById(R.id.debugCard)

        applyLook()
        Nav.attach(this, findViewById<BottomNavigationView>(R.id.navBar), R.id.nav_dashboard)

        Notifications.ensure(this)
        askForNotifications()
        MonitorService.start(this)

        findViewById<Button>(R.id.btnStop).setOnClickListener {
            MonitorService.send(this, MonitorService.ACTION_STOP_ALARM)
        }
        findViewById<Button>(R.id.btnUpdateHide).setOnClickListener {
            updateCard.visibility = View.GONE
        }
        findViewById<Button>(R.id.btnDebugData).setOnClickListener {
            openDebug(DebugActivity.MODE_DATA)
        }
        findViewById<Button>(R.id.btnDebugFiles).setOnClickListener {
            openDebug(DebugActivity.MODE_FILES)
        }
        findViewById<TextView>(R.id.btnManageEvents).setOnClickListener {
            startActivity(Intent(this, RemindersActivity::class.java))
        }

        findViewById<TextView>(R.id.hintText).text =
            "A low alarm ends when the charger goes in, or when the battery rises above its level."
        update()
        checkForUpdate()
    }

    override fun onResume() {
        super.onResume()
        applyLook()
        update()
        showUsage()
        handler.postDelayed(refresh, 1000L)
    }

    override fun onNewIntent(intent: Intent?) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    /** A tap on the downloaded-update notification opens Android's installer. */
    private fun handleIntent(intent: Intent?) {
        val path = intent?.getStringExtra("install_update") ?: return
        if (path.isBlank()) return
        intent.removeExtra("install_update")
        if (!Updater.isVerifiedDownload(this, File(path))) {
            Toast.makeText(this, "That update file is not trusted. Download it again.", Toast.LENGTH_LONG).show()
            return
        }
        Updater.installApk(this, File(path))
    }

    override fun onPause() {
        handler.removeCallbacks(refresh)
        super.onPause()
    }

    /** The colours of the PC app, plus the accent the user picked. */
    private fun applyLook() {
        val accent = Palette.accent(this)
        val base = Palette.bg(this)
        root.setBackgroundColor(base)
        findViewById<View>(R.id.headerBand)?.background = GradientDrawable().apply {
            cornerRadius = Ui.dp(this@MainActivity, 8).toFloat()
            setColor(mix(accent, 0.11f, base))
            setStroke(Ui.dp(this@MainActivity, 1), mix(accent, 0.30f, base))
        }
        listOf(
            R.id.cardHero,
            R.id.cardDetail,
            R.id.cardHistory,
            R.id.cardActivity,
            R.id.cardNext,
            R.id.usageCard,
            R.id.updateCard,
            R.id.debugCard
        ).forEach { id ->
            findViewById<View>(id)?.background = Ui.cardDrawable(this)
        }
        listOf(
            R.id.headBattery,
            R.id.headDetail,
            R.id.headHistory,
            R.id.headActivity,
            R.id.headNext,
            R.id.headUsage,
            R.id.headUpdate,
            R.id.headDebug
        ).forEach { id ->
            findViewById<TextView>(id)?.setTextColor(accent)
        }
        gauge.accent = accent
        chartView.setAccent(accent)
        pillWatch.setTextColor(if (MonitorService.running) accent else Palette.warn)
        pillWatch.background = pill(if (MonitorService.running) accent else Palette.warn)
        findViewById<TextView>(R.id.btnManageEvents).setTextColor(accent)
        val debugOn = Settings.get(this).debugMode
        debugCard.visibility = if (debugOn) View.VISIBLE else View.GONE
        Ui.applyAccessibility(root, this)
        DebugUi.sync(this, root)
    }

    private fun openDebug(mode: String) {
        startActivity(
            Intent(this, DebugActivity::class.java)
                .putExtra(DebugActivity.EXTRA_MODE, mode)
        )
    }

    private fun pill(colour: Int) = GradientDrawable().apply {
        cornerRadius = Ui.dp(this@MainActivity, 4).toFloat()
        setColor((colour and 0x00FFFFFF) or 0x2E000000)
    }

    /** Mix [colour] into [base]; [amount] 0 keeps the base, 1 gives the colour. */
    private fun mix(colour: Int, amount: Float, base: Int): Int {
        fun part(a: Int, b: Int) = (a * (1f - amount) + b * amount).toInt()
        return Color.rgb(
            part(Color.red(base), Color.red(colour)),
            part(Color.green(base), Color.green(colour)),
            part(Color.blue(base), Color.blue(colour))
        )
    }

    private fun askForNotifications() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        val granted = checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        if (!granted) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
    }

    private fun update() {
        val i = batteryIntent() ?: return
        val level = i.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = i.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
        if (level < 0 || scale <= 0) return
        val pct = (level * 100 / scale).coerceIn(0, 100)
        val plugged = i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0

        gauge.pct = pct
        gauge.charging = plugged
        statusLine.text = if (plugged) "Charging" else "On battery"

        val running = MonitorService.running
        pillWatch.text = if (running) "Watching" else "Stopped"
        watchText.text = if (running) {
            "Watch running. It reads the battery every second."
        } else {
            "The watch is stopped. Open the app again to restart it."
        }
        applyPill(running)

        val voltage = i.getIntExtra(BatteryManager.EXTRA_VOLTAGE, -1)
        statVoltage.text = if (voltage > 0) {
            String.format(Locale.US, "%.2f V", voltage / 1000f)
        } else {
            "-"
        }

        val temp = i.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE)
        statTemp.text = if (temp != Int.MIN_VALUE) "${temp / 10} C" else "-"

        statHealth.text = health(i.getIntExtra(BatteryManager.EXTRA_HEALTH, -1))
        statTech.text = i.getStringExtra(BatteryManager.EXTRA_TECHNOLOGY) ?: "-"
        statPlug.text = pluggedBy(i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0))
        statState.text = state(i.getIntExtra(BatteryManager.EXTRA_STATUS, -1))

        val now = System.currentTimeMillis()
        if (now - lastChart >= 10_000L) {
            lastChart = now
            val samples = History.samples(this)
            chartView.setSamples(samples)
            historyText.text = if (samples.isEmpty()) {
                "No readings yet"
            } else {
                "${samples.size} readings"
            }
            showEvents()
            showNextEvents()
        }
    }

    /** The next three events, with the time they ring. */
    private fun showNextEvents() {
        nextEventsBox.removeAllViews()
        val next = Reminders.next(this, 3)
        if (next.isEmpty()) {
            nextEventsBox.addView(TextView(this).apply {
                text = "No events yet. Press Manage to add one."
                setTextColor(Palette.muted)
                textSize = 12f
                setPadding(0, Ui.dp(this@MainActivity, 6), 0, 0)
            })
            return
        }
        var first = true
        for ((reminder, at) in next) {
            if (!first) nextEventsBox.addView(Ui.divider(this))
            first = false
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = android.view.Gravity.CENTER_VERTICAL
                setPadding(0, Ui.dp(this@MainActivity, 8), 0, Ui.dp(this@MainActivity, 8))
            }
            row.addView(TextView(this).apply {
                text = reminder.name
                setTextColor(Palette.text)
                textSize = 13f
                layoutParams = LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f
                )
            })
            row.addView(TextView(this).apply {
                text = Reminders.whenText(at)
                setTextColor(Palette.muted)
                textSize = 11.5f
            })
            nextEventsBox.addView(row)
        }
    }

    private fun applyPill(running: Boolean) {
        val colour = if (running) Palette.accent(this) else Palette.warn
        pillWatch.setTextColor(colour)
        pillWatch.background = pill(colour)
    }

    private fun showEvents() {
        eventsBox.removeAllViews()
        val list = History.events(this).takeLast(5).reversed()
        if (list.isEmpty()) {
            eventsBox.addView(TextView(this).apply {
                text = "Nothing yet. Plug the charger in or out to start the list."
                setTextColor(Palette.muted)
                textSize = 12f
                setPadding(0, Ui.dp(this@MainActivity, 6), 0, 0)
            })
            return
        }
        val fmt = SimpleDateFormat("HH:mm", Locale.getDefault())
        val accent = Palette.accent(this)
        var first = true
        for (event in list) {
            if (!first) eventsBox.addView(Ui.divider(this))
            first = false
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = android.view.Gravity.CENTER_VERTICAL
                setPadding(0, Ui.dp(this@MainActivity, 8), 0, Ui.dp(this@MainActivity, 8))
            }
            row.addView(TextView(this).apply {
                text = fmt.format(Date(event.ts))
                setTextColor(Palette.muted)
                textSize = 12f
                width = Ui.dp(this@MainActivity, 46)
            })
            row.addView(TextView(this).apply {
                text = event.label
                setTextColor(Palette.text)
                textSize = 13f
                layoutParams = LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f
                )
            })
            event.pct?.let { pct ->
                row.addView(TextView(this).apply {
                    text = "$pct%"
                    setTextColor(accent)
                    textSize = 12f
                })
            }
            eventsBox.addView(row)
        }
    }

    /** The app usage card, hidden unless the setting is on. */
    private fun showUsage() {
        if (!Settings.get(this).usageOn) {
            usageCard.visibility = View.GONE
            return
        }
        usageCard.visibility = View.VISIBLE
        usageToday.removeAllViews()
        usageWeek.removeAllViews()
        if (!Usage.canRead(this)) {
            usageNote.text = "Allow usage access in Settings, App usage, to see this list."
            return
        }
        usageNote.text = "The time each app was in front. Android keeps this record."
        fillUsage(usageToday, Usage.today(this), "Nothing yet today.")
        fillUsage(usageWeek, Usage.week(this), "Nothing yet this week.")
    }

    private fun fillUsage(box: LinearLayout, rows: List<Usage.AppUse>, empty: String) {
        box.removeAllViews()
        if (rows.isEmpty()) {
            box.addView(TextView(this).apply {
                text = empty
                setTextColor(Palette.muted)
                textSize = 12f
                setPadding(0, Ui.dp(this@MainActivity, 6), 0, 0)
            })
            return
        }
        val accent = Palette.accent(this)
        var first = true
        for (row in rows) {
            if (!first) box.addView(Ui.divider(this))
            first = false
            val line = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = android.view.Gravity.CENTER_VERTICAL
                setPadding(0, Ui.dp(this@MainActivity, 8), 0, Ui.dp(this@MainActivity, 8))
            }
            line.addView(TextView(this).apply {
                text = row.name
                setTextColor(Palette.text)
                textSize = 13f
                layoutParams = LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f
                )
            })
            line.addView(TextView(this).apply {
                text = Usage.timeText(row.seconds)
                setTextColor(accent)
                textSize = 12f
            })
            box.addView(line)
        }
    }

    private fun checkForUpdate() {
        val s = Settings.get(this)
        if (!s.updateAuto) return
        val now = System.currentTimeMillis()
        val interval = s.updateIntervalMinutes * 60_000L
        val last = s.updateLastCheck
        if (last > 0L && now - last < interval) return
        // Record the attempt before the network call, so every path keeps the wait.
        s.updateLastCheck = now
        Thread {
            val release = Updater.check(this) ?: return@Thread
            runOnUiThread { showUpdate(release) }
        }.apply { isDaemon = true }.start()
    }

    private fun showUpdate(release: Updater.Release) {
        if (isFinishing || isDestroyed) return
        updateTitle.text = Updater.title(release)
        val facts = mutableListOf("You have ${Updater.currentVersion(this)}")
        Updater.dateText(release.publishedAt).takeIf { it.isNotBlank() }?.let { facts.add(it) }
        Updater.sizeText(release.sizeBytes).takeIf { it.isNotBlank() }?.let { facts.add(it) }
        val preview = Updater.notesPreview(release.notes, 180)
        updateText.text = buildString {
            append(facts.joinToString(" · "))
            if (preview.isNotBlank()) append("\n").append(preview)
            append("\nDownload the APK, then open it to install it.")
        }
        updateCard.visibility = View.VISIBLE
        btnUpdate.text = "Download"
        btnUpdate.setOnClickListener {
            if (release.apk.isBlank()) openLink(release.page) else downloadUpdate(release)
        }
    }

    private fun downloadUpdate(release: Updater.Release) {
        Toast.makeText(this, "Downloading ${release.tag}...", Toast.LENGTH_SHORT).show()
        val app = applicationContext
        Thread {
            val file = Updater.downloadApk(app, release)
            runOnUiThread {
                if (isFinishing || isDestroyed) return@runOnUiThread
                if (file == null) {
                    Toast.makeText(
                        this,
                        Updater.lastError.ifBlank { "Could not download ${release.tag}." },
                        Toast.LENGTH_LONG
                    ).show()
                } else {
                    try {
                        Notifications.ensure(this)
                        getSystemService(android.app.NotificationManager::class.java)?.notify(
                            Notifications.UPDATE_DOWNLOAD_ID,
                            Notifications.updateDownloaded(this, release, file)
                        )
                    } catch (e: Exception) {
                        // The dialog below is still enough.
                    }
                    AlertDialog.Builder(this)
                        .setTitle("Downloaded")
                        .setMessage("The APK is in the download folder. Android asks you to allow the install.")
                        .setPositiveButton("Install") { _, _ -> Updater.installApk(this, file) }
                        .setNegativeButton("Later", null)
                        .show()
                }
            }
        }.apply { isDaemon = true }.start()
    }

    private fun openLink(url: String) {
        if (url.isBlank()) {
            Toast.makeText(this, "No link found for this release.", Toast.LENGTH_LONG).show()
            return
        }
        try {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (e: Exception) {
            Toast.makeText(this, "No app can open this link.", Toast.LENGTH_LONG).show()
        }
    }

    private fun batteryIntent(): Intent? =
        registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))

    private fun health(code: Int) = when (code) {
        BatteryManager.BATTERY_HEALTH_GOOD -> "Good"
        BatteryManager.BATTERY_HEALTH_OVERHEAT -> "Too hot"
        BatteryManager.BATTERY_HEALTH_DEAD -> "Dead"
        BatteryManager.BATTERY_HEALTH_OVER_VOLTAGE -> "Over voltage"
        BatteryManager.BATTERY_HEALTH_COLD -> "Too cold"
        BatteryManager.BATTERY_HEALTH_UNSPECIFIED_FAILURE -> "Failure"
        else -> "Unknown"
    }

    private fun pluggedBy(code: Int) = when (code) {
        BatteryManager.BATTERY_PLUGGED_AC -> "Wall socket"
        BatteryManager.BATTERY_PLUGGED_USB -> "USB"
        BatteryManager.BATTERY_PLUGGED_WIRELESS -> "Wireless"
        8 -> "Dock"
        else -> "Battery"
    }

    private fun state(code: Int) = when (code) {
        BatteryManager.BATTERY_STATUS_CHARGING -> "Charging"
        BatteryManager.BATTERY_STATUS_DISCHARGING -> "On battery"
        BatteryManager.BATTERY_STATUS_NOT_CHARGING -> "Not charging"
        BatteryManager.BATTERY_STATUS_FULL -> "Full"
        else -> "Unknown"
    }
}
