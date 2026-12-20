package com.shadow.powerguard

import android.content.Context
import android.media.AudioAttributes
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import java.util.Locale

/**
 * Reads alert and update text out loud with the phone's text-to-speech engine.
 * It supports the installed Android voices and built-in voice styles, so even a
 * phone with one installed voice can speak in different ways.
 */
object Speech {
    data class Style(val id: String, val name: String, val description: String, val rate: Float, val pitch: Float)

    val styles = listOf(
        Style("natural", "Natural", "The normal speed and pitch.", 0.95f, 1.0f),
        Style("calm", "Calm", "Slower and softer.", 0.82f, 0.92f),
        Style("bright", "Bright", "A little faster and higher.", 1.05f, 1.18f),
        Style("deep", "Deep", "Slower with a lower pitch.", 0.88f, 0.78f),
        Style("fast", "Fast", "Clear and quick for short warnings.", 1.25f, 1.02f),
        Style("slow", "Slow", "Very slow and easy to follow.", 0.7f, 0.95f)
    )

    private var engine: TextToSpeech? = null
    private var ready = false
    private var pending: String? = null
    private var appContext: Context? = null
    private var voices: List<String> = emptyList()
    private val waiting = mutableListOf<(List<String>) -> Unit>()

    fun style(id: String): Style = styles.firstOrNull { it.id == id } ?: styles[0]

    fun styleName(context: Context): String = style(Settings.get(context).voiceStyle).name

    fun voiceLabel(context: Context): String {
        val chosen = Settings.get(context).alertVoice
        return chosen.ifBlank { "Phone default" }
    }

    fun prepare(context: Context, done: (List<String>) -> Unit) {
        val app = context.applicationContext
        appContext = app
        Handler(Looper.getMainLooper()).post {
            val current = engine
            if (current != null && ready) {
                done(voices)
                return@post
            }
            waiting.add(done)
            if (current == null) {
                engine = TextToSpeech(app) { status ->
                    ready = status == TextToSpeech.SUCCESS
                    if (ready) {
                        try {
                            engine?.language = Locale.UK
                        } catch (e: Exception) {
                            // Keep the phone's default language.
                        }
                        try {
                            voices = engine?.voices
                                ?.map { it.name }
                                ?.filter { it.isNotBlank() }
                                ?.distinct()
                                ?.sorted()
                                ?: emptyList()
                        } catch (e: Exception) {
                            voices = emptyList()
                        }
                        configure()
                        pending?.let { say(it) }
                    }
                    pending = null
                    val callbacks = waiting.toList()
                    waiting.clear()
                    callbacks.forEach { it(voices) }
                }
            }
        }
    }

    private fun configure() {
        val e = engine ?: return
        val context = appContext ?: return
        val s = Settings.get(context)
        val st = style(s.voiceStyle)
        try {
            val wanted = s.alertVoice
            if (wanted.isNotBlank()) {
                e.voices?.firstOrNull { it.name == wanted }?.let { e.voice = it }
            }
            e.setSpeechRate(st.rate)
            e.setPitch(st.pitch)
            e.setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                    .build()
            )
        } catch (ex: Exception) {
            // Keep the default voice settings.
        }
    }

    fun speak(context: Context, text: String) {
        if (text.isBlank()) return
        val app = context.applicationContext
        appContext = app
        Handler(Looper.getMainLooper()).post {
            val current = engine
            if (current == null) {
                pending = text
                prepare(app) {}
            } else if (ready) {
                configure()
                say(text)
            } else {
                pending = text
            }
        }
    }

    private fun say(text: String) {
        try {
            engine?.speak(text, TextToSpeech.QUEUE_FLUSH, null, "powerguard-alert")
        } catch (e: Exception) {
            // No speech engine on this phone.
        }
    }

    fun stop() {
        Handler(Looper.getMainLooper()).post {
            try {
                engine?.stop()
            } catch (e: Exception) {
                // Already stopped.
            }
        }
    }
}
