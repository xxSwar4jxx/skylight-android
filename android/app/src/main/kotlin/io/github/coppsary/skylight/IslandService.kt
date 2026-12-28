package io.github.coppsary.skylight

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.PixelFormat
import android.graphics.Point
import android.graphics.Rect
import android.graphics.RectF
import android.hardware.display.DisplayManager
import android.os.Build
import android.os.IBinder
import android.util.DisplayMetrics
import android.util.Log
import android.view.Display
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import android.view.WindowManager.LayoutParams
import java.util.Locale

/** Keeps the island on the screen, over the other apps. */
class IslandService : Service() {
    lateinit var system: SystemNews
        private set
    private var view: Island? = null
    private var manager: WindowManager? = null
    private var over = false
    private var ending = false
    private val params = LayoutParams()
    /** How the user moved it, and how large it should be. */
    private var fit = Fit()
    private val watcher = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(id: Int) {}
        override fun onDisplayRemoved(id: Int) {}
        override fun onDisplayChanged(id: Int) {
            if (id == Display.DEFAULT_DISPLAY) tellDisplay()
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Host.island = this
        fit = Fit.load(this, NOTES)
        system = SystemNews(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        if (endingNow && intent?.action == FIT) {
            fit = Fit.of(intent)
            fit.save(this, NOTES)
            val keep = isWanted(this)
            if (!keep) stopSelf()
            Host.main.post(Host::endProcess)
            return if (keep) START_STICKY else START_NOT_STICKY
        }
        if (endingNow && intent?.action != STOP) {
            wanted(this, true)
            Host.main.post(Host::endProcess)
            return START_STICKY
        }
        val news = notification()
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, news, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(1, news)
        }
        if (!isWanted(this) && intent?.action != STOP && intent?.action != FIT) {
            Compat.stopForeground(this)
            stopSelf()
            return START_NOT_STICKY
        }
        if (intent?.action == STOP) {
            wanted(this, false)
            if (Host.running) Native.tell("quit", "") else end()
            return START_NOT_STICKY
        }
        if (intent?.action == FIT) {
            fit = Fit.of(intent)
            fit.save(this, NOTES)
            // Only to change it, not to start it.
            if (view == null && !isWanted(this)) {
                stopSelf()
                return START_NOT_STICKY
            }
            view?.move()
            if (view != null) tellDisplay()
        }
        if (!allowed(this)) {
            stopSelf()
            return START_NOT_STICKY
        }
        wanted(this, true)
        if (view == null && attach()) {
            displays.registerDisplayListener(watcher, Host.main)
            tellDisplay()
            if (!Native.start(Host::class.java, filesDir.path, cacheDir.path, Locale.getDefault().toLanguageTag())) {
                // This process already ran the island and cannot start it again.
                Host.main.post(Host::endProcess)
                return START_STICKY
            }
            Host.running = true
            system.start()
            watchScreen()
            Host.listener?.tellAll()
            Host.overCamera?.tellOver()
            Host.main.postDelayed({ Listener.wake(this) }, 3000)
        }
        if (intent?.action == SETTINGS) Host.tell("settings")
        return START_STICKY
    }

