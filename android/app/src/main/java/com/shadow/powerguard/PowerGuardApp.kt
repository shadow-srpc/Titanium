package com.shadow.powerguard

import android.app.Application
import android.os.Process

/** Application entry point and the crash handler for automatic bug reports. */
class PowerGuardApp : Application() {
    override fun onCreate() {
        super.onCreate()
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            try {
                Report.autoReport(this, thread, error)
            } catch (e: Exception) {
                // Never replace the real crash with a report failure.
            }
            if (previous != null) {
                previous.uncaughtException(thread, error)
            } else {
                Process.killProcess(Process.myPid())
                kotlin.system.exitProcess(10)
            }
        }
    }
}
