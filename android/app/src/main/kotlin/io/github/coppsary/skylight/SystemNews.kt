package io.github.coppsary.skylight

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import org.json.JSONObject

/** Tells the island about the battery, the screen, the volume and Bluetooth devices. */
class SystemNews(private val context: Context) : BroadcastReceiver() {
    private var battery: Intent? = null
    private var said = ""
    private var on = false

    fun start() {
        if (on) return
        on = true
        val plain = IntentFilter().apply {
            addAction(Intent.ACTION_BATTERY_CHANGED)
            addAction(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED)
            addAction(Intent.ACTION_SCREEN_ON)
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(VOLUME)
            addAction(BluetoothDevice.ACTION_ACL_CONNECTED)
            addAction(BluetoothDevice.ACTION_ACL_DISCONNECTED)
            addAction(LEVEL)
        }
        // These come from the system or this app, never from another app.
        if (Build.VERSION.SDK_INT >= 33) {
            context.registerReceiver(this, plain, Context.RECEIVER_NOT_EXPORTED)
        } else {
            @SuppressLint("UnspecifiedRegisterReceiverFlag")
            context.registerReceiver(this, plain)
        }
    }

    fun stop() {
        if (on) context.unregisterReceiver(this)
        on = false
    }

    override fun onReceive(context: Context, news: Intent) {
        when (news.action) {
            Intent.ACTION_BATTERY_CHANGED -> {
                battery = news
                tellPower()
            }
            PowerManager.ACTION_POWER_SAVE_MODE_CHANGED -> tellPower()
            Intent.ACTION_SCREEN_ON -> Host.tell("screen", "on")
            Intent.ACTION_SCREEN_OFF -> Host.tell("screen", "off")
            VOLUME -> Host.tell("volume")
            else -> tellDevice(news)
        }
    }

    fun tellPower() {
        val news = battery ?: return
        val level = news.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val most = news.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1)
        if (level < 0) return
        val now = JSONObject()
            .put("percent", level * 100 / most)
            .put("plugged", news.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0)
            .put("saver", context.service<PowerManager>(Context.POWER_SERVICE).isPowerSaveMode)
            .toString()
        // The system also tells about the temperature and the voltage.
        if (now != said) {
            said = now
            Host.tell("power", now)
        }
    }

    @SuppressLint("MissingPermission")
    private fun tellDevice(news: Intent) {
        if (Build.VERSION.SDK_INT >= 31 &&
            context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED
        ) return
        @Suppress("DEPRECATION")
        val device: BluetoothDevice = news.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE) ?: return
        val level = news.getIntExtra("android.bluetooth.device.extra.BATTERY_LEVEL", -1)
        if (news.action == LEVEL && level < 0) return
        val name = (if (Build.VERSION.SDK_INT >= 30) device.alias else null) ?: device.name ?: return
        Host.tell("device", JSONObject()
            .put("name", name)
            .put("class", device.bluetoothClass?.deviceClass ?: -1)
            .put("on", news.action != BluetoothDevice.ACTION_ACL_DISCONNECTED)
            .put("battery", level)
            .toString())
    }

    companion object {
        private const val VOLUME = "android.media.VOLUME_CHANGED_ACTION"
        private const val LEVEL = "android.bluetooth.device.action.BATTERY_LEVEL_CHANGED"
    }
}
