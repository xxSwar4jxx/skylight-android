package io.github.coppsary.skylight

import android.annotation.SuppressLint
import android.app.KeyguardManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.Drawable
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.MediaRouter2
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.provider.MediaStore
import android.provider.Settings
import android.text.format.DateFormat
import android.util.Log
import java.io.File
import java.nio.ByteBuffer
import java.util.Calendar
import kotlin.math.roundToInt

/** What the island asks Android for. Called from its threads. */
@SuppressLint("StaticFieldLeak")
object Host {
    lateinit var app: Context
    val main = Handler(Looper.getMainLooper())

    @Volatile var island: IslandService? = null
    @Volatile var settings: SettingsActivity? = null
    @Volatile var listener: Listener? = null
    @Volatile var overCamera: OverCamera? = null
    /** The Rust side runs, so it can be told things. */
    @Volatile var running = false

    fun tell(kind: String, what: String = "") {
        if (running) Native.tell(kind, what)
    }

    private val audio get() = app.service<AudioManager>(Context.AUDIO_SERVICE)
    private val clipboard get() = app.service<ClipboardManager>(Context.CLIPBOARD_SERVICE)

    @JvmStatic
    fun ask(what: String, with: String): String = try {
        answer(what, with)
    } catch (e: Exception) {
        Log.w("Skylight", "$what failed", e)
        ""
    }

