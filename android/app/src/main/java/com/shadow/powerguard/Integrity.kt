package com.shadow.powerguard

import android.app.Activity
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.AssetManager
import android.os.Build
import java.security.MessageDigest
import java.util.TreeMap

/**
 * Startup integrity check for bundled files, build metadata and the APK
 * signing certificate.
 *
 * The trusted baseline for assets is generated at build time from the exact
 * files in src/main/assets and compiled into the APK. The APK signature covers
 * that baseline. The expected signing certificate can be pinned at build time
 * with POWERGUARD_SIGNING_CERT_SHA256; if it is not set, the first run records
 * the certificate and later runs compare against it.
 *
 * A legitimate update brings its own new compiled baseline. The app also
 * stores a verified update registry: when the updater checks an APK hash and
 * signature and hands it to Android's installer, it records the expected
 * version and digest. The next start consumes that record, so a real update
 * refreshes the baseline without an alert. Missing, changed or unexpected
 * assets and changed build or signing metadata halt sensitive work.
 */
object Integrity {
    private const val PREFS = "powerguard_integrity"
    private const val KEY_SIGNING_PIN = "signing_pin"
    private const val KEY_MARKER = "verified_marker"
    private const val KEY_VERSION = "verified_version"
    private const val KEY_PENDING_VERSION = "pending_update_version"
    private const val KEY_PENDING_SHA = "pending_update_sha256"
    private const val KEY_PENDING_SIGNER = "pending_update_signer"
    private const val KEY_PENDING_AT = "pending_update_at"

    data class Failure(val items: List<String>)

    @Volatile
    private var result: Failure? = null

    @Volatile
    private var checked = false

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** Run the check once per process and return the failure, if any. */
    fun verifyIfNeeded(context: Context): Failure? {
        if (checked) return result
        synchronized(this) {
            if (!checked) {
                result = verify(context.applicationContext)
                checked = true
            }
        }
        return result
    }

    fun blocked(context: Context): Boolean = verifyIfNeeded(context) != null

    fun isFailed(): Boolean = result != null

    fun message(): String = result?.items?.joinToString("\n") ?: ""

    /** Check again now, even when this process passed an earlier check. */
    fun recheck(context: Context): Failure? {
        synchronized(this) {
            result = verify(context.applicationContext)
            checked = true
            return result
        }
    }

    /** True when the app may show this screen. Otherwise open the warning. */
    fun allowed(activity: Activity): Boolean {
        val protection = try {
            Settings.get(activity).tamperProtection
        } catch (e: Exception) {
            false
        }
        val failure = if (protection) recheck(activity) else verifyIfNeeded(activity)
        if (failure == null) return true
        try {
            activity.startActivity(Intent(activity, IntegrityActivity::class.java))
        } catch (e: Exception) {
            // The activity still finishes below, so no protected screen stays open.
        }
        activity.finish()
        return false
    }

    /** Stop background work, post a warning and open the warning screen. */
    fun halt(context: Context): Boolean {
        val failure = verifyIfNeeded(context) ?: return false
        try {
            Notifications.ensure(context)
            context.getSystemService(NotificationManager::class.java)?.notify(
                Notifications.INTEGRITY_ID,
                Notifications.integrityWarning(
                    context,
                    failure.items.firstOrNull() ?: "Protected files changed."
                )
            )
        } catch (e: Exception) {
            // The warning screen below is still attempted.
        }
        try {
            context.startActivity(
                Intent(context, IntegrityActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
            )
        } catch (e: Exception) {
            // Android can refuse a background activity start. The notification stays.
        }
        return true
    }

    /** Record one APK that passed the hash and signature checks in Updater. */
    fun registerVerifiedUpdate(
        context: Context,
        versionName: String,
        versionCode: Long,
        apkSha256: String,
        signerSha256: String
    ) {
        if (versionName.isBlank() || apkSha256.isBlank() || signerSha256.isBlank()) return
        prefs(context).edit()
            .putString(KEY_PENDING_VERSION, "$versionCode:$versionName")
            .putString(KEY_PENDING_SHA, apkSha256.lowercase())
            .putString(KEY_PENDING_SIGNER, signerSha256.lowercase())
            .putLong(KEY_PENDING_AT, System.currentTimeMillis())
            .apply()
    }

    /** SHA-256 of the app's current signing certificate, lowercase hex. */
    fun signingCertSha256(context: Context): String? {
        return try {
            val pm = context.packageManager
            val signatures = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                val info = pm.getPackageInfo(context.packageName, PackageManager.GET_SIGNING_CERTIFICATES)
                info.signingInfo?.apkContentsSigners
            } else {
                @Suppress("DEPRECATION")
                pm.getPackageInfo(context.packageName, PackageManager.GET_SIGNATURES).signatures
            }
            val first = signatures?.firstOrNull() ?: return null
            sha256(first.toByteArray())
        } catch (e: Exception) {
            null
        }
    }

