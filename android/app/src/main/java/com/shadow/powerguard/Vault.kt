package com.shadow.powerguard

import android.content.Context
import android.util.Base64
import android.util.Log
import java.io.File
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

/**
 * The app lock. A PIN, four digits or more, keeps the app closed, and a key
 * derived from the same PIN encrypts the files in the app's folder.
 *
 * The PIN is never saved. PBKDF2-HMAC-SHA256 with a random per-install salt
 * and stored cost gives two keys: a verifier key and a file key. Only an HMAC
 * verifier is stored, never the file key or the raw PBKDF2 output. The verifier
 * also uses a random device secret wrapped by Android Keystore, so copying the
 * preferences to another device is not enough to test PIN guesses.
 *
 * With the lock on, each file has its own random salt and looks like
 * `PG2:<iterations>:<salt>:<iv>:<cipher>` in base64, with AES-GCM so a changed
 * file is noticed. Old `PG1` files are migrated on the first unlock.
 *
 * The files are plain when the lock is off, so nothing changes for anyone who
 * does not turn it on.
 */
object Vault {
    private const val TAG = "PowerGuard"
    private const val PREFS = "powerguard_lock"
    private const val MAGIC_V1 = "PG1"
    private const val MAGIC_V2 = "PG2"
    private const val VERSION = 2
    private const val ITERATIONS = 210_000
    private const val MIN_ITERATIONS = 120_000
    private const val MAX_ITERATIONS = 2_000_000
    private const val LEGACY_ITERATIONS = 120_000
    private const val KEY_BITS = 512
    private const val LEGACY_KEY_BITS = 256
    private const val SALT_BYTES = 32
    private const val FILE_SALT_BYTES = 16
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128
    private const val DEVICE_SECRET_BYTES = 32
    private val DATA_FILES = listOf("history.json", "events.json", "reminders.json")

    @Volatile
    private var key: SecretKey? = null

    @Volatile
    var lastError: String = ""
        private set

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** True when the user turned the lock on. */
    fun isLockOn(context: Context): Boolean = prefs(context).getBoolean("on", false)

    /** True while the app needs the PIN before it shows anything. */
    fun isLocked(context: Context): Boolean = isLockOn(context) && key == null

    /** True while the files can be read and written. */
    fun hasKey(): Boolean = key != null

    /**
     * Save a new PIN, and keep the derived file key in memory so the app does
     * not ask for it again straight away.
     */
    fun setPin(context: Context, pin: String): Boolean {
        lastError = ""
        if (pin.length < 4) {
            lastError = "The PIN has at least four digits."
            return false
        }
        val app = context.applicationContext
        val device = deviceSecret(app, true)
        if (device == null) {
            lastError = "The secure device key could not be prepared. Try again."
            return false
        }
        val salt = ByteArray(SALT_BYTES).also { SecureRandom().nextBytes(it) }
        val derived = derive(pin, salt, ITERATIONS)
        val authKey = derived.copyOfRange(0, 32)
        val fileKey = derived.copyOfRange(32, 64)
        val verifier = hmac(authKey, "powerguard:verify:v2".toByteArray(Charsets.UTF_8) + device)
        prefs(app).edit()
            .remove("hash")
            .remove("legacy")
            .putBoolean("on", true)
            .putInt("version", VERSION)
            .putString("kdf", "PBKDF2WithHmacSHA256")
            .putInt("iterations", ITERATIONS)
            .putString("salt", b64(salt))
            .putString("verifier", b64(verifier))
            .apply()
        key = SecretKeySpec(fileKey, "AES")
        derived.fill(0)
        authKey.fill(0)
        fileKey.fill(0)
        device.fill(0)
        return true
    }

    /** Turn the lock off. The files are written as plain text from now on. */
    fun clear(context: Context) {
        prefs(context).edit().clear().apply()
        key = null
        lastError = ""
        DeviceKeystore.deleteVaultKey()
    }

    /** Check a PIN and keep the file key when it is right. */
    fun unlock(context: Context, pin: String): Boolean {
        lastError = ""
        val app = context.applicationContext
        val stored = prefs(app)
        return if (stored.getInt("version", 0) == VERSION) {
            unlockV2(app, stored, pin)
        } else {
            unlockLegacy(app, stored, pin)
        }
    }

