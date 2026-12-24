package com.mali.openhuaweiband10.ble

import android.app.Notification
import android.content.ComponentName
import android.content.Context
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.provider.Settings
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import android.view.KeyEvent
import com.mali.openhuaweiband10.OpenBandApp
import com.mali.openhuaweiband10.protocol.BandVolume
import com.mali.openhuaweiband10.storage.label
import java.util.concurrent.ConcurrentHashMap

data class MusicState(
    val artist: String,
    val title: String,
    val playing: Boolean,
    val paused: Boolean,
    val volume: Int,
)

class BandNotificationListener : NotificationListenerService() {

    private val recent = ConcurrentHashMap<String, Long>()
    private var trackedController: MediaController? = null
    private val mediaCallback = object : MediaController.Callback() {
        override fun onMetadataChanged(metadata: MediaMetadata?) {
            (applicationContext as? OpenBandApp)?.band?.onMediaChanged()
        }
        override fun onPlaybackStateChanged(state: PlaybackState?) {
            (applicationContext as? OpenBandApp)?.band?.onMediaChanged()
        }
    }
    private val sessionsListener = MediaSessionManager.OnActiveSessionsChangedListener { controllers ->
        rebindActiveController(controllers)
        (applicationContext as? OpenBandApp)?.band?.onMediaChanged()
    }