    private fun answer(what: String, with: String): String {
        when (what) {
            "restart" -> main.post { island?.restart() }
            "ended" -> main.post { island?.end() }
            "front" -> return if (settings?.front == true) "yes" else ""
            "settings" -> main.post { if (with == "open") openSettings() else settings?.finishAndRemoveTask() }
            "keyboard" -> main.post {
                val (pane, on) = with.split(" ")
                if (pane == "island") island?.keyboard(on == "on") else settings?.keyboard(on == "on")
            }
            "tick" -> main.post { island?.tick() }
            "clipboard" -> return clipText(allowOwn = true)
            "copy" -> clipboard.setPrimaryClip(ClipData.newPlainText(OWN, with))
            "clips" -> main.post { clips(with) }
            "hears" -> return if (OverCamera.allowed(app)) "yes" else ""
            "week" -> return (Calendar.getInstance().firstDayOfWeek - 1).toString()
            "animations" ->
                return if (Settings.Global.getFloat(app.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f) "off" else "on"
            "hours" -> return if (DateFormat.is24HourFormat(app)) "24" else "12"
            "label" -> return label(with)
            "web" -> open(Intent(Intent.ACTION_VIEW, Uri.parse(with)))
            "locked" -> return if (locked()) "yes" else ""
            "shade" -> return if (overCamera?.shade() == true) "yes" else ""
            "chat" -> main.post { if (listener?.follow(with) != true) app.packageManager.getLaunchIntentForPackage(with)?.let(::open) }
            "hang up" -> main.post { listener?.hangUp() }
            "app" -> app.packageManager.getLaunchIntentForPackage(with)?.let(::open)
            "place" -> open(Intent(when (with) {
                "power" -> Intent.ACTION_POWER_USAGE_SUMMARY
                "bluetooth" -> Settings.ACTION_BLUETOOTH_SETTINGS
                else -> Settings.ACTION_MANAGE_APPLICATIONS_SETTINGS
            }))
            "media" -> main.post { listener?.tellMedia() }
            "control" -> main.post { listener?.control(with.split(" ")) }
            "notices" -> return listener?.names() ?: ""
            "calls" -> main.post { listener?.tellCall() }
            "power" -> main.post { island?.system?.tellPower() }
            "volume" -> return volume(with.toFloatOrNull())
            "output" -> return if (with == "choose") "".also { main.post(::chooseOutput) } else output()
            "mic" -> return mic(with)
            "pick" -> return PickActivity.ask(app, theme = with == "theme")
            "export" -> return export(File(with))
        }
        return ""
    }

    /** Whoever holds the device has not unlocked it. */
    fun locked(): Boolean {
        val keys = app.service<KeyguardManager>(Context.KEYGUARD_SERVICE)
        return if (Build.VERSION.SDK_INT >= 22) keys.isDeviceLocked else keys.isKeyguardLocked && keys.isKeyguardSecure
    }

    private const val OWN = "Skylight"
    private val copied = ClipboardManager.OnPrimaryClipChangedListener { tellClip() }
    private var clipSeen = 0L

    /** From Android 10 on only the app in front may read the clipboard, so the card asks when it is opened. */
    private fun clips(what: String) {
        clipboard.removePrimaryClipChangedListener(copied)
        if (what == "off") return
        clipboard.addPrimaryClipChangedListener(copied)
        if (what == "look" && Build.VERSION.SDK_INT >= 29) island?.focused(::tellClip)
    }

    private fun tellClip() {
        val clip = runCatching { clipboard.primaryClip }.getOrNull() ?: return
        val text = clipText(clip)
        if (text.isEmpty()) return
        val about = clip.description
        if (Build.VERSION.SDK_INT >= 26) {
            // What was taken off the list does not come back.
            if (about.timestamp == clipSeen) return
            clipSeen = about.timestamp
        }
        tell("clip", text)
    }

    /** Text on the clipboard, unless it is ours or marked as a password. */
    private fun clipText(allowOwn: Boolean = false): String =
        runCatching { clipboard.primaryClip }.getOrNull()?.let { clipText(it, allowOwn) }.orEmpty()

    private fun clipText(clip: ClipData, allowOwn: Boolean = false): String {
        val about = clip.description
        if ((!allowOwn && about.label == OWN) || clip.itemCount == 0) return ""
        // Passwords, as the app they are from says.
        if (Build.VERSION.SDK_INT >= 24 && about.extras?.getBoolean("android.content.extra.IS_SENSITIVE") == true) return ""
        return clip.getItemAt(0).coerceToText(app)?.toString().orEmpty()
    }

    /** In-call mute where the phone allows it; otherwise the microphone switch. */
    private fun mic(with: String): String {
        return try {
            if (with.isNotEmpty()) {
                val mute = with == "off"
                audio.isMicrophoneMute = mute
            }
            if (audio.isMicrophoneMute) "off" else "on"
        } catch (e: Exception) {
            Log.w("Skylight", "microphone", e)
            ""
        }
    }

    /** The Rust side has a new picture. */
    @JvmStatic
    fun frame(
        pane: Int, width: Int, height: Int, wide: Int, high: Int,
        left: Int, top: Int, right: Int, bottom: Int, down: Int,
        hitLeft: Int, hitTop: Int, hitRight: Int, hitBottom: Int,
    ) {
        val area = Rect(left, top, right, bottom)
        val hit = Rect(hitLeft, hitTop, hitRight, hitBottom)
        main.post {
            if (pane == 0) island?.frame(width, height, wide, area, down, hit) else settings?.frame(width, height)
        }
    }

    /** An icon or artwork as premultiplied RGBA, [side] pixels wide and high. */
    @JvmStatic
    fun picture(what: String, of: String, side: Int): ByteArray? = try {
        when (what) {
            "icon" -> icon(of, side)
            "art" -> listener?.art(of)?.let { square(it, side) }
            else -> null
        }?.let(::bytes)
    } catch (e: Exception) {
        Log.w("Skylight", "no $what of $of", e)
        null
    }

    fun label(id: String): String = try {
        val apps = app.packageManager
        apps.getApplicationLabel(apps.getApplicationInfo(id, 0)).toString()
    } catch (e: Exception) {
        ""
    }

    /** Package names grouped by lowercased launcher label, to detect ambiguous display names. */
    fun launcherLabels(): Map<String, Set<String>> = try {
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val apps = app.packageManager
        val byLabel = HashMap<String, MutableSet<String>>()
        for (info in apps.queryIntentActivities(intent, 0)) {
            val pkg = info.activityInfo?.packageName ?: continue
            val name = label(pkg).lowercase()
            if (name.isNotEmpty()) byLabel.getOrPut(name) { HashSet() }.add(pkg)
        }
        byLabel
    } catch (e: Exception) {
        emptyMap()
    }

    private fun open(intent: Intent) {
        app.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    private fun openSettings() {
        val wide = app.resources.configuration.smallestScreenWidthDp >= 600
        val page = settings?.javaClass ?: if (wide) WideSettingsActivity::class.java else SettingsActivity::class.java
        open(Intent(app, page))
    }

    private fun volume(to: Float?): String {
        val most = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        if (to != null) audio.setStreamVolume(AudioManager.STREAM_MUSIC, (to * most).roundToInt(), 0)
        return (audio.getStreamVolume(AudioManager.STREAM_MUSIC).toFloat() / most).toString()
    }

    private fun output(): String {
        if (Build.VERSION.SDK_INT < 23) {
            @Suppress("DEPRECATION")
            return if (audio.isBluetoothA2dpOn) "Bluetooth" else if (audio.isWiredHeadsetOn) "Headphones" else "This device"
        }
        val all = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
        val outside = all.firstOrNull {
            it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP || it.type == 26 // TYPE_BLE_HEADSET
        } ?: all.firstOrNull {
            it.type in listOf(
                AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET,
                AudioDeviceInfo.TYPE_USB_HEADSET, AudioDeviceInfo.TYPE_HDMI,
            )
        }
        return outside?.productName?.toString() ?: "This device"
    }

    private fun chooseOutput() {
        if (Build.VERSION.SDK_INT >= 34 && MediaRouter2.getInstance(app).showSystemOutputSwitcher()) return
        open(Intent(Settings.ACTION_SOUND_SETTINGS))
    }

    /** Copies a shared theme to where the user finds it. */
    private fun export(file: File): String {
        if (Build.VERSION.SDK_INT < 29) {
            val to = app.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: return ""
            file.copyTo(File(to, file.name), overwrite = true)
            return "yes"
        }
        val about = android.content.ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, file.name)
            put(MediaStore.Downloads.MIME_TYPE, "application/octet-stream")
        }
        val to = app.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, about) ?: return ""
        app.contentResolver.openOutputStream(to)?.use { out -> file.inputStream().use { it.copyTo(out) } } ?: return ""
        return "yes"
    }

    private fun icon(id: String, side: Int): Bitmap {
        val icon = app.packageManager.getApplicationIcon(id)
        (icon as? BitmapDrawable)?.bitmap?.let { return square(it, side) }
        return paint(icon, side)
    }

    private fun paint(what: Drawable, side: Int): Bitmap {
        val on = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        what.setBounds(0, 0, side, side)
        what.draw(Canvas(on))
        return on
    }

    /** The middle of a picture, as large as asked. */
    fun square(from: Bitmap, side: Int): Bitmap {
        val soft = if (Build.VERSION.SDK_INT >= 26 && from.config == Bitmap.Config.HARDWARE) from.copy(Bitmap.Config.ARGB_8888, false) else from
        val edge = minOf(soft.width, soft.height)
        val (x, y) = (soft.width - edge) / 2 to (soft.height - edge) / 2
        val on = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        Canvas(on).drawBitmap(soft, Rect(x, y, x + edge, y + edge), Rect(0, 0, side, side), Paint(Paint.FILTER_BITMAP_FLAG))
        return on
    }

    fun bytes(from: Bitmap): ByteArray {
        val to = ByteBuffer.allocate(from.byteCount)
        from.copyPixelsToBuffer(to)
        return to.array()
    }

    fun endProcess() {
        Process.killProcess(Process.myPid())
    }
}
