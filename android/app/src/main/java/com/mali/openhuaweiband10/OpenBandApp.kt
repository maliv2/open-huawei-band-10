package com.mali.openhuaweiband10

import android.app.Application
import com.mali.openhuaweiband10.ble.DirectBand
import com.mali.openhuaweiband10.ble.RouteRecorder
import com.mali.openhuaweiband10.companion.PCSession
import com.mali.openhuaweiband10.health.HealthArchive
import com.mali.openhuaweiband10.storage.AppStrings
import com.mali.openhuaweiband10.storage.SecureStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

class OpenBandApp : Application() {
    val appScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    lateinit var store: SecureStore
        private set
    lateinit var archive: HealthArchive
        private set
    lateinit var recorder: RouteRecorder
        private set
    lateinit var band: DirectBand
        private set
    lateinit var pcSession: PCSession
        private set

    override fun onCreate() {
        super.onCreate()
        AppStrings.init(this)
        store = SecureStore(this)
        AppStrings.languageChoice = store.language
        archive = HealthArchive(filesDir)
        recorder = RouteRecorder(this, store)
        band = DirectBand(this, store, archive, recorder)
        pcSession = PCSession(store, band, recorder)

        band.onCaptureChanged = { state -> recorder.follow(state) }
        recorder.onFix = { loc -> band.onLocationFix(loc) }
        recorder.onRecording = { active -> band.setRecording(active) }
        band.onSyncCompleted = { pcSession.requestSync() }

        appScope.launch {
            runCatching { archive.load() }
            if (store.automaticBand && store.savedBandAddress != null) {
                band.resumeSavedBand()
            }
        }
    }
}
