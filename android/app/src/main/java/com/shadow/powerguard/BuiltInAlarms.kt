package com.shadow.powerguard

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.util.Log
import kotlin.math.PI
import kotlin.math.min
import kotlin.math.sin

/** The built-in alarm sounds. Each one is made from short tones, so no audio file is needed. */
object BuiltInAlarms {
    data class Tone(val hz: Double, val ms: Int, val amp: Double = 0.72)
    data class Preset(val id: String, val name: String, val tones: List<Tone>)

    val presets = listOf(
        Preset("beacon", "Beacon", listOf(
            Tone(880.0, 180), Tone(0.0, 120), Tone(880.0, 180), Tone(0.0, 700)
        )),
        Preset("siren", "Siren", listOf(
            Tone(650.0, 330), Tone(980.0, 330), Tone(650.0, 330), Tone(980.0, 330), Tone(0.0, 260)
        )),
        Preset("harbor", "Harbor", listOf(
            Tone(440.0, 260), Tone(554.0, 260), Tone(659.0, 380), Tone(0.0, 700)
        )),
        Preset("spark", "Spark", listOf(
            Tone(1250.0, 55), Tone(0.0, 70), Tone(1250.0, 55), Tone(0.0, 70),
            Tone(1250.0, 55), Tone(0.0, 520)
        )),
        Preset("pulse", "Pulse", listOf(
            Tone(520.0, 130), Tone(0.0, 170), Tone(520.0, 130), Tone(0.0, 170),
            Tone(520.0, 130), Tone(0.0, 600)
        )),
        Preset("chime", "Chime", listOf(
            Tone(523.25, 280), Tone(659.25, 280), Tone(783.99, 300), Tone(1046.5, 500), Tone(0.0, 900)
        )),
        Preset("rise", "Rise", listOf(
            Tone(400.0, 120), Tone(500.0, 120), Tone(650.0, 120), Tone(800.0, 210), Tone(0.0, 600)
        )),
        Preset("drop", "Drop", listOf(
            Tone(800.0, 120), Tone(650.0, 120), Tone(500.0, 120), Tone(400.0, 210), Tone(0.0, 600)
        )),
        Preset("gong", "Gong", listOf(
            Tone(220.0, 700, 0.65), Tone(330.0, 420, 0.45), Tone(0.0, 1000)
        ))
    )

    fun byId(id: String): Preset = presets.firstOrNull { it.id == id } ?: presets[0]

    fun idFrom(tone: String): String? =
        if (tone.startsWith("builtin:")) tone.removePrefix("builtin:").takeIf { it.isNotBlank() } else null
}

/** Streams one built-in alarm preset on loop through an alarm audio track. */
class BuiltInAlarmPlayer(private val preset: BuiltInAlarms.Preset) {
    private val rate = 22050
    @Volatile private var running = true
    private var track: AudioTrack? = null
    private val thread = Thread { run() }.apply {
        isDaemon = true
        name = "powerguard-alarm-sound"
    }

    fun start() {
        thread.start()
    }

    fun stop() {
        running = false
        try {
            track?.pause()
            track?.flush()
        } catch (e: Exception) {
            // Already stopped.
        }
        try {
            track?.release()
        } catch (e: Exception) {
            // Already gone.
        }
        track = null
    }

    private fun run() {
        val minBuffer = AudioTrack.getMinBufferSize(
            rate, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT
        )
        if (minBuffer <= 0) return
        val bufferSize = maxOf(minBuffer, rate * 2 / 5)
        val made = try {
            AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ALARM)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build()
                )
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(rate)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build()
                )
                .setBufferSizeInBytes(bufferSize)
                .setTransferMode(AudioTrack.MODE_STREAM)
                .build()
        } catch (e: Exception) {
            Log.w("PowerGuard", "built-in alarm track failed: ${e.message}")
            return
        }
        track = made
        try {
            made.play()
        } catch (e: Exception) {
            made.release()
            return
        }
        val chunk = ShortArray(1024)
        var at = 0
        while (running) {
            for (tone in preset.tones) {
                if (!running) break
                val total = (tone.ms * rate / 1000).coerceAtLeast(1)
                if (tone.hz <= 0.0) {
                    java.util.Arrays.fill(chunk, 0)
                    var left = total
                    while (left > 0 && running) {
                        val n = min(left, chunk.size)
                        val wrote = try { made.write(chunk, 0, n) } catch (e: Exception) { -1 }
                        if (wrote < 0) break
                        left -= n
                    }
                    continue
                }
                val fade = min(total / 8, rate / 100)
                var done = 0
                while (done < total && running) {
                    val n = min(chunk.size, total - done)
                    for (i in 0 until n) {
                        val pos = done + i
                        val env = when {
                            fade > 0 && pos < fade -> pos.toDouble() / fade
                            fade > 0 && pos > total - fade -> (total - pos).toDouble() / fade
                            else -> 1.0
                        }.coerceIn(0.0, 1.0)
                        val angle = 2.0 * PI * tone.hz * (at + i) / rate
                        val sample = sin(angle) * tone.amp * env * Short.MAX_VALUE
                        chunk[i] = sample.toInt().coerceIn(-32768, 32767).toShort()
                    }
                    val wrote = try { made.write(chunk, 0, n) } catch (e: Exception) { -1 }
                    if (wrote < 0) break
                    at = (at + n) % rate
                    done += n
                }
            }
        }
        try {
            made.stop()
        } catch (e: Exception) {
            // Already stopped.
        }
    }
}
