package com.mali.openhuaweiband10.ble

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import com.mali.openhuaweiband10.MainActivity
import com.mali.openhuaweiband10.OpenBandApp
import com.mali.openhuaweiband10.R
import com.mali.openhuaweiband10.storage.label
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

class BandForegroundService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var monitorJob: Job? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        createChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val app = application as OpenBandApp
        promoteForeground(
            connected = app.band.confirmed.value,
            battery = app.band.battery.value,
            recording = app.recorder.running.value,
        )
        if (!app.band.ready.value && !app.band.busy.value && app.store.automaticBand && app.store.savedBandAddress != null) {
            app.band.resumeSavedBand()
        }

        if (monitorJob == null) {
            monitorJob = scope.launch {
                var lastRecording = app.recorder.running.value
                combine(app.band.confirmed, app.band.battery, app.recorder.running) { c, b, r ->
                    Triple(c, b, r)
                }.collect { (connected, battery, recording) ->
                    if (recording != lastRecording) {
                        lastRecording = recording
                        promoteForeground(connected, battery, recording)
                    } else {
                        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
                        runCatching { nm.notify(NOTIFICATION_ID, buildNotification(connected, battery, recording)) }
                    }
                }
            }
        }
        return START_STICKY
    }

    private fun promoteForeground(connected: Boolean, battery: Int?, recording: Boolean) {
        val notif = buildNotification(connected, battery, recording)
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val type = if (recording) {
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE or ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
                } else {
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
                }
                startForeground(NOTIFICATION_ID, notif, type)
            } else {
                startForeground(NOTIFICATION_ID, notif)
            }
        }
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        val app = application as? OpenBandApp
        if (app != null && app.store.automaticBand && app.store.savedBandAddress != null) {
            start(applicationContext)
        }
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        monitorJob?.cancel()
        monitorJob = null
        super.onDestroy()
    }

    private fun createChannel() {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        val channel = NotificationChannel(
            CHANNEL_ID,
            label("Band connection", "Bileklik bağlantısı"),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            setShowBadge(false)
        }
        nm.createNotificationChannel(channel)
    }

    private fun buildNotification(connected: Boolean, battery: Int?, recording: Boolean): Notification {
        val pending = PendingIntent.getActivity(
            this, 0,
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val statusText = when {
            recording -> label("Recording workout route…", "Antrenman rotası kaydediliyor…")
            connected && battery != null -> label("Connected · $battery%", "Bağlı · %$battery")
            connected -> label("Connected", "Bağlı")
            else -> label("Ready to connect", "Bağlanmaya hazır")
        }
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_band)
            .setContentTitle("Huawei Band 10")
            .setContentText(statusText)
            .setContentIntent(pending)
            .setOngoing(true)
            .setSilent(true)
            .build()
    }

    companion object {
        private const val CHANNEL_ID = "open_band_connection"
        private const val NOTIFICATION_ID = 1001

        fun start(context: Context) {
            val intent = Intent(context, BandForegroundService::class.java)
            runCatching {
                context.startForegroundService(intent)
            }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, BandForegroundService::class.java))
        }
    }
}
