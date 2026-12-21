package com.shadow.powerguard

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Small wrapper around Android Keystore for two separate AES-GCM keys.
 *
 * The vault key wraps a random per-install device secret. That secret is mixed
 * into the password verifier, so a copy of the preferences alone cannot be
 * cracked on another device without the Keystore key. The password-derived key
 * still encrypts the files.
 *
 * The secrets key protects app settings that contain credentials, such as the
 * GitHub token and webhook addresses.
 */
object DeviceKeystore {
    private const val PROVIDER = "AndroidKeyStore"
    private const val VAULT_ALIAS = "powerguard_vault_device_v2"
    private const val SECRETS_ALIAS = "powerguard_settings_v1"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val TAG_BITS = 128
    const val SECRET_PREFIX = "KS1:"

    private fun load(alias: String): SecretKey? = try {
        val store = KeyStore.getInstance(PROVIDER).apply { load(null) }
        store.getKey(alias, null) as? SecretKey
    } catch (e: Exception) {
        null
    }

    private fun getOrCreate(alias: String): SecretKey? = try {
        load(alias) ?: run {
            val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
            generator.init(
                KeyGenParameterSpec.Builder(
                    alias,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .setRandomizedEncryptionRequired(true)
                    .build()
            )
            generator.generateKey()
        }
    } catch (e: Exception) {
        null
    }

    private fun seal(alias: String, plain: ByteArray): String? {
        return try {
            val secret = getOrCreate(alias) ?: return null
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.ENCRYPT_MODE, secret)
            val iv = cipher.iv
            val body = cipher.doFinal(plain)
            b64(iv) + ":" + b64(body)
        } catch (e: Exception) {
            null
        }
    }

    private fun open(alias: String, blob: String): ByteArray? {
        return try {
            val secret = load(alias) ?: return null
            val parts = blob.split(':')
            if (parts.size != 2) return null
            val iv = Base64.decode(parts[0], Base64.NO_WRAP)
            val body = Base64.decode(parts[1], Base64.NO_WRAP)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, secret, GCMParameterSpec(TAG_BITS, iv))
            cipher.doFinal(body)
        } catch (e: Exception) {
            null
        }
    }

    fun sealVaultSecret(secret: ByteArray): String? = seal(VAULT_ALIAS, secret)

    fun openVaultSecret(blob: String): ByteArray? = open(VAULT_ALIAS, blob)

    fun deleteVaultKey() {
        try {
            val store = KeyStore.getInstance(PROVIDER).apply { load(null) }
            if (store.containsAlias(VAULT_ALIAS)) store.deleteEntry(VAULT_ALIAS)
        } catch (e: Exception) {
            // The lock is off, so a missing key is fine.
        }
    }

    fun sealSecret(text: String): String? =
        seal(SECRETS_ALIAS, text.toByteArray(Charsets.UTF_8))?.let { SECRET_PREFIX + it }

    fun openSecret(stored: String): String? {
        if (!stored.startsWith(SECRET_PREFIX)) return null
        return open(SECRETS_ALIAS, stored.removePrefix(SECRET_PREFIX))
            ?.toString(Charsets.UTF_8)
    }

    private fun b64(bytes: ByteArray): String = Base64.encodeToString(bytes, Base64.NO_WRAP)
}
