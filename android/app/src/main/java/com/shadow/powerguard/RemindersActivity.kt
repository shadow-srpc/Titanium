package com.shadow.powerguard

import android.app.TimePickerDialog
import android.content.Intent
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.TextView
import android.widget.TimePicker
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import com.google.android.material.bottomnavigation.BottomNavigationView
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

/**
 * The calendar tab. A month grid shows every event as coloured dots, the
 * selected day lists its events, and navigation moves between months.
 */
class RemindersActivity : AppCompatActivity() {
    private lateinit var content: LinearLayout
    private lateinit var calendarBox: LinearLayout
    private lateinit var selectedTitle: TextView
    private lateinit var listBox: LinearLayout

    private val viewMonth: Calendar = Calendar.getInstance().apply {
        set(Calendar.DAY_OF_MONTH, 1)
        set(Calendar.HOUR_OF_DAY, 0)
        set(Calendar.MINUTE, 0)
        set(Calendar.SECOND, 0)
        set(Calendar.MILLISECOND, 0)
    }
    private val selected: Calendar = Calendar.getInstance().apply {
        set(Calendar.HOUR_OF_DAY, 0)
        set(Calendar.MINUTE, 0)
        set(Calendar.SECOND, 0)
        set(Calendar.MILLISECOND, 0)
    }

