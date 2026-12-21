package com.shadow.powerguard

import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import java.io.File

/**
 * Asks for the PIN before the app shows anything. The PIN opens the encrypted
 * files, so a wrong PIN simply shows the same empty screen again.
 */
class LockActivity : AppCompatActivity() {
    private lateinit var field: EditText
    private lateinit var error: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!Integrity.allowed(this)) return
        if (!Vault.isLockOn(this) || !Vault.isLocked(this)) {
            openApp()
            return
        }
        setContentView(R.layout.activity_lock)
        field = findViewById(R.id.pinField)
        error = findViewById(R.id.pinError)

        findViewById<Button>(R.id.btnUnlock).setOnClickListener { tryUnlock() }
        findViewById<Button>(R.id.btnForgot).setOnClickListener { askReset() }
    }

    private fun tryUnlock() {
        val pin = field.text.toString()
        if (pin.length < 4) {
            error.text = "The PIN has at least four digits."
            return
        }
        if (Vault.unlock(this, pin)) {
            openApp()
        } else {
            error.text = Vault.lastError.ifBlank { "That PIN is not right." }
            field.setText("")
        }
    }

    private fun openApp() {
        startActivity(Intent(this, MainActivity::class.java))
        finish()
    }

    /** A forgotten PIN cannot be recovered, so the only way on is a fresh start. */
    private fun askReset() {
        AlertDialog.Builder(this)
            .setTitle("Forgot the PIN?")
            .setMessage(
                "The PIN cannot be recovered. A reset turns the lock off and deletes " +
                    "the battery history, the activity list and the events. The app " +
                    "settings stay."
            )
            .setPositiveButton("Reset") { _, _ -> reset() }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun reset() {
        val dir = filesDir
        for (name in listOf("history.json", "events.json", "reminders.json")) {
            File(dir, name).delete()
        }
        Vault.clear(this)
        openApp()
    }

    /** True when the app may open; otherwise this opens the lock screen. */
    companion object {
        fun allowed(activity: AppCompatActivity): Boolean {
            if (!Vault.isLocked(activity)) return true
            activity.startActivity(Intent(activity, LockActivity::class.java))
            activity.finish()
            return false
        }

        /** Wait a moment, so the classes that need the key are ready. */
        fun lockNow() {
            Vault.lock()
        }
    }
}
