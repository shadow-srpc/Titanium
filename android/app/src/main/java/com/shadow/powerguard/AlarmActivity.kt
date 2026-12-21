package com.shadow.powerguard

import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import java.util.Locale

/**
 * The alarm screen. It shows over the lock screen and turns the screen on. The
 * alert mode setting makes it full screen, a large window, a corner card or
 * notification only. Size, position, text scale, rounding, dim and text size
 * can all be changed. A manual test always opens the screen and never obeys
 * quiet hours, bedtime, Do Not Disturb or Silent mode.
 */
class AlarmActivity : AppCompatActivity() {
    private val handler = Handler(Looper.getMainLooper())
    private lateinit var settings: Settings

    private lateinit var root: ScrollView
    private lateinit var content: LinearLayout
    private lateinit var titleView: TextView
    private lateinit var messageView: TextView
    private lateinit var info: TextView
    private lateinit var buttons: LinearLayout
    private lateinit var hint: TextView

    private var shownKind: AlertKind? = null
    private var cornerMode = false
    private var windowMode = false
    private var floatingMode = false

    private val refresh = object : Runnable {
        override fun run() {
            val kind = AlarmBus.kind
            if (kind == null) {
                finish()
                return
            }
            if (kind != shownKind) {
                shownKind = kind
                paint(kind)
                addButtons(kind)
            }
            showReading()
            handler.postDelayed(this, 500L)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!Integrity.allowed(this)) return
        settings = Settings.get(this)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        } else {
            @Suppress("DEPRECATION")
            window.addFlags(
                WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or
                    WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON
            )
        }
        setContentView(R.layout.activity_alarm)
        root = findViewById(R.id.alarmRoot)
        content = findViewById(R.id.alarmContent)
        titleView = findViewById(R.id.alarmTitle)
        messageView = findViewById(R.id.alarmMessage)
        info = findViewById(R.id.alarmInfo)
        buttons = findViewById(R.id.alarmButtons)
        hint = findViewById(R.id.alarmHint)

