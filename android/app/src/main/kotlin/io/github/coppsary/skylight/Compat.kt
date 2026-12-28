package io.github.coppsary.skylight

import android.app.ActivityManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.hardware.display.DisplayManager
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.view.WindowManager
import android.view.WindowManager.LayoutParams

// What older versions of Android do in another way. The app runs on 5.0 and later.

/** Before Android 6 services were known by name only. */
@Suppress("UNCHECKED_CAST")
fun <T> Context.service(name: String): T = getSystemService(name) as T

val Context.windows: WindowManager get() = service(Context.WINDOW_SERVICE)
val Context.displays: DisplayManager get() = service(Context.DISPLAY_SERVICE)

object Compat {
    /** Up to Android 7 a normal window may lie over the status bar. Later only one of an accessibility service may. */
    val plainOver = Build.VERSION.SDK_INT < 26

    @Suppress("DEPRECATION")
    val overlay get() = if (plainOver) LayoutParams.TYPE_SYSTEM_ERROR else LayoutParams.TYPE_APPLICATION_OVERLAY

    /** A window that does not need to cover the status bar, for the watch pixel. */
    @Suppress("DEPRECATION")
    val watchOverlay get() = when {
        Build.VERSION.SDK_INT >= 26 -> LayoutParams.TYPE_APPLICATION_OVERLAY
        else -> LayoutParams.TYPE_PHONE
    }

    /** Before Android 6 this comes with installing the app. */
    fun mayOverlay(context: Context) = Build.VERSION.SDK_INT < 23 || Settings.canDrawOverlays(context)

    /** Phones with little memory (Android Go) refuse windows over other apps to every app. */
    fun refusesOverlays(context: Context) =
        Build.VERSION.SDK_INT >= 29 && context.service<ActivityManager>(Context.ACTIVITY_SERVICE).isLowRamDevice && !mayOverlay(context)

    fun startForeground(context: Context, intent: Intent) {
        try {
            if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(intent) else context.startService(intent)
        } catch (e: Exception) {
            // API 31+ refuses a foreground start from the background. Open the app so the user can start it.
            android.util.Log.w("Skylight", "could not start", e)
            if (Build.VERSION.SDK_INT >= 31) {
                val open = Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                runCatching { context.startActivity(open) }
            }
        }
    }

    @Suppress("DEPRECATION")
    fun stopForeground(service: Service) {
        if (Build.VERSION.SDK_INT >= 24) service.stopForeground(Service.STOP_FOREGROUND_REMOVE) else service.stopForeground(true)
    }

    /** The phone does not put the app to sleep. */
    fun kept(context: Context) = Build.VERSION.SDK_INT < 23 ||
        context.service<PowerManager>(Context.POWER_SERVICE).isIgnoringBatteryOptimizations(context.packageName)
}
