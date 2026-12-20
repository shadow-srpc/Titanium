package com.shadow.powerguard

import android.app.Activity
import android.app.TimePickerDialog
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import androidx.core.content.res.ResourcesCompat
import java.util.Locale

/**
 * The PowerGuard palette. The default is the blue look, matching the PC app:
 * background #0D1826, card #162232 and accent #60CDFF. Other presets and a
 * custom colour choice are applied by [refresh]. The fields are mutable so
 * older code can keep reading them after each screen calls refresh.
 */
object Palette {
    var cardLine = 0xFF2A4160.toInt(); private set
    var line = 0xFF31506E.toInt(); private set
    var text = 0xFFFFFFFF.toInt(); private set
    var muted = 0xFFA9BCD0.toInt(); private set
    var ok = 0xFF4ADE80.toInt(); private set
    var warn = 0xFFFBBF24.toInt(); private set
    var danger = 0xFFF87171.toInt(); private set
    var onPrimary = 0xFF000000.toInt(); private set
    var low = 0xFF1E2E44.toInt(); private set
    var chartBg = 0xFF101E32.toInt(); private set
    var bgColor = 0xFF0D1826.toInt(); private set
    var cardColor = 0xFF162232.toInt(); private set
    var accentColor = 0xFF60CDFF.toInt(); private set

    val alertCritical = 0xFFC81010.toInt()
    val alertWarning = 0xFFA95C06.toInt()
    val alertFull = 0xFF117F3A.toInt()
    val alertUpdate = 0xFF2563EB.toInt()

    fun parseHex(value: String, fallback: Int): Int = try {
        val clean = value.trim().removePrefix("#")
        when (clean.length) {
            6 -> (0xFF000000.toInt() or clean.toLong(16).toInt())
            8 -> clean.toLong(16).toInt()
            else -> fallback
        }
    } catch (e: Exception) {
        fallback
    }

    private fun mix(a: Int, b: Int, t: Float): Int {
        val f = t.coerceIn(0f, 1f)
        fun part(x: Int, y: Int) = (x * (1f - f) + y * f).toInt().coerceIn(0, 255)
        return Color.rgb(
            part(Color.red(a), Color.red(b)),
            part(Color.green(a), Color.green(b)),
            part(Color.blue(a), Color.blue(b))
        )
    }

    private fun luminance(c: Int): Float =
        (0.2126f * Color.red(c) + 0.7152f * Color.green(c) + 0.0722f * Color.blue(c)) / 255f

