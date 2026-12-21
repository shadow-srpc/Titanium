package com.shadow.powerguard

import android.app.Activity
import android.graphics.Color
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView

/**
 * The visible mark of debug mode. A red bar sits at the very top of each main
 * screen while debug mode is on, so raw data can never be mistaken for normal
 * app screens.
 */
object DebugUi {
    private const val TAG = "powerguard_debug_banner"
    const val BANNER_COLOR = 0xFFC81010.toInt()

    fun sync(activity: Activity, root: View) {
        if (root !is ViewGroup) return
        root.findViewWithTag<View>(TAG)?.let { root.removeView(it) }
        if (!Settings.get(activity).debugMode) return
        val pad = Ui.dp(activity, 7)
        val banner = TextView(activity).apply {
            tag = TAG
            text = "DEBUG MODE"
            setTextColor(Color.WHITE)
            setBackgroundColor(BANNER_COLOR)
            gravity = Gravity.CENTER
            typeface = Typeface.DEFAULT_BOLD
            textSize = 13f
            letterSpacing = 0.08f
            setPadding(pad, pad, pad, pad)
        }
        root.addView(
            banner,
            0,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        )
    }
}
