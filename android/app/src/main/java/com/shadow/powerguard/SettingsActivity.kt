package com.shadow.powerguard

import android.content.Intent
import android.graphics.drawable.GradientDrawable
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.text.InputType
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import com.google.android.material.bottomnavigation.BottomNavigationView
import java.io.File

/**
 * Every setting, in cards. A switch or a slider writes at once, so the battery
 * watch picks the change up on its next tick. A text field writes as the user
 * types, and no value can be out of range.
 */
class SettingsActivity : AppCompatActivity() {
    private lateinit var s: Settings
    private lateinit var content: LinearLayout
    private var askedForOverlay = false
    private var askedForUsage = false
    private var askedForDnd = false

    /** The file picker for a custom alarm sound. */
    private val pickSound = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null || !this::s.isInitialized) return@registerForActivityResult
        try {
            contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        } catch (e: Exception) {
            // Some file apps do not give a lasting permission. The sound still
            // plays while Android keeps the file open, which is enough here.
        }
        val name = try {
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
        } catch (e: Exception) {
            null
        }
        s.alarmSoundUri = uri.toString()
        s.alarmSoundName = name ?: "Picked file"
        recreate()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!Integrity.allowed(this)) return
        if (!LockActivity.allowed(this)) return
        setContentView(R.layout.activity_settings)
        s = Settings.get(this)
        content = findViewById(R.id.content)
        Nav.attach(this, findViewById<BottomNavigationView>(R.id.navBar), R.id.nav_settings)
        findViewById<Button>(R.id.btnDone).setOnClickListener {
            startActivity(
                Intent(this, MainActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
            )
            finish()
        }
        build()
        val root = findViewById<View>(R.id.root)
        Ui.applyWindow(this, root)
        DebugUi.sync(this, root)
    }

    override fun onResume() {
        super.onResume()
        // Coming back from the Android permission page: redraw the rows, so
        // the app can show that the permission is now on.
        if (askedForOverlay) {
            askedForOverlay = false
            recreate()
        }
        if (askedForUsage) {
            askedForUsage = false
            recreate()
        }
        if (askedForDnd) {
            askedForDnd = false
            recreate()
        }
    }

    private fun build() {
        addRows(
            "Simple mode",
            listOf(
                Ui.switchRow(
                    this,
                    "Simple mode",
                    "Show only the basic settings, so the app is easy to use and hard to misuse.",
                    s.simpleMode
                ) { s.simpleMode = it; recreate() }
            )
        )
        if (s.simpleMode) {
            levels()
            alarmScreen()
            sound()
            appearance()
            updates()
            debug()
            help()
            tests()
            return
        }
        levels()
        alarmScreen()
        sound()
        quiet()
        bedtime()
        phoneState()
        notice()
        floating()
        watching()
        usage()
        events()
        hooks()
        appearance()
        profiles()
        lock()
        network()
        updates()
        debug()
        help()
        tests()
    }

    private fun profiles() {
        val names = s.profiles
        val active = names.getOrElse(s.activeProfile) { names.first() }
        val rows = mutableListOf<View>()
        rows.add(
            chips(
                "Profile",
                "Switch between profiles. Each profile can keep its own settings when per-profile settings is on.",
                names.map { it to it },
                active
            ) { chosen ->
                val index = names.indexOf(chosen)
                if (index >= 0) {
                    s.activeProfile = index
                    s = Settings.get(this)
                    recreate()
                }
            }
        )
        rows.add(
            Ui.actionRow(this, "Add a profile", "Make a new profile with its own name.", "Add") {
                val input = EditText(this)
                AlertDialog.Builder(this)
                    .setTitle("New profile")
                    .setView(input)
                    .setPositiveButton("Add") { _, _ ->
                        s.addProfile(input.text.toString())
                        recreate()
                    }
                    .setNegativeButton("Cancel", null)
                    .show()
            }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Per-profile settings",
                "Each profile keeps its own levels, sounds and look.",
                s.perProfile
            ) { s.perProfile = it; recreate() }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Lock every profile",
                "The app lock PIN is needed to switch profiles.",
                s.lockAllProfiles
            ) { s.lockAllProfiles = it }
        )
        addCard("Profiles", rows)
    }

    private fun addCard(section: String, rows: List<View>) {
        if (content.childCount > 2) content.addView(Ui.spacer(this, 10))
        val card = Ui.card(this, section)
        rows.forEach { card.addView(it) }
        content.addView(card)
    }

    // ---- sections

    private fun levels() {
        addCard(
            "Battery levels",
            listOf(
                Ui.switchRow(
                    this,
                    "Warning alarm",
                    "At or below this level, while on battery.",
                    s.warnOn
                ) { s.warnOn = it },
                Ui.sliderRow(this, "Warning level", null, 1, 100, s.warnLevel, "%") { v ->
                    s.warnLevel = v
                    if (s.critLevel > s.warnLevel) s.critLevel = s.warnLevel
                },
                Ui.switchRow(
                    this,
                    "Critical alarm",
                    "The loud one, with the red screen.",
                    s.critOn
                ) { s.critOn = it },
                Ui.sliderRow(this, "Critical level", null, 1, 100, s.critLevel, "%") { v ->
                    s.critLevel = v
                    if (s.warnLevel < s.critLevel) s.warnLevel = s.critLevel
                },
                Ui.switchRow(
                    this,
                    "Fully charged alarm",
                    "While the charger is in, at or above this level.",
                    s.fullOn
                ) { s.fullOn = it },
                Ui.sliderRow(this, "Full level", null, 50, 100, s.fullLevel, "%") { v ->
                    s.fullLevel = v
                }
            )
        )
    }

    private fun alarmScreen() {
        val rows = mutableListOf<View>()
        rows.add(
            chips(
                "Alert style",
                "How an alert appears. Tests still open the screen when notification only is chosen.",
                listOf(
                    "fullscreen" to "Full screen",
                    "window" to "Big window",
                    "corner" to "Corner card",
                    "notification" to "Notification only"
                ),
                s.alertMode
            ) { s.alertMode = it; recreate() }
        )
        if (s.alertMode == "corner") {
            rows.add(
                chips(
                    "Corner position",
                    "Where the small alert card sits.",
                    listOf(
                        "top_left" to "Top left",
                        "top_right" to "Top right",
                        "bottom_left" to "Bottom left",
                        "bottom_right" to "Bottom right"
                    ),
                    s.alertCorner
                ) { s.alertCorner = it; recreate() }
            )
        }
        if (s.alertMode == "window") {
            rows.add(
                chips(
                    "Window position",
                    "Where the big alert window sits on the screen.",
                    listOf(
                        "center" to "Centre",
                        "top" to "Top",
                        "bottom" to "Bottom",
                        "top_left" to "Top left",
                        "top_right" to "Top right",
                        "middle_left" to "Mid left",
                        "middle_right" to "Mid right",
                        "bottom_left" to "Bottom left",
                        "bottom_right" to "Bottom right"
                    ),
                    s.alertPosition
                ) { s.alertPosition = it; recreate() }
            )
        }
        if (s.alertMode != "notification") {
            rows.add(
                Ui.sliderRow(
                    this,
                    "Alert width",
                    "For the big window and corner card, as a share of the screen width.",
                    40,
                    100,
                    s.alertWidthPct,
                    "%"
                ) { s.alertWidthPct = it }
            )
            rows.add(
                Ui.sliderRow(
                    this,
                    "Alert text size",
                    "Makes every line and button on the alert bigger or smaller.",
                    70,
                    180,
                    s.alertTextPct,
                    "%"
                ) { s.alertTextPct = it }
            )
        }
        if (s.alertMode == "window" || s.alertMode == "corner") {
            rows.add(
                Ui.sliderRow(
                    this,
                    "Corner rounding",
                    "Round the corners of the alert card.",
                    0,
                    40,
                    s.alertRadius,
                    " dp"
                ) { s.alertRadius = it }
            )
        }
        if (s.alertMode == "window") {
            rows.add(
                Ui.switchRow(
                    this,
                    "Dim behind the window",
                    "Make the rest of the screen darker while the big window is open.",
                    s.alertDimBehind
                ) { s.alertDimBehind = it }
            )
        }
        rows.add(
            Ui.switchRow(
                this,
                "Show the battery reading",
                "Show the battery percent chip on the alert screen.",
                s.alertShowReading
            ) { s.alertShowReading = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Show the hint text",
                "Show the line under the buttons that explains how the alert ends.",
                s.alertShowHint
            ) { s.alertShowHint = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Only a Dismiss button",
                "No snooze button on the alarm screen.",
                s.dismissOnly
            ) { s.dismissOnly = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "No buttons on the critical alarm",
                "Only the charger or a higher level ends it.",
                s.noButtonCritical
            ) { s.noButtonCritical = it }
        )
        rows.add(
            Ui.textRow(
                this,
                "Snooze buttons",
                "Up to three, in minutes, for example 5,10,20.",
                s.snoozeText
            ) { s.snoozeText = it }
        )
        rows.add(
            Ui.numberRow(
                this,
                "Most snoozes",
                "0 means no limit.",
                s.maxSnoozes
            ) { s.maxSnoozes = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Shorter snoozes",
                "Each snooze gives one minute less.",
                s.shrinkSnooze
            ) { s.shrinkSnooze = it }
        )
        addRows("Alarm screen", rows)
    }

    private fun sound() {
        val rows = mutableListOf<View>()
        rows.add(
            Ui.switchRow(
                this,
                "Alarm sound",
                "Loops until the alarm ends. Tests always play sound and vibration.",
                s.soundOn
            ) { s.soundOn = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Vibrate",
                "A long buzz, then a pause, then again.",
                s.vibrateOn
            ) { s.vibrateOn = it }
        )
        rows.add(
            Ui.actionRow(
                this,
                "Alarm sound",
                soundLabel(),
                "Choose"
            ) { chooseSound() }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Speak alerts out loud",
                "Read the alert text with the phone's text-to-speech engine.",
                s.speakAlerts
            ) { s.speakAlerts = it; recreate() }
        )
        if (s.speakAlerts) {
            rows.add(
                Ui.inputRow(
                    this,
                    "Spoken text",
                    "Use {headline} for the alert title and {percent} for the battery level.",
                    s.spokenTemplate
                ) { s.spokenTemplate = it }
            )
            rows.add(
                Ui.actionRow(
                    this,
                    "Alert voice",
                    "The installed Android voice that reads alerts.",
                    Speech.voiceLabel(this)
                ) { chooseVoice() }
            )
            rows.add(
                chips(
                    "Voice style",
                    "Changes speed and pitch. Each style sounds different even with one phone voice.",
                    Speech.styles.map { it.id to it.name },
                    s.voiceStyle
                ) { s.voiceStyle = it; recreate() }
            )
            rows.add(
                Ui.actionRow(
                    this,
                    "Test the voice",
                    "Speaks the current text now, even in quiet hours.",
                    "Speak"
                ) {
                    val sample = s.spokenTemplate
                        .ifBlank { "{headline}. Battery is at {percent} percent." }
                        .replace("{headline}", "Test alert")
                        .replace("{percent}", "50")
                    Speech.speak(this, sample)
                }
            )
        }
        addRows("Sound and speech", rows)
    }

    private fun quiet() {
        addRows(
            "Quiet hours",
            listOf(
                Ui.switchRow(
                    this,
                    "Use quiet hours",
                    "A window on the phone's local time.",
                    s.quietOn
                ) { s.quietOn = it },
                Ui.timeRow(
                    this,
                    "Start time",
                    "The window may cross midnight.",
                    s.quietStart,
                    s.quietStartMinute
                ) { h, m ->
                    s.quietStart = h
                    s.quietStartMinute = m
                },
                Ui.timeRow(
                    this,
                    "End time",
                    "The window may cross midnight.",
                    s.quietEnd,
                    s.quietEndMinute
                ) { h, m ->
                    s.quietEnd = h
                    s.quietEndMinute = m
                },
                daysRow(
                    "Days",
                    "A window that crosses midnight belongs to the day it starts.",
                    s.quietDays
                ) { s.quietDays = it },
                Ui.switchRow(
                    this,
                    "All day",
                    "Ignore the start and end time on the days above.",
                    s.quietAllDay
                ) { s.quietAllDay = it },
                Ui.switchRow(
                    this,
                    "No alerts at all",
                    "Stops every alarm, screen, sound, vibration, floating alert, webhook, event and update notice. It overrides the critical alarm.",
                    s.quietNoAlerts
                ) { s.quietNoAlerts = it },
                Ui.switchRow(
                    this,
                    "Critical alarm ignores quiet hours",
                    "Only in screen-only mode. No alerts at all wins.",
                    s.criticalIgnoresQuiet
                ) { s.criticalIgnoresQuiet = it },
                Ui.info(
                    this,
                    "All day ignores the start and end time. Screen-only mode shows new alarms without sound or vibration. The window follows the phone's time zone."
                )
            )
        )
    }

    private fun bedtime() {
        addRows(
            "Bedtime mode",
            listOf(
                Ui.switchRow(
                    this,
                    "Use bedtime mode",
                    "No alert at all during this window.",
                    s.bedtimeOn
                ) { s.bedtimeOn = it },
                Ui.timeRow(
                    this,
                    "Start time",
                    "Bedtime may cross midnight.",
                    s.bedtimeStart,
                    s.bedtimeStartMinute
                ) { h, m ->
                    s.bedtimeStart = h
                    s.bedtimeStartMinute = m
                },
                Ui.timeRow(
                    this,
                    "End time",
                    "The window may cross midnight.",
                    s.bedtimeEnd,
                    s.bedtimeEndMinute
                ) { h, m ->
                    s.bedtimeEnd = h
                    s.bedtimeEndMinute = m
                },
                daysRow(
                    "Days",
                    "A window that crosses midnight belongs to the day it starts.",
                    s.bedtimeDays
                ) { s.bedtimeDays = it },
                Ui.switchRow(
                    this,
                    "Alert when bedtime starts",
                    "One notification at the start. It is blocked by the phone state settings below.",
                    s.bedtimeAlertAtStart
                ) { s.bedtimeAlertAtStart = it },
                Ui.info(
                    this,
                    "Bedtime mode stops battery alarms, events, sounds, vibration, floating alerts, webhooks and update notices, including the critical alarm. The start notice is the only alert, and only if you turn it on."
                )
            )
        )
    }

    private fun phoneState() {
        val rows = mutableListOf<View>(
            Ui.switchRow(
                this,
                "No alerts in Do Not Disturb",
                if (s.skipDnd && !PhoneState.canReadDnd(this)) {
                    "On, but Android access is needed. Press Allow below."
                } else {
                    "Stops when Android is in Priority, Alarms-only or Total silence."
                },
                s.skipDnd
            ) { on ->
                s.skipDnd = on
                recreate()
            },
            Ui.switchRow(
                this,
                "No alerts when the phone is silent",
                "Only the Silent ringer mode. Vibrate is not silent.",
                s.skipSilent
            ) { s.skipSilent = it }
        )
        if (s.skipDnd && !PhoneState.canReadDnd(this)) {
            rows.add(
                Ui.actionRow(
                    this,
                    "Do Not Disturb access",
                    "Android must allow Titanium Guard to read the Do Not Disturb state.",
                    "Allow"
                ) { openDndAccess() }
            )
        }
        rows.add(
            Ui.info(
                this,
                "These apply to battery alarms, events, webhooks and the bedtime start notice. Test buttons and the update test always bypass them. Do Not Disturb access is needed only for the first switch."
            )
        )
        addCard("Phone state", rows)
    }

    private fun notice() {
        val rows = mutableListOf<View>()
        rows.add(
            Ui.switchRow(
                this,
                "Not charging warning",
                "Warn if plugged in but the battery isn't rising.",
                s.notChargingOn
            ) { s.notChargingOn = it }
        )
        if (s.notChargingOn) {
            rows.add(
                Ui.numberRow(
                    this,
                    "Check after (minutes)",
                    "Minimum 2 minutes, maximum 120 minutes.",
                    s.notChargingMinutes
                ) { s.notChargingMinutes = it }
            )
        }
        rows.add(
            Ui.switchRow(
                this,
                "Fast drain warning",
                "Warn if the battery drains unusually fast.",
                s.fastDrainOn
            ) { s.fastDrainOn = it; recreate() }
        )
        if (s.fastDrainOn) {
            rows.add(
                Ui.decimalRow(
                    this,
                    "Warn when draining (times usual)",
                    "Minimum 1.1x, maximum 4.0x. For example 1.5x warns at half again the usual drain.",
                    s.fastDrainMult
                ) { s.fastDrainMult = it }
            )
        }
        rows.add(
            Ui.switchRow(
                this,
                "Charging guard",
                "Remind me when charging reaches a set level.",
                s.chargeGuardOn
            ) { s.chargeGuardOn = it; recreate() }
        )
        if (s.chargeGuardOn) {
            rows.add(
                Ui.numberRow(
                    this,
                    "Remind at (%)",
                    "Type any level from 40% to 100%. The default is 80%.",
                    s.chargeGuardPct
                ) { s.chargeGuardPct = it }
            )
            rows.add(
                chips(
                    "Quick charging levels",
                    "Pick a common level, or type your own above.",
                    listOf(
                        "60" to "60%",
                        "70" to "70%",
                        "80" to "80%",
                        "90" to "90%"
                    ),
                    s.chargeGuardPct.toString()
                ) { s.chargeGuardPct = it.toInt(); recreate() }
            )
        }
        addRows("Not charging, fast drain and charging guard", rows)
    }

    private fun floating() {
        val rows = mutableListOf<View>(
            Ui.switchRow(
                this,
                "Floating alert on top",
                "A small card that stays over other apps.",
                s.overlayOn
            ) { on ->
                s.overlayOn = on
                if (on) askForOverlay()
            }
        )
        if (!Overlay.canDraw(this)) {
            rows.add(
                Ui.actionRow(
                    this,
                    "Permission",
                    "Android must allow \"Display over other apps\".",
                    "Allow"
                ) { askForOverlay() }
            )
        }
        rows.add(
            Ui.numberRow(
                this,
                "Close after",
                "In seconds. 0 keeps the alert until the alarm ends.",
                s.overlaySeconds
            ) { s.overlaySeconds = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Put it at the bottom",
                "Off puts it near the top of the screen.",
                s.overlayBottom
            ) { s.overlayBottom = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Only the critical alarm",
                "Off: every alert floats.",
                s.overlayCriticalOnly
            ) { s.overlayCriticalOnly = it }
        )
        rows.add(
            Ui.actionRow(
                this,
                "Test the floating alert",
                "It closes after six seconds and bypasses quiet hours, bedtime, Do Not Disturb and Silent mode.",
                "Show"
            ) {
                if (!Overlay.canDraw(this)) {
                    askForOverlay()
                } else {
                    Overlay.test(this, s.overlayBottom, s.alertCorner)
                }
            }
        )
        addCard("Floating alert", rows)
    }

    private fun watching() {
        addRows(
            "Watching",
            listOf(
                Ui.switchRow(
                    this,
                    "Check every second",
                    "Off reads the battery every five seconds, which saves power.",
                    s.tickFast
                ) { s.tickFast = it },
                Ui.switchRow(
                    this,
                    "Start after a restart",
                    "The watch returns when the phone starts again.",
                    s.startOnBoot
                ) { s.startOnBoot = it },
                Ui.switchRow(
                    this,
                    "Tamper protection",
                    "Checks the app files and signing certificate again while the app runs. If they change, it stops the app and shows the safety warning. Android still lets the user stop or uninstall the app.",
                    s.tamperProtection
                ) { s.tamperProtection = it }
            )
        )
    }

    private fun usage() {
        val rows = mutableListOf<View>(
            Ui.switchRow(
                this,
                "Track app usage",
                "Shows the time each app was in front today and over seven days. It does not limit or lock other apps.",
                s.usageOn
            ) { on ->
                s.usageOn = on
                if (on && !Usage.canRead(this)) {
                    askedForUsage = true
                    Usage.openSettings(this)
                }
            }
        )
        if (s.usageOn && !Usage.canRead(this)) {
            rows.add(
                Ui.actionRow(
                    this,
                    "Usage access",
                    "Android must allow \"Usage access\" for Titanium Guard.",
                    "Allow"
                ) {
                    askedForUsage = true
                    Usage.openSettings(this)
                }
            )
        }
        rows.add(
            Ui.info(
                this,
                "Android keeps this record. Titanium Guard only reads it while this setting is on. This is a list only: no app limits and no lock for other apps. The Titanium Guard app lock stays as it is."
            )
        )
        addCard("App usage", rows)
    }

    private fun hooks() {
        addRows(
            "Webhooks",
            listOf(
                Ui.switchRow(
                    this,
                    "Send alarms to webhooks",
                    "Discord, Slack or your own server.",
                    s.webhookOn
                ) { s.webhookOn = it },
                Ui.textRow(
                    this,
                    "Addresses",
                    "One address per line.",
                    s.webhookUrls
                ) { s.webhookUrls = it },
                Ui.actionRow(
                    this,
                    "Test message",
                    "It goes to the addresses above and bypasses quiet hours, bedtime, Do Not Disturb and Silent mode.",
                    "Send"
                ) {
                    Webhook.send(this, "Titanium Guard test message")
                    Toast.makeText(
                        this,
                        "Passed to the webhook addresses.",
                        Toast.LENGTH_SHORT
                    ).show()
                }
            )
        )
    }

    private fun appearance() {
        val rows = mutableListOf<View>()
        rows.add(
            chips(
                "Theme",
                "Blue is the default and matches the PC app.",
                listOf(
                    "blue" to "Blue",
                    "dark" to "Dark",
                    "light" to "Light",
                    "black" to "Black",
                    "custom" to "Custom"
                ),
                s.themePreset
            ) { s.themePreset = it; recreate() }
        )
        if (s.themePreset == "custom") {
            rows.add(
                Ui.inputRow(this, "Background colour", "Hex, for example #0D1826", s.customBg) {
                    s.customBg = it
                    Palette.refresh(this)
                }
            )
            rows.add(
                Ui.inputRow(this, "Card colour", "Hex, for example #162232", s.customCard) {
                    s.customCard = it
                    Palette.refresh(this)
                }
            )
        }
        rows.add(
            chips(
                "Accent colour",
                "Buttons, the gauge and the chart use it.",
                listOf(
                    "blue" to "Blue",
                    "cyan" to "Cyan",
                    "teal" to "Teal",
                    "green" to "Green",
                    "lime" to "Lime",
                    "amber" to "Amber",
                    "orange" to "Orange",
                    "red" to "Red",
                    "rose" to "Rose",
                    "pink" to "Pink",
                    "violet" to "Violet",
                    "custom" to "Custom"
                ),
                s.accent
            ) { s.accent = it; recreate() }
        )
        if (s.accent == "custom") {
            rows.add(
                Ui.inputRow(this, "Custom accent colour", "Hex, for example #60CDFF", s.customAccent) {
                    s.customAccent = it
                    Palette.refresh(this)
                }
            )
        }
        rows.add(
            chips(
                "Font",
                "The text face used across the app.",
                listOf(
                    "system" to "System",
                    "ubuntu" to "Ubuntu Light",
                    "atkinson" to "Atkinson",
                    "lato" to "Lato",
                    "fira" to "Fira Sans",
                    "ptsans" to "PT Sans",
                    "serif" to "Serif",
                    "mono" to "Mono"
                ),
                if (s.dyslexicFont) "opendyslexic" else s.fontChoice
            ) { s.fontChoice = it; s.dyslexicFont = false; recreate() }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Dyslexia-friendly text",
                "OpenDyslexic with wider spacing and larger text.",
                s.dyslexicFont
            ) { s.dyslexicFont = it; recreate() }
        )
        rows.add(
            Ui.switchRow(
                this,
                "High contrast",
                "Near-black background with bright, thick outlines.",
                s.highContrast
            ) { s.highContrast = it; recreate() }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Reduced motion",
                "Turn off animations and smooth transitions.",
                s.reduceMotion
            ) { s.reduceMotion = it; recreate() }
        )
        addCard("Theme custom", rows)
    }

    private fun updates() {
        val rows = mutableListOf<View>()
        rows.add(
            Ui.info(
                this,
                "Android cannot install an app by itself. Titanium Guard downloads the APK, then you open it to install it."
            )
        )
        rows.add(
            Ui.numberRow(
                this,
                "Check every (minutes)",
                "Minimum 60 minutes, maximum 1440 minutes (24 hours).",
                s.updateIntervalMinutes
            ) { s.updateIntervalMinutes = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Check for updates automatically",
                "Reads the newest release from GitHub.",
                s.updateAuto
            ) { s.updateAuto = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Beta channel (pre-release builds)",
                "Off: normal releases only. On: beta and pre-release builds are included.",
                s.updatePrerelease
            ) { s.updatePrerelease = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Download dev beta updates",
                "Include dev builds and pre-releases. A GitHub token can be kept on this phone for a private repository.",
                s.updateDevBeta
            ) { s.updateDevBeta = it; recreate() }
        )
        if (s.updateDevBeta) {
            rows.add(
                Ui.inputRow(
                    this,
                    "GitHub repository",
                    "owner/repo or a full GitHub link, for example shadow-srpc/Titanium.",
                    s.updateRepo
                ) { s.updateRepo = it }
            )
            rows.add(
                Ui.inputRow(
                    this,
                    "GitHub token (private repository)",
                    "Kept on this phone only and sent only to GitHub. Leave empty for public builds.",
                    s.githubToken,
                    secret = true
                ) { s.githubToken = it }
            )
        }
        rows.add(
            Ui.switchRow(
                this,
                "Download a fix without a notice or a window",
                "Download fixes quietly in the background. You install the downloaded APK yourself.",
                s.silentFixUpdates
            ) { s.silentFixUpdates = it; recreate() }
        )
        if (s.silentFixUpdates) {
            rows.add(
                Ui.switchRow(this, "Automatically download bug fixes", "Fixes for the current version.", s.silentFixBugs) {
                    s.silentFixBugs = it
                }
            )
            rows.add(
                Ui.switchRow(this, "Automatically download beta fixes", "Fixes in beta releases.", s.silentFixBetas) {
                    s.silentFixBetas = it
                }
            )
            rows.add(
                Ui.switchRow(this, "Automatically download dev fixes", "Dev beta fixes when Download dev beta updates is on.", s.silentFixDev) {
                    s.silentFixDev = it
                }
            )
        }
        rows.add(
            Ui.switchRow(
                this,
                "Download updates automatically",
                "Download a new APK when an update is found. You install it yourself.",
                s.updateAutoDownload
            ) { s.updateAutoDownload = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Show a short notice when an update is found",
                "Post a notification when a new version is found.",
                s.updateAnnounce
            ) { s.updateAnnounce = it }
        )
        rows.add(
            Ui.switchRow(
                this,
                "Announce an available update with an alarm",
                "Open the blue update alert screen, like on Windows.",
                s.updateAlarm
            ) { s.updateAlarm = it; recreate() }
        )
        if (s.updateAlarm) {
            rows.add(
                Ui.switchRow(this, "Play the alarm sound", "Play a sound with the update alarm.", s.updateAlarmSound) {
                    s.updateAlarmSound = it
                }
            )
            rows.add(
                Ui.switchRow(this, "Also speak the update out loud", "Read the update message out loud with the alert voice.", s.updateSpeak) {
                    s.updateSpeak = it
                }
            )
            rows.add(
                Ui.actionRow(
                    this,
                    "Test the update alarm",
                    "Shows the blue update alarm now. It bypasses quiet hours, bedtime, Do Not Disturb and Silent mode.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST_UPDATE) }
            )
        }
        rows.add(
            Ui.actionRow(
                this,
                "Check for updates now",
                "Reads the newest release from GitHub and lets you download the APK.",
                "Check"
            ) { checkNow() }
        )
        rows.add(
            Ui.numberRow(
                this,
                "Message check (minutes)",
                "How often message.md, message.txt and the command file are checked.",
                s.messageCheckMinutes
            ) { s.messageCheckMinutes = it }
        )
        rows.add(
            Ui.numberRow(
                this,
                "Keep logs (hours)",
                "How long the debug log is kept.",
                s.logKeepHours
            ) { s.logKeepHours = it }
        )
        rows.add(
            Ui.info(
                this,
                "You have version ${Updater.currentVersion(this)} on Android ${Build.VERSION.RELEASE}."
            )
        )
        val history = Updater.installedHistory(this)
        if (history.isNotEmpty()) {
            rows.add(Ui.info(this, "Earlier versions on this phone"))
            for (item in history.asReversed()) {
                val whenText = if (item.installedAt > 0) " on ${Updater.dateText(item.installedAt)}" else ""
                rows.add(
                    Ui.actionRow(
                        this,
                        "Version ${item.version}",
                        "Installed$whenText. Download this APK to install it again.",
                        "Download"
                    ) { downloadOld(item.tag) }
                )
            }
        }
        addCard("Updates", rows)
    }

    private fun debug() {
        val rows = mutableListOf<View>()
        rows.add(
            Ui.actionRow(
                this,
                "Debug mode",
                "Show a red DEBUG MODE banner at the top of the app and allow the raw data viewer.",
                if (s.debugMode) "Turn off" else "Turn on"
            ) {
                s.debugMode = !s.debugMode
                recreate()
            }
        )
        rows.add(
            Ui.actionRow(
                this,
                "Raw data",
                "Read the app's data files as stored on the phone. Encrypted files stay encrypted.",
                "View"
            ) {
                if (!s.debugMode) {
                    Toast.makeText(this, "Turn on Debug mode first.", Toast.LENGTH_SHORT).show()
                } else {
                    startActivity(
                        Intent(this, DebugActivity::class.java)
                            .putExtra(DebugActivity.EXTRA_MODE, DebugActivity.MODE_DATA)
                    )
                }
            }
        )
        rows.add(
            Ui.actionRow(
                this,
                "Raw folders and files",
                "Browse the app's private folders and files. Tap a file to read its raw contents.",
                "Browse"
            ) {
                if (!s.debugMode) {
                    Toast.makeText(this, "Turn on Debug mode first.", Toast.LENGTH_SHORT).show()
                } else {
                    startActivity(
                        Intent(this, DebugActivity::class.java)
                            .putExtra(DebugActivity.EXTRA_MODE, DebugActivity.MODE_FILES)
                    )
                }
            }
        )
        addCard("Debug", rows)
    }

    private fun help() {
        val rows = mutableListOf<View>()
        rows.add(
            Ui.switchRow(
                this,
                "Automatically report bugs",
                "If Titanium Guard crashes, save a bug report with the last log lines. It is sent with your GitHub token when one is set, or opened on GitHub for you to send.",
                s.autoReportBugs
            ) { s.autoReportBugs = it }
        )
        rows.add(
            Ui.actionRow(
                this,
                "Report a bug / Suggest an idea",
                "Open a public GitHub issue with the app version, phone details and the last log lines. Do not write passwords or private details.",
                "Open"
            ) { askReport() }
        )
        addCard("Help and feedback", rows)
    }

    private fun askReport() {
        AlertDialog.Builder(this)
            .setTitle("Report a bug or suggest an idea")
            .setItems(arrayOf("Report a bug", "Suggest an idea")) { _, which ->
                val kind = if (which == 0) Report.BUG_TITLE else Report.SUGGESTION_TITLE
                val input = EditText(this).apply {
                    hint = if (which == 0) "What went wrong?" else "What would you like to see?"
                    setTextColor(Palette.text)
                    setHintTextColor(Palette.muted)
                    inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
                    minLines = 4
                }
                val attach = android.widget.CheckBox(this).apply {
                    text = "Attach the last 120 log lines"
                    isChecked = true
                    setTextColor(Palette.text)
                }
                val column = LinearLayout(this).apply {
                    orientation = LinearLayout.VERTICAL
                    setPadding(
                        Ui.dp(this@SettingsActivity, 22),
                        Ui.dp(this@SettingsActivity, 8),
                        Ui.dp(this@SettingsActivity, 22),
                        0
                    )
                    addView(input)
                    addView(attach)
                }
                AlertDialog.Builder(this)
                    .setTitle(kind)
                    .setMessage("This opens a public GitHub issue page. Anyone can read it.")
                    .setView(column)
                    .setPositiveButton("Open GitHub") { _, _ ->
                        val text = input.text.toString().trim()
                        if (text.isEmpty()) {
                            Toast.makeText(this, "Write a few words first.", Toast.LENGTH_SHORT).show()
                            return@setPositiveButton
                        }
                        if (s.offlineOn) {
                            Toast.makeText(this, "Offline mode is on, so no issue can be opened.", Toast.LENGTH_LONG).show()
                            return@setPositiveButton
                        }
                        val body = Report.reportBody(this, kind, text, attach.isChecked)
                        val title = "Titanium Guard $kind: " + text.lineSequence().firstOrNull().orEmpty().take(60)
                        if (!Report.openIssue(this, title, body)) {
                            Toast.makeText(this, "No browser could open the GitHub issue page.", Toast.LENGTH_LONG).show()
                        }
                    }
                    .setNegativeButton("Cancel", null)
                    .show()
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun tests() {
        addCard(
            "Alarm tests",
            listOf(
                Ui.actionRow(
                    this,
                    "Test the critical alarm",
                    "Opens the loud critical alarm screen. Nothing is wrong with the battery.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST) },
                Ui.actionRow(
                    this,
                    "Test warning",
                    "Shows a test low battery warning. Nothing is wrong with the battery.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST_WARNING) },
                Ui.actionRow(
                    this,
                    "Test fully charged alarm",
                    "Shows the green fully charged alarm screen.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST_FULL) },
                Ui.actionRow(
                    this,
                    "Test not charging warning",
                    "Shows the not charging warning screen.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST_NOT_CHARGING) },
                Ui.actionRow(
                    this,
                    "Test fast drain warning",
                    "Shows the fast drain warning screen.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST_FAST_DRAIN) },
                Ui.actionRow(
                    this,
                    "Test charging guard",
                    "Shows the charging guard reminder screen.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST_CHARGE_GUARD) },
                Ui.actionRow(
                    this,
                    "Test the update alarm",
                    "Shows the blue update alarm screen.",
                    "Test"
                ) { startTest(MonitorService.ACTION_TEST_UPDATE) },
                Ui.info(
                    this,
                    "Every test bypasses quiet hours, bedtime mode, Do Not Disturb and Silent mode. It also plays sound, vibration and speech so you can check them."
                )
            )
        )
    }

    private fun startTest(action: String) {
        // Tests are never blocked: no quiet hours, bedtime, DND or Silent check.
        MonitorService.send(this, action)
    }

    /** Fetch an earlier release's APK so the user can install it. */
    private fun downloadOld(tag: String) {
        Toast.makeText(this, "Looking for $tag...", Toast.LENGTH_SHORT).show()
        val app = applicationContext
        Thread {
            val release = Updater.releaseByTag(app, tag)
            val file = release?.let { Updater.downloadApk(app, it) }
            runOnUiThread {
                if (isFinishing) return@runOnUiThread
                if (file == null) {
                    Toast.makeText(
                        this,
                        Updater.lastError.ifBlank { "Could not download $tag." },
                        Toast.LENGTH_LONG
                    ).show()
                } else {
                    offerInstall(file, release)
                }
            }
        }.start()
    }

    private fun offerInstall(file: File, release: Updater.Release?) {
        try {
            Notifications.ensure(this)
            getSystemService(android.app.NotificationManager::class.java)?.notify(
                Notifications.UPDATE_DOWNLOAD_ID,
                Notifications.updateDownloaded(this, release ?: Updater.Release("", "Titanium Guard", "", "", "", 0L, 0L, false), file)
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

    private fun downloadRelease(release: Updater.Release) {
        if (release.apk.isBlank()) {
            Toast.makeText(this, "This release has no APK file.", Toast.LENGTH_LONG).show()
            return
        }
        Toast.makeText(this, "Downloading ${release.tag}...", Toast.LENGTH_SHORT).show()
        val app = applicationContext
        Thread {
            val file = Updater.downloadApk(app, release)
            runOnUiThread {
                if (isFinishing) return@runOnUiThread
                if (file == null) {
                    Toast.makeText(
                        this,
                        Updater.lastError.ifBlank { "Could not download ${release.tag}." },
                        Toast.LENGTH_LONG
                    ).show()
                } else {
                    offerInstall(file, release)
                }
            }
        }.apply { isDaemon = true }.start()
    }

    private fun addRows(section: String, rows: List<View>) {
        addCard(section, rows)
    }

    /** A row of small buttons, with the chosen one filled in the accent colour. */
    private fun chips(
        head: String,
        note: String?,
        options: List<Pair<String, String>>,
        current: String,
        onPick: (String) -> Unit
    ): LinearLayout {
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, Ui.dp(this@SettingsActivity, 12), 0, Ui.dp(this@SettingsActivity, 12))
        }
        column.addView(TextView(this).apply {
            text = head
            setTextColor(Palette.text)
            textSize = 14f
        })
        if (!note.isNullOrBlank()) {
            column.addView(TextView(this).apply {
                text = note
                setTextColor(Palette.muted)
                textSize = 11.5f
                setPadding(0, Ui.dp(this@SettingsActivity, 3), 0, 0)
            })
        }

        // Three buttons per row keeps every label on one line. Six buttons on
        // one row squeezed the text into one letter per line.
        for (chunk in options.chunked(3)) {
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(0, Ui.dp(this@SettingsActivity, 8), 0, 0)
            }
            for ((key, label) in chunk) {
                val chosen = key == current
                row.addView(Button(this).apply {
                    text = label
                    textSize = 12f
                    isAllCaps = false
                    maxLines = 1
                    isSingleLine = true
                    includeFontPadding = false
                    setTextColor(if (chosen) Palette.onPrimary else Palette.text)
                    background = GradientDrawable().apply {
                        cornerRadius = Ui.dp(this@SettingsActivity, 4).toFloat()
                        if (chosen) {
                            setColor(Palette.accent(this@SettingsActivity))
                        } else {
                            setColor(Palette.low)
                            setStroke(Ui.dp(this@SettingsActivity, 1), Palette.line)
                        }
                    }
                    stateListAnimator = null
                    minHeight = 0
                    minimumHeight = 0
                    setPadding(
                        Ui.dp(this@SettingsActivity, 4),
                        Ui.dp(this@SettingsActivity, 8),
                        Ui.dp(this@SettingsActivity, 4),
                        Ui.dp(this@SettingsActivity, 8)
                    )
                    layoutParams = LinearLayout.LayoutParams(
                        0,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                        1f
                    ).apply { marginEnd = Ui.dp(this@SettingsActivity, 6) }
                    setOnClickListener { onPick(key) }
                })
            }
            column.addView(row)
        }
        return column
    }

    /** Seven day buttons. The chosen days write on every tap. */
    private fun daysRow(
        head: String,
        note: String?,
        current: List<Boolean>,
        onChange: (List<Boolean>) -> Unit
    ): LinearLayout {
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, Ui.dp(this@SettingsActivity, 12), 0, Ui.dp(this@SettingsActivity, 12))
        }
        column.addView(TextView(this).apply {
            text = head
            setTextColor(Palette.text)
            textSize = 14f
        })
        if (!note.isNullOrBlank()) {
            column.addView(TextView(this).apply {
                text = note
                setTextColor(Palette.muted)
                textSize = 11.5f
                setPadding(0, Ui.dp(this@SettingsActivity, 3), 0, 0)
            })
        }

        val chosen = current.toMutableList()
        while (chosen.size < 7) chosen.add(true)
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(0, Ui.dp(this@SettingsActivity, 10), 0, 0)
        }
        val summary = TextView(this).apply {
            text = "Selected: " + Days.label(chosen)
            setTextColor(Palette.muted)
            textSize = 11.5f
            setPadding(0, Ui.dp(this@SettingsActivity, 7), 0, 0)
        }
        val buttons = mutableListOf<Button>()

        fun paint() {
            buttons.forEachIndexed { i, button ->
                val on = chosen.getOrElse(i) { true }
                button.setTextColor(if (on) Palette.onPrimary else Palette.text)
                button.background = GradientDrawable().apply {
                    cornerRadius = Ui.dp(this@SettingsActivity, 4).toFloat()
                    if (on) {
                        setColor(Palette.accent(this@SettingsActivity))
                    } else {
                        setColor(Palette.low)
                        setStroke(Ui.dp(this@SettingsActivity, 1), Palette.line)
                    }
                }
            }
        }

        for (i in 0 until 7) {
            val button = Button(this).apply {
                text = Days.labels[i]
                textSize = 10.5f
                isAllCaps = false
                stateListAnimator = null
                minHeight = 0
                minimumHeight = 0
                minWidth = 0
                minimumWidth = 0
                setPadding(
                    Ui.dp(this@SettingsActivity, 3),
                    Ui.dp(this@SettingsActivity, 8),
                    Ui.dp(this@SettingsActivity, 3),
                    Ui.dp(this@SettingsActivity, 8)
                )
                layoutParams = LinearLayout.LayoutParams(
                    0,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    1f
                ).apply { marginEnd = Ui.dp(this@SettingsActivity, 3) }
                setOnClickListener {
                    chosen[i] = !chosen.getOrElse(i) { true }
                    onChange(chosen.toList())
                    summary.text = "Selected: " + Days.label(chosen)
                    paint()
                }
            }
            buttons.add(button)
            row.addView(button)
        }
        paint()
        column.addView(row)
        column.addView(summary)
        return column
    }

    /** "Phone alarm (default)", a tone title, or the picked file name. */
    private fun soundLabel(): String {
        if (s.alarmSoundUri.isNotBlank()) {
            return "Your file: " + s.alarmSoundName.ifBlank { "picked file" }
        }
        BuiltInAlarms.idFrom(s.alarmTone)?.let { id ->
            return "Built-in: " + BuiltInAlarms.byId(id).name
        }
        return when (s.alarmTone) {
            "ringtone" -> "Phone ringtone"
            "notification" -> "Notification tone"
            else -> "Phone alarm (default)"
        }
    }

    /** Pick an installed text-to-speech voice, or keep the phone default. */
    private fun chooseVoice() {
        Speech.prepare(this) { voices ->
            if (isFinishing || isDestroyed) return@prepare
            val labels = mutableListOf("Phone default")
            labels.addAll(voices)
            AlertDialog.Builder(this)
                .setTitle("Alert voice")
                .setItems(labels.toTypedArray()) { _, which ->
                    s.alertVoice = if (which == 0) "" else labels[which]
                    recreate()
                }
                .setNegativeButton("Cancel", null)
                .show()
        }
    }

    /** The built-in alarm tones on this phone, and a file picker for an MP3. */
    private fun chooseSound() {
        val labels = mutableListOf("Phone alarm (default)", "Phone ringtone", "Notification tone")
        val values = mutableListOf("alarm", "ringtone", "notification")
        for (preset in BuiltInAlarms.presets) {
            labels.add("Built-in: ${preset.name}")
            values.add("builtin:${preset.id}")
        }
        try {
            val manager = RingtoneManager(this)
            manager.setType(RingtoneManager.TYPE_ALARM)
            val cursor = manager.cursor
            while (cursor.moveToNext()) {
                val title = cursor.getString(RingtoneManager.TITLE_COLUMN_INDEX)
                val uri = manager.getRingtoneUri(cursor.position)?.toString() ?: continue
                labels.add(title)
                values.add(uri)
            }
            cursor.close()
        } catch (e: Exception) {
            // No ringtone list on this phone. The three choices above still work.
        }
        labels.add("Pick an MP3 file")

        AlertDialog.Builder(this)
            .setTitle("Alarm sound")
            .setItems(labels.toTypedArray()) { _, which ->
                if (which == labels.size - 1) {
                    pickSound.launch(arrayOf("audio/*"))
                    return@setItems
                }
                val value = values[which]
                if (value == "alarm" || value == "ringtone" || value == "notification" ||
                    value.startsWith("builtin:")
                ) {
                    s.alarmSoundUri = ""
                    s.alarmSoundName = ""
                    s.alarmTone = value
                } else {
                    s.alarmSoundUri = value
                    s.alarmSoundName = labels[which]
                }
                recreate()
            }
            .show()
    }

    private fun events() {
        val on = Reminders.all(this).count { it.enabled }
        addRows(
            "Events",
            listOf(
                Ui.actionRow(
                    this,
                    "Calendar events",
                    "$on switched on. A notification at the time of each one.",
                    "Manage"
                ) { startActivity(Intent(this, RemindersActivity::class.java)) }
            )
        )
    }

    private fun lock() {
        val on = Vault.isLockOn(this)
        val rows = mutableListOf<View>(
            Ui.switchRow(
                this,
                "App lock",
                "A PIN of 4 digits or more. The history and the events are encrypted.",
                on
            ) { want -> if (want) askNewPin() else askPinToTurnOff() }
        )
        if (on) {
            rows.add(
                Ui.actionRow(this, "Lock now", "Ask for the PIN again.", "Lock") {
                    Vault.lock()
                    startActivity(Intent(this, LockActivity::class.java))
                    // Close every PowerGuard screen, so the lock screen is the
                    // only one left in the task.
                    finishAffinity()
                }
            )
        }
        rows.add(
            Ui.info(
                this,
                if (on) {
                    "The PIN cannot be recovered. A wrong PIN leaves the data closed."
                } else {
                    "With the lock off, the files are plain text in the app's own folder."
                }
            )
        )
        addCard("App lock", rows)
    }

    private fun network() {
        addRows(
            "Network",
            listOf(
                Ui.switchRow(
                    this,
                    "Offline mode",
                    "No update check and no webhooks. Nothing leaves the phone.",
                    s.offlineOn
                ) { s.offlineOn = it; recreate() }
            )
        )
    }

    private fun askNewPin() {
        val first = EditText(this).apply {
            hint = "New PIN, 4 digits or more"
            inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD
            setTextColor(Palette.text)
        }
        val second = EditText(this).apply {
            hint = "The PIN again"
            inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD
            setTextColor(Palette.text)
        }
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(Ui.dp(this@SettingsActivity, 22), 0, Ui.dp(this@SettingsActivity, 22), 0)
            addView(first)
            addView(second)
        }
        AlertDialog.Builder(this)
            .setTitle("Set the PIN")
            .setMessage("The PIN encrypts the battery history, the activity list and the events. It cannot be recovered.")
            .setView(column)
            .setPositiveButton("Set") { _, _ ->
                val one = first.text.toString()
                val two = second.text.toString()
                when {
                    one.length < 4 -> {
                        Toast.makeText(this, "Use 4 digits or more.", Toast.LENGTH_LONG).show()
                        recreate()
                    }
                    one != two -> {
                        Toast.makeText(this, "The two PINs are not the same.", Toast.LENGTH_LONG).show()
                        recreate()
                    }
                    else -> {
                        if (Vault.setPin(this, one)) {
                            encryptFiles()
                        } else {
                            Toast.makeText(
                                this,
                                Vault.lastError.ifBlank { "The app lock could not be set." },
                                Toast.LENGTH_LONG
                            ).show()
                        }
                        recreate()
                    }
                }
            }
            .setNegativeButton("Cancel") { _, _ -> recreate() }
            .show()
    }

    private fun askPinToTurnOff() {
        val pin = EditText(this).apply {
            hint = "PIN"
            inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD
            setTextColor(Palette.text)
        }
        AlertDialog.Builder(this)
            .setTitle("Turn the lock off?")
            .setMessage("The files are saved as plain text again.")
            .setView(pin)
            .setPositiveButton("Turn off") { _, _ ->
                if (Vault.unlock(this, pin.text.toString())) {
                    val plain = DATA_FILES.map { name ->
                        val file = File(filesDir, name)
                        name to Vault.read(this, file)
                    }
                    Vault.clear(this)
                    plain.forEach { (name, text) ->
                        if (text != null) File(filesDir, name).writeText(text)
                    }
                    Toast.makeText(this, "The lock is off.", Toast.LENGTH_SHORT).show()
                } else {
                    Toast.makeText(
                        this,
                        Vault.lastError.ifBlank { "That PIN is not right." },
                        Toast.LENGTH_LONG
                    ).show()
                }
                recreate()
            }
            .setNegativeButton("Cancel") { _, _ -> recreate() }
            .show()
    }

    /** Encrypt the files that are still plain, now that a PIN is set. */
    private fun encryptFiles() {
        for (name in DATA_FILES) {
            val file = File(filesDir, name)
            if (!file.isFile || Vault.isEncrypted(file)) continue
            val text = try {
                file.readText()
            } catch (e: Exception) {
                null
            } ?: continue
            Vault.write(this, file, text)
        }
    }

    /** Android's page for Do Not Disturb access, which is needed to read the state. */
    private fun openDndAccess() {
        try {
            askedForDnd = true
            startActivity(
                Intent(android.provider.Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS)
            )
        } catch (e: Exception) {
            askedForDnd = false
            Toast.makeText(
                this,
                "Open Android settings, Notifications, Do Not Disturb access, Titanium Guard.",
                Toast.LENGTH_LONG
            ).show()
        }
    }

    private fun askForOverlay() {
        if (Overlay.canDraw(this)) return
        try {
            askedForOverlay = true
            startActivity(
                Intent(
                    android.provider.Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                    Uri.parse("package:$packageName")
                )
            )
        } catch (e: Exception) {
            Toast.makeText(
                this,
                "Open Android settings, Apps, Titanium Guard, Display over other apps.",
                Toast.LENGTH_LONG
            ).show()
        }
    }

    private fun checkNow() {
        Toast.makeText(this, "Checking GitHub", Toast.LENGTH_SHORT).show()
        Settings.get(this).updateLastCheck = System.currentTimeMillis()
        Thread {
            val release = Updater.check(this)
            runOnUiThread {
                if (isFinishing) return@runOnUiThread
                val now = Updater.currentVersion(this)
                if (release == null) {
                    val why = Updater.lastError.ifBlank {
                        "You have version $now, so there is nothing newer."
                    }
                    AlertDialog.Builder(this)
                        .setTitle(if (Updater.lastRateLimited) "GitHub is busy" else "No update found")
                        .setMessage(why)
                        .setPositiveButton("OK", null)
                        .show()
                } else {
                    val facts = mutableListOf("You have $now")
                    Updater.dateText(release.publishedAt).takeIf { it.isNotBlank() }
                        ?.let { facts.add("Published $it") }
                    Updater.sizeText(release.sizeBytes).takeIf { it.isNotBlank() }
                        ?.let { facts.add(it) }
                    val notes = Updater.notesPreview(release.notes, 1400)
                    AlertDialog.Builder(this)
                        .setTitle(Updater.title(release))
                        .setMessage(
                            facts.joinToString(" · ") + "\n\n" +
                                (notes.ifBlank { "This release has no notes." }) +
                                "\n\nDownload the APK, then open it to install it."
                        )
                        .setPositiveButton("Download") { _, _ -> downloadRelease(release) }
                        .setNegativeButton("Later", null)
                        .show()
                }
            }
        }.apply { isDaemon = true }.start()
    }

    private companion object {
        val DATA_FILES = listOf("history.json", "events.json", "reminders.json")
    }
}