    /** Read the settings and update every colour for the current screen. */
    fun refresh(context: Context) {
        val s = Settings.get(context)
        if (s.highContrast) {
            bgColor = 0xFF000000.toInt()
            cardColor = 0xFF0A0A0A.toInt()
            low = 0xFF1A1A1A.toInt()
            chartBg = 0xFF000000.toInt()
            line = 0xFFFFFFFF.toInt()
            cardLine = 0xFFFFFFFF.toInt()
            text = 0xFFFFFFFF.toInt()
            muted = 0xFFF0F0F0.toInt()
            accentColor = 0xFFFFD400.toInt()
        } else {
            when (s.themePreset) {
                "dark" -> {
                    bgColor = 0xFF202020.toInt()
                    cardColor = 0xFF2B2B2B.toInt()
                    low = 0xFF333333.toInt()
                    chartBg = 0xFF252525.toInt()
                    line = 0xFF4D4D4D.toInt()
                    cardLine = 0xFF3A3A3A.toInt()
                    text = 0xFFFFFFFF.toInt()
                    muted = 0xFFAAAAAA.toInt()
                }
                "light" -> {
                    bgColor = 0xFFF3F3F3.toInt()
                    cardColor = 0xFFFFFFFF.toInt()
                    low = 0xFFE7EBF0.toInt()
                    chartBg = 0xFFEEF2F7.toInt()
                    line = 0xFF9AA6B2.toInt()
                    cardLine = 0xFFCDD5DF.toInt()
                    text = 0xFF111827.toInt()
                    muted = 0xFF4B5563.toInt()
                }
                "black" -> {
                    bgColor = 0xFF000000.toInt()
                    cardColor = 0xFF1A1A1A.toInt()
                    low = 0xFF242424.toInt()
                    chartBg = 0xFF0A0A0A.toInt()
                    line = 0xFF3A3A3A.toInt()
                    cardLine = 0xFF2A2A2A.toInt()
                    text = 0xFFFFFFFF.toInt()
                    muted = 0xFFAAAAAA.toInt()
                }
                "custom" -> {
                    bgColor = parseHex(s.customBg, 0xFF0D1826.toInt())
                    cardColor = parseHex(s.customCard, 0xFF162232.toInt())
                    low = mix(cardColor, textFor(bgColor), 0.08f)
                    chartBg = mix(bgColor, cardColor, 0.5f)
                    text = textFor(bgColor)
                    muted = mix(text, bgColor, 0.4f)
                    line = mix(cardColor, text, 0.32f)
                    cardLine = mix(cardColor, text, 0.18f)
                }
                else -> {
                    bgColor = 0xFF0D1826.toInt()
                    cardColor = 0xFF162232.toInt()
                    low = 0xFF1E2E44.toInt()
                    chartBg = 0xFF101E32.toInt()
                    line = 0xFF31506E.toInt()
                    cardLine = 0xFF2A4160.toInt()
                    text = 0xFFFFFFFF.toInt()
                    muted = 0xFFA9BCD0.toInt()
                }
            }
            val light = luminance(bgColor) > 0.5f
            accentColor = when (s.accent) {
                "green" -> if (light) 0xFF15803D.toInt() else 0xFF4ADE80.toInt()
                "violet" -> if (light) 0xFF6D28D9.toInt() else 0xFFA78BFA.toInt()
                "amber" -> if (light) 0xFFB45309.toInt() else 0xFFFBBF24.toInt()
                "rose" -> if (light) 0xFFBE123C.toInt() else 0xFFF87171.toInt()
                "custom" -> parseHex(s.customAccent, 0xFF60CDFF.toInt())
                else -> if (light) 0xFF0067C0.toInt() else 0xFF60CDFF.toInt()
            }
        }
        onPrimary = if (luminance(accentColor) > 0.55f) 0xFF000000.toInt() else 0xFFFFFFFF.toInt()
        ok = if (luminance(bgColor) > 0.5f) 0xFF15803D.toInt() else 0xFF4ADE80.toInt()
        warn = if (luminance(bgColor) > 0.5f) 0xFFB45309.toInt() else 0xFFFBBF24.toInt()
        danger = if (luminance(bgColor) > 0.5f) 0xFFB91C1C.toInt() else 0xFFF87171.toInt()
    }

    private fun textFor(bg: Int): Int =
        if (luminance(bg) > 0.5f) 0xFF111827.toInt() else 0xFFFFFFFF.toInt()

    fun accent(context: Context): Int = accentColorFor(Settings.get(context))

    private fun accentColorFor(s: Settings): Int {
        if (s.highContrast) return 0xFFFFD400.toInt()
        val bg = when (s.themePreset) {
            "dark" -> 0xFF202020.toInt()
            "light" -> 0xFFF3F3F3.toInt()
            "black" -> 0xFF000000.toInt()
            "custom" -> parseHex(s.customBg, 0xFF0D1826.toInt())
            else -> 0xFF0D1826.toInt()
        }
        val light = luminance(bg) > 0.5f
        return when (s.accent) {
            "red" -> if (light) 0xFFB91C1C.toInt() else 0xFFF87171.toInt()
            "orange" -> if (light) 0xFFC2410C.toInt() else 0xFFFB923C.toInt()
            "green" -> if (light) 0xFF15803D.toInt() else 0xFF4ADE80.toInt()
            "teal" -> if (light) 0xFF0F766E.toInt() else 0xFF2DD4BF.toInt()
            "cyan" -> if (light) 0xFF0E7490.toInt() else 0xFF22D3EE.toInt()
            "violet" -> if (light) 0xFF6D28D9.toInt() else 0xFFA78BFA.toInt()
            "pink" -> if (light) 0xFFBE185D.toInt() else 0xFFF472B6.toInt()
            "amber" -> if (light) 0xFFB45309.toInt() else 0xFFFBBF24.toInt()
            "lime" -> if (light) 0xFF3F6212.toInt() else 0xFFA3E635.toInt()
            "rose" -> if (light) 0xFFBE123C.toInt() else 0xFFF87171.toInt()
            "custom" -> parseHex(s.customAccent, 0xFF60CDFF.toInt())
            else -> if (light) 0xFF0067C0.toInt() else 0xFF60CDFF.toInt()
        }
    }

