package com.shadow.powerguard

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.util.AttributeSet
import android.view.View
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * The last 24 hours as one flat line and tint, drawn by hand so the app
 * carries no chart library. The line goes from left (oldest reading) to right
 * (newest reading), with the level on the vertical axis.
 */
class ChartView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : View(context, attrs) {

    private var samples: List<Sample> = emptyList()
    private val density = resources.displayMetrics.density

    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2f * density
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        color = Color.parseColor("#60CDFF")
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val dot = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val grid = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = density
        color = 0xFF3A3A3A.toInt()
    }
    private val label = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = 0xFFAAAAAA.toInt()
        textSize = 10f * density
    }

    fun setSamples(list: List<Sample>) {
        samples = list
        invalidate()
    }

    /** The colour of the line and of the flat tint under it. */
    fun setAccent(colour: Int) {
        line.color = colour
        fill.color = Color.argb(38, Color.red(colour), Color.green(colour), Color.blue(colour))
        dot.color = colour
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val left = 32f * density
        val right = width - 6f * density
        val top = 8f * density
        val bottom = height - 18f * density
        if (right <= left || bottom <= top) return

        for (pct in intArrayOf(0, 25, 50, 75, 100)) {
            val y = yOf(pct, top, bottom)
            canvas.drawLine(left, y, right, y, grid)
            canvas.drawText("$pct", 2f * density, y + 3f * density, label)
        }

        if (samples.isEmpty()) {
            canvas.drawText("No history yet", left + 6f * density, (top + bottom) / 2f, label)
            return
        }

        val minTs = samples.first().ts
        val maxTs = samples.last().ts
        val span = (maxTs - minTs).coerceAtLeast(1L)

        val path = Path()
        val area = Path()
        samples.forEachIndexed { i, sample ->
            val x = left + (right - left) * ((sample.ts - minTs).toFloat() / span.toFloat())
            val y = yOf(sample.pct, top, bottom)
            if (i == 0) {
                path.moveTo(x, y)
                area.moveTo(x, bottom)
                area.lineTo(x, y)
            } else {
                path.lineTo(x, y)
                area.lineTo(x, y)
            }
        }
        area.lineTo(right, bottom)
        area.close()

        fill.color = Color.argb(38, Color.red(line.color), Color.green(line.color), Color.blue(line.color))
        canvas.drawPath(area, fill)
        canvas.drawPath(path, line)

        val last = samples.last()
        val lx = left + (right - left) * ((last.ts - minTs).toFloat() / span.toFloat())
        dot.color = line.color
        canvas.drawCircle(lx, yOf(last.pct, top, bottom), 2.8f * density, dot)

        val fmt = SimpleDateFormat("HH:mm", Locale.getDefault())
        canvas.drawText(fmt.format(Date(minTs)), left, height - 4f * density, label)
        val end = fmt.format(Date(maxTs))
        canvas.drawText(end, right - label.measureText(end), height - 4f * density, label)
    }

    private fun yOf(pct: Int, top: Float, bottom: Float): Float {
        val clamped = pct.coerceIn(0, 100)
        return bottom - (bottom - top) * (clamped / 100f)
    }
}
