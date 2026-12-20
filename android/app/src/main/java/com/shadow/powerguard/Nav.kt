package com.shadow.powerguard

import android.content.Intent
import android.content.res.ColorStateList
import androidx.appcompat.app.AppCompatActivity
import com.google.android.material.bottomnavigation.BottomNavigationView

/**
 * The bottom bar links the three screens. A chosen tab replaces the current
 * screen instead of stacking, so Back still leaves the app from any tab.
 */
object Nav {
    fun attach(activity: AppCompatActivity, bar: BottomNavigationView, current: Int) {
        Palette.refresh(activity)
        val accent = Palette.accent(activity)
        val states = arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf())
        val colours = intArrayOf(accent, Palette.muted)
        bar.itemIconTintList = ColorStateList(states, colours)
        bar.itemTextColor = ColorStateList(states, colours)
        bar.setItemActiveIndicatorColor(
            ColorStateList.valueOf((accent and 0x00FFFFFF) or 0x2E000000)
        )
        bar.setBackgroundColor(Palette.card(activity))
        bar.selectedItemId = current
        bar.setOnItemSelectedListener { item ->
            if (item.itemId == current) return@setOnItemSelectedListener true
            val next = when (item.itemId) {
                R.id.nav_dashboard -> MainActivity::class.java
                R.id.nav_calendar -> RemindersActivity::class.java
                R.id.nav_settings -> SettingsActivity::class.java
                else -> return@setOnItemSelectedListener false
            }
            activity.startActivity(
                Intent(activity, next).addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
            )
            if (!Settings.get(activity).reduceMotion) {
                activity.overridePendingTransition(0, 0)
            }
            activity.finish()
            true
        }
    }
}
