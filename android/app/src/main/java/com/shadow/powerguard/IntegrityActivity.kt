package com.shadow.powerguard

import android.os.Bundle
import android.widget.Button
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import kotlin.system.exitProcess

/**
 * The warning that replaces every app screen when the startup integrity check
 * fails. It names each missing or changed protected item and closes the app.
 */
class IntegrityActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_integrity)
        val body = Integrity.message().ifBlank {
            "The app could not verify its protected files or build metadata."
        }
        findViewById<TextView>(R.id.integrityMessage).text = body
        findViewById<Button>(R.id.btnClose).setOnClickListener {
            finishAffinity()
            exitProcess(2)
        }
    }

    @Deprecated("The warning is closed with the Close app button")
    override fun onBackPressed() {
        // Keep the warning on screen until the user closes the app.
    }
}
