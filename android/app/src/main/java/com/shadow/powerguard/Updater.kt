package com.shadow.powerguard

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings as AndroidSettings
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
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
        val draft: Boolean = false,
        val apkSha256: String = ""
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
    fun repo(settings: Settings): String {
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

    /** True when a tag or name carries a standalone dev marker, not words such as device or developer. */
    fun isDevTag(tag: String, name: String): Boolean {
        val token = Regex("(?i)^dev\\d*$")
        fun hasDev(text: String): Boolean =
            text.split(Regex("[^A-Za-z0-9]+")).any { it.isNotBlank() && token.matches(it) }
        return hasDev(tag) || hasDev(name)
    }

    private fun headers(connection: HttpURLConnection, token: String, accept: String) {
        connection.setRequestProperty("Accept", accept)
        connection.setRequestProperty("User-Agent", "PowerGuard-Android")
        if (token.isNotBlank()) connection.setRequestProperty("Authorization", "Bearer $token")
    }

    private data class Reply(val code: Int, val body: String, val location: String = "")

    private class FetchError(message: String, val rateLimited: Boolean = false) : Exception(message)

    private fun get(url: String, token: String, accept: String): Reply {
        val connection = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 8000
            readTimeout = 8000
            instanceFollowRedirects = false
            headers(this, token, accept)
        }
        return try {
            val code = connection.responseCode
            val location = connection.getHeaderField("Location") ?: ""
            val stream = if (code in 200..299) connection.inputStream else connection.errorStream
            Reply(code, stream?.bufferedReader()?.use { it.readText() } ?: "", location)
        } finally {
            connection.disconnect()
        }
    }

    private fun failCode(code: Int, token: String): Nothing {
        when (code) {
            401 -> throw FetchError("GitHub rejected the request. Check the token in Settings, Updates, and that the repository is public.")
            403, 429 -> throw FetchError(
                if (token.isBlank()) {
                    "GitHub asked for a pause: the hourly check limit is full. Add a token for dev beta updates, or wait a while."
                } else {
                    "GitHub asked for a pause or refused the token. Check the token, or wait a while."
                },
                rateLimited = true
            )
            404 -> throw FetchError("GitHub has no published release for this app, or the repository is private. A dev beta token may be needed.")
            else -> throw FetchError("GitHub answered with HTTP $code.")
        }
    }

    /** True when release notes or the title carry the skip marker. */
    fun skipped(text: String): Boolean {
        val lower = text.lowercase(Locale.US)
        val markers = listOf(
            "[skip]",
            "[skip update]",
            "[blocked]",
            "[do not install]",
            "skip: true",
            "skip: yes",
            "blocked: true",
            "blocked: yes",
            "do not install this update",
            "skip this update"
        )
        return markers.any { lower.contains(it) }
    }

    private fun decodeEntities(text: String): String {
        if ('&' !in text) return text
        val out = StringBuilder(text.length)
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (c == '&') {
                val end = text.indexOf(';', i)
                if (end in (i + 1)..(i + 10)) {
                    val entity = text.substring(i + 1, end)
                    val replacement: String? = when (entity) {
                        "amp" -> "&"
                        "lt" -> "<"
                        "gt" -> ">"
                        "quot" -> "\""
                        "apos" -> "'"
                        "nbsp" -> " "
                        "hellip" -> "..."
                        "mdash", "ndash" -> "-"
                        else -> {
                            val code = when {
                                entity.startsWith("#x", true) -> entity.substring(2).toIntOrNull(16)
                                entity.startsWith("#") -> entity.substring(1).toIntOrNull()
                                else -> null
                            }
                            if (code != null && code in 0..0x10FFFF) String(Character.toChars(code)) else null
                        }
                    }
                    if (replacement != null) {
                        out.append(replacement)
                        i = end + 1
                        continue
                    }
                }
            }
            out.append(c)
            i += 1
        }
        return out.toString()
    }

    private fun htmlToText(html: String): String {
        var text = decodeEntities(html)
        for ((from, to) in listOf(
            "<h1>" to "# ", "</h1>" to "\n\n",
            "<h2>" to "## ", "</h2>" to "\n\n",
            "<h3>" to "### ", "</h3>" to "\n\n",
            "<li>" to "- ", "</li>" to "\n",
            "</p>" to "\n\n", "<br>" to "\n", "<br/>" to "\n", "<br />" to "\n",
            "<strong>" to "**", "</strong>" to "**",
            "<b>" to "**", "</b>" to "**",
            "<em>" to "*", "</em>" to "*",
            "<i>" to "*", "</i>" to "*",
            "<code>" to "`", "</code>" to "`"
        )) {
            text = text.replace(from, to)
        }
        val out = StringBuilder(text.length)
        var inTag = false
        for (ch in text) {
            when (ch) {
                '<' -> inTag = true
                '>' -> inTag = false
                else -> if (!inTag) out.append(ch)
            }
        }
        return out.toString().lines().joinToString("\n") { it.trim() }.trim()
    }

    private fun fieldAfter(block: String, open: String, close: String): String {
        val start = block.indexOf(open)
        if (start < 0) return ""
        val rest = block.substring(start)
        val tagEnd = rest.indexOf('>')
        if (tagEnd < 0) return ""
        val after = rest.substring(tagEnd + 1)
        val end = after.indexOf(close)
        return (if (end < 0) after else after.substring(0, end)).trim()
    }

    private data class FeedRelease(
        val tag: String,
        val name: String,
        val notes: String,
        val publishedAt: Long,
        val prerelease: Boolean
    )

    /** The tag `/releases/latest` redirects to. It is a github.com page, not an API call. */
    private fun latestTag(settings: Settings, token: String): String {
        val url = "https://github.com/${repo(settings)}/releases/latest"
        val reply = get(url, token, "text/html,application/atom+xml")
        if (reply.code in 300..399) {
            val raw = reply.location.substringAfter("/releases/tag/", "")
            val tag = decodeEntities(
                raw.substringBefore('?').substringBefore('#').trim('/').replace("%20", " ")
            )
            if (tag.isBlank()) throw FetchError("GitHub did not redirect to a release tag.")
            return tag
        }
        if (reply.code != 200) failCode(reply.code, token)
        val fromBody = reply.body.substringAfter("/releases/tag/", "")
            .substringBefore('"').substringBefore('<').substringBefore('?').trim('/')
            .replace("%20", " ")
        if (fromBody.isNotBlank()) return decodeEntities(fromBody)
        throw FetchError("GitHub did not redirect to a release tag.")
    }

    /** Every release in the public Atom feed, newest first. No API quota is used. */
    private fun feedReleases(settings: Settings, token: String): List<FeedRelease> {
        val url = "https://github.com/${repo(settings)}/releases.atom"
        val reply = get(url, token, "application/atom+xml")
        if (reply.code != 200) failCode(reply.code, token)
        val out = mutableListOf<FeedRelease>()
        for (block in reply.body.split("<entry>").drop(1)) {
            val entry = block.substringBefore("</entry>")
            val pos = entry.indexOf("releases/tag/")
            if (pos < 0) continue
            val rawTag = entry.substring(pos + "releases/tag/".length)
                .substringBefore('"').substringBefore('<').substringBefore('?').substringBefore('#').trim()
            if (rawTag.isBlank()) continue
            val tag = decodeEntities(rawTag)
            val title = decodeEntities(fieldAfter(entry, "<title>", "</title>")).trim()
            val updated = decodeEntities(fieldAfter(entry, "<updated>", "</updated>")).trim()
            val content = fieldAfter(entry, "<content", "</content>")
            out.add(
                FeedRelease(
                    tag = tag,
                    name = if (title.isBlank()) "Titanium Guard $tag" else title,
                    notes = htmlToText(content),
                    publishedAt = publishedAt(updated),
                    prerelease = tag.trim().removePrefix("v").removePrefix("V").contains('-')
                )
            )
        }
        if (out.isEmpty()) {
            throw FetchError("GitHub has no published release with a version tag for that repository. Publish one.")
        }
        return out
    }

    private data class PublicAsset(val name: String, val url: String, val sha256: String)

    /** File links from the public expanded assets page for one tag. */
    private fun expandedAssets(settings: Settings, tag: String, token: String): List<PublicAsset> {
        val url = "https://github.com/${repo(settings)}/releases/expanded_assets/$tag"
        val reply = get(url, token, "text/html,application/atom+xml")
        if (reply.code != 200) failCode(reply.code, token)
        val out = mutableListOf<PublicAsset>()
        val body = reply.body
        var from = 0
        while (true) {
            val pos = body.indexOf("/releases/download/", from)
            if (pos < 0) break
            val before = body.substring(0, pos)
            val dq = before.lastIndexOf('"')
            val sq = before.lastIndexOf('\'')
            val quoteAt = maxOf(dq, sq)
            if (quoteAt < 0) { from = pos + 1; continue }
            val quote = body[quoteAt]
            val hrefEnd = body.indexOf(quote, pos)
            if (hrefEnd < 0) break
            val href = decodeEntities(body.substring(quoteAt + 1, hrefEnd))
            from = hrefEnd + 1
            val after = href.substringAfter("/releases/download/", "")
            val hrefTag = after.substringBefore('/')
            val file = after.substringAfter('/', "").substringBefore('?').substringBefore('#').replace("%20", " ")
            if (!hrefTag.equals(tag, true) || file.isBlank()) continue
            if (out.any { it.name.equals(file, true) }) continue
            val full = if (href.startsWith("http://") || href.startsWith("https://")) href
                else "https://github.com/${href.trimStart('/')}"
            val rowStart = body.lastIndexOf("<li", pos).let { if (it < 0) pos else it }
            val rowEnd = body.indexOf("</li>", hrefEnd).let { if (it < 0) minOf(body.length, hrefEnd + 1500) else it }
            val row = body.substring(rowStart, rowEnd)
            val digest = Regex("sha256:([0-9a-fA-F]{64})", RegexOption.IGNORE_CASE)
                .find(row)?.groupValues?.get(1)?.lowercase(Locale.US) ?: ""
            out.add(PublicAsset(file, full, digest))
        }
        return out
    }

    private fun releaseFromPublic(
        settings: Settings,
        tag: String,
        token: String,
        feed: List<FeedRelease>? = null
    ): Release? {
        val list = feed ?: feedReleases(settings, token)
        val entry = list.firstOrNull { it.tag.equals(tag, true) }
        if (entry != null && skipped(entry.name + "\n" + entry.notes)) return null
        val assets = expandedAssets(settings, tag, token)
        val apk = assets.firstOrNull { it.name.endsWith(".apk", true) }
        if (entry == null && apk == null) return null
        val cleanTag = entry?.tag ?: tag
        return Release(
            tag = cleanTag,
            name = entry?.name ?: "Titanium Guard $cleanTag",
            page = "https://github.com/${repo(settings)}/releases/tag/$cleanTag",
            apk = apk?.url ?: "",
            notes = entry?.notes ?: "",
            publishedAt = entry?.publishedAt ?: 0L,
            sizeBytes = 0L,
            prerelease = entry?.prerelease
                ?: cleanTag.trim().removePrefix("v").removePrefix("V").contains('-'),
            draft = false,
            apkSha256 = apk?.sha256 ?: ""
        )
    }

    private fun normalChannelHints(feed: List<FeedRelease>, current: String) {
        var newerBeta = false
        var newerDev = false
        for (entry in feed) {
            if (!newer(entry.tag, current)) continue
            if (skipped(entry.name + "\n" + entry.notes)) continue
            if (entry.prerelease) newerBeta = true
            if (isDevTag(entry.tag, entry.name)) newerDev = true
        }
        lastError = when {
            newerDev -> "A newer dev beta is available. Turn on Download dev beta updates in Settings, Updates."
            newerBeta -> "A newer beta is available. Turn on Include beta and pre-release updates in Settings, Updates."
            else -> ""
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
            if (!includeBeta) {
                val tag = latestTag(settings, token)
                val feed = try {
                    feedReleases(settings, token)
                } catch (e: Exception) {
                    emptyList()
                }
                val latestEntry = feed.firstOrNull { it.tag.equals(tag, true) }
                val latestIsDev = isDevTag(tag, latestEntry?.name ?: "") || latestEntry?.prerelease == true
                val latestSkipped = latestEntry != null &&
                    skipped(latestEntry.name + "\n" + latestEntry.notes)
                if (!latestIsDev && !latestSkipped) {
                    if (!newer(tag, current)) {
                        normalChannelHints(feed, current)
                        return null
                    }
                    val release = releaseFromPublic(settings, tag, token, feed)
                    if (release == null) {
                        lastError = "GitHub has no release details for $tag."
                        return null
                    }
                    return release
                }
                // The normal channel never takes a dev or pre-release tag, and
                // it ignores a release marked with [skip].
                var best: FeedRelease? = null
                for (entry in feed) {
                    if (entry.prerelease || isDevTag(entry.tag, entry.name)) continue
                    if (skipped(entry.name + "\n" + entry.notes)) continue
                    if (!newer(entry.tag, current)) continue
                    if (best == null || newer(entry.tag, best.tag)) best = entry
                }
                if (best != null) return releaseFromPublic(settings, best.tag, token, feed)
                normalChannelHints(feed, current)
                return null
            }
            val feed = feedReleases(settings, token)
            var anyAllowed = false
            var best: FeedRelease? = null
            for (release in feed) {
                val devTag = isDevTag(release.tag, release.name)
                if (release.prerelease && !includeBeta) continue
                if (!includeBeta && devTag) continue
                if (skipped(release.name + "\n" + release.notes)) continue
                anyAllowed = true
                if (!newer(release.tag, current)) continue
                if (best == null || newer(release.tag, best.tag)) best = release
            }
            if (best == null) {
                lastError = when {
                    !anyAllowed && includeBeta ->
                        "GitHub has no published release with a version tag."
                    !anyAllowed ->
                        "GitHub has no normal release with a version tag."
                    else -> ""
                }
                return null
            }
            val release = releaseFromPublic(settings, best.tag, token, feed)
            if (release == null) lastError = "GitHub has no release details for ${best.tag}."
            release
        } catch (e: FetchError) {
            lastRateLimited = e.rateLimited
            lastError = e.message ?: "GitHub could not be reached."
            null
        } catch (e: Exception) {
            lastError = "The phone could not reach GitHub. Check the connection."
            null
        }
    }

    /** Find one release by its exact tag, for the rollback list. */
    fun releaseByTag(context: Context, tag: String): Release? {
        val settings = Settings.get(context)
        val token = tokenFor(settings)
        val clean = tag.trim()
        return try {
            val feed = feedReleases(settings, token)
            var release = releaseFromPublic(settings, clean, token, feed)
            if (release == null && !clean.startsWith("v", ignoreCase = true)) {
                release = releaseFromPublic(settings, "v$clean", token, feed)
            }
            if (release == null) lastError = "Release $clean was not found."
            release
        } catch (e: FetchError) {
            lastError = e.message ?: "Release $clean was not found."
            null
        } catch (e: Exception) {
            lastError = "The phone could not reach GitHub for that release."
            null
        }
    }

    /**
     * Download the APK for [release] into the app's private download folder.
     * The file must match the release hash (when GitHub gives one) and the
     * app's signing certificate. Returns the file, or null with [lastError] set.
     */
    fun downloadApk(context: Context, release: Release): File? {
        lastError = ""
        lastDownloaded = null
        if (skipped(release.name + "\n" + release.notes)) {
            lastError = "This release is marked skip and will not be installed."
            return null
        }
        if (release.apk.isBlank()) {
            lastError = "This release has no APK file."
            return null
        }
        if (!release.apk.startsWith("https://", ignoreCase = true)) {
            lastError = "The update link is not HTTPS."
            return null
        }
        if (!isGitHubHost(URL(release.apk).host.lowercase(Locale.US))) {
            lastError = "The update link is not a GitHub address."
            return null
        }
        val settings = Settings.get(context)
        val token = tokenFor(settings)
        val dir = File(context.applicationContext.filesDir, "downloads")
        if (!dir.isDirectory && !dir.mkdirs()) {
            lastError = "Cannot create the download folder."
            return null
        }
        val safeTag = release.tag.trim().removePrefix("v").replace(Regex("[^A-Za-z0-9._-]"), "_")
        val file = File(dir, "TitaniumGuard-$safeTag.apk")
        if (file.isFile && file.length() > 0 && (release.sizeBytes <= 0L || file.length() == release.sizeBytes)) {
            val hashOk = release.apkSha256.isBlank() ||
                sha256File(file).equals(release.apkSha256, ignoreCase = true)
            if (hashOk && apkSignedByApp(context, file)) {
                lastDownloaded = file
                return file
            }
            file.delete()
        }
        val temp = File(dir, file.name + ".part")
        return try {
            var url = release.apk
            var redirects = 0
            val digest = MessageDigest.getInstance("SHA-256")
            while (true) {
                val connection = (URL(url).openConnection() as HttpURLConnection).apply {
                    requestMethod = "GET"
                    connectTimeout = 12000
                    readTimeout = 30000
                    instanceFollowRedirects = false
                    setRequestProperty("User-Agent", "PowerGuard-Android")
                    val host = URL(url).host.lowercase(Locale.US)
                    if (token.isNotBlank() && isGitHubHost(host)) {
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
                    val nextUrl = if (next.startsWith("http", ignoreCase = true)) next else URL(URL(url), next).toString()
                    if (!nextUrl.startsWith("https://", ignoreCase = true) ||
                        !isGitHubHost(URL(nextUrl).host.lowercase(Locale.US))
                    ) {
                        lastError = "The download redirect went to an untrusted address."
                        return null
                    }
                    url = nextUrl
                    redirects += 1
                    continue
                }
                if (code != 200) {
                    connection.disconnect()
                    lastError = "Download failed with HTTP $code."
                    return null
                }
                connection.inputStream.use { input ->
                    temp.outputStream().use { output ->
                        val buffer = ByteArray(8192)
                        while (true) {
                            val read = input.read(buffer)
                            if (read < 0) break
                            digest.update(buffer, 0, read)
                            output.write(buffer, 0, read)
                        }
                    }
                }
                connection.disconnect()
                val actual = digest.digest().joinToString("") { "%02x".format(it) }
                if (release.apkSha256.isNotBlank() &&
                    !actual.equals(release.apkSha256, ignoreCase = true)
                ) {
                    temp.delete()
                    lastError = "The update file failed its hash check."
                    return null
                }
                if (!apkSignedByApp(context, temp)) {
                    temp.delete()
                    lastError = "The update file is not signed by the same key as this app."
                    return null
                }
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
            DebugLog.log(context, "update: download failed: ${e.javaClass.simpleName}")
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
        if (Integrity.blocked(context)) return false
        if (!isVerifiedDownload(context, file)) {
            lastError = "That update file is not trusted. Download it again."
            return false
        }
        if (!canInstall(context)) {
            lastError = "Allow Titanium Guard to install unknown apps, then press Install to continue."
            openInstallSettings(context)
            return false
        }
        val info = archiveInfo(context, file)
        val versionName = info?.versionName ?: ""
        val versionCode = if (info == null) -1L else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            info.longVersionCode
        } else {
            @Suppress("DEPRECATION")
            info.versionCode.toLong()
        }
        val signer = Integrity.signingCertSha256(context) ?: ""
        if (versionName.isNotBlank() && versionCode >= 0L) {
            Integrity.registerVerifiedUpdate(
                context,
                versionName,
                versionCode,
                sha256File(file),
                signer
            )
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

    /** True when a path is inside this app's private download folder and the APK is trusted. */
    fun isVerifiedDownload(context: Context, file: File): Boolean {
        return try {
            val dir = File(context.applicationContext.filesDir, "downloads").canonicalFile
            val target = file.canonicalFile
            if (target.parentFile != dir) return false
            if (!target.isFile || target.length() <= 0L) return false
            if (!target.name.endsWith(".apk", ignoreCase = true)) return false
            apkSignedByApp(context, target)
        } catch (e: Exception) {
            false
        }
    }

    private fun isGitHubHost(host: String): Boolean =
        host == "github.com" || host.endsWith(".github.com") ||
            host == "githubusercontent.com" || host.endsWith(".githubusercontent.com")

    private fun sha256File(file: File): String = try {
        val md = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buffer = ByteArray(8192)
            while (true) {
                val read = input.read(buffer)
                if (read < 0) break
                md.update(buffer, 0, read)
            }
        }
        md.digest().joinToString("") { "%02x".format(it) }
    } catch (e: Exception) {
        ""
    }

    private fun archiveInfo(context: Context, file: File): android.content.pm.PackageInfo? {
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            PackageManager.GET_SIGNING_CERTIFICATES
        } else {
            @Suppress("DEPRECATION")
            PackageManager.GET_SIGNATURES
        }
        return try {
            context.packageManager.getPackageArchiveInfo(file.absolutePath, flags)
        } catch (e: Exception) {
            null
        }
    }

    /** The update must have the same package name and signing certificate as this app. */
    private fun apkSignedByApp(context: Context, file: File): Boolean {
        val archive = archiveInfo(context, file) ?: return false
        if (archive.packageName != context.packageName) return false
        val archiveSigners = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            archive.signingInfo?.apkContentsSigners
        } else {
            @Suppress("DEPRECATION")
            archive.signatures
        }
        val appInfo = try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                context.packageManager.getPackageInfo(context.packageName, PackageManager.GET_SIGNING_CERTIFICATES)
            } else {
                @Suppress("DEPRECATION")
                context.packageManager.getPackageInfo(context.packageName, PackageManager.GET_SIGNATURES)
            }
        } catch (e: Exception) {
            null
        } ?: return false
        val appSigners = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            appInfo.signingInfo?.apkContentsSigners
        } else {
            @Suppress("DEPRECATION")
            appInfo.signatures
        }
        if (archiveSigners.isNullOrEmpty() || appSigners.isNullOrEmpty()) return false
        val wanted = appSigners.map { sha256Bytes(it.toByteArray()) }.toSet()
        val got = archiveSigners.map { sha256Bytes(it.toByteArray()) }.toSet()
        return wanted == got
    }

    private fun sha256Bytes(bytes: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(bytes)
            .joinToString("") { "%02x".format(it) }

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