    fun bg(context: Context): Int {
        val s = Settings.get(context)
        if (s.highContrast) return 0xFF000000.toInt()
        if (s.blackBg) return 0xFF000000.toInt()
        return when (s.themePreset) {
            "dark" -> 0xFF202020.toInt()
            "light" -> 0xFFF3F3F3.toInt()
            "custom" -> parseHex(s.customBg, 0xFF0D1826.toInt())
            else -> 0xFF0D1826.toInt()
        }
    }

    fun card(context: Context): Int {
        val s = Settings.get(context)
        if (s.highContrast) return 0xFF0A0A0A.toInt()
        if (s.blackBg) return 0xFF1A1A1A.toInt()
        return when (s.themePreset) {
            "dark" -> 0xFF2B2B2B.toInt()
            "light" -> 0xFFFFFFFF.toInt()
            "custom" -> parseHex(s.customCard, 0xFF162232.toInt())
            else -> 0xFF162232.toInt()
        }
    }
}

/** Small builders for the cards and rows in the app. */
object Ui {
    fun dp(context: Context, value: Int): Int =
        (value * context.resources.displayMetrics.density + 0.5f).toInt()

    fun cardDrawable(context: Context): GradientDrawable = GradientDrawable().apply {
        cornerRadius = dp(context, 8).toFloat()
        setColor(Palette.card(context))
        setStroke(dp(context, 1), Palette.cardLine)
    }

    fun inputDrawable(context: Context): GradientDrawable = GradientDrawable().apply {
        cornerRadius = dp(context, 4).toFloat()
        setColor(Palette.low)
        setStroke(dp(context, 1), Palette.line)
    }

