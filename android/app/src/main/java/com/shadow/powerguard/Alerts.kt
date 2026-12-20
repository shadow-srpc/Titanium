package com.shadow.powerguard

/** The kinds of alert this app knows. */
enum class AlertKind(val headline: String, val level: Boolean) {
    WARNING("Battery is getting low", true),
    CRITICAL("Charge device!", true),
    FULL("Fully charged", true),
    NOT_CHARGING("Not charging", false),
    FAST_DRAIN("Battery is draining fast", false),
    CHARGE_GUARD("Charge limit reached", false),
    UPDATE("Update available", false);
}

/**
 * The alarm that is up right now. The battery watch sets it, the alarm window
 * draws it and the alarm service plays it, all in one process.
 */
object AlarmBus {
    @Volatile
    var kind: AlertKind? = null
        private set

    @Volatile
    var test: Boolean = false
        private set

    @Volatile
    var sound: Boolean = false
        private set

    @Volatile
    var startedAt: Long = 0
        private set

    @Volatile
    var snoozesUsed: Int = 0

    fun start(kind: AlertKind, test: Boolean, sound: Boolean) {
        this.kind = kind
        this.test = test
        this.sound = sound
        this.startedAt = System.currentTimeMillis()
    }

    fun stop() {
        kind = null
        test = false
        sound = false
    }
}

/** A battery reading. */
data class Battery(val pct: Int, val plugged: Boolean)

/** One point on the history graph. */
data class Sample(val ts: Long, val pct: Int, val plugged: Boolean)
