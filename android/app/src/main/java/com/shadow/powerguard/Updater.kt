package com.shadow.powerguard

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings as AndroidSettings
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.time.OffsetDateTime
import java.util.Date
import java.util.Locale

/**
 * Asks GitHub for PowerGuard releases and compares them with the version on
 * the phone. It can download an APK and hand it to Android's installer. Android
 * still asks the user to allow the install: an app cannot install silently.
 */
object Updater {
    private const val DEFAULT_REPO = "shadow-srpc/Titanium"
    private const val PREF = "powerguard"
    private const val KEY_HISTORY = "installed_versions"

    data class Release(
        val tag: String,
        val name: String,
        val page: String,
        val apk: String,
        val notes: String,
        val publishedAt: Long,
        val sizeBytes: Long,
        val prerelease: Boolean,
        val draft: Boolean = false
    )

    data class InstalledVersion(val version: String, val tag: String, val installedAt: Long)

    @Volatile
    var lastError: String = ""

    @Volatile
    var lastRateLimited: Boolean = false

    @Volatile
    var lastDownloaded: File? = null

    fun currentVersion(context: Context): String = try {
        context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "?"
    } catch (e: Exception) {
        "?"
    }

    /**
     * True when [remote] is newer than [current]. A final release is newer
     * than its betas, and beta.2 is newer than beta.1.
     */
    fun newer(remote: String, current: String): Boolean {
        val a = parseVersion(remote)
        val b = parseVersion(current)
        for (i in 0 until maxOf(a.core.size, b.core.size)) {
            val x = a.core.getOrElse(i) { 0 }
            val y = b.core.getOrElse(i) { 0 }
            if (x != y) return x > y
        }
        if (a.pre.isEmpty() && b.pre.isEmpty()) return false
        if (a.pre.isEmpty()) return true
        if (b.pre.isEmpty()) return false
        for (i in 0 until maxOf(a.pre.size, b.pre.size)) {
            val x = a.pre.getOrNull(i)
            val y = b.pre.getOrNull(i)
            if (x == null) return false
            if (y == null) return true
            val xn = x.toIntOrNull()
            val yn = y.toIntOrNull()
            val order = when {
                xn != null && yn != null -> xn.compareTo(yn)
                xn != null -> -1
                yn != null -> 1
                else -> x.compareTo(y)
            }
            if (order != 0) return order > 0
        }
        return false
    }

    fun title(release: Release): String {
        val name = release.name.ifBlank { "Version ${release.tag}" }
        val bare = release.tag.trim().removePrefix("v").removePrefix("V")
        val hasTag = name.contains(release.tag, ignoreCase = true) ||
            (bare.isNotBlank() && name.contains(bare, ignoreCase = true))
        val label = if (hasTag) name else "$name (${release.tag})"
        val prefix = when {
            release.draft -> "Dev: "
            release.prerelease -> "Beta: "
            else -> ""
        }
        return prefix + label
    }

    private fun tokenFor(settings: Settings): String =
        if (settings.updateDevBeta) settings.githubToken.trim() else ""

    /** Turn the typed repository link into owner/repo, or use the default. */
    private fun repo(settings: Settings): String {
        var text = settings.updateRepo.trim().trimEnd('/')
        for (prefix in listOf(
            "https://github.com/",
            "http://github.com/",
            "https://www.github.com/",
            "www.github.com/",
            "github.com/"
        )) {
            if (text.startsWith(prefix, ignoreCase = true)) {
                text = text.substring(prefix.length)
                break
            }
        }
        text = text.removeSuffix(".git").trim('/')
        val parts = text.split('/')
        if (parts.size == 2 && parts[0].isNotBlank() && parts[1].isNotBlank() &&
            parts.none { it.any(Char::isWhitespace) }
        ) {
            return "${parts[0]}/${parts[1]}"
        }
        return DEFAULT_REPO
    }

    private fun api(settings: Settings, suffix: String): String =
        "https://api.github.com/repos/${repo(settings)}/releases$suffix"

    private fun headers(connection: HttpURLConnection, token: String) {
        connection.setRequestProperty("Accept", "application/vnd.github+json")
        connection.setRequestProperty("User-Agent", "PowerGuard-Android")
        if (token.isNotBlank()) connection.setRequestProperty("Authorization", "Bearer $token")
    }

