package io.github.coppsary.skylight

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Log
import java.io.File
import java.lang.ref.WeakReference
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit

/** Lets the user choose a file, and copies it to where the Rust side can read it. */
class PickActivity : Activity() {
    private var requestId = -1L

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        requestId = intent.getLongExtra(EXTRA_ID, -1L)
        if (!attach(requestId, this)) {
            finish()
            return
        }
        if (state != null) return
        val what = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(if (intent.getBooleanExtra("theme", false)) "*/*" else "image/*")
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(what, 1)
        } catch (e: Exception) {
            Log.w("Skylight", "no file picker", e)
            complete(requestId, "")
            finish()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(code: Int, result: Int, data: Intent?) {
        val id = requestId
        val from = data?.data
        if (result != RESULT_OK || from == null) {
            complete(id, "")
            return finish()
        }
        if (!beginCopy(id)) return finish()
        Thread {
            val pickedRoot = File(cacheDir, "picked")
            val folder = File(pickedRoot, id.toString())
            try {
                val name = contentResolver.query(from, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                    ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file"
                folder.deleteRecursively()
                folder.mkdirs()
                val safe = name.replace(Regex("[^\\w. -]"), "_").trimStart('.').takeLast(80).ifEmpty { "file" }
                val to = File(folder, safe)
                contentResolver.openInputStream(from)!!.use { input -> to.outputStream().use { input.copyTo(it) } }
                if (complete(id, to.path)) {
                    sweepOthers(pickedRoot, id)
                } else {
                    folder.deleteRecursively()
                }
            } catch (e: Exception) {
                Log.w("Skylight", "could not read it", e)
                folder.deleteRecursively()
                complete(id, "")
            } finally {
                endCopy(id)
                runOnUiThread(::finish)
            }
        }.start()
    }

    override fun onDestroy() {
        detach(requestId, this)
        super.onDestroy()
        // Without a file there is still an answer for this request only.
        if (isFinishing) complete(requestId, "")
    }

    companion object {
        private const val EXTRA_ID = "request_id"
        private const val WAIT_MS = 120_000L

        private class Pending(val id: Long) {
            val result = ArrayBlockingQueue<String>(1)
            var active = true
        }

        private val lock = Any()
        private var nextId = 1L
        private val pending = HashMap<Long, Pending>()
        private val activities = HashMap<Long, WeakReference<PickActivity>>()
        private val copying = HashSet<Long>()

        private fun attach(id: Long, activity: PickActivity): Boolean = synchronized(lock) {
            val req = pending[id] ?: return false
            if (!req.active) return false
            activities[id] = WeakReference(activity)
            true
        }

        private fun detach(id: Long, activity: PickActivity) = synchronized(lock) {
            if (activities[id]?.get() === activity) activities.remove(id)
        }

        private fun beginCopy(id: Long): Boolean = synchronized(lock) {
            val req = pending[id] ?: return false
            if (!req.active) return false
            copying.add(id)
            true
        }

        private fun endCopy(id: Long) = synchronized(lock) {
            copying.remove(id)
        }

        private fun complete(id: Long, path: String): Boolean = synchronized(lock) {
            val req = pending.remove(id) ?: return false
            activities.remove(id)
            if (!req.active) return false
            req.active = false
            req.result.offer(path)
        }

        private fun cancel(id: Long) {
            val activity = synchronized(lock) {
                val req = pending.remove(id)
                if (req != null) req.active = false
                activities.remove(id)?.get()
            }
            if (activity != null) Host.main.post { if (!activity.isFinishing) activity.finish() }
        }

        private fun sweepOthers(pickedRoot: File, keepId: Long) {
            val busy = synchronized(lock) { copying.map(Long::toString).toSet() }
            val keep = keepId.toString()
            pickedRoot.listFiles()?.forEach { child ->
                if (child.name != keep && child.name !in busy) child.deleteRecursively()
            }
        }

        /** Waits for the user, so never on the main thread. Empty if nothing comes. */
        @Synchronized
        fun ask(context: Context, theme: Boolean): String {
            val req = synchronized(lock) {
                val id = nextId++
                Pending(id).also { pending[id] = it }
            }
            val what = Intent(context, PickActivity::class.java)
                .putExtra("theme", theme)
                .putExtra(EXTRA_ID, req.id)
            // From the settings, so that the user is back in them after.
            val from = Host.settings
            try {
                if (from != null) from.startActivity(what) else context.startActivity(what.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            } catch (e: Exception) {
                Log.w("Skylight", "no file picker", e)
                cancel(req.id)
                return ""
            }
            return req.result.poll(WAIT_MS, TimeUnit.MILLISECONDS) ?: run {
                cancel(req.id)
                ""
            }
        }
    }
}
