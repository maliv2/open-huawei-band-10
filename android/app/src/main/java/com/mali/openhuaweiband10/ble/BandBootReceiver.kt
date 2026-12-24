package com.mali.openhuaweiband10.ble

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.mali.openhuaweiband10.OpenBandApp

class BandBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (action != Intent.ACTION_BOOT_COMPLETED && action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        val app = context.applicationContext as? OpenBandApp ?: return
        if (app.store.automaticBand && app.store.savedBandAddress != null && app.band.hasBluetoothPermissions()) {
            BandForegroundService.start(context)
        }
    }
}