    private fun verify(context: Context): Failure? {
        val failures = mutableListOf<String>()
        val prefs = prefs(context)
        val pm = context.packageManager
        val packageInfo = try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                pm.getPackageInfo(context.packageName, PackageManager.GET_SIGNING_CERTIFICATES)
            } else {
                @Suppress("DEPRECATION")
                pm.getPackageInfo(context.packageName, PackageManager.GET_SIGNATURES)
            }
        } catch (e: Exception) {
            failures.add("App package metadata is missing or unreadable.")
            null
        }

        var versionCode = -1L
        var versionName = ""
        if (packageInfo != null) {
            versionCode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                packageInfo.longVersionCode
            } else {
                @Suppress("DEPRECATION")
                packageInfo.versionCode.toLong()
            }
            versionName = packageInfo.versionName ?: ""
            if (packageInfo.packageName != IntegrityBaseline.PACKAGE_NAME ||
                context.packageName != IntegrityBaseline.PACKAGE_NAME
            ) {
                failures.add("Package name changed.")
            }
            if (versionCode != IntegrityBaseline.VERSION_CODE.toLong()) {
                failures.add("Build version code changed.")
            }
            if (versionName != IntegrityBaseline.VERSION_NAME) {
                failures.add("Build version name changed.")
            }
        }

        val signer = signingCertSha256(context)
        if (signer.isNullOrBlank()) {
            failures.add("App signing certificate is missing.")
        } else {
            val pinned = IntegrityBaseline.SIGNING_CERT_SHA256.trim().lowercase()
            val stored = prefs.getString(KEY_SIGNING_PIN, "") ?: ""
            val expected = if (pinned.isNotBlank()) pinned else stored
            if (expected.isBlank()) {
                // No build-time pin was supplied. Trust on first run, then compare.
                prefs.edit().putString(KEY_SIGNING_PIN, signer).apply()
            } else if (!MessageDigest.isEqual(expected.toByteArray(), signer.toByteArray())) {
                failures.add("App signing certificate changed.")
            }
        }

        val baseline = IntegrityBaseline.ASSETS
        val actual = TreeMap<String, String>()
        try {
            collectAssets(context.assets, "", actual)
        } catch (e: Exception) {
            failures.add("Bundled files could not be read.")
        }
        for ((path, expectedHash) in baseline) {
            val found = actual[path]
            if (found == null) {
                failures.add("Missing bundled file: $path")
            } else if (!expectedHash.equals(found, ignoreCase = true)) {
                failures.add("Changed bundled file: $path")
            }
        }
        for (path in actual.keys) {
            if (!baseline.containsKey(path) && isProtectedAssetPath(path, baseline)) {
                failures.add("Unexpected bundled file: $path")
            }
        }

        if (failures.isEmpty() && signer != null) {
            val currentVersion = "$versionCode:$versionName"
            val marker = marker(currentVersion, signer, actual)
            val oldMarker = prefs.getString(KEY_MARKER, "") ?: ""
            val oldVersion = prefs.getString(KEY_VERSION, "") ?: ""
            val storedSigner = prefs.getString(KEY_SIGNING_PIN, "") ?: ""
            val pendingVersion = prefs.getString(KEY_PENDING_VERSION, "") ?: ""
            val pendingSigner = prefs.getString(KEY_PENDING_SIGNER, "") ?: ""
            val pendingAt = prefs.getLong(KEY_PENDING_AT, 0L)
            val pendingFresh = pendingAt > 0L &&
                System.currentTimeMillis() - pendingAt < 30L * 24L * 60L * 60L * 1000L
            val registryMatch = pendingFresh && pendingVersion == currentVersion &&
                (pendingSigner.isBlank() || pendingSigner.equals(signer, ignoreCase = true))
            val signedUpdate = oldVersion.isNotBlank() && oldVersion != currentVersion &&
                (storedSigner.isBlank() || storedSigner.equals(signer, ignoreCase = true))

            if (oldMarker.isNotBlank() && oldMarker != marker) {
                if (!(registryMatch || signedUpdate)) {
                    failures.add("Verified file baseline changed without a valid update record.")
                } else if (registryMatch) {
                    DebugLog.log(context, "integrity: verified self-update $currentVersion")
                } else {
                    DebugLog.log(context, "integrity: verified signed update $oldVersion -> $currentVersion")
                }
            }

            if (failures.isEmpty()) {
                val edit = prefs.edit()
                    .putString(KEY_SIGNING_PIN, signer)
                    .putString(KEY_MARKER, marker)
                    .putString(KEY_VERSION, currentVersion)
                if (pendingFresh && pendingVersion == currentVersion) {
                    edit.remove(KEY_PENDING_VERSION)
                        .remove(KEY_PENDING_SHA)
                        .remove(KEY_PENDING_SIGNER)
                        .remove(KEY_PENDING_AT)
                }
                edit.apply()
            }
        }

        return if (failures.isEmpty()) null else Failure(failures.distinct())
    }

    /**
     * Only folders that hold a shipped asset are protected. Android libraries
     * merge their own assets into other top-level folders (geoid_map, images,
     * webkit, dexopt and similar). Those files are part of the signed APK, not
     * this app's baseline, so they must not be reported as tampering.
     */
    private fun isProtectedAssetPath(path: String, baseline: Map<String, String>): Boolean {
        val slash = path.indexOf('/')
        if (slash <= 0) return false
        val root = path.substring(0, slash)
        return baseline.keys.any { it.startsWith("$root/") }
    }

    private fun collectAssets(
        assets: AssetManager,
        dir: String,
        out: MutableMap<String, String>
    ) {
        val names = assets.list(dir) ?: return
        for (name in names.sorted()) {
            val path = if (dir.isEmpty()) name else "$dir/$name"
            val children = assets.list(path)
            if (!children.isNullOrEmpty()) {
                collectAssets(assets, path, out)
            } else {
                val md = MessageDigest.getInstance("SHA-256")
                assets.open(path).use { input ->
                    val buffer = ByteArray(8192)
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        md.update(buffer, 0, read)
                    }
                }
                out[path] = hex(md.digest())
            }
        }
    }

    private fun marker(version: String, signer: String, assets: Map<String, String>): String {
        val md = MessageDigest.getInstance("SHA-256")
        md.update("$version|$signer|".toByteArray(Charsets.UTF_8))
        for ((path, hash) in assets) {
            md.update("$path:$hash\n".toByteArray(Charsets.UTF_8))
        }
        return hex(md.digest())
    }

    private fun sha256(bytes: ByteArray): String =
        hex(MessageDigest.getInstance("SHA-256").digest(bytes))

    private fun hex(bytes: ByteArray): String {
        val out = StringBuilder(bytes.size * 2)
        for (b in bytes) out.append(String.format("%02x", b.toInt() and 0xFF))
        return out.toString()
    }
}
