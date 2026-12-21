package com.shadow.powerguard

import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** The full-screen repository message. OK records it and closes the screen. */
class MessageActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!Integrity.allowed(this)) return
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
        val pending = MessageSystem.pending(this)
        if (pending == null) {
            finish()
            return
        }
        Palette.refresh(this)
        val bg = Palette.bgColor
        val card = Palette.cardColor
        val accent = Palette.accentColor
        val textColor = Palette.text
        val muted = Palette.muted

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(bg)
            setPadding(Ui.dp(this@MessageActivity, 22), Ui.dp(this@MessageActivity, 28),
                Ui.dp(this@MessageActivity, 22), Ui.dp(this@MessageActivity, 22))
            gravity = Gravity.CENTER_HORIZONTAL
        }
        root.addView(TextView(this).apply {
            text = "MESSAGE"
            setTextColor(accent)
            textSize = 12f
            letterSpacing = 0.12f
            typeface = android.graphics.Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
        })
        root.addView(TextView(this).apply {
            text = buildString {
                append(pending.file)
                append(" · ")
                append("github.com/shadow-srpc/Titanium")
                pending.at?.let {
                    append(" · ")
                    append(SimpleDateFormat("d MMM yyyy HH:mm", Locale.UK).format(Date(it)))
                }
            }
            setTextColor(muted)
            textSize = 11.5f
            gravity = Gravity.CENTER
            setPadding(0, Ui.dp(this@MessageActivity, 6), 0, Ui.dp(this@MessageActivity, 12))
        })

        val body = TextView(this).apply {
            text = pending.text
            setTextColor(textColor)
            textSize = 16f
            setLineSpacing(Ui.dp(this@MessageActivity, 4).toFloat(), 1f)
            setPadding(Ui.dp(this@MessageActivity, 16), Ui.dp(this@MessageActivity, 16),
                Ui.dp(this@MessageActivity, 16), Ui.dp(this@MessageActivity, 16))
            background = GradientDrawable().apply {
                cornerRadius = Ui.dp(this@MessageActivity, 8).toFloat()
                setColor(card)
                setStroke(Ui.dp(this@MessageActivity, 1), Palette.cardLine)
            }
        }
        val scroll = ScrollView(this).apply {
            isFillViewport = true
            addView(body)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f
            )
        }
        root.addView(scroll)

        root.addView(Button(this).apply {
            text = "OK"
            textSize = 14f
            isAllCaps = false
            typeface = android.graphics.Typeface.DEFAULT_BOLD
            setTextColor(Palette.onPrimary)
            background = GradientDrawable().apply {
                cornerRadius = Ui.dp(this@MessageActivity, 4).toFloat()
                setColor(accent)
            }
            stateListAnimator = null
            minHeight = Ui.dp(this@MessageActivity, 46).coerceAtLeast(Ui.dp(this@MessageActivity, 46))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = Ui.dp(this@MessageActivity, 14) }
            setOnClickListener {
                MessageSystem.ack(this@MessageActivity)
                finish()
            }
        })

        setContentView(root)
        Ui.applyAccessibility(root, this)
    }

    @Deprecated("OK is the only way to close a message")
    override fun onBackPressed() {
        // Do not close the message with Back. OK records it.
    }
}
