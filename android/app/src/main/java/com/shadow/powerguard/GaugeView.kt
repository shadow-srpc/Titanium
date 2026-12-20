package com.shadow.powerguard

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.util.AttributeSet
import android.view.View
import kotlin.math.min

/**
 * The battery level as a flat ring, with the number in the middle. The ring
 * takes the accent colour, and turns amber or red as the level falls.
 */
class GaugeView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : View(context, attrs) {

    private val density = resources.displayMetrics.density

    var pct: Int = 0
        set(value) {
            field = value.coerceIn(0, 100)
            invalidate()
        }

    var charging: Boolean = false
        set(value) {
            field = value
            invalidate()
        }

    var accent: Int = Color.parseColor("#60CDFF")
        set(value) {
            field = value
            invalidate()
        }

    private val track = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 11f * density
        strokeCap = Paint.Cap.ROUND
        color = 0xFF3A3A3A.toInt()
    }

    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 11f * density
        strokeCap = Paint.Cap.ROUND
    }

    private val big = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        typeface = Typeface.DEFAULT_BOLD
        textSize = 38f * density
        color = 0xFFFFFFFF.toInt()
    }

    private val small = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        textSize = 10.5f * density
        color = 0xFFAAAAAA.toInt()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val pad = 16f * density
        val size = min(width, height).toFloat() - pad * 2
        if (size <= 0f) return
        val rect = RectF(pad, pad, pad + size, pad + size)

        canvas.drawArc(rect, START, SWEEP, false, track)

        ring.color = when {
            pct <= 15 -> 0xFFF87171.toInt()
            pct <= 35 -> 0xFFFBBF24.toInt()
            else -> accent
        }
        canvas.drawArc(rect, START, SWEEP * pct / 100f, false, ring)

        val cx = width / 2f
        val cy = height / 2f
        canvas.drawText("$pct%", cx, cy + big.textSize * 0.34f, big)
        canvas.drawText(
            if (charging) "charging" else "on battery",
            cx,
            cy + big.textSize * 0.34f + small.textSize * 1.75f,
            small
        )
    }

    private companion object {
        const val START = 135f
        const val SWEEP = 270f
    }
}