        val kind = AlarmBus.kind
        if (kind == null) {
            finish()
            return
        }
        configureWindowMode()
        applyTextScale()
        shownKind = kind
        paint(kind)
        addButtons(kind)
        showReading()
        handler.postDelayed(refresh, 500L)
    }

    private fun configureWindowMode() {
        val mode = if (AlarmBus.test && settings.alertMode == "notification") {
            "fullscreen"
        } else {
            settings.alertMode
        }
        cornerMode = mode == "corner"
        windowMode = mode == "window"
        floatingMode = cornerMode || windowMode
        if (!floatingMode) return

        val lp = window.attributes
        val screenW = resources.displayMetrics.widthPixels
        val screenH = resources.displayMetrics.heightPixels
        val margin = Ui.dp(this, 16)
        val maxWidth = (screenW - margin * 2).coerceAtLeast(Ui.dp(this, 180))
        val minWidth = Ui.dp(this, 220).coerceAtMost(maxWidth)
        val width = (screenW * settings.alertWidthPct / 100)
            .coerceIn(minWidth, maxWidth)

        lp.width = width
        lp.height = WindowManager.LayoutParams.WRAP_CONTENT
        lp.x = 0
        lp.y = 0
        if (cornerMode) {
            lp.gravity = when (settings.alertCorner) {
                "top_left" -> Gravity.TOP or Gravity.START
                "top_right" -> Gravity.TOP or Gravity.END
                "bottom_left" -> Gravity.BOTTOM or Gravity.START
                else -> Gravity.BOTTOM or Gravity.END
            }
            lp.x = margin
            lp.y = margin
        } else {
            when (settings.alertPosition) {
                "top" -> {
                    lp.gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
                    lp.y = margin
                }
                "bottom" -> {
                    lp.gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
                    lp.y = margin
                }
                "top_left" -> {
                    lp.gravity = Gravity.TOP or Gravity.START
                    lp.x = margin
                    lp.y = margin
                }
                "top_right" -> {
                    lp.gravity = Gravity.TOP or Gravity.END
                    lp.x = margin
                    lp.y = margin
                }
                "middle_left" -> {
                    lp.gravity = Gravity.CENTER_VERTICAL or Gravity.START
                    lp.x = margin
                }
                "middle_right" -> {
                    lp.gravity = Gravity.CENTER_VERTICAL or Gravity.END
                    lp.x = margin
                }
                "bottom_left" -> {
                    lp.gravity = Gravity.BOTTOM or Gravity.START
                    lp.x = margin
                    lp.y = margin
                }
                "bottom_right" -> {
                    lp.gravity = Gravity.BOTTOM or Gravity.END
                    lp.x = margin
                    lp.y = margin
                }
                else -> lp.gravity = Gravity.CENTER
            }
        }
        window.attributes = lp
        window.setLayout(width, lp.height)
        window.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
        window.decorView.setBackgroundColor(Color.TRANSPARENT)
        window.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
        if (settings.alertDimBehind && windowMode) {
            window.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
            val attrs = window.attributes
            attrs.dimAmount = 0.55f
            window.attributes = attrs
        }
        content.setPadding(
            Ui.dp(this, if (windowMode) 22 else 18),
            Ui.dp(this, if (windowMode) 22 else 18),
            Ui.dp(this, if (windowMode) 22 else 18),
            Ui.dp(this, if (windowMode) 22 else 18)
        )
    }

    private fun applyTextScale() {
        val scale = settings.alertTextPct / 100f
        titleView.textSize = (if (floatingMode) 25f else 36f) * scale
        messageView.textSize = (if (floatingMode) 14f else 16f) * scale
        info.textSize = (if (floatingMode) 12.5f else 14f) * scale
        hint.textSize = (if (floatingMode) 11.5f else 12f) * scale
    }

    override fun onDestroy() {
        handler.removeCallbacks(refresh)
        super.onDestroy()
    }

    @Deprecated("The alarm ends when the battery state changes")
    override fun onBackPressed() {
        if (AlarmBus.test) MonitorService.send(this, MonitorService.ACTION_STOP_ALARM)
    }

    private fun tone(kind: AlertKind): Int = when (kind) {
        AlertKind.CRITICAL -> Palette.alertCritical
        AlertKind.WARNING, AlertKind.NOT_CHARGING, AlertKind.FAST_DRAIN, AlertKind.CHARGE_GUARD ->
            Palette.alertWarning
        AlertKind.FULL -> Palette.alertFull
        AlertKind.UPDATE -> Palette.alertUpdate
    }

    private fun paint(kind: AlertKind) {
        val colour = tone(kind)
        window.decorView.setBackgroundColor(colour)
        root.setBackgroundColor(colour)
        content.setBackgroundColor(colour)
        if (floatingMode) {
            val shape = GradientDrawable().apply {
                cornerRadius = Ui.dp(this@AlarmActivity, settings.alertRadius).toFloat()
                setColor(colour)
            }
            root.background = shape
            content.background = null
            window.decorView.setBackgroundColor(Color.TRANSPARENT)
        }
        titleView.text = kind.headline
        messageView.text = when (kind) {
            AlertKind.NOT_CHARGING ->
                "Plugged in, but the battery isn't charging. Check the cable or adapter."
            AlertKind.FULL -> "Fully charged. You can unplug now."
            AlertKind.FAST_DRAIN ->
                String.format(
                    Locale.US,
                    "The battery is draining %.1f times faster than usual.",
                    settings.fastDrainMult
                )
            AlertKind.CHARGE_GUARD ->
                "Battery reached ${settings.chargeGuardPct}%. Unplug the charger to reduce wear."
            AlertKind.WARNING ->
                "Battery is at or below ${settings.warnLevel}%. Charge the device soon."
            AlertKind.UPDATE ->
                "A new version of Titanium Guard is available. Open Settings, Updates to download it."
            else -> "Charge the device now."
        }
        info.visibility = if (settings.alertShowReading) View.VISIBLE else View.GONE
        hint.visibility = if (settings.alertShowHint) View.VISIBLE else View.GONE
        hint.text = when {
            AlarmBus.test -> "This is a test alarm. It bypasses quiet hours, bedtime, Do Not Disturb and Silent mode."
            kind == AlertKind.NOT_CHARGING -> "This notice goes away when the charger changes."
            kind == AlertKind.FULL -> "This alarm ends when you unplug the charger."
            kind == AlertKind.FAST_DRAIN || kind == AlertKind.CHARGE_GUARD ->
                "Press OK to close this notice."
            kind == AlertKind.UPDATE -> "Press OK to close this notice."
            kind == AlertKind.CRITICAL && settings.noButtonCritical ->
                "Plug in the charger, or let the battery go above ${settings.critLevel}%, to stop this."
            else -> "The alarm ends when the charger goes in, or when the battery leaves this level."
        }
    }

    private fun showReading() {
        if (!settings.alertShowReading) return
        val b = battery() ?: return
        info.text = "${b.pct}% battery" + if (b.plugged) ", charging" else ", on battery"
    }

    private fun addButtons(kind: AlertKind) {
        buttons.removeAllViews()

        if (AlarmBus.test) {
            buttons.addView(button("Stop test") {
                MonitorService.send(this, MonitorService.ACTION_STOP_ALARM)
                finish()
            })
            return
        }

        if (kind == AlertKind.NOT_CHARGING || kind == AlertKind.FAST_DRAIN ||
            kind == AlertKind.CHARGE_GUARD || kind == AlertKind.UPDATE
        ) {
            buttons.addView(button("OK") {
                MonitorService.send(this, MonitorService.ACTION_STOP_ALARM)
                finish()
            })
            return
        }

        if (kind == AlertKind.CRITICAL && settings.noButtonCritical) {
            return
        }

        if (settings.dismissOnly) {
            buttons.addView(button("Dismiss") {
                MonitorService.send(this, MonitorService.ACTION_DISMISS)
                finish()
            })
            return
        }

        if (settings.maxSnoozes > 0 && AlarmBus.snoozesUsed >= settings.maxSnoozes) {
            val label = TextView(this).apply {
                text = "No snoozes left."
                setTextColor(Color.WHITE)
                textSize = 15f * settings.alertTextPct / 100f
                gravity = Gravity.CENTER
            }
            buttons.addView(label)
            return
        }

        for (base in settings.snoozes()) {
            val mins = if (settings.shrinkSnooze) {
                (base - AlarmBus.snoozesUsed).coerceAtLeast(1)
            } else {
                base
            }
            buttons.addView(button("Snooze $mins min") {
                MonitorService.send(this, MonitorService.ACTION_SNOOZE)
                finish()
            })
        }
    }

    private fun button(label: String, onClick: () -> Unit): Button {
        val b = Button(this)
        b.text = label
        b.textSize = 14f * settings.alertTextPct / 100f
        b.isAllCaps = false
        b.setTextColor(Color.BLACK)
        b.background = GradientDrawable().apply {
            setColor(Color.WHITE)
            cornerRadius = Ui.dp(this@AlarmActivity, 4).toFloat()
        }
        b.stateListAnimator = null
        b.minHeight = Ui.dp(this, 44)
        b.minimumHeight = Ui.dp(this, 44)
        b.setPadding(Ui.dp(this, 16), 0, Ui.dp(this, 16), 0)
        val params = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        )
        params.marginEnd = Ui.dp(this, 8)
        b.layoutParams = params
        b.setOnClickListener { onClick() }
        return b
    }

    private fun battery(): Battery? {
        val i = registerReceiver(null, android.content.IntentFilter(android.content.Intent.ACTION_BATTERY_CHANGED))
            ?: return null
        val level = i.getIntExtra(android.os.BatteryManager.EXTRA_LEVEL, -1)
        val scale = i.getIntExtra(android.os.BatteryManager.EXTRA_SCALE, 100)
        if (level < 0 || scale <= 0) return null
        return Battery(
            level * 100 / scale,
            i.getIntExtra(android.os.BatteryManager.EXTRA_PLUGGED, 0) != 0
        )
    }
}
