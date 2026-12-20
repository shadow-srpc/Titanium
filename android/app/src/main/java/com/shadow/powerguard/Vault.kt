package com.shadow.powerguard

import android.content.Context
import android.util.Base64
import android.util.Log
import java.io.File
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

/**
 * The app lock. A PIN, four digits or more, keeps the app closed, and the same
 * PIN encrypts the files in the app's folder.
 *
 * The PIN is never saved. The app keeps a salt and a slow hash of the PIN, and
 * it keeps the key in memory only after a correct PIN, so the battery watch
 * cannot read or write the files while the app is locked. A phone that reboots
 * starts locked again.
 *
 * The files are plain when the lock is off, so nothing changes for anyone who
 * does not turn it on. With the lock on, each file is one line:
 * `PG1:<iv>:<cipher>` in base64, with AES-GCM so a changed file is noticed.
 */
object Vault {
    private const val TAG = "PowerGuard"
    private const val PREFS = "powerguard_lock"
    private const val MAGIC = "PG1"
    private const val ITERATIONS = 120_000
    private const val KEY_BITS = 256
    private const val TAG_BITS = 128

    @Volatile
    private var key: SecretKey? = null

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** True when the user turned the lock on. */
    fun isLockOn(context: Context): Boolean = prefs(context).getBoolean("on", false)

    /** True while the app needs the PIN before it shows anything. */
    fun isLocked(context: Context): Boolean = isLockOn(context) && key == null

    /** True while the files can be read and written. */
    fun hasKey(): Boolean = key != null

    /**
     * Save a new PIN, and keep the key it gives, so the app does not ask for it
     * again straight away.
     */
    fun setPin(context: Context, pin: String) {
        val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }
        val hash = derive(pin, salt)
        prefs(context).edit()
            .putBoolean("on", true)
            .putString("salt", Base64.encodeToString(salt, Base64.NO_WRAP))
            .putString("hash", Base64.encodeToString(hash, Base64.NO_WRAP))
            .apply()
        key = SecretKeySpec(hash, "AES")
    }

    /** Turn the lock off. The files are written as plain text from now on. */
    fun clear(context: Context) {
        prefs(context).edit().clear().apply()
        key = null
    }

    /** Check a PIN and keep the key when it is right. */
    fun unlock(context: Context, pin: String): Boolean {
        val stored = prefs(context)
        val salt = stored.getString("salt", null) ?: return false
        val hash = stored.getString("hash", null) ?: return false
        val saltBytes = Base64.decode(salt, Base64.NO_WRAP)
        val hashBytes = Base64.decode(hash, Base64.NO_WRAP)
        val candidate = derive(pin, saltBytes)
        if (!java.security.MessageDigest.isEqual(candidate, hashBytes)) return false
        key = SecretKeySpec(candidate, "AES")
        return true
    }

    /** Forget the key, so the next open asks for the PIN. */
    fun lock() {
        key = null
    }

    /**
     * Write one file. With the lock on but no key, nothing is written: the
     * battery watch must not put plain text beside encrypted files.
     */
    fun write(context: Context, file: File, text: String) {
        try {
            val out = if (isLockOn(context)) {
                val secret = key ?: return
                encrypt(text, secret) ?: return
            } else {
                text
            }
            val temp = File(file.parentFile, file.name + ".tmp")
            temp.writeText(out)
            if (!temp.renameTo(file)) {
                file.writeText(out)
                temp.delete()
            }
        } catch (e: Exception) {
            Log.w(TAG, "cannot write ${file.name}: ${e.message}")
        }
    }

    /** Read one file, or null when it is missing, encrypted and locked, or bad. */
    fun read(context: Context, file: File): String? {
        if (!file.isFile) return null
        return try {
            val text = file.readText()
            if (text.startsWith("$MAGIC:")) {
                val secret = key ?: return null
                decrypt(text, secret)
            } else {
                text
            }
        } catch (e: Exception) {
            Log.w(TAG, "cannot read ${file.name}: ${e.message}")
            null
        }
    }

    /** True when a file holds encrypted text. */
    fun isEncrypted(file: File): Boolean = try {
        file.isFile && file.readText().startsWith("$MAGIC:")
    } catch (e: Exception) {
        false
    }

    private fun derive(pin: String, salt: ByteArray): ByteArray {
        val spec = PBEKeySpec(pin.toCharArray(), salt, ITERATIONS, KEY_BITS)
        return SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).encoded
    }

    private fun encrypt(text: String, secret: SecretKey): String? = try {
        val iv = ByteArray(12).also { SecureRandom().nextBytes(it) }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, secret, GCMParameterSpec(TAG_BITS, iv))
        val body = cipher.doFinal(text.toByteArray(Charsets.UTF_8))
        "$MAGIC:${b64(iv)}:${b64(body)}"
    } catch (e: Exception) {
        Log.w(TAG, "cannot encrypt: ${e.message}")
        null
    }

    private fun decrypt(text: String, secret: SecretKey): String? = try {
        val parts = text.split(':')
        if (parts.size != 3) {
            null
        } else {
            val iv = Base64.decode(parts[1], Base64.NO_WRAP)
            val body = Base64.decode(parts[2], Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, secret, GCMParameterSpec(TAG_BITS, iv))
            String(cipher.doFinal(body), Charsets.UTF_8)
        }
    } catch (e: Exception) {
        // A wrong key, or a file that was changed. Both mean no data.
        null
    }

    private fun b64(bytes: ByteArray): String = Base64.encodeToString(bytes, Base64.NO_WRAP)
}