    private val colours = intArrayOf(
        0xFF60CDFF.toInt(),
        0xFF4ADE80.toInt(),
        0xFFA78BFA.toInt(),
        0xFFFBBF24.toInt(),
        0xFFF87171.toInt(),
        0xFF2DD4BF.toInt()
    )

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!Integrity.allowed(this)) return
        if (!LockActivity.allowed(this)) return
        setContentView(R.layout.activity_reminders)
        content = findViewById(R.id.reminderContent)
        Nav.attach(this, findViewById<BottomNavigationView>(R.id.navBar), R.id.nav_calendar)
        findViewById<Button>(R.id.btnRemindersDone).setOnClickListener {
            startActivity(
                Intent(this, MainActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
            )
            finish()
        }
        findViewById<Button>(R.id.btnAddReminder).setOnClickListener { askNew() }

        calendarBox = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = Ui.dp(this@RemindersActivity, 12) }
        }
        selectedTitle = TextView(this).apply {
            setTextColor(Palette.text)
            textSize = 15f
            setTypeface(typeface, Typeface.BOLD)
            setPadding(
                Ui.dp(this@RemindersActivity, 2),
                Ui.dp(this@RemindersActivity, 16),
                Ui.dp(this@RemindersActivity, 2),
                Ui.dp(this@RemindersActivity, 6)
            )
        }
        listBox = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        }
        content.addView(calendarBox)
        content.addView(selectedTitle)
        content.addView(listBox)
        show()
    }

    override fun onResume() {
        super.onResume()
        show()
    }

    private fun show() {
        buildMonth()
        buildDayList()
        val root = findViewById<View>(R.id.root)
        Ui.applyAccessibility(root, this)
        DebugUi.sync(this, root)
    }

    private fun buildMonth() {
        calendarBox.removeAllViews()
        val card = Ui.card(this)
        val accent = Palette.accent(this)

        // Month title with previous, next and Today buttons.
        val head = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        fun navButton(label: String, onClick: () -> Unit): TextView =
            TextView(this).apply {
                text = label
                textSize = 18f
                gravity = Gravity.CENTER
                setTextColor(accent)
                setPadding(Ui.dp(this@RemindersActivity, 12), Ui.dp(this@RemindersActivity, 4),
                    Ui.dp(this@RemindersActivity, 12), Ui.dp(this@RemindersActivity, 4))
                setOnClickListener { onClick() }
            }
        head.addView(navButton("‹") {
            viewMonth.add(Calendar.MONTH, -1)
            if (selected.get(Calendar.YEAR) != viewMonth.get(Calendar.YEAR) ||
                selected.get(Calendar.MONTH) != viewMonth.get(Calendar.MONTH)
            ) {
                selected.timeInMillis = viewMonth.timeInMillis
            }
            show()
        })
        val title = TextView(this).apply {
            text = SimpleDateFormat("MMMM yyyy", Locale.getDefault()).format(viewMonth.time)
            textSize = 17f
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(Palette.text)
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        head.addView(title)
        head.addView(navButton("›") {
            viewMonth.add(Calendar.MONTH, 1)
            if (selected.get(Calendar.YEAR) != viewMonth.get(Calendar.YEAR) ||
                selected.get(Calendar.MONTH) != viewMonth.get(Calendar.MONTH)
            ) {
                selected.timeInMillis = viewMonth.timeInMillis
            }
            show()
        })
        card.addView(head)

        val tools = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, Ui.dp(this@RemindersActivity, 6))
        }
        tools.addView(TextView(this).apply {
            text = "${Reminders.all(this@RemindersActivity).size} events"
            setTextColor(Palette.muted)
            textSize = 11.5f
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        })
        tools.addView(Button(this).apply {
            text = "Today"
            textSize = 12f
            isAllCaps = false
            setTextColor(accent)
            background = GradientDrawable().apply {
                cornerRadius = Ui.dp(this@RemindersActivity, 4).toFloat()
                setColor(Palette.low)
                setStroke(Ui.dp(this@RemindersActivity, 1), Palette.line)
            }
            stateListAnimator = null
            minWidth = 0
            minimumWidth = 0
            minHeight = 0
            minimumHeight = 0
            setPadding(Ui.dp(this@RemindersActivity, 12), Ui.dp(this@RemindersActivity, 4),
                Ui.dp(this@RemindersActivity, 12), Ui.dp(this@RemindersActivity, 4))
            setOnClickListener {
                val now = Calendar.getInstance()
                viewMonth.timeInMillis = now.timeInMillis
                viewMonth.set(Calendar.DAY_OF_MONTH, 1)
                selected.timeInMillis = now.timeInMillis
                show()
            }
        })
        card.addView(tools)

        // Weekday heading, Sunday first to match the stored day bits.
        val weekdays = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        for (name in listOf("Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat")) {
            weekdays.addView(TextView(this).apply {
                text = name
                textSize = 10.5f
                gravity = Gravity.CENTER
                setTextColor(Palette.muted)
                layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            })
        }
        card.addView(weekdays)

        val all = Reminders.all(this)
        val first = (viewMonth.clone() as Calendar).apply {
            set(Calendar.DAY_OF_MONTH, 1)
            val dow = get(Calendar.DAY_OF_WEEK) - 1
            add(Calendar.DAY_OF_MONTH, -dow)
        }
        val today = Calendar.getInstance()
        val cellHeight = Ui.dp(this, 48)
        for (week in 0 until 6) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            for (d in 0 until 7) {
                val day = (first.clone() as Calendar).apply {
                    add(Calendar.DAY_OF_MONTH, week * 7 + d)
                }
                val inMonth = day.get(Calendar.MONTH) == viewMonth.get(Calendar.MONTH)
                val isToday = day.get(Calendar.YEAR) == today.get(Calendar.YEAR) &&
                    day.get(Calendar.DAY_OF_YEAR) == today.get(Calendar.DAY_OF_YEAR)
                val isSelected = day.get(Calendar.YEAR) == selected.get(Calendar.YEAR) &&
                    day.get(Calendar.DAY_OF_YEAR) == selected.get(Calendar.DAY_OF_YEAR)
                val dayEvents = if (inMonth) all.filter { occursOn(it, day) } else emptyList()
                val cell = FrameLayout(this).apply {
                    layoutParams = LinearLayout.LayoutParams(0, cellHeight, 1f).apply {
                        setMargins(1, 1, 1, 1)
                    }
                    background = GradientDrawable().apply {
                        cornerRadius = Ui.dp(this@RemindersActivity, 6).toFloat()
                        when {
                            isSelected -> setColor(Palette.accent(this@RemindersActivity))
                            isToday -> {
                                setColor(Palette.low)
                                setStroke(Ui.dp(this@RemindersActivity, 1), Palette.accent(this@RemindersActivity))
                            }
                            else -> setColor(0x00000000)
                        }
                    }
                    setOnClickListener {
                        selected.timeInMillis = day.timeInMillis
                        if (!inMonth) {
                            viewMonth.timeInMillis = day.timeInMillis
                            viewMonth.set(Calendar.DAY_OF_MONTH, 1)
                        }
                        show()
                    }
                }
                cell.addView(TextView(this@RemindersActivity).apply {
                    text = day.get(Calendar.DAY_OF_MONTH).toString()
                    textSize = 13f
                    gravity = Gravity.CENTER
                    includeFontPadding = false
                    setTextColor(
                        when {
                            isSelected -> Palette.onPrimary
                            inMonth -> Palette.text
                            else -> Palette.muted
                        }
                    )
                    setTypeface(typeface, if (isToday) Typeface.BOLD else Typeface.NORMAL)
                    layoutParams = FrameLayout.LayoutParams(
                        FrameLayout.LayoutParams.MATCH_PARENT,
                        FrameLayout.LayoutParams.MATCH_PARENT
                    ).apply { gravity = Gravity.CENTER }
                })
                val dots = LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER
                    layoutParams = FrameLayout.LayoutParams(
                        FrameLayout.LayoutParams.WRAP_CONTENT,
                        Ui.dp(this@RemindersActivity, 10)
                    ).apply {
                        gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
                        bottomMargin = Ui.dp(this@RemindersActivity, 4)
                    }
                }
                for (r in dayEvents.take(4)) {
                    dots.addView(View(this).apply {
                        background = GradientDrawable().apply {
                            shape = GradientDrawable.OVAL
                            setColor(if (isSelected) Palette.onPrimary else colours[(r.id % colours.size).toInt()])
                        }
                        layoutParams = LinearLayout.LayoutParams(Ui.dp(this@RemindersActivity, 4),
                            Ui.dp(this@RemindersActivity, 4)).apply { setMargins(1, 0, 1, 0) }
                    })
                }
                cell.addView(dots)
                row.addView(cell)
            }
            card.addView(row)
        }
        calendarBox.addView(card)
    }

    private fun buildDayList() {
        listBox.removeAllViews()
        val fmt = SimpleDateFormat("EEE, d MMM yyyy", Locale.getDefault())
        selectedTitle.text = fmt.format(selected.time)
        val all = Reminders.all(this)
        val dayEvents = all.filter { occursOn(it, selected) }
            .sortedBy { it.hour * 60 + it.minute }
        if (dayEvents.isEmpty()) {
            val card = Ui.card(this)
            card.addView(Ui.info(this, "No events on this day. Tap Add an event to make one."))
            listBox.addView(card)
            listBox.addView(Ui.spacer(this, 20))
            return
        }
        val card = Ui.card(this)
        dayEvents.forEachIndexed { index, r ->
            if (index > 0) card.addView(Ui.divider(this))
            card.addView(row(r, null))
        }
        listBox.addView(card)
        listBox.addView(Ui.spacer(this, 20))
    }

    private fun occursOn(r: Reminder, day: Calendar): Boolean = when (r.repeat) {
        "Daily" -> true
        "Custom" -> r.days.getOrElse(day.get(Calendar.DAY_OF_WEEK) - 1) { false }
        else -> {
            val today = Calendar.getInstance()
            day.get(Calendar.DAY_OF_YEAR) == today.get(Calendar.DAY_OF_YEAR) &&
                day.get(Calendar.YEAR) == today.get(Calendar.YEAR)
        }
    }

    private fun row(reminder: Reminder, at: Long?): View {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, Ui.dp(this@RemindersActivity, 8), 0, Ui.dp(this@RemindersActivity, 8))
        }
        val dot = View(this).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(colours[(reminder.id % colours.size).toInt()])
            }
            layoutParams = LinearLayout.LayoutParams(
                Ui.dp(this@RemindersActivity, 9),
                Ui.dp(this@RemindersActivity, 9)
            ).apply { marginEnd = Ui.dp(this@RemindersActivity, 10) }
        }
        row.addView(dot)

        val label = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            setOnClickListener { askEdit(reminder) }
        }
        label.addView(TextView(this).apply {
            text = reminder.name
            setTextColor(if (reminder.enabled) Palette.text else Palette.muted)
            textSize = 14f
        })
        val whenText = when {
            at != null -> "Next ${Reminders.whenText(at)} · ${reminder.repeatText()}"
            reminder.enabled -> "${reminder.timeText()} · ${reminder.repeatText()}"
            else -> "Off · ${reminder.timeText()} · ${reminder.repeatText()}"
        }
        label.addView(TextView(this).apply {
            text = whenText
            setTextColor(Palette.muted)
            textSize = 11.5f
            setPadding(0, Ui.dp(this@RemindersActivity, 3), 0, 0)
        })
        row.addView(label)

        row.addView(Ui.switch(this, reminder.enabled) { on ->
            val list = Reminders.all(this@RemindersActivity)
            list.firstOrNull { it.id == reminder.id }?.enabled = on
            Reminders.save(this@RemindersActivity, list)
            show()
        })
        row.addView(TextView(this).apply {
            text = "⋮"
            setTextColor(Palette.muted)
            textSize = 20f
            gravity = Gravity.CENTER
            setPadding(
                Ui.dp(this@RemindersActivity, 10),
                0,
                Ui.dp(this@RemindersActivity, 2),
                0
            )
            setOnClickListener { menu(this, reminder) }
        })
        return row
    }

    private fun menu(anchor: View, reminder: Reminder) {
        PopupMenu(this, anchor).apply {
            menu.add("Edit")
            menu.add("Duplicate")
            menu.add("Delete")
            setOnMenuItemClickListener { item ->
                when (item.title.toString()) {
                    "Edit" -> askEdit(reminder)
                    "Duplicate" -> duplicate(reminder)
                    "Delete" -> askDelete(reminder)
                }
                true
            }
            show()
        }
    }

    private fun duplicate(reminder: Reminder) {
        val list = Reminders.all(this)
        list.add(
            Reminder(
                Reminders.newId(list),
                "${reminder.name} (copy)",
                reminder.enabled,
                reminder.hour,
                reminder.minute,
                reminder.repeat,
                reminder.days
            )
        )
        Reminders.save(this, list)
        show()
    }

    private fun askNew() {
        val name = EditText(this).apply {
            hint = "Name"
            setText("Event")
            setTextColor(Palette.text)
            setHintTextColor(Palette.muted)
        }
        AlertDialog.Builder(this)
            .setTitle("New event")
            .setView(name)
            .setPositiveButton("Next") { _, _ ->
                val calendar = Calendar.getInstance().apply { add(Calendar.HOUR_OF_DAY, 1) }
                pickTime(name.text.toString().ifBlank { "Event" }, calendar, repeat = "Daily", id = 0L)
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun askEdit(reminder: Reminder) {
        val name = EditText(this).apply {
            setText(reminder.name)
            setTextColor(Palette.text)
        }
        AlertDialog.Builder(this)
            .setTitle("Edit event")
            .setView(name)
            .setPositiveButton("Time") { _, _ ->
                val calendar = Calendar.getInstance().apply {
                    set(Calendar.HOUR_OF_DAY, reminder.hour)
                    set(Calendar.MINUTE, reminder.minute)
                }
                pickTime(
                    name.text.toString().ifBlank { reminder.name },
                    calendar,
                    reminder.repeat,
                    reminder.id,
                    reminder.days,
                    reminder.enabled
                )
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun pickTime(
        name: String,
        calendar: Calendar,
        repeat: String,
        id: Long,
        days: List<Boolean> = listOf(false, true, true, true, true, true, false),
        enabled: Boolean = true
    ) {
        TimePickerDialog(
            this,
            { _: TimePicker, hour: Int, minute: Int -> askRepeat(name, hour, minute, repeat, id, days, enabled) },
            calendar.get(Calendar.HOUR_OF_DAY),
            calendar.get(Calendar.MINUTE),
            true
        ).show()
    }

    private fun askRepeat(
        name: String,
        hour: Int,
        minute: Int,
        repeat: String,
        id: Long,
        days: List<Boolean>,
        enabled: Boolean
    ) {
        val options = arrayOf("Once", "Every day", "Weekdays", "Weekend")
        val checked = when (repeat) {
            "Daily" -> 1
            "Custom" -> if (days.getOrElse(1) { false }) 2 else 3
            else -> 0
        }
        AlertDialog.Builder(this)
            .setTitle("How often?")
            .setSingleChoiceItems(options, checked) { dialog, which ->
                val newRepeat = if (which == 0) "Once" else if (which == 1) "Daily" else "Custom"
                val newDays = when (which) {
                    2 -> listOf(false, true, true, true, true, true, false)
                    3 -> listOf(true, false, false, false, false, false, true)
                    else -> listOf(true, true, true, true, true, true, true)
                }
                save(name, hour, minute, newRepeat, newDays, id, enabled)
                dialog.dismiss()
                show()
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun save(
        name: String,
        hour: Int,
        minute: Int,
        repeat: String,
        days: List<Boolean>,
        id: Long,
        enabled: Boolean
    ) {
        val list = Reminders.all(this)
        if (id == 0L) {
            list.add(Reminder(Reminders.newId(list), name, enabled, hour, minute, repeat, days))
        } else {
            val old = list.firstOrNull { it.id == id } ?: return
            old.name = name
            old.hour = hour
            old.minute = minute
            old.repeat = repeat
            old.days = days
        }
        Reminders.save(this, list)
        show()
    }

    private fun askDelete(reminder: Reminder) {
        AlertDialog.Builder(this)
            .setTitle("Delete ${reminder.name}?")
            .setPositiveButton("Delete") { _, _ ->
                val list = Reminders.all(this).filterNot { it.id == reminder.id }
                Reminders.save(this, list)
                show()
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

}
