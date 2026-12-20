package com.shadow.powerguard

import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.widget.LinearLayout
import android.widget.TextView

/**
 * The small alert that stays on top of other apps. It can sit in a chosen
 * corner and it shows for tests even when quiet rules would block a real alert.
 */
object Overlay {
    private const val TAG = "PowerGuard"

    private var manager: WindowManager? = null
    private var view: View? = null
    private var params: WindowManager.LayoutParams? = null
    private var titleView: TextView? = null
    private var bodyView: TextView? = null

    private val handler = Handler(Looper.getMainLooper())
    private val hideTask = Runnable { hide() }

    fun canDraw(context: Context): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.M ||
            android.provider.Settings.canDrawOverlays(context)

    fun showing(): Boolean = view != null

    fun show(
        context: Context,
        kind: AlertKind,
        pct: Int?,
        seconds: Int,
        bottom: Boolean,
        corner: String = ""
    ) {
        if (!canDraw(context)) {
            Log.i(TAG, "no overlay permission, so the alert stays a notification")
            return
        }
        val app = context.applicationContext
        Palette.refresh(app)
        hide()
        try {
            val wm = app.getSystemService(Context.WINDOW_SERVICE) as WindowManager
            val margin = Ui.dp(app, 16)
            val layout = WindowManager.LayoutParams(
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT
            ).apply {
                if (corner.isNotBlank()) {
                    gravity = when (corner) {
                        "top_left" -> Gravity.TOP or Gravity.START
                        "top_right" -> Gravity.TOP or Gravity.END
                        "bottom_left" -> Gravity.BOTTOM or Gravity.START
                        else -> Gravity.BOTTOM or Gravity.END
                    }
                    x = margin
                    y = margin
                } else {
                    gravity = if (bottom) {
                        Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
                    } else {
                        Gravity.TOP or Gravity.CENTER_HORIZONTAL
                    }
                    y = Ui.dp(app, if (bottom) 96 else 48)
                }
            }
            val card = build(app, kind, pct, layout, wm)
            wm.addView(card, layout)
            manager = wm
            view = card
            params = layout
            if (seconds >= 0) handler.postDelayed(hideTask, seconds * 1000L)
        } catch (e: Exception) {
            Log.w(TAG, "the floating alert did not open: ${e.message}")
            hide()
        }
    }

    fun update(pct: Int, plugged: Boolean) {
        val text = bodyView ?: return
        text.text = "$pct% battery" + if (plugged) ", charging" else ", on battery"
    }

    fun hide() {
        handler.removeCallbacks(hideTask)
        val wm = manager
        val card = view
        view = null
        manager = null
        params = null
        titleView = null
        bodyView = null
        if (wm != null && card != null) {
            try {
                wm.removeView(card)
            } catch (e: Exception) {
                // Already gone.
            }
        }
    }

    private fun build(
        context: Context,
        kind: AlertKind,
        pct: Int?,
        layout: WindowManager.LayoutParams,
        wm: WindowManager
    ): LinearLayout {
        val tone = when (kind) {
            AlertKind.CRITICAL -> Palette.alertCritical
            AlertKind.WARNING, AlertKind.NOT_CHARGING, AlertKind.FAST_DRAIN,
            AlertKind.CHARGE_GUARD -> Palette.alertWarning
            AlertKind.FULL -> Palette.alertFull
            AlertKind.UPDATE -> Palette.alertUpdate
        }
        val accent = 0xFFFFFFFF.toInt()

        val card = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            background = GradientDrawable().apply {
                cornerRadius = Ui.dp(context, 8).toFloat()
                setColor(tone)
            }
            setPadding(
                Ui.dp(context, 16),
                Ui.dp(context, 12),
                Ui.dp(context, 16),
                Ui.dp(context, 12)
            )
            minimumWidth = Ui.dp(context, 230)
            elevation = Ui.dp(context, 8).toFloat()
        }

        val top = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }

        val dot = View(context).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(accent)
            }
            layoutParams = LinearLayout.LayoutParams(Ui.dp(context, 9), Ui.dp(context, 9)).apply {
                marginEnd = Ui.dp(context, 8)
            }
        }
        top.addView(dot)

        val title = TextView(context).apply {
            text = kind.headline
            setTextColor(0xFFFFFFFF.toInt())
            textSize = 13f
            typeface = Typeface.DEFAULT_BOLD
            layoutParams = LinearLayout.LayoutParams(
                0,
                LinearLayout.LayoutParams.WRAP_CONTENT,
                1f
            )
        }
        top.addView(title)

        val close = TextView(context).apply {
            text = "\u00D7"
            setTextColor(0xD9FFFFFF.toInt())
            textSize = 18f
            setPadding(Ui.dp(context, 12), 0, 0, 0)
            setOnClickListener { hide() }
        }
        top.addView(close)
        card.addView(top)

        val body = TextView(context).apply {
            text = if (pct == null) "Test alert" else "$pct% battery"
            setTextColor(0xD9FFFFFF.toInt())
            textSize = 12.5f
            setPadding(0, Ui.dp(context, 4), 0, 0)
        }
        card.addView(body)

        titleView = title
        bodyView = body

        var downX = 0f
        var downY = 0f
        var startX = 0
        var startY = 0
        var moved = false
        card.setOnTouchListener { _, event ->
            when (event.action) {
                MotionEvent.ACTION_DOWN -> {
                    downX = event.rawX
                    downY = event.rawY
                    startX = layout.x
                    startY = layout.y
                    moved = false
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = (event.rawX - downX).toInt()
                    val dy = (event.rawY - downY).toInt()
                    if (kotlin.math.abs(dx) > Ui.dp(context, 6) ||
                        kotlin.math.abs(dy) > Ui.dp(context, 6)
                    ) {
                        moved = true
                    }
                    layout.x = startX + dx
                    layout.y = startY + dy
                    try {
                        wm.updateViewLayout(card, layout)
                    } catch (e: Exception) {
                        // The window went away.
                    }
                    true
                }
                MotionEvent.ACTION_UP -> {
                    if (!moved) openApp(context)
                    true
                }
                else -> false
            }
        }
        card.setOnClickListener { openApp(context) }
        return card
    }

    private fun openApp(context: Context) {
        try {
            context.startActivity(
                Intent(context, MainActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            )
        } catch (e: Exception) {
            Log.i(TAG, "the app did not open from the alert: ${e.message}")
        }
    }

    /** A short test alert, so the user can see where it lands. */
    fun test(context: Context, bottom: Boolean, corner: String = "") {
        show(context, AlertKind.CRITICAL, null, seconds = 6, bottom = bottom, corner = corner)
    }
}