    @Suppress("DEPRECATION")
    private fun notification(): Notification {
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            val channel = NotificationChannel("island", "Island is on", NotificationManager.IMPORTANCE_MIN)
            channel.setShowBadge(false)
            service<NotificationManager>(NOTIFICATION_SERVICE).createNotificationChannel(channel)
            Notification.Builder(this, "island")
        } else {
            Notification.Builder(this).setPriority(Notification.PRIORITY_MIN)
        }
        val to = { action: String, code: Int ->
            val intent = Intent(this, IslandService::class.java).setAction(action)
            val fixed = if (Build.VERSION.SDK_INT >= 23) PendingIntent.FLAG_IMMUTABLE else 0
            if (Build.VERSION.SDK_INT >= 26) PendingIntent.getForegroundService(this, code, intent, fixed)
            else PendingIntent.getService(this, code, intent, fixed)
        }
        return builder
            .setSmallIcon(R.drawable.ic_island)
            .setContentTitle("Skylight is on")
            .setContentText("Tap for its settings")
            .setContentIntent(to(SETTINGS, 1))
            .addAction(Notification.Action.Builder(R.drawable.ic_island, "Stop", to(STOP, 2)).build())
            .setOngoing(true)
            .build()
    }

    /** Puts the window up: over the status bar where that is allowed, else below it. */
    private fun attach(): Boolean {
        val high = Host.overCamera.takeUnless { Compat.plainOver }
        val base: Context = high ?: this
        val type = if (high != null) LayoutParams.TYPE_ACCESSIBILITY_OVERLAY else Compat.overlay
        val context = if (Build.VERSION.SDK_INT >= 30 && high == null) {
            createDisplayContext(displays.getDisplay(Display.DEFAULT_DISPLAY)).createWindowContext(type, null)
        } else {
            base
        }
        val manager = context.windows
        val view = Island(context)
        params.type = type
        params.format = PixelFormat.TRANSLUCENT
        params.gravity = Gravity.TOP or Gravity.LEFT
        params.width = 1
        params.height = 1
        params.flags = LayoutParams.FLAG_NOT_FOCUSABLE or LayoutParams.FLAG_NOT_TOUCH_MODAL or
            LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH or LayoutParams.FLAG_LAYOUT_IN_SCREEN or
            LayoutParams.FLAG_LAYOUT_NO_LIMITS or LayoutParams.FLAG_HARDWARE_ACCELERATED
        params.title = "Skylight"
        params.softInputMode = LayoutParams.SOFT_INPUT_ADJUST_NOTHING
        // The window goes where the island is at once. Android would let it glide there.
        if (Build.VERSION.SDK_INT >= 34) {
            params.setCanPlayMoveAnimation(false)
        } else {
            runCatching {
                val flags = LayoutParams::class.java.getField("privateFlags")
                flags.setInt(params, flags.getInt(params) or 0x40)
            }
        }
        if (Build.VERSION.SDK_INT >= 30) {
            params.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            params.fitInsetsTypes = 0
        } else if (Build.VERSION.SDK_INT >= 28) {
            params.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        return try {
            manager.addView(view, params)
            this.manager = manager
            this.view = view
            over = high != null || Compat.plainOver
            true
        } catch (e: Exception) {
            Log.e("Skylight", "no window", e)
            false
        }
    }

    /** The accessibility service came or went, so the window has to move. */
    fun moveWindow() {
        val old = view ?: return
        val from = manager
        view = null
        try {
            from?.removeViewImmediate(old)
        } catch (e: Exception) {
            Log.w("Skylight", "the window was gone already", e)
        }
        if (attach()) {
            tellDisplay()
            Host.tell("redraw", "0")
        } else {
            stopSelf()
        }
    }

    /** Held another way than usual, where the camera is not above the island. */
    private var turned = false

    /** The screen as it is held now. */
    @Suppress("DEPRECATION")
    fun tellDisplay() {
        val display = displays.getDisplay(Display.DEFAULT_DISPLAY) ?: return
        val size = Point().also(display::getRealSize)
        val metrics = DisplayMetrics().also(display::getRealMetrics)
        var status = 0
        var hole = Rect()
        if (Build.VERSION.SDK_INT >= 30) {
            val insets = (manager ?: windows).maximumWindowMetrics.windowInsets
            status = insets.getInsetsIgnoringVisibility(WindowInsets.Type.statusBars()).top
        } else {
            val id = resources.getIdentifier("status_bar_height", "dimen", "android")
            if (id != 0) status = resources.getDimensionPixelSize(id)
        }
        val cut = when {
            Build.VERSION.SDK_INT >= 29 -> display.cutout
            Build.VERSION.SDK_INT >= 28 -> view?.rootWindowInsets?.displayCutout
            else -> null
        }
        if (cut != null && Build.VERSION.SDK_INT >= 28) {
            hole = cut.boundingRects.firstOrNull { it.top < size.y / 4 && it.left < size.x / 2 && it.right > size.x / 2 } ?: hole
        }
        turned = display.rotation != Surface.ROTATION_0
        // As large as the text is elsewhere. A phone has no room for more than fits.
        val words = resources.configuration.fontScale.coerceIn(1f, 1.5f)
        val narrow = Fit.narrowest(this, display)
        Native.display(size.x, size.y, metrics.density, status, hole.width(), hole.centerY(), hole.bottom, over, display.refreshRate, narrow, fit.size / 100f * words)
        view?.move()
    }

    override fun onConfigurationChanged(new: Configuration) {
        super.onConfigurationChanged(new)
        tellDisplay()
    }

    fun frame(width: Int, height: Int, wide: Int, area: Rect, down: Int, hit: Rect) {
        view?.frame(width, height, wide, area, down, hit)
    }

    /** Does it while the island has the focus, and gives that back. */
    fun focused(what: () -> Unit) {
        view?.borrow(what)
    }

    fun tick() {
        view?.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
    }

    fun keyboard(on: Boolean) {
        val view = view ?: return
        val without = LayoutParams.FLAG_NOT_FOCUSABLE
        params.flags = if (on) params.flags and without.inv() else params.flags or without
        if (!on) view.keyboard(false)
        manager?.updateViewLayout(view, params)
        // Only a window that has the focus gets the keyboard.
        if (on) view.wantsKeyboard()
    }

    /** Begins afresh, for a screen of another scale. */
    fun restart() {
        if (ending) return
        ending = true
        endingNow = true
        Host.running = false
        // The system starts the service again, as it is still wanted.
        Host.main.post(Host::endProcess)
    }

    /** The user is done with it. */
    fun end() {
        if (ending) return
        ending = true
        endingNow = true
        wanted(this, false)
        Host.running = false
        Host.settings?.finishAndRemoveTask()
        Compat.stopForeground(this)
        // Keep the service started so a kill restarts it. A later start can then see wanted.
        // A new start needs a new process. Kill at once so a start cannot revive a dead island.
        Host.main.post(Host::endProcess)
    }

    override fun onDestroy() {
        displays.unregisterDisplayListener(watcher)
        system.stop()
        view?.let { runCatching { manager?.removeViewImmediate(it) } }
        watch?.let { (from, one) -> runCatching { from.removeViewImmediate(one) } }
        view = null
        Host.island = null
        super.onDestroy()
    }

    /**
     * Sees when an app fills the screen, as that takes the status bar away. A window that lies over
     * the status bar is not told, so this is one of its own: a single pixel nobody can touch.
     */
    private inner class Watch(context: Context) : View(context) {
        private var full = false

        init {
            if (Build.VERSION.SDK_INT >= 30) {
                setOnApplyWindowInsetsListener { _, insets ->
                    tellFull(!insets.isVisible(WindowInsets.Type.statusBars()))
                    insets
                }
            } else {
                @Suppress("DEPRECATION")
                setOnSystemUiVisibilityChangeListener { tellFull(it and View.SYSTEM_UI_FLAG_FULLSCREEN != 0) }
            }
        }

        private fun tellFull(now: Boolean) {
            if (now != full) {
                full = now
                Host.tell("full", if (now) "yes" else "no")
            }
        }
    }

    private var watch: Pair<WindowManager, View>? = null

    private fun watchScreen() {
        if (watch != null || !Compat.mayOverlay(this)) return
        val type = Compat.watchOverlay
        val context = if (Build.VERSION.SDK_INT >= 30) {
            createDisplayContext(displays.getDisplay(Display.DEFAULT_DISPLAY)).createWindowContext(type, null)
        } else {
            this
        }
        val manager = context.windows
        val how = LayoutParams(
            1, 1, type,
            LayoutParams.FLAG_NOT_FOCUSABLE or LayoutParams.FLAG_NOT_TOUCHABLE or LayoutParams.FLAG_LAYOUT_IN_SCREEN or LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT,
        )
        how.gravity = Gravity.TOP or Gravity.LEFT
        how.title = "Skylight watch"
        if (Build.VERSION.SDK_INT >= 30) how.fitInsetsTypes = 0
        val view = Watch(context)
        runCatching { manager.addView(view, how) }.onSuccess { watch = manager to view }
    }

    @SuppressLint("ViewConstructor")
    private inner class Island(context: Context) : Pane(context, 0) {
        private val area = Rect()
        private val hit = Rect()
        private val to = RectF()
        private var down = 0

        private fun origin(width: Int): Int {
            val size = Point()
            @Suppress("DEPRECATION")
            displays.getDisplay(Display.DEFAULT_DISPLAY).getRealSize(size)
            return (size.x - width) / 2
        }

        fun frame(width: Int, height: Int, wide: Int, to: Rect, down: Int, hit: Rect) {
            if (!take(width, height)) return
            this.wide = wide
            area.set(to)
            this.hit.set(hit)
            this.down = down
            move()
        }

        private var wide = 0
        /** Where the canvas starts on the screen, with what the user added. */
        private val at = Point()

        /** Puts the window where the island is. */
        fun move() {
            if (wide == 0) return
            val dp = if (turned) 0f else resources.displayMetrics.density
            at.set(origin(wide) + (fit.x * dp).toInt(), down + (fit.y * dp).toInt())
            // Nothing to see and nothing to touch, but the window stays to hear of the screen.
            val hidden = area.isEmpty && hit.isEmpty
            val flags = if (hidden) params.flags or LayoutParams.FLAG_NOT_TOUCHABLE else params.flags and LayoutParams.FLAG_NOT_TOUCHABLE.inv()
            // The window follows the visible island, so spare drawing padding does not take touches.
            val now = when {
                hidden -> Rect(0, 0, 1, 1)
                !hit.isEmpty -> hit
                else -> area
            }
            val x = at.x + now.left
            val y = at.y + now.top
            if (params.x != x || params.y != y || params.width != now.width() || params.height != now.height() || params.flags != flags) {
                params.x = x
                params.y = y
                params.width = now.width()
                params.height = now.height()
                params.flags = flags
                manager?.updateViewLayout(this, params)
            }
        }

        override fun onDraw(canvas: Canvas) {
            to.set(place[0].toFloat(), place[1].toFloat(), place[2].toFloat(), place[3].toFloat())
            val origin = if (!hit.isEmpty) hit else area
            to.offset(-origin.left.toFloat(), -origin.top.toFloat())
            drawAt(canvas, to)
        }

        @SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(event: MotionEvent): Boolean {
            val what = event.actionMasked
            if (what > MotionEvent.ACTION_OUTSIDE) return true
            if (picture == null) return true
            val x = event.rawX - at.x
            val y = event.rawY - at.y
            // From the screen, as the window itself may be moving.
            Native.touch(0, what, x, y)
            return true
        }

        private var waits = false

        private var asked: (() -> Unit)? = null

        fun borrow(what: () -> Unit) {
            if (hasWindowFocus()) return what()
            asked = what
            focusable(true)
            // It may never come, such as under the notification shade.
            postDelayed(::giveBack, 1000)
        }

        private fun giveBack() {
            if (asked == null) return
            asked = null
            if (!waits && !writing) focusable(false)
        }

        private fun focusable(on: Boolean) {
            val without = LayoutParams.FLAG_NOT_FOCUSABLE
            params.flags = if (on) params.flags and without.inv() else params.flags or without
            if (isAttachedToWindow) manager?.updateViewLayout(this, params)
        }

        fun wantsKeyboard() {
            if (hasWindowFocus()) keyboard(true) else waits = true
        }

        override fun onWindowFocusChanged(has: Boolean) {
            super.onWindowFocusChanged(has)
            if (has) asked?.let { what ->
                // Android counts it as in front only a moment later.
                post {
                    what()
                    giveBack()
                }
            }
            if (has && waits) {
                waits = false
                // The keyboard is ready for the window only after this.
                post { keyboard(true) }
            }
        }

        override fun onKeyPreIme(code: Int, event: KeyEvent): Boolean {
            if (code != KeyEvent.KEYCODE_BACK || !writing) return super.onKeyPreIme(code, event)
            if (event.action == KeyEvent.ACTION_UP) Host.tell("unfocused")
            return true
        }
    }

    companion object {
        private const val STOP = "stop"
        const val SETTINGS = "settings"
        private const val FIT = "fit"
        private const val NOTES = "app"
        @Volatile private var endingNow = false

        fun allowed(context: Context) = Compat.mayOverlay(context) || Host.overCamera != null

        private fun notes(context: Context) = context.getSharedPreferences(NOTES, Context.MODE_PRIVATE)

        private fun wanted(context: Context, on: Boolean) = notes(context).edit().putBoolean("on", on).commit()

        /** The user has not stopped it. */
        fun isWanted(context: Context) = notes(context).getBoolean("on", false)

        fun start(context: Context, action: String? = null) {
            if (action != STOP && action != FIT) wanted(context, true)
            if (endingNow && action != STOP && action != FIT) {
                // The process is about to die. Sticky restart sees wanted and starts again.
                return
            }
            Compat.startForeground(context, Intent(context, IslandService::class.java).setAction(action))
        }

        fun stop(context: Context) = start(context, STOP)

        fun fit(context: Context, fit: Fit) {
            runCatching { Compat.startForeground(context, fit.put(Intent(context, IslandService::class.java).setAction(FIT))) }
        }
    }
}
