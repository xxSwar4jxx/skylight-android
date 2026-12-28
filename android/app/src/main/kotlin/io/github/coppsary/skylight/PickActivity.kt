package io.github.coppsary.skylight

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Log
import java.io.File
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit

/** Lets the user choose a file, and copies it to where the Rust side can read it. */
class PickActivity : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        if (state != null) return
        val what = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(if (intent.getBooleanExtra("theme", false)) "*/*" else "image/*")
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(what, 1)
        } catch (e: Exception) {
            Log.w("Skylight", "no file picker", e)
            finish()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(code: Int, result: Int, data: Intent?) {
        val from = data?.data
        if (result != RESULT_OK || from == null) return finish()
        Thread {
            try {
                val name = contentResolver.query(from, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                    ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file"
                val folder = File(cacheDir, "picked").apply { mkdirs() }
                folder.listFiles()?.forEach { it.delete() }
                val to = File(folder, name.replace(Regex("[^\\w. -]"), "_").trimStart('.').takeLast(80).ifEmpty { "file" })
                contentResolver.openInputStream(from)!!.use { input -> to.outputStream().use { input.copyTo(it) } }
                answer.offer(to.path)
            } catch (e: Exception) {
                Log.w("Skylight", "could not read it", e)
            }
            runOnUiThread(::finish)
        }.start()
    }

    override fun onDestroy() {
        super.onDestroy()
        // Without a file there is still an answer.
        if (isFinishing) answer.offer("")
    }

    companion object {
        private val answer = ArrayBlockingQueue<String>(1)
        private const val WAIT_MS = 120_000L

        /** Waits for the user, so never on the main thread. Empty if nothing comes. */
        @Synchronized
        fun ask(context: Context, theme: Boolean): String {
            answer.clear()
            val what = Intent(context, PickActivity::class.java).putExtra("theme", theme)
            // From the settings, so that the user is back in them after.
            val from = Host.settings
            try {
                if (from != null) from.startActivity(what) else context.startActivity(what.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            } catch (e: Exception) {
                Log.w("Skylight", "no file picker", e)
                return ""
            }
            return answer.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: ""
        }
    }
}