    private fun unlockV2(
        context: Context,
        stored: android.content.SharedPreferences,
        pin: String
    ): Boolean {
        val saltText = stored.getString("salt", null)
        val verifierText = stored.getString("verifier", null)
        val iterations = stored.getInt("iterations", 0)
        if (saltText.isNullOrBlank() || verifierText.isNullOrBlank() ||
            iterations !in MIN_ITERATIONS..MAX_ITERATIONS
        ) {
            lastError = "The app lock settings are damaged."
            return false
        }
        val device = deviceSecret(context, false)
        if (device == null) {
            lastError = "The secure device key is not available. The data stays locked."
            return false
        }
        val salt = Base64.decode(saltText, Base64.NO_WRAP)
        val expected = Base64.decode(verifierText, Base64.NO_WRAP)
        val derived = derive(pin, salt, iterations)
        val authKey = derived.copyOfRange(0, 32)
        val fileKey = derived.copyOfRange(32, 64)
        val candidate = hmac(authKey, "powerguard:verify:v2".toByteArray(Charsets.UTF_8) + device)
        val right = candidate.size == expected.size && MessageDigest.isEqual(candidate, expected)
        derived.fill(0)
        authKey.fill(0)
        candidate.fill(0)
        device.fill(0)
        if (!right) {
            fileKey.fill(0)
            lastError = "That PIN is not right."
            return false
        }
        key = SecretKeySpec(fileKey, "AES")
        fileKey.fill(0)
        return true
    }

