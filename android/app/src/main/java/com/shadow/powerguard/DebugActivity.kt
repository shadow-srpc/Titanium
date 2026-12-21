package com.shadow.powerguard

import android.graphics.Typeface
import android.os.Bundle
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import java.io.File
import java.io.FileInputStream
import java.nio.ByteBuffer
import java.nio.charset.CodingErrorAction
import java.nio.charset.StandardCharsets
import java.util.Locale

/**
 * The debug mode viewer. It only opens while debug mode is on and shows the
 * app's own files exactly as stored on the phone: plain text stays text,
 * encrypted files stay encrypted, and folders can be browsed one by one.
 */
class DebugActivity : AppCompatActivity() {
    companion object {
        const val EXTRA_MODE = "mode"
        const val MODE_DATA = "data"
        const val MODE_FILES = "files"
        private const val MAX_TEXT_BYTES = 48_000
        private const val MAX_HEX_BYTES = 2_048
    }

    private lateinit var content: LinearLayout
    private lateinit var pathLabel: TextView
    private lateinit var btnUp: Button
    private lateinit var btnRoot: Button
    private val dataRoot: File by lazy { applicationContext.dataDir }
    private var mode = MODE_DATA
    private var currentDir: File? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!Integrity.allowed(this)) return
        if (!LockActivity.allowed(this)) return
        if (!Settings.get(this).debugMode) {
            Toast.makeText(this, "Turn on Debug mode in Settings first.", Toast.LENGTH_SHORT).show()
            finish()
            return
        }
        setContentView(R.layout.activity_debug)
        val root = findViewById<LinearLayout>(R.id.debugRoot)
        content = findViewById(R.id.debugContent)
        pathLabel = findViewById(R.id.debugPath)
        btnUp = findViewById(R.id.btnDebugUp)
        btnRoot = findViewById(R.id.btnDebugRoot)
        Ui.applyWindow(this, root)
        DebugUi.sync(this, root)

        mode = if (intent.getStringExtra(EXTRA_MODE) == MODE_FILES) MODE_FILES else MODE_DATA
        currentDir = File(applicationContext.filesDir.absolutePath)

        findViewById<Button>(R.id.btnDebugData).setOnClickListener {
            mode = MODE_DATA
            show()
        }
        findViewById<Button>(R.id.btnDebugFiles).setOnClickListener {
            mode = MODE_FILES
            currentDir = File(applicationContext.filesDir.absolutePath)
            show()
        }
        findViewById<Button>(R.id.btnDebugDone).setOnClickListener { finish() }
        btnUp.setOnClickListener {
            val dir = currentDir ?: return@setOnClickListener
            val parent = dir.parentFile ?: return@setOnClickListener
            if (insideRoot(parent)) {
                currentDir = parent
                show()
            }
        }
        btnRoot.setOnClickListener {
            currentDir = dataRoot
            show()
        }
        show()
    }

    private fun show() {
        if (mode == MODE_DATA) showData() else showFiles()
    }

    /** Raw contents of the app's data files, read only and not decrypted. */
    private fun showData() {
        btnUp.visibility = View.GONE
        btnRoot.visibility = View.GONE
        pathLabel.text = "Raw data files, as stored on the phone"
        content.removeAllViews()
        val files = mutableListOf<Pair<String, File>>()
        fun collect(label: String, dir: File) {
            val list = try {
                dir.listFiles()
            } catch (e: Exception) {
                null
            } ?: return
            list.filter { it.isFile }
                .sortedBy { it.name.lowercase() }
                .forEach { files.add("$label/${it.name}" to it) }
        }
        collect("files", applicationContext.filesDir)
        collect("shared_prefs", File(dataRoot, "shared_prefs"))
        collect("no_backup", applicationContext.noBackupFilesDir)
        collect("databases", File(dataRoot, "databases"))
        if (files.isEmpty()) {
            content.addView(Ui.info(this, "No data files yet."))
            return
        }
        for ((label, file) in files) {
            val card = Ui.card(this, label)
            card.addView(Ui.info(this, "${humanSize(file.length())} | ${file.absolutePath}"))
            card.addView(Ui.divider(this))
            card.addView(rawView(rawPreview(file)))
            content.addView(card)
            content.addView(Ui.spacer(this, 10))
        }
    }

    /** Raw folder browser, starting in the app's files folder. */
    private fun showFiles() {
        val dir = currentDir ?: dataRoot
        if (!insideRoot(dir) || !dir.isDirectory) {
            currentDir = dataRoot
            showFiles()
            return
        }
        pathLabel.text = dir.absolutePath
        btnUp.visibility = if (dir.canonicalPath == dataRoot.canonicalPath) View.GONE else View.VISIBLE
        val start = File(applicationContext.filesDir.absolutePath)
        btnRoot.visibility = if (dir.canonicalPath == start.canonicalPath) View.GONE else View.VISIBLE
        content.removeAllViews()
        val children = try {
            dir.listFiles()
        } catch (e: Exception) {
            null
        }
        if (children == null) {
            content.addView(Ui.info(this, "This folder cannot be read."))
            return
        }
        val safe = children
            .filter { insideRoot(it) }
            .sortedWith(compareBy<File> { !it.isDirectory }.thenBy { it.name.lowercase() })
        if (safe.isEmpty()) {
            content.addView(Ui.info(this, "This folder is empty."))
            return
        }
        val card = Ui.card(this, dir.name.ifBlank { "App data" })
        var first = true
        for (child in safe) {
            if (!first) card.addView(Ui.divider(this))
            first = false
            val note = if (child.isDirectory) "Folder" else humanSize(child.length())
            val label = if (child.isDirectory) "${child.name}/" else child.name
            card.addView(
                Ui.actionRow(
                    this,
                    label,
                    note,
                    if (child.isDirectory) "Open" else "View"
                ) {
                    if (child.isDirectory) {
                        currentDir = child
                        show()
                    } else {
                        showFile(child)
                    }
                }
            )
        }
        content.addView(card)
        Ui.applyAccessibility(content, this)
    }

    /** One raw file, exactly as it is stored, with a way back to its folder. */
    private fun showFile(file: File) {
        btnUp.visibility = View.GONE
        btnRoot.visibility = View.GONE
        pathLabel.text = file.absolutePath
        content.removeAllViews()
        val card = Ui.card(this, file.name)
        card.addView(Ui.info(this, "${humanSize(file.length())} | ${file.absolutePath}"))
        card.addView(Ui.divider(this))
        card.addView(
            Ui.actionRow(this, "Back to folder", "Return to the folder list.", "Back") {
                show()
            }
        )
        card.addView(Ui.divider(this))
        card.addView(rawView(rawPreview(file)))
        content.addView(card)
    }

    private fun insideRoot(file: File): Boolean = try {
        val root = dataRoot.canonicalPath
        val path = file.canonicalPath
        path == root || path.startsWith(root + File.separator)
    } catch (e: Exception) {
        false
    }

    private fun rawView(text: String): TextView = TextView(this).apply {
        this.text = text
        setTextColor(Palette.text)
        textSize = 11.5f
        typeface = Typeface.MONOSPACE
        setTextIsSelectable(true)
        setLineSpacing(Ui.dp(this@DebugActivity, 2).toFloat(), 1f)
        setPadding(0, Ui.dp(this@DebugActivity, 6), 0, Ui.dp(this@DebugActivity, 6))
    }

    private fun rawPreview(file: File): String {
        val total = file.length()
        if (total == 0L) return "(empty file)"
        val limit = minOf(total, MAX_TEXT_BYTES.toLong()).toInt()
        val bytes = readHead(file, limit)
        val text = decodeText(bytes)
        val body = if (text != null) {
            if (text.length > MAX_TEXT_BYTES) text.substring(0, MAX_TEXT_BYTES) else text
        } else {
            "Binary data, shown as hex:\n" +
                hexPreview(bytes.copyOf(minOf(bytes.size, MAX_HEX_BYTES)))
        }
        return if (total > limit.toLong()) {
            "$body\n\n... truncated. Showing $limit of $total bytes."
        } else {
            body
        }
    }

    private fun readHead(file: File, limit: Int): ByteArray {
        val size = minOf(file.length(), limit.toLong()).toInt()
        val out = ByteArray(size)
        var offset = 0
        try {
            FileInputStream(file).use { input ->
                while (offset < size) {
                    val read = input.read(out, offset, size - offset)
                    if (read < 0) break
                    offset += read
                }
            }
        } catch (e: Exception) {
            // Return what was read before the error.
        }
        return if (offset == size) out else out.copyOf(offset)
    }

    private fun decodeText(bytes: ByteArray): String? {
        for (b in bytes) {
            val v = b.toInt() and 0xFF
            if (v == 0) return null
            if (v < 9 || v in 14..31) return null
        }
        return try {
            val decoder = StandardCharsets.UTF_8.newDecoder()
                .onMalformedInput(CodingErrorAction.REPORT)
                .onUnmappableCharacter(CodingErrorAction.REPORT)
            decoder.decode(ByteBuffer.wrap(bytes)).toString().removePrefix("\uFEFF")
        } catch (e: Exception) {
            null
        }
    }

    private fun hexPreview(bytes: ByteArray): String {
        val sb = StringBuilder()
        var offset = 0
        while (offset < bytes.size) {
            val count = minOf(16, bytes.size - offset)
            sb.append(String.format(Locale.US, "%08x  ", offset))
            for (i in 0 until 16) {
                if (i < count) {
                    sb.append(String.format(Locale.US, "%02x ", bytes[offset + i].toInt() and 0xFF))
                } else {
                    sb.append("   ")
                }
            }
            sb.append(" |")
            for (i in 0 until count) {
                val v = bytes[offset + i].toInt() and 0xFF
                sb.append(if (v in 32..126) v.toChar() else '.')
            }
            sb.append("|\n")
            offset += count
        }
        return sb.toString().trimEnd()
    }

    private fun humanSize(bytes: Long): String = when {
        bytes < 1024L -> "$bytes B"
        bytes < 1024L * 1024L -> String.format(Locale.US, "%.1f KB", bytes / 1024.0)
        else -> String.format(Locale.US, "%.2f MB", bytes / (1024.0 * 1024.0))
    }
}
