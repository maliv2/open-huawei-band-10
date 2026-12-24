package com.mali.openhuaweiband10.ble

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.mali.openhuaweiband10.OpenBandApp

class FindPhoneSilenceReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val app = context.applicationContext as? OpenBandApp ?: return
        app.band.phoneAlert(false, notifyBand = true)
    }
}
