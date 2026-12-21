package com.shadow.powerguard

import android.app.Service
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.os.Build
import android.os.IBinder
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.util.Log
import androidx.core.content.ContextCompat

/**
 * Plays the alarm, the spoken alert and the vibration, so they keep going
 * while the screen is off or the alarm window is closed.
 */
class AlarmService : Service() {
    private var player: MediaPlayer? = null
    private var synth: BuiltInAlarmPlayer? = null
    private var vibrator: Vibrator? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (Integrity.blocked(this)) {
            Integrity.halt(this)
            stopEverything()
            return START_NOT_STICKY
        }
        val kind = intent?.getStringExtra(EXTRA_KIND)
            ?.let { runCatching { AlertKind.valueOf(it) }.getOrNull() }
            ?: AlarmBus.kind

        if (intent?.action == ACTION_STOP || kind == null) {
            stopEverything()
            return START_NOT_STICKY
        }

        val settings = Settings.get(this)
        val sound = intent?.getBooleanExtra(EXTRA_SOUND, settings.soundOn) ?: settings.soundOn
        val vibrate = intent?.getBooleanExtra(EXTRA_VIBRATE, settings.vibrateOn) ?: settings.vibrateOn
        val speak = intent?.getBooleanExtra(EXTRA_SPEAK, settings.speakAlerts) ?: settings.speakAlerts
        Notifications.ensure(this)
        startForeground(Notifications.ALARM_ID, Notifications.alarm(this, kind, sound))
        if (sound) play() else stopSound()
        if (vibrate) vibrate() else stopVibrate()
        if (speak) Speech.speak(this, spokenText(kind)) else Speech.stop()
        return START_STICKY
    }

    override fun onDestroy() {
        stopSound()
        stopVibrate()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun spokenText(kind: AlertKind): String {
        val s = Settings.get(this)
        val pct = batteryPercent()?.toString() ?: "unknown"
        val template = s.spokenTemplate.ifBlank { "{headline}. Battery is at {percent} percent." }
        val text = template
            .replace("{headline}", kind.headline)
            .replace("{percent}", pct)
        return if (kind == AlertKind.UPDATE) "Titanium Guard update available. $text" else text
    }

    private fun batteryPercent(): Int? {
        val i = registerReceiver(null, android.content.IntentFilter(android.content.Intent.ACTION_BATTERY_CHANGED))
            ?: return null
        val level = i.getIntExtra(android.os.BatteryManager.EXTRA_LEVEL, -1)
        val scale = i.getIntExtra(android.os.BatteryManager.EXTRA_SCALE, 100)
        if (level < 0 || scale <= 0) return null
        val pct = level * 100 / scale
        return pct.coerceIn(0, 100)
    }

    private fun play() {
        if (player != null || synth != null) return
        val settings = Settings.get(this)
        BuiltInAlarms.idFrom(settings.alarmTone)?.let { id ->
            val built = BuiltInAlarmPlayer(BuiltInAlarms.byId(id))
            synth = built
            built.start()
            return
        }
        val chosen = settings.alarmSoundUri
        val uri = if (chosen.isNotBlank()) {
            Uri.parse(chosen)
        } else {
            when (settings.alarmTone) {
                "ringtone" -> RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
                "notification" -> RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION)
                else -> RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM)
            } ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION)
        }
        try {
            val made = MediaPlayer()
            made.setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build()
            )
            made.setDataSource(this, uri)
            made.isLooping = true
            made.prepare()
            made.start()
            player = made
        } catch (e: Exception) {
            Log.w(TAG, "no alarm sound: ${e.message}")
        }
    }

    private fun stopSound() {
        synth?.stop()
        synth = null
        player?.let {
            try {
                if (it.isPlaying) it.stop()
            } catch (e: Exception) {
                // Already gone.
            }
            it.release()
        }
        player = null
    }

    private fun vibrate() {
        val v = systemVibrator() ?: return
        vibrator = v
        val pattern = longArrayOf(0L, 800L, 400L)
        try {
            v.vibrate(VibrationEffect.createWaveform(pattern, 0))
        } catch (e: Exception) {
            Log.w(TAG, "no vibration: ${e.message}")
        }
    }

    private fun stopVibrate() {
        try {
            vibrator?.cancel()
        } catch (e: Exception) {
            // Nothing to cancel.
        }
        vibrator = null
    }

    private fun systemVibrator(): Vibrator? {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            getSystemService(VibratorManager::class.java)?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        }
    }

    private fun stopEverything() {
        stopSound()
        stopVibrate()
        Speech.stop()
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    companion object {
        private const val TAG = "PowerGuard"
        const val ACTION_START = "com.shadow.powerguard.ALARM_START"
        const val ACTION_STOP = "com.shadow.powerguard.ALARM_STOP"
        const val EXTRA_KIND = "kind"
        const val EXTRA_SOUND = "sound"
        const val EXTRA_VIBRATE = "vibrate"
        const val EXTRA_SPEAK = "speak"

        fun stop(context: Context) {
            ContextCompat.startForegroundService(
                context,
                Intent(context, AlarmService::class.java).setAction(ACTION_STOP)
            )
        }
    }
}