    private data class Reply(val code: Int, val body: String)

    private fun get(url: String, token: String): Reply {
        val connection = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 8000
            readTimeout = 8000
            instanceFollowRedirects = true
            headers(this, token)
        }
        return try {
            val code = connection.responseCode
            val stream = if (code in 200..299) connection.inputStream else connection.errorStream
            Reply(code, stream?.bufferedReader()?.use { it.readText() } ?: "")
        } finally {
            connection.disconnect()
        }
    }

    /**
     * The newest release the settings allow, or null when it is not newer or
     * the network failed. The normal channel takes final releases. Beta takes
     * pre-releases too. Dev beta takes drafts and dev builds, and can use the
     * GitHub token typed in Settings.
     */
    fun check(context: Context): Release? {
        lastError = ""
        lastRateLimited = false
        val settings = Settings.get(context)
        if (settings.offlineOn) {
            lastError = "Offline mode is on, so update checks are paused."
            return null
        }
        val current = currentVersion(context)
        val dev = settings.updateDevBeta
        val includeBeta = settings.updatePrerelease || dev
        val token = tokenFor(settings)
        return try {
            val reply = get(api(settings, "?per_page=100"), token)
            when (reply.code) {
                200 -> {
                    val list = JSONArray(reply.body)
                    var anyAllowed = false
                    var newerBeta = false
                    var newerDev = false
                    var best: Release? = null
                    for (i in 0 until list.length()) {
                        val json = list.optJSONObject(i) ?: continue
                        val draft = json.optBoolean("draft", false)
                        if (draft && !(dev && token.isNotBlank())) continue
                        val release = releaseFrom(json) ?: continue
                        val devTag = release.draft ||
                            release.tag.contains("dev", ignoreCase = true) ||
                            release.name.contains("dev", ignoreCase = true)
                        if (release.prerelease && !includeBeta) {
                            if (newer(release.tag, current)) newerBeta = true
                            continue
                        }
                        if (!includeBeta && devTag) {
                            if (newer(release.tag, current)) newerDev = true
                            continue
                        }
                        anyAllowed = true
                        if (!newer(release.tag, current)) continue
                        if (best == null || newer(release.tag, best.tag)) best = release
                    }
                    if (best == null) {
                        lastError = when {
                            newerDev ->
                                "A newer dev beta is available. Turn on Download dev beta updates in Settings, Updates."
                            newerBeta ->
                                "A newer beta is available. Turn on Include beta and pre-release updates in Settings, Updates."
                            !anyAllowed && includeBeta ->
                                "GitHub has no published release with a version tag."
                            !anyAllowed ->
                                "GitHub has no normal release with a version tag."
                            else -> ""
                        }
                    }
                    best
                }
                401 -> {
                    lastError = "GitHub rejected the request. Check the token in Settings, Updates, and that the repository is public."
                    null
                }
                403, 429 -> {
                    lastRateLimited = true
                    lastError = if (token.isBlank()) {
                        "GitHub asked for a pause: the hourly check limit is full. Add a token for dev beta updates, or wait a while."
                    } else {
                        "GitHub asked for a pause or refused the token. Check the token, or wait a while."
                    }
                    null
                }
                404 -> {
                    lastError = "GitHub has no published release for this app, or the repository is private. A dev beta token may be needed."
                    null
                }
                else -> {
                    lastError = "GitHub answered with HTTP ${reply.code}."
                    null
                }
            }
        } catch (e: Exception) {
            lastError = "The phone could not reach GitHub. Check the connection."
            null
        }
    }

    /** One release from the GitHub list. A blank tag is skipped. */
    private fun releaseFrom(json: JSONObject): Release? {
        val tag = json.optString("tag_name")
        if (tag.isBlank()) return null
        val assets = json.optJSONArray("assets")
        var apk = ""
        var size = 0L
        if (assets != null) {
            for (i in 0 until assets.length()) {
                val asset = assets.optJSONObject(i) ?: continue
                if (asset.optString("name").endsWith(".apk", true)) {
                    apk = asset.optString("browser_download_url")
                    size = asset.optLong("size", 0L)
                    if (apk.isNotBlank()) break
                }
            }
        }
        val name = json.optString("name")
            .takeUnless { it.isBlank() || it == "null" }
            ?: "Titanium Guard $tag"
        val notes = json.optString("body").takeUnless { it == "null" } ?: ""
        return Release(
            tag = tag,
            name = name,
            page = json.optString("html_url"),
            apk = apk,
            notes = notes,
            publishedAt = publishedAt(json.optString("published_at")),
            sizeBytes = size,
            prerelease = isPrerelease(json, tag),
            draft = json.optBoolean("draft", false)
        )
    }

    private fun isPrerelease(json: JSONObject, tag: String): Boolean =
        json.optBoolean("prerelease", false) ||
            tag.trim().removePrefix("v").removePrefix("V").contains('-')

    /** Find one release by its exact tag, for the rollback list. */
    fun releaseByTag(context: Context, tag: String): Release? {
        val settings = Settings.get(context)
        val token = tokenFor(settings)
        val clean = tag.trim()
        return try {
            var reply = get(api(settings, "/tags/$clean"), token)
            if (reply.code == 404 && !clean.startsWith("v", ignoreCase = true)) {
                reply = get(api(settings, "/tags/v$clean"), token)
            }
            if (reply.code != 200) {
                lastError = "Release $clean was not found."
                return null
            }
            releaseFrom(JSONObject(reply.body))
        } catch (e: Exception) {
            lastError = "The phone could not reach GitHub for that release."
            null
        }
    }

    /**
     * Download the APK for [release] into the app's external Download folder.
     * Returns the file, or null on failure with [lastError] set.
     */
    fun downloadApk(context: Context, release: Release): File? {
        lastError = ""
        lastDownloaded = null
        if (release.apk.isBlank()) {
            lastError = "This release has no APK file."
            return null
        }
        val settings = Settings.get(context)
        val token = tokenFor(settings)
        val dir = context.getExternalFilesDir("Download") ?: File(context.filesDir, "downloads")
        if (!dir.isDirectory && !dir.mkdirs()) {
            lastError = "Cannot create the download folder."
            return null
        }
        val safeTag = release.tag.trim().removePrefix("v").replace(Regex("[^A-Za-z0-9._-]"), "_")
        val file = File(dir, "TitaniumGuard-$safeTag.apk")
        if (file.isFile && file.length() > 0 && (release.sizeBytes <= 0L || file.length() == release.sizeBytes)) {
            lastDownloaded = file
            return file
        }
        val temp = File(dir, file.name + ".part")
        return try {
            var url = release.apk
            var redirects = 0
            while (true) {
                val connection = (URL(url).openConnection() as HttpURLConnection).apply {
                    requestMethod = "GET"
                    connectTimeout = 12000
                    readTimeout = 30000
                    instanceFollowRedirects = false
                    setRequestProperty("User-Agent", "PowerGuard-Android")
                    val host = URL(url).host.lowercase(Locale.US)
                    if (token.isNotBlank() && (host.endsWith("github.com") || host.endsWith("githubusercontent.com"))) {
                        setRequestProperty("Authorization", "Bearer $token")
                    }
                }
                val code = connection.responseCode
                if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                    val next = connection.getHeaderField("Location")
                    connection.disconnect()
                    if (next.isNullOrBlank() || redirects >= 5) {
                        lastError = "The download redirect was not valid."
                        return null
                    }
                    url = if (next.startsWith("http")) next else URL(URL(url), next).toString()
                    redirects += 1
                    continue
                }
                if (code != 200) {
                    connection.disconnect()
                    lastError = "Download failed with HTTP $code."
                    return null
                }
                connection.inputStream.use { input ->
                    temp.outputStream().use { output -> input.copyTo(output) }
                }
                connection.disconnect()
                if (!temp.renameTo(file)) {
                    temp.copyTo(file, overwrite = true)
                    temp.delete()
                }
                lastDownloaded = file
                DebugLog.log(context, "update: downloaded ${release.tag}")
                return file
            }
            @Suppress("UNREACHABLE_CODE")
            file
        } catch (e: Exception) {
            lastError = "Download failed. Check the connection and the token."
            DebugLog.log(context, "update: download failed: ${e.message}")
            temp.delete()
            null
        }
    }

    /** True when Android lets this app ask its installer to open an APK. */
    fun canInstall(context: Context): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.O || context.packageManager.canRequestPackageInstalls()

    fun openInstallSettings(context: Context) {
        try {
            context.startActivity(
                Intent(
                    AndroidSettings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${context.packageName}")
                ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            )
        } catch (e: Exception) {
            lastError = "Open Android settings, Apps, Titanium Guard, Install unknown apps."
        }
    }

    /** Hand the downloaded APK to Android's installer. Returns false if settings must be opened. */
    fun installApk(context: Context, file: File): Boolean {
        if (!file.isFile) {
            lastError = "The APK file is missing. Download it first."
            return false
        }
        if (!canInstall(context)) {
            lastError = "Allow Titanium Guard to install unknown apps, then press Install to continue."
            openInstallSettings(context)
            return false
        }
        return try {
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(intent)
            true
        } catch (e: Exception) {
            lastError = "No installer could open the APK."
            false
        }
    }

    /** Remember the version that ran on this phone, for the rollback list. */
    fun recordInstalled(context: Context) {
        val version = currentVersion(context)
        if (version.isBlank() || version == "?") return
        val prefs = context.applicationContext.getSharedPreferences(PREF, Context.MODE_PRIVATE)
        val list = installedHistory(context).toMutableList()
        list.removeAll { it.version == version }
        list.add(0, InstalledVersion(version, "v$version", System.currentTimeMillis()))
        val array = JSONArray()
        list.take(30).forEach { item ->
            array.put(
                JSONObject()
                    .put("version", item.version)
                    .put("tag", item.tag)
                    .put("at", item.installedAt)
            )
        }
        prefs.edit().putString(KEY_HISTORY, array.toString()).apply()
    }

    /** Every version that has run on this phone, newest first. */
    fun installedHistory(context: Context): List<InstalledVersion> {
        val prefs = context.applicationContext.getSharedPreferences(PREF, Context.MODE_PRIVATE)
        val raw = prefs.getString(KEY_HISTORY, "") ?: ""
        if (raw.isBlank()) return emptyList()
        return try {
            val array = JSONArray(raw)
            (0 until array.length()).mapNotNull { i ->
                val o = array.optJSONObject(i) ?: return@mapNotNull null
                InstalledVersion(
                    version = o.optString("version"),
                    tag = o.optString("tag"),
                    installedAt = o.optLong("at", 0L)
                )
            }.filter { it.version.isNotBlank() }
        } catch (e: Exception) {
            emptyList()
        }
    }

    private data class Version(val core: List<Int>, val pre: List<String>)

    private fun parseVersion(text: String): Version {
        val clean = text.trim().removePrefix("v").removePrefix("V").substringBefore('+')
        val core = clean.substringBefore('-')
            .split('.')
            .map { it.toIntOrNull() ?: 0 }
        val pre = if (clean.contains('-')) {
            clean.substringAfter('-')
                .split('.')
                .filter { it.isNotEmpty() }
                .map { it.lowercase() }
        } else {
            emptyList()
        }
        return Version(core, pre)
    }

    fun dateText(ms: Long): String = if (ms <= 0L) "" else {
        SimpleDateFormat("d MMM yyyy", Locale.getDefault()).format(Date(ms))
    }

    fun sizeText(bytes: Long): String = when {
        bytes <= 0L -> ""
        bytes >= 1024L * 1024L -> String.format(Locale.getDefault(), "%.1f MB", bytes / 1048576.0)
        else -> "${bytes / 1024L} KB"
    }

    fun notesPreview(notes: String, limit: Int = 220): String {
        val clean = notes
            .lineSequence()
            .map { it.replace("**", "").replace("#", "").replace("`", "").trim() }
            .filter { it.isNotEmpty() && it != "---" }
            .joinToString("\n")
        return if (clean.length <= limit) clean else clean.take(limit).trimEnd() + "…"
    }

    private fun publishedAt(text: String): Long = try {
        if (text.isBlank()) 0L else OffsetDateTime.parse(text).toInstant().toEpochMilli()
    } catch (e: Exception) {
        0L
    }
}