    private fun rebindActiveController(controllers: List<MediaController>?) {
        runCatching { trackedController?.unregisterCallback(mediaCallback) }
        trackedController = null
        val list = controllers ?: return
        val chosen = list.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PLAYING }
            ?: list.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PAUSED }
            ?: list.firstOrNull()
        if (chosen != null) {
            trackedController = chosen
            runCatching { chosen.registerCallback(mediaCallback) }
        }
    }

    override fun onListenerConnected() {
        super.onListenerConnected()
        instance = this
        runCatching {
            val msm = getSystemService(Context.MEDIA_SESSION_SERVICE) as? MediaSessionManager ?: return
            val comp = ComponentName(this, BandNotificationListener::class.java)
            msm.addOnActiveSessionsChangedListener(sessionsListener, comp)
            rebindActiveController(msm.getActiveSessions(comp))
        }
    }

    override fun onListenerDisconnected() {
        super.onListenerDisconnected()
        runCatching { trackedController?.unregisterCallback(mediaCallback) }
        trackedController = null
        runCatching {
            val msm = getSystemService(Context.MEDIA_SESSION_SERVICE) as? MediaSessionManager
            msm?.removeOnActiveSessionsChangedListener(sessionsListener)
        }
        if (instance === this) instance = null
    }

    override fun onNotificationPosted(sbn: StatusBarNotification?) {
        if (sbn == null) return
        if (sbn.packageName == packageName) return
        if (sbn.isOngoing) return
        val notif = sbn.notification
        if ((notif.flags and Notification.FLAG_ONGOING_EVENT) != 0) return
        if (notif.category == Notification.CATEGORY_TRANSPORT) return
        if (notif.extras?.containsKey(Notification.EXTRA_MEDIA_SESSION) == true) return
        val app = applicationContext as? OpenBandApp ?: return
        if (!app.store.forwardNotifications) return
        val band = app.band
        if (!band.confirmed.value) return

        val appName = runCatching {
            val ai = packageManager.getApplicationInfo(sbn.packageName, 0)
            packageManager.getApplicationLabel(ai).toString()
        }.getOrDefault(sbn.packageName)

        if (!shouldForward(appName, sbn.packageName, app.store.excludedNotificationApps)) return

        val extras = sbn.notification.extras
        val rawTitle = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString()?.trim().orEmpty()
        val rawText = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString()?.trim()
            ?.takeIf { it.isNotEmpty() }
            ?: extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()?.trim().orEmpty()

        if (rawTitle.isEmpty() && rawText.isEmpty()) return
        val title = when {
            rawTitle.isEmpty() -> appName
            rawTitle.contains(appName, ignoreCase = true) -> rawTitle
            else -> "$appName: $rawTitle"
        }.take(64)
        val body = rawText.ifEmpty { rawTitle }.take(180)

        val now = System.currentTimeMillis()
        recent.entries.removeIf { now - it.value > 5_000L }
        val dedupKey = "$title|$body"
        if (recent.putIfAbsent(dedupKey, now) != null) return

        band.forwardNotification(title, body, sbn.packageName)
    }

    companion object {
        @Volatile
        var instance: BandNotificationListener? = null
            private set

        fun isEnabled(context: Context): Boolean {
            val flat = Settings.Secure.getString(context.contentResolver, "enabled_notification_listeners") ?: return false
            return flat.contains(context.packageName)
        }

        fun shouldForward(appName: String, packageName: String, excludedCsv: String): Boolean {
            if (excludedCsv.isBlank()) return true
            val nameLower = appName.trim().lowercase()
            val pkgLower = packageName.trim().lowercase()
            for (entry in excludedCsv.split(',', '\n', ';')) {
                val pattern = entry.trim().lowercase()
                if (pattern.isNotEmpty() && (nameLower.contains(pattern) || pkgLower.contains(pattern))) {
                    return false
                }
            }
            return true
        }

        private fun activeController(context: Context): MediaController? {
            val msm = context.getSystemService(Context.MEDIA_SESSION_SERVICE) as? MediaSessionManager ?: return null
            val component = ComponentName(context, BandNotificationListener::class.java)
            val controllers = runCatching { msm.getActiveSessions(component) }.getOrNull() ?: return null
            return controllers.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PLAYING }
                ?: controllers.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PAUSED }
                ?: controllers.firstOrNull()
        }

        fun currentVolumeLevel(context: Context): Int {
            val am = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return 7
            val cur = am.getStreamVolume(AudioManager.STREAM_MUSIC)
            val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
            return BandVolume.level(cur.toFloat() / max.toFloat())
        }

        fun setVolumeLevel(context: Context, level: Int) {
            val am = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
            val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
            val target = ((level.coerceIn(0, BandVolume.MAXIMUM).toFloat() / BandVolume.MAXIMUM) * max).toInt().coerceIn(0, max)
            am.setStreamVolume(AudioManager.STREAM_MUSIC, target, 0)
        }

        fun currentMusic(context: Context): MusicState {
            val vol = currentVolumeLevel(context)
            val ctrl = activeController(context)
            val meta = ctrl?.metadata
            val title = meta?.getString(MediaMetadata.METADATA_KEY_TITLE)?.takeIf { it.isNotBlank() }
            if (ctrl != null && title != null) {
                val artist = meta.getString(MediaMetadata.METADATA_KEY_ARTIST)
                    ?: meta.getString(MediaMetadata.METADATA_KEY_ALBUM_ARTIST)
                    ?: ""
                val state = ctrl.playbackState?.state
                return MusicState(
                    artist = artist.take(48),
                    title = title.take(80),
                    playing = state == PlaybackState.STATE_PLAYING,
                    paused = state == PlaybackState.STATE_PAUSED,
                    volume = vol,
                )
            }
            val am = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager
            val active = am?.isMusicActive == true
            return MusicState(
                artist = "",
                title = if (active) label("Playing media", "Medya oynatılıyor") else label("No media playing", "Oynatılan medya yok"),
                playing = active,
                paused = false,
                volume = vol,
            )
        }

        private fun sendMediaKey(context: Context, keyCode: Int) {
            val am = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
            val now = android.os.SystemClock.uptimeMillis()
            am.dispatchMediaKeyEvent(KeyEvent(now, now, KeyEvent.ACTION_DOWN, keyCode, 0))
            am.dispatchMediaKeyEvent(KeyEvent(now, now, KeyEvent.ACTION_UP, keyCode, 0))
        }

        fun controlMedia(context: Context, button: Int?, volume: Int?) {
            val ctrl = activeController(context)
            if (button != null) {
                if (ctrl != null) {
                    val tc = ctrl.transportControls
                    when (button) {
                        1 -> tc.play()
                        2 -> tc.pause()
                        3 -> tc.skipToPrevious()
                        4 -> tc.skipToNext()
                    }
                } else {
                    when (button) {
                        1 -> sendMediaKey(context, KeyEvent.KEYCODE_MEDIA_PLAY)
                        2 -> sendMediaKey(context, KeyEvent.KEYCODE_MEDIA_PAUSE)
                        3 -> sendMediaKey(context, KeyEvent.KEYCODE_MEDIA_PREVIOUS)
                        4 -> sendMediaKey(context, KeyEvent.KEYCODE_MEDIA_NEXT)
                    }
                }
            }
            val targetVol = volume ?: when (button) {
                5 -> minOf(BandVolume.MAXIMUM, currentVolumeLevel(context) + 1)
                6 -> maxOf(0, currentVolumeLevel(context) - 1)
                else -> null
            }
            if (targetVol != null) setVolumeLevel(context, targetVol)
        }
    }
}