    fun divider(context: Context): View = View(context).apply {
        setBackgroundColor(Palette.cardLine)
        layoutParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            dp(context, 1)
        )
    }

    private fun legacyColour(context: Context, current: Int): Int? = when (current) {
        0xFFFFFFFF.toInt() -> Palette.text
        0xFFAAAAAA.toInt() -> Palette.muted
        0xFF60CDFF.toInt() -> Palette.accent(context)
        else -> null
    }

    /**
     * Apply theme colours, the chosen font, OpenDyslexic spacing and high
     * contrast to every text view under [root]. Call it after setContentView
     * and after building rows in code.
     */
    fun applyAccessibility(root: View, context: Context) {
        val s = Settings.get(context)
        Palette.refresh(context)
        root.setBackgroundColor(Palette.bg(context))
        val chosen = when {
            s.dyslexicFont -> "opendyslexic"
            else -> s.fontChoice
        }
        val customFont: Typeface? = when (chosen) {
            "opendyslexic" -> try {
                ResourcesCompat.getFont(context, R.font.opendyslexic)
            } catch (e: Exception) {
                null
            }
            "ubuntu" -> try {
                ResourcesCompat.getFont(context, R.font.ubuntu_light)
            } catch (e: Exception) {
                null
            }
            "atkinson" -> try {
                ResourcesCompat.getFont(context, R.font.atkinson)
            } catch (e: Exception) {
                null
            }
            "lato" -> try {
                ResourcesCompat.getFont(context, R.font.lato)
            } catch (e: Exception) {
                null
            }
            "fira" -> try {
                ResourcesCompat.getFont(context, R.font.fira_sans)
            } catch (e: Exception) {
                null
            }
            "ptsans" -> try {
                ResourcesCompat.getFont(context, R.font.pt_sans)
            } catch (e: Exception) {
                null
            }
            "serif" -> Typeface.SERIF
            "mono" -> Typeface.MONOSPACE
            else -> null
        }
        fun walk(view: View) {
            if (view is TextView) {
                val current = view.currentTextColor
                if (view !is Button && view !is EditText) {
                    legacyColour(context, current)?.let { view.setTextColor(it) }
                } else if (view is Button && current == 0xFFFFFFFF.toInt()) {
                    view.setTextColor(Palette.text)
                }
                if (customFont != null) {
                    val bold = view.typeface?.isBold == true || view.typeface?.style == Typeface.BOLD
                    view.typeface = Typeface.create(customFont, if (bold) Typeface.BOLD else Typeface.NORMAL)
                } else if (s.dyslexicFont) {
                    view.typeface = Typeface.DEFAULT
                }
                if (chosen == "opendyslexic") {
                    view.letterSpacing = maxOf(view.letterSpacing, 0.035f)
                }
            }
            if (view is ViewGroup) {
                for (i in 0 until view.childCount) walk(view.getChildAt(i))
            }
        }
        walk(root)
    }

    fun applyWindow(activity: Activity, root: View) {
        Palette.refresh(activity)
        root.setBackgroundColor(Palette.bg(activity))
        activity.window.statusBarColor = Palette.bg(activity)
        activity.window.navigationBarColor = Palette.bg(activity)
        applyAccessibility(root, activity)
    }

    /** A flat card. When [heading] is given it starts with an accent title and rule. */
    fun card(context: Context, heading: String? = null): LinearLayout = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        background = cardDrawable(context)
        setPadding(
            dp(context, 16),
            if (heading.isNullOrBlank()) dp(context, 8) else dp(context, 12),
            dp(context, 16),
            dp(context, 8)
        )
        layoutParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        )
        if (!heading.isNullOrBlank()) addView(cardHeader(context, heading))
    }

    /** Accent dot, uppercase title and a thin rule, the same as a card in the PC app. */
    fun cardHeader(context: Context, title: String): LinearLayout = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        row.addView(View(context).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Palette.accent(context))
            }
            layoutParams = LinearLayout.LayoutParams(dp(context, 7), dp(context, 7)).apply {
                marginEnd = dp(context, 7)
            }
        })
        row.addView(TextView(context).apply {
            text = title.uppercase()
            setTextColor(Palette.accent(context))
            textSize = 11f
            letterSpacing = 0.08f
            typeface = Typeface.DEFAULT_BOLD
        })
        addView(row)
        addView(divider(context).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                dp(context, 1)
            ).apply {
                topMargin = dp(context, 8)
                bottomMargin = dp(context, 8)
            }
        })
    }

    fun section(context: Context, heading: String): TextView = TextView(context).apply {
        text = "\u25CF  ${heading.uppercase()}"
        setTextColor(Palette.accent(context))
        textSize = 11f
        letterSpacing = 0.08f
        typeface = Typeface.DEFAULT_BOLD
        setPadding(dp(context, 2), dp(context, 16), 0, dp(context, 4))
    }

    private fun headingText(context: Context, text: String) = TextView(context).apply {
        this.text = text
        setTextColor(Palette.text)
        textSize = 13.5f
    }

    private fun noteText(context: Context, text: String) = TextView(context).apply {
        this.text = text
        setTextColor(Palette.muted)
        textSize = 11f
        setPadding(0, dp(context, 3), 0, 0)
    }

    private fun block(context: Context, head: String, note: String?): LinearLayout =
        LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(headingText(context, head))
            if (!note.isNullOrBlank()) addView(noteText(context, note))
            layoutParams = LinearLayout.LayoutParams(
                0,
                LinearLayout.LayoutParams.WRAP_CONTENT,
                1f
            )
            setPadding(0, dp(context, 9), dp(context, 8), dp(context, 9))
        }

    fun switch(context: Context, checked: Boolean, onChange: (Boolean) -> Unit): Switch =
        Switch(context).apply {
            isChecked = checked
            val accent = Palette.accent(context)
            val states = arrayOf(
                intArrayOf(android.R.attr.state_checked),
                intArrayOf()
            )
            thumbTintList = ColorStateList(
                states,
                intArrayOf(Palette.onPrimary, Palette.muted)
            )
            trackTintList = ColorStateList(states, intArrayOf(accent, Palette.line))
            setOnCheckedChangeListener { _, value -> onChange(value) }
        }

    fun switchRow(
        context: Context,
        head: String,
        note: String?,
        checked: Boolean,
        onChange: (Boolean) -> Unit
    ): LinearLayout {
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        row.addView(block(context, head, note))
        row.addView(switch(context, checked, onChange))
        return row
    }

    fun numberRow(
        context: Context,
        head: String,
        note: String?,
        value: Int,
        onChange: (Int) -> Unit
    ): LinearLayout {
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        row.addView(block(context, head, note))
        row.addView(EditText(context).apply {
            setText(value.toString())
            inputType = InputType.TYPE_CLASS_NUMBER
            setTextColor(Palette.text)
            textSize = 14f
            gravity = Gravity.END
            background = inputDrawable(context)
            setPadding(dp(context, 10), dp(context, 6), dp(context, 10), dp(context, 6))
            layoutParams = LinearLayout.LayoutParams(
                dp(context, 86),
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    s?.toString()?.toIntOrNull()?.let(onChange)
                }
            })
        })
        return row
    }

    /** A decimal number field, for values such as 1.1x to 4.0x. */
    fun decimalRow(
        context: Context,
        head: String,
        note: String?,
        value: Float,
        onChange: (Float) -> Unit
    ): LinearLayout {
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        row.addView(block(context, head, note))
        row.addView(EditText(context).apply {
            setText(String.format(Locale.US, "%.2f", value).trimEnd('0').trimEnd('.'))
            inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL
            setTextColor(Palette.text)
            textSize = 14f
            gravity = Gravity.END
            background = inputDrawable(context)
            setPadding(dp(context, 10), dp(context, 6), dp(context, 10), dp(context, 6))
            layoutParams = LinearLayout.LayoutParams(
                dp(context, 86),
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    s?.toString()?.toFloatOrNull()?.let(onChange)
                }
            })
        })
        return row
    }

    fun timeRow(
        context: Context,
        head: String,
        note: String?,
        hour: Int,
        minute: Int,
        onChange: (Int, Int) -> Unit
    ): LinearLayout {
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        row.addView(block(context, head, note))
        var currentHour = hour
        var currentMinute = minute
        val button = Button(context).apply {
            text = String.format(Locale.US, "%02d:%02d", currentHour, currentMinute)
            textSize = 14f
            isAllCaps = false
            setTextColor(Palette.text)
            background = inputDrawable(context)
            stateListAnimator = null
            minimumHeight = 0
            minHeight = 0
            setPadding(dp(context, 10), dp(context, 6), dp(context, 10), dp(context, 6))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }
        button.setOnClickListener {
            TimePickerDialog(
                context,
                { _, h, m ->
                    currentHour = h
                    currentMinute = m
                    button.text = String.format(Locale.US, "%02d:%02d", h, m)
                    onChange(h, m)
                },
                currentHour,
                currentMinute,
                true
            ).show()
        }
        row.addView(button)
        return row
    }

    fun textRow(
        context: Context,
        head: String,
        note: String?,
        value: String,
        onChange: (String) -> Unit
    ): LinearLayout {
        val column = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(context, 10), 0, dp(context, 10))
        }
        column.addView(headingText(context, head))
        if (!note.isNullOrBlank()) column.addView(noteText(context, note))
        column.addView(EditText(context).apply {
            setText(value)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
            setTextColor(Palette.text)
            setHintTextColor(Palette.muted)
            textSize = 13.5f
            background = inputDrawable(context)
            minLines = 2
            setPadding(dp(context, 10), dp(context, 8), dp(context, 10), dp(context, 8))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(context, 8) }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    onChange(s?.toString().orEmpty())
                }
            })
        })
        return column
    }

    /** A single-line field, hidden as dots when [secret] is true. */
    fun inputRow(
        context: Context,
        head: String,
        note: String?,
        value: String,
        secret: Boolean = false,
        onChange: (String) -> Unit
    ): LinearLayout {
        val column = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(context, 10), 0, dp(context, 10))
        }
        column.addView(headingText(context, head))
        if (!note.isNullOrBlank()) column.addView(noteText(context, note))
        column.addView(EditText(context).apply {
            setText(value)
            inputType = if (secret) {
                InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            } else {
                InputType.TYPE_CLASS_TEXT
            }
            setSingleLine(true)
            setTextColor(Palette.text)
            setHintTextColor(Palette.muted)
            textSize = 13.5f
            background = inputDrawable(context)
            setPadding(dp(context, 10), dp(context, 8), dp(context, 10), dp(context, 8))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(context, 8) }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    onChange(s?.toString().orEmpty())
                }
            })
        })
        return column
    }

    fun sliderRow(
        context: Context,
        head: String,
        note: String?,
        min: Int,
        max: Int,
        value: Int,
        suffix: String,
        onChange: (Int) -> Unit
    ): LinearLayout {
        val column = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(context, 10), 0, dp(context, 4))
        }
        val label = headingText(context, "$head  $value$suffix").apply {
            setTextColor(Palette.text)
        }
        column.addView(label)
        if (!note.isNullOrBlank()) column.addView(noteText(context, note))
        column.addView(SeekBar(context).apply {
            this.max = max - min
            progress = (value - min).coerceIn(0, max - min)
            val accent = ColorStateList.valueOf(Palette.accent(context))
            progressTintList = accent
            thumbTintList = accent
            progressBackgroundTintList = ColorStateList.valueOf(Palette.line)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(bar: SeekBar?, progress: Int, fromUser: Boolean) {
                    if (!fromUser) return
                    val now = progress + min
                    label.text = "$head  $now$suffix"
                    onChange(now)
                }

                override fun onStartTrackingTouch(bar: SeekBar?) {}

                override fun onStopTrackingTouch(bar: SeekBar?) {}
            })
        })
        return column
    }

    fun actionRow(
        context: Context,
        head: String,
        note: String?,
        label: String,
        onClick: () -> Unit
    ): LinearLayout {
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        row.addView(block(context, head, note))
        row.addView(Button(context).apply {
            text = label
            textSize = 11.5f
            isAllCaps = false
            setTextColor(Palette.accent(context))
            background = GradientDrawable().apply {
                cornerRadius = dp(context, 4).toFloat()
                setColor(Palette.low)
                setStroke(dp(context, 1), Palette.line)
            }
            stateListAnimator = null
            minimumHeight = 0
            minHeight = 0
            setPadding(dp(context, 12), dp(context, 7), dp(context, 12), dp(context, 7))
            setOnClickListener { onClick() }
        })
        return row
    }

    fun info(context: Context, text: String): TextView = TextView(context).apply {
        this.text = text
        setTextColor(Palette.muted)
        textSize = 11.5f
        setLineSpacing(dp(context, 2).toFloat(), 1f)
        setPadding(0, dp(context, 9), 0, dp(context, 9))
    }

    fun spacer(context: Context, height: Int): View = View(context).apply {
        layoutParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            dp(context, height)
        )
    }
}