    /** Upgrade a lock created by the older format, which stored the key itself. */
    private fun unlockLegacy(
        context: Context,
        stored: android.content.SharedPreferences,
        pin: String
    ): Boolean {
        val saltText = stored.getString("salt", null)
        val hashText = stored.getString("hash", null)
        if (saltText.isNullOrBlank() || hashText.isNullOrBlank()) {
            lastError = "That PIN is not right."
            return false
        }
        val salt = Base64.decode(saltText, Base64.NO_WRAP)
        val expected = Base64.decode(hashText, Base64.NO_WRAP)
        val oldKeyBytes = deriveLegacy(pin, salt)
        val right = oldKeyBytes.size == expected.size && MessageDigest.isEqual(oldKeyBytes, expected)
        if (!right) {
            oldKeyBytes.fill(0)
            lastError = "That PIN is not right."
            return false
        }
        val oldKey = SecretKeySpec(oldKeyBytes, "AES")
        oldKeyBytes.fill(0)

        val plainFiles = mutableMapOf<String, String>()
        for (name in DATA_FILES) {
            val file = File(context.filesDir, name)
            if (!file.isFile) continue
            val text = try {
                file.readText()
            } catch (e: Exception) {
                null
            } ?: continue
            val plain = when {
                text.startsWith("$MAGIC_V1:") -> decryptV1(text, oldKey)
                text.startsWith("$MAGIC_V2:") -> null
                else -> text
            }
            if (plain != null) plainFiles[name] = plain
        }

        val device = deviceSecret(context, true)
        if (device == null) {
            lastError = "The secure device key could not be prepared. Try again."
            return false
        }
        val newSalt = ByteArray(SALT_BYTES).also { SecureRandom().nextBytes(it) }
        val derived = derive(pin, newSalt, ITERATIONS)
        val authKey = derived.copyOfRange(0, 32)
        val fileKey = derived.copyOfRange(32, 64)
        val verifier = hmac(authKey, "powerguard:verify:v2".toByteArray(Charsets.UTF_8) + device)
        val edit = stored.edit()
            .remove("hash")
            .putBoolean("on", true)
            .putInt("version", VERSION)
            .putString("kdf", "PBKDF2WithHmacSHA256")
            .putInt("iterations", ITERATIONS)
            .putString("salt", b64(newSalt))
            .putString("verifier", b64(verifier))
        key = SecretKeySpec(fileKey, "AES")
        // Rewrite the files under the new key, then save the new lock record.
        for ((name, plain) in plainFiles) {
            writeEncrypted(File(context.filesDir, name), plain)
        }
        edit.apply()
        derived.fill(0)
        authKey.fill(0)
        fileKey.fill(0)
        device.fill(0)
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
                encryptV2(text, secret) ?: return
            } else {
                text
            }
            writeAtomic(file, out)
        } catch (e: Exception) {
            Log.w(TAG, "cannot write ${file.name}")
        }
    }

    /** Read one file, or null when it is missing, encrypted and locked, or bad. */
    fun read(context: Context, file: File): String? {
        if (!file.isFile) return null
        return try {
            val text = file.readText()
            when {
                text.startsWith("$MAGIC_V2:") -> {
                    val secret = key ?: return null
                    decryptV2(text, secret)
                }
                text.startsWith("$MAGIC_V1:") -> {
                    // Old files are re-encrypted during the first unlock.
                    null
                }
                isLockOn(context) -> null
                else -> text
            }
        } catch (e: Exception) {
            Log.w(TAG, "cannot read ${file.name}")
            null
        }
    }

    /** True when a file holds encrypted text. */
    fun isEncrypted(file: File): Boolean = try {
        file.isFile && (file.readText().startsWith("$MAGIC_V2:") ||
            file.readText().startsWith("$MAGIC_V1:"))
    } catch (e: Exception) {
        false
    }

    private fun writeAtomic(file: File, text: String) {
        val parent = file.parentFile
        if (parent != null && !parent.isDirectory) parent.mkdirs()
        val temp = File(parent, file.name + ".tmp")
        temp.writeText(text)
        if (!temp.renameTo(file)) {
            file.writeText(text)
            temp.delete()
        }
    }

    private fun writeEncrypted(file: File, plain: String) {
        val secret = key ?: return
        val out = encryptV2(plain, secret) ?: return
        writeAtomic(file, out)
    }

    private fun derive(pin: String, salt: ByteArray, iterations: Int): ByteArray {
        val chars = pin.toCharArray()
        val spec = PBEKeySpec(chars, salt, iterations, KEY_BITS)
        return try {
            SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
                .generateSecret(spec).encoded
        } finally {
            spec.clearPassword()
            chars.fill('\u0000')
        }
    }

    private fun deriveLegacy(pin: String, salt: ByteArray): ByteArray {
        val chars = pin.toCharArray()
        val spec = PBEKeySpec(chars, salt, LEGACY_ITERATIONS, LEGACY_KEY_BITS)
        return try {
            SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
                .generateSecret(spec).encoded
        } finally {
            spec.clearPassword()
            chars.fill('\u0000')
        }
    }

    private fun hmac(keyBytes: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(keyBytes, "HmacSHA256"))
        return mac.doFinal(data)
    }

    private fun deviceSecret(context: Context, create: Boolean): ByteArray? {
        val stored = prefs(context)
        val blob = stored.getString("device_blob", null)
        if (!blob.isNullOrBlank()) {
            val opened = DeviceKeystore.openVaultSecret(blob)
            if (opened != null && opened.size == DEVICE_SECRET_BYTES) return opened
            if (!create) return null
        } else if (!create) {
            return null
        }
        val secret = ByteArray(DEVICE_SECRET_BYTES).also { SecureRandom().nextBytes(it) }
        val sealed = DeviceKeystore.sealVaultSecret(secret) ?: return null
        stored.edit().putString("device_blob", sealed).apply()
        return secret
    }

    private fun encryptV2(text: String, secret: SecretKey): String? {
        return try {
            val fileSalt = ByteArray(FILE_SALT_BYTES).also { SecureRandom().nextBytes(it) }
            val iv = ByteArray(IV_BYTES).also { SecureRandom().nextBytes(it) }
            val fileKey = fileKey(secret, fileSalt) ?: return null
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, fileKey, GCMParameterSpec(TAG_BITS, iv))
            val body = cipher.doFinal(text.toByteArray(Charsets.UTF_8))
            "$MAGIC_V2:$ITERATIONS:${b64(fileSalt)}:${b64(iv)}:${b64(body)}"
        } catch (e: Exception) {
            Log.w(TAG, "cannot encrypt")
            null
        }
    }

    private fun decryptV2(text: String, secret: SecretKey): String? {
        return try {
            val parts = text.split(':')
            if (parts.size != 5) {
                null
            } else {
                val fileSalt = Base64.decode(parts[2], Base64.NO_WRAP)
                val iv = Base64.decode(parts[3], Base64.NO_WRAP)
                val body = Base64.decode(parts[4], Base64.NO_WRAP)
                val fileKey = fileKey(secret, fileSalt) ?: return null
                val cipher = Cipher.getInstance("AES/GCM/NoPadding")
                cipher.init(Cipher.DECRYPT_MODE, fileKey, GCMParameterSpec(TAG_BITS, iv))
                String(cipher.doFinal(body), Charsets.UTF_8)
            }
        } catch (e: Exception) {
            // A wrong key, or a file that was changed. Both mean no data.
            null
        }
    }

    private fun decryptV1(text: String, secret: SecretKey): String? = try {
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
        null
    }

    private fun fileKey(master: SecretKey, salt: ByteArray): SecretKey? {
        val raw = master.encoded ?: return null
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(raw, "HmacSHA256"))
        mac.update("powerguard:file:v2".toByteArray(Charsets.UTF_8))
        mac.update(salt)
        return SecretKeySpec(mac.doFinal(), "AES")
    }

    private fun b64(bytes: ByteArray): String = Base64.encodeToString(bytes, Base64.NO_WRAP)
}
