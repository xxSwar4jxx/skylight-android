package io.github.coppsary.skylight

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.UserManager
import java.io.File

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val unlocked = Build.VERSION.SDK_INT < 24 ||
            context.service<UserManager>(Context.USER_SERVICE).isUserUnlocked
        // Settings live in credential storage, so wait until the user has unlocked.
        if (!unlocked) return
        val wanted = when (intent.action) {
            // The file is there while "Start with the phone" is off.
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_LOCKED_BOOT_COMPLETED ->
                !File(context.filesDir, "no-autostart").exists()
            Intent.ACTION_MY_PACKAGE_REPLACED -> true
            else -> false
        }
        if (wanted && IslandService.isWanted(context) && IslandService.allowed(context)) IslandService.start(context)
    }
}
