package com.mali.openhuaweiband10.ui.screens

import android.app.DatePickerDialog
import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.BluetoothSearching
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Alarm
import androidx.compose.material.icons.rounded.Backup
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Notifications
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material.icons.rounded.Schedule
import androidx.compose.material.icons.rounded.Sensors
import androidx.compose.material.icons.rounded.TextFields
import androidx.compose.material.icons.rounded.Watch
import androidx.compose.material.icons.rounded.WbSunny
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mali.openhuaweiband10.R
import com.mali.openhuaweiband10.ble.BandNotificationListener
import com.mali.openhuaweiband10.ble.DirectBand
import com.mali.openhuaweiband10.ble.RouteRecorder
import com.mali.openhuaweiband10.companion.PCSession
import com.mali.openhuaweiband10.health.BatteryLevel
import com.mali.openhuaweiband10.protocol.BandProfile
import com.mali.openhuaweiband10.protocol.BandSetting
import com.mali.openhuaweiband10.protocol.BandSnapshot
import com.mali.openhuaweiband10.protocol.MonitorAlert
import com.mali.openhuaweiband10.protocol.OperationContext
import com.mali.openhuaweiband10.protocol.PhoneNotification
import com.mali.openhuaweiband10.protocol.Wire
import com.mali.openhuaweiband10.protocol.Zones
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.components.BatteryBadge
import com.mali.openhuaweiband10.ui.components.Chevron
import com.mali.openhuaweiband10.ui.components.GroupedCard
import com.mali.openhuaweiband10.ui.components.IosDivider
import com.mali.openhuaweiband10.ui.components.IosSwitch
import com.mali.openhuaweiband10.ui.components.OperationStatusBanner
import com.mali.openhuaweiband10.ui.components.QrScannerDialog
import com.mali.openhuaweiband10.ui.components.SectionFooter
import com.mali.openhuaweiband10.ui.components.SectionHeader
import com.mali.openhuaweiband10.ui.components.formatDateTimeShort
import com.mali.openhuaweiband10.ui.theme.IosBlue
import com.mali.openhuaweiband10.ui.theme.IosCyan
import com.mali.openhuaweiband10.ui.theme.IosGray
import com.mali.openhuaweiband10.ui.theme.IosGreen
import com.mali.openhuaweiband10.ui.theme.IosIndigo
import com.mali.openhuaweiband10.ui.theme.IosOrange
import com.mali.openhuaweiband10.ui.theme.IosPink
import com.mali.openhuaweiband10.ui.theme.IosRed
import com.mali.openhuaweiband10.ui.theme.IosTeal
import com.mali.openhuaweiband10.ui.theme.IosYellow
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.random.Random

enum class BandSubRoute {
    NONE, CONNECTION, LINUX_PC, WEATHER, FACES, ALARMS, DISPLAY, NOTIFICATIONS, PROFILE, ZONES, BACKUP
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BandScreen(
    band: DirectBand,
    pc: PCSession,
    recorder: RouteRecorder,
    subRoute: BandSubRoute,
    onNavigate: (BandSubRoute) -> Unit,
    onRequestBlePermissions: () -> Unit,
    onRequestLocationPermission: ((() -> Unit)?) -> Unit,
    onRequestCameraPermission: ((() -> Unit)?) -> Unit,
) {
    when (subRoute) {
        BandSubRoute.CONNECTION -> ConnectionScreen(band, recorder, onRequestBlePermissions) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.LINUX_PC -> LinuxPCScreen(pc, onRequestCameraPermission) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.WEATHER -> WeatherScreen(band, recorder, onRequestLocationPermission) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.FACES -> FacesScreen(band) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.ALARMS -> AlarmsScreen(band) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.DISPLAY -> DisplayScreen(band) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.NOTIFICATIONS -> NotificationScreen(band) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.PROFILE -> ProfileScreen(band) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.ZONES -> ZonesScreen(band) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.BACKUP -> DeviceBackupScreen(band) { onNavigate(BandSubRoute.NONE) }
        BandSubRoute.NONE -> BandHomeContent(band, pc, onNavigate)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BandHomeContent(
    band: DirectBand,
    pc: PCSession,
    onNavigate: (BandSubRoute) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val confirmed by band.confirmed.collectAsState()
    val busy by band.busy.collectAsState()
    val battery by band.battery.collectAsState()
    val needsSetup by band.needsSetup.collectAsState()
    val confirmPair by band.confirmPair.collectAsState()
    val devices by band.devices.collectAsState()
    val locating by band.locating.collectAsState()
    val ringing by band.ringing.collectAsState()
    val working by band.working.collectAsState()
    val progress by band.progress.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val settingsRev by band.settingsRevision.collectAsState()
    val pcActive by pc.active.collectAsState()
    val pcNote by pc.note.collectAsState()

    var alertsExpanded by remember { mutableStateOf(false) }
    var refreshing by remember { mutableStateOf(false) }

    PullToRefreshBox(
        isRefreshing = refreshing,
        onRefresh = {
            scope.launch {
                refreshing = true
                band.refresh()
                refreshing = false
            }
        },
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background),
    ) {
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item {
                Text(label("Band", "Bileklik"), fontSize = 34.sp, fontWeight = FontWeight.Bold)
            }

            // Linux PC card (matches screenshot!)
            item {
                GroupedCard {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onNavigate(BandSubRoute.LINUX_PC) }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.Computer, contentDescription = null, tint = IosBlue, modifier = Modifier.size(22.dp))
                        Spacer(Modifier.width(12.dp))
                        Text(label("Computer", "Bilgisayar"), fontSize = 16.sp, modifier = Modifier.weight(1f))
                        Chevron()
                    }
                    if (pcActive && pcNote.isNotEmpty()) {
                        IosDivider()
                        Text(
                            pcNote,
                            fontSize = 13.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                        )
                    }
                }
            }

            // Gradient Band Device Hero Card with BandDevice.png (matches screenshot!)
            item {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(22.dp),
                    color = Color.Transparent,
                    contentColor = MaterialTheme.colorScheme.onSurface,
                    onClick = { onNavigate(BandSubRoute.CONNECTION) },
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(
                                Brush.linearGradient(
                                    listOf(
                                        IosCyan.copy(alpha = 0.18f),
                                        IosIndigo.copy(alpha = 0.14f),
                                    )
                                )
                            )
                            .padding(16.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(width = 82.dp, height = 108.dp)
                                    .clip(RoundedCornerShape(20.dp))
                                    .background(Color(0xFFD4EDFF))
                                    .padding(6.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Image(
                                    painter = painterResource(id = R.drawable.band_device),
                                    contentDescription = "Huawei Band 10",
                                    contentScale = ContentScale.Fit,
                                    modifier = Modifier.fillMaxSize(),
                                )
                            }
                            Spacer(Modifier.width(16.dp))
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text("Huawei Band 10", fontSize = 20.sp, fontWeight = FontWeight.Bold)
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Box(
                                        Modifier
                                            .size(8.dp)
                                            .clip(CircleShape)
                                            .background(if (confirmed) IosGreen else IosOrange)
                                    )
                                    Text(
                                        text = when {
                                            confirmed -> label("Connected", "Bağlı")
                                            busy -> label("Connecting…", "Bağlanıyor…")
                                            else -> label("Connect", "Bağlan")
                                        },
                                        fontSize = 15.sp,
                                    )
                                }
                                battery?.let { level ->
                                    val toneColor = when (BatteryLevel(level).tone) {
                                        BatteryLevel.Tone.CRITICAL -> IosRed
                                        BatteryLevel.Tone.LOW -> IosYellow
                                        BatteryLevel.Tone.NORMAL -> IosGreen
                                    }
                                    BatteryBadge(level = level, color = toneColor)
                                }
                            }
                            Chevron()
                        }
                        if (needsSetup || confirmPair || devices.isNotEmpty()) {
                            Spacer(Modifier.height(10.dp))
                            Text(
                                label("Open Connection above to finish setup.", "Kurulumu tamamlamak için üstteki bağlantı kartını açın."),
                                fontSize = 13.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }

            // 3 quick shortcut tiles (Weather, Watch faces, Alarms — matches screenshot!)
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    QuickTile(
                        title = label("Weather", "Hava durumu"),
                        icon = Icons.Rounded.WbSunny,
                        color = IosYellow,
                        modifier = Modifier.weight(1f),
                        onClick = { onNavigate(BandSubRoute.WEATHER) },
                    )
                    QuickTile(
                        title = label("Watch faces", "Kadranlar"),
                        icon = Icons.Rounded.Watch,
                        color = IosIndigo,
                        modifier = Modifier.weight(1f),
                        onClick = { onNavigate(BandSubRoute.FACES) },
                    )
                    QuickTile(
                        title = label("Alarms", "Alarmlar"),
                        icon = Icons.Rounded.Alarm,
                        color = IosOrange,
                        modifier = Modifier.weight(1f),
                        onClick = { onNavigate(BandSubRoute.ALARMS) },
                    )
                }
            }

            // Find my band · 5 s card
            item {
                GroupedCard {
                    val enabled = band.canSync || locating
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(enabled = enabled) {
                                if (locating) band.stopAlert() else band.findBand()
                            }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        val tint = if (enabled) IosBlue else IosBlue.copy(alpha = 0.4f)
                        Icon(Icons.Rounded.Sensors, contentDescription = null, tint = tint, modifier = Modifier.size(22.dp))
                        Spacer(Modifier.width(12.dp))
                        Text(
                            if (locating) label("Stop", "Durdur") else label("Find my band · 5 s", "Bilekliği bul · 5 sn"),
                            color = tint,
                            fontSize = 16.sp,
                        )
                    }
                    if (ringing) {
                        IosDivider()
                        TextButton(
                            onClick = { band.phoneAlert(false, notifyBand = true) },
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                        ) {
                            Text(label("Silence phone", "Telefonu sustur"), color = IosRed)
                        }
                    }
                    if (opCtx == OperationContext.Find && progress.isNotEmpty()) {
                        IosDivider()
                        OperationStatusBanner(working = working, message = progress)
                    }
                    if (working && opCtx == OperationContext.Sync) {
                        IosDivider()
                        OperationStatusBanner(working = true, message = progress)
                    }
                }
            }

            // Personalize section (matches screenshot with colored rounded square icon badges!)
            item {
                SectionHeader(label("Personalize", "Kişiselleştir"))
                GroupedCard {
                    PersonalizeRow(label("Display and language", "Ekran ve dil"), Icons.Rounded.TextFields, IosBlue) {
                        onNavigate(BandSubRoute.DISPLAY)
                    }
                    IosDivider()
                    PersonalizeRow(label("Notifications", "Bildirimler"), Icons.Rounded.Notifications, IosRed) {
                        onNavigate(BandSubRoute.NOTIFICATIONS)
                    }
                    IosDivider()
                    PersonalizeRow(label("Profile and goals", "Profil ve hedefler"), Icons.Rounded.Person, IosTeal) {
                        onNavigate(BandSubRoute.PROFILE)
                    }
                    IosDivider()
                    PersonalizeRow(label("Heart rate zones", "Nabız bölgeleri"), Icons.Rounded.Favorite, IosPink) {
                        onNavigate(BandSubRoute.ZONES)
                    }
                }
            }

            // Health monitoring switches
            item {
                @Suppress("UNUSED_VARIABLE")
                val rev = settingsRev
                SectionHeader(label("Health monitoring", "Sağlık takibi"))
                GroupedCard {
                    val items = BandSetting.ALL.filter { it.isHealth }
                    items.forEachIndexed { idx, setting ->
                        if (idx > 0) IosDivider()
                        SettingSwitchRow(band, setting)
                    }
                }
                SectionFooter(
                    label(
                        "Switches show this phone’s last selection. A dash means it hasn’t been set here.",
                        "Anahtarlar bu telefonun son seçimini gösterir. Çizgi, burada henüz seçim yapılmadığını belirtir."
                    )
                )
            }

            // Heart rate and SpO2 alerts disclosure card
            item {
                @Suppress("UNUSED_VARIABLE")
                val rev = settingsRev
                GroupedCard {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { alertsExpanded = !alertsExpanded }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(label("Heart rate and SpO₂ alerts", "Nabız ve SpO₂ uyarıları"), fontSize = 16.sp)
                        Chevron()
                    }
                    if (alertsExpanded) {
                        for (alert in MonitorAlert.entries) {
                            IosDivider()
                            MonitorAlertRow(band, alert)
                        }
                        IosDivider()
                        Text(
                            label(
                                "Defaults are shown for adults and haven’t been sent to the band. Enable automatic measurement above, then select a value to send it.",
                                "Yetişkinler için gösterilen varsayılanlar bilekliğe gönderilmedi. Önce yukarıdan otomatik ölçümü aç, sonra göndermek istediğin değeri seç."
                            ),
                            fontSize = 12.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
            }

            // Daily use switches
            item {
                @Suppress("UNUSED_VARIABLE")
                val rev = settingsRev
                SectionHeader(label("Daily use", "Günlük kullanım"))
                GroupedCard {
                    val items = BandSetting.ALL.filter { !it.isHealth }
                    items.forEachIndexed { idx, setting ->
                        if (idx > 0) IosDivider()
                        SettingSwitchRow(band, setting)
                    }
                }
            }

            // Sync clock & Band backup card
            item {
                GroupedCard {
                    val enabled = band.canSync
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(enabled = enabled) { band.syncClock() }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        val tint = if (enabled) IosBlue else IosBlue.copy(alpha = 0.4f)
                        Icon(Icons.Rounded.Schedule, contentDescription = null, tint = tint, modifier = Modifier.size(22.dp))
                        Spacer(Modifier.width(12.dp))
                        Text(label("Sync clock", "Saati eşitle"), color = tint, fontSize = 16.sp)
                    }
                    if (opCtx == OperationContext.Clock && progress.isNotEmpty()) {
                        IosDivider()
                        OperationStatusBanner(working = working, message = progress)
                    }
                    IosDivider()
                    PersonalizeRow(label("Band backup", "Bileklik yedeği"), Icons.Rounded.Backup, IosGray) {
                        onNavigate(BandSubRoute.BACKUP)
                    }
                }
            }
        }
    }
}

@Composable
private fun QuickTile(
    title: String,
    icon: ImageVector,
    color: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Surface(
        modifier = modifier.height(92.dp),
        shape = RoundedCornerShape(18.dp),
        color = MaterialTheme.colorScheme.surface,
        onClick = onClick,
    ) {
        Column(
            modifier = Modifier.fillMaxSize().padding(10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Icon(icon, contentDescription = title, tint = color, modifier = Modifier.size(26.dp))
            Spacer(Modifier.height(8.dp))
            Text(title, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center, maxLines = 2)
        }
    }
}

@Composable
private fun PersonalizeRow(
    title: String,
    icon: ImageVector,
    badgeColor: Color,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(28.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(badgeColor),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = Color.White, modifier = Modifier.size(17.dp))
        }
        Spacer(Modifier.width(12.dp))
        Text(title, fontSize = 16.sp, modifier = Modifier.weight(1f))
        Chevron()
    }
}

@Composable
private fun SettingSwitchRow(band: DirectBand, setting: BandSetting) {
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()
    val saved = band.preferenceID?.let { band.store.getSetting(it, setting.id) }
    val requested = opCtx.requestedValue(setting.id)
    val pending = if (working) requested else null

    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                Text(setting.title, fontSize = 16.sp)
                if (pending != null) {
                    Spacer(Modifier.width(8.dp))
                    CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp)
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (saved == null && pending == null) {
                    Text("—", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                }
                IosSwitch(
                    checked = pending ?: saved ?: false,
                    onCheckedChange = { band.applySetting(setting, it) },
                    enabled = band.canSync,
                )
            }
        }
        if (requested != null && !working && progress.isNotEmpty()) {
            Text(progress, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun MonitorAlertRow(band: DirectBand, alert: MonitorAlert) {
    var expanded by remember { mutableStateOf(false) }
    val saved = band.preferenceID?.let { band.store.getAlert(it, alert.command) }

    Box {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(enabled = band.canSync) { expanded = true }
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(alert.title, fontSize = 15.sp)
            Text(alert.selectionText(saved), color = IosBlue, fontSize = 14.sp)
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            for (v in alert.choices) {
                DropdownMenuItem(
                    text = { Text(alert.display(v)) },
                    onClick = { expanded = false; band.setMonitorAlert(alert, v) },
                )
            }
        }
    }
}

@Composable
fun SubScreenHeader(title: String, onBack: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = onBack) {
            Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = null)
        }
        Text(title, fontSize = 24.sp, fontWeight = FontWeight.Bold)
    }
}

// --- Connection & Pairing Screen ---
@Composable
private fun ConnectionScreen(
    band: DirectBand,
    recorder: RouteRecorder,
    onRequestBlePermissions: () -> Unit,
    onBack: () -> Unit,
) {
    val ready by band.ready.collectAsState()
    val confirmed by band.confirmed.collectAsState()
    val busy by band.busy.collectAsState()
    val status by band.status.collectAsState()
    val battery by band.battery.collectAsState()
    val needsSetup by band.needsSetup.collectAsState()
    val configuring by band.configuring.collectAsState()
    val working by band.working.collectAsState()
    val locating by band.locating.collectAsState()
    val reconnect by band.reconnect.collectAsState()
    val offerRePair by band.offerRePair.collectAsState()
    val confirmPair by band.confirmPair.collectAsState()
    val devices by band.devices.collectAsState()
    val pairingStages by band.pairingStages.collectAsState()
    val diagnostic by band.diagnostic.collectAsState()
    val gpsStatus by band.gpsStatus.collectAsState()
    val recording by recorder.running.collectAsState()

    var showActivation by remember { mutableStateOf(false) }
    var rePairOpen by remember { mutableStateOf(false) }

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Connection", "Bağlantı"), onBack) }
        item {
            SectionHeader(label("Direct connection", "Doğrudan bağlantı"))
            GroupedCard {
                if (ready) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Huawei Band 10", fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                        battery?.let { BatteryBadge(it) }
                    }
                    if (needsSetup) {
                        IosDivider()
                        TextButton(
                            onClick = { showActivation = true },
                            enabled = !configuring && !recording && !working && !locating,
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                        ) {
                            Text(label("Complete account-free setup", "Hesapsız kurulumu tamamla"))
                        }
                    }
                } else if (!busy) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(label("Reconnect automatically", "Otomatik yeniden bağlan"), fontSize = 16.sp)
                        IosSwitch(checked = reconnect, onCheckedChange = { band.setReconnect(it) })
                    }
                }

                if (status.isNotEmpty()) {
                    IosDivider()
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            if (confirmed) Icons.Rounded.CheckCircle else Icons.Rounded.Info,
                            contentDescription = null,
                            tint = if (confirmed) IosGreen else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                        Text(status, color = if (confirmed) IosGreen else MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp)
                    }
                }

                if (pairingStages.isNotEmpty() && !confirmed) {
                    IosDivider()
                    Text(
                        pairingStages.joinToString(" · "),
                        fontFamily = FontFamily.Monospace,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    )
                }
                if (diagnostic.isNotEmpty()) {
                    IosDivider()
                    Text(
                        diagnostic,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    )
                }
                if (gpsStatus.isNotEmpty() && ready) {
                    IosDivider()
                    Text(
                        "GPS · $gpsStatus",
                        fontSize = 12.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    )
                }

                for (dev in devices) {
                    IosDivider()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { band.select(dev.device) }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text("${dev.name} · ${dev.address.takeLast(5)}", color = IosBlue, fontSize = 16.sp)
                        Chevron()
                    }
                }

                IosDivider()
                if (busy) {
                    TextButton(
                        onClick = { band.disconnect() },
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    ) {
                        Text(label("Disconnect", "Bağlantıyı kes"), color = IosRed, fontSize = 16.sp)
                    }
                } else {
                    if (offerRePair) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { rePairOpen = true }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Icon(Icons.Rounded.Refresh, contentDescription = null, tint = IosOrange)
                            Text(label("Pair reset band", "Sıfırlanmış bilekliği eşleştir"), color = IosOrange, fontSize = 16.sp)
                        }
                        IosDivider()
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                if (!band.hasBluetoothPermissions()) onRequestBlePermissions()
                                else band.scan()
                            }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(Icons.AutoMirrored.Rounded.BluetoothSearching, contentDescription = null, tint = IosBlue)
                        Text(label("Find Band 10", "Band 10’u ara"), color = IosBlue, fontSize = 16.sp)
                    }
                }
            }
            SectionFooter(
                label(
                    "Connect directly over Bluetooth LE. Enable Notification Access under Band → Notifications for phone alerts and music control.",
                    "Doğrudan Bluetooth LE üzerinden bağlanır. Telefon bildirimleri ve müzik kontrolü için Bileklik → Bildirimler altından Bildirim Erişimi iznini aç."
                )
            )
        }
    }

    if (showActivation) {
        AlertDialog(
            onDismissRequest = { showActivation = false },
            title = { Text(label("Complete setup?", "Kurulum tamamlansın mı?")) },
            text = {
                Text(
                    label(
                        "Sync the clock and declare account-free use. This sends acceptance of Huawei’s user license, device information management and software update service statements to the band.",
                        "Saat eşitlenir ve hesapsız kullanım bildirilir. Huawei kullanıcı lisansı, cihaz bilgisi yönetimi ve yazılım güncelleme hizmeti beyanlarını kabul ettiğin bilekliğe iletilir."
                    )
                )
            },
            confirmButton = {
                TextButton(onClick = { showActivation = false; band.activate() }) {
                    Text(label("Accept and set up", "Kabul et ve kur"))
                }
            },
            dismissButton = {
                TextButton(onClick = { showActivation = false }) { Text(label("Cancel", "Vazgeç")) }
            },
        )
    }

    if (confirmPair || rePairOpen) {
        val isReset = rePairOpen
        PairingProfileDialog(
            initial = band.store.loadProfile(band.preferenceID),
            reset = isReset,
            onCancel = {
                if (isReset) rePairOpen = false else band.dismissPairPrompt()
            },
            onSubmit = { profile ->
                if (isReset) {
                    rePairOpen = false
                    band.pair(profile, reset = true)
                } else {
                    band.pair(profile, reset = false)
                }
            },
        )
    }
}

@Composable
private fun PairingProfileDialog(
    initial: BandProfile?,
    reset: Boolean,
    onCancel: () -> Unit,
    onSubmit: (BandProfile) -> Unit,
) {
    val context = LocalContext.current
    var height by remember { mutableStateOf(initial?.height?.toString() ?: "") }
    var weight by remember { mutableStateOf(initial?.weight?.toString() ?: "") }
    var year by remember { mutableIntStateOf(initial?.birthYear ?: 1996) }
    var month by remember { mutableIntStateOf(initial?.birthMonth ?: 1) }
    var day by remember { mutableIntStateOf(initial?.birthDay ?: 1) }
    var gender by remember { mutableIntStateOf(initial?.gender ?: 0) }
    val validProfile = BandProfile.pairing(height, weight, year, month, day, gender)

    AlertDialog(
        onDismissRequest = {},
        title = { Text(label("Personal profile", "Kişisel profil")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = height,
                    onValueChange = { height = it.filter(Char::isDigit).take(3) },
                    label = { Text(label("Height (cm)", "Boy (cm)")) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = weight,
                    onValueChange = { weight = it.filter(Char::isDigit).take(3) },
                    label = { Text(label("Weight (kg)", "Kilo (kg)")) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    singleLine = true,
                )
                OutlinedButton(
                    onClick = {
                        DatePickerDialog(context, { _, y, m, d ->
                            year = y; month = m + 1; day = d
                        }, year, month - 1, day).show()
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(label("Birth date", "Doğum tarihi") + ": %04d-%02d-%02d".format(year, month, day))
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(1 to label("Male", "Erkek"), 2 to label("Female", "Kadın")).forEach { (g, t) ->
                        Surface(
                            modifier = Modifier.weight(1f),
                            shape = RoundedCornerShape(10.dp),
                            color = if (gender == g) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                            onClick = { gender = g },
                        ) {
                            Text(
                                t,
                                color = if (gender == g) Color.White else MaterialTheme.colorScheme.onSurface,
                                textAlign = TextAlign.Center,
                                modifier = Modifier.padding(vertical = 8.dp),
                            )
                        }
                    }
                }
                Text(
                    if (reset) label("Pair again only after a band reset.", "Yalnızca bilekliği sıfırladıysan yeniden eşleştir.")
                    else label("Enter 100–230 cm, 30–200 kg and age 5–120.", "Boy 100–230 cm, kilo 30–200 kg, yaş 5–120."),
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        },
        confirmButton = {
            TextButton(enabled = validProfile != null, onClick = { validProfile?.let(onSubmit) }) {
                Text(label("Pair and set up", "Eşleştir ve kur"))
            }
        },
        dismissButton = {
            TextButton(onClick = onCancel) { Text(label("Cancel", "Vazgeç")) }
        },
    )
}

// --- Linux PC Wi-Fi Companion Screen ---
@Composable
private fun LinuxPCScreen(
    pc: PCSession,
    onRequestCameraPermission: ((() -> Unit)?) -> Unit,
    onBack: () -> Unit,
) {
    val active by pc.active.collectAsState()
    val note by pc.note.collectAsState()
    val result by pc.result.collectAsState()
    var code by remember { mutableStateOf("") }
    var scanning by remember { mutableStateOf(false) }
    var manualOpen by remember { mutableStateOf(false) }

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Computer", "Bilgisayar"), onBack) }
        item {
            GroupedCard {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Icon(
                        if (active) Icons.Rounded.Computer else Icons.Rounded.QrCodeScanner,
                        contentDescription = null,
                        tint = IosBlue,
                        modifier = Modifier.size(54.dp),
                    )
                    Text(
                        if (active) note else label("Connect to computer", "Bilgisayara bağlan"),
                        fontSize = 20.sp,
                        fontWeight = FontWeight.Bold,
                        textAlign = TextAlign.Center,
                    )
                    if (!active) {
                        Text(
                            label("On your computer, open Band → Phone · Wi-Fi and start a session.", "Bilgisayarda Bileklik → Telefon · Wi-Fi bölümünden oturum başlat."),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            textAlign = TextAlign.Center,
                            fontSize = 14.sp,
                        )
                        if (note.isNotEmpty()) Text(note, color = IosOrange, fontSize = 14.sp, textAlign = TextAlign.Center)
                        Button(
                            onClick = {
                                onRequestCameraPermission { scanning = true }
                            },
                            modifier = Modifier.fillMaxWidth(),
                            colors = ButtonDefaults.buttonColors(containerColor = IosBlue),
                        ) {
                            Icon(Icons.Rounded.QrCodeScanner, contentDescription = null)
                            Spacer(Modifier.width(8.dp))
                            Text(label("Scan QR code", "QR kodunu okut"))
                        }
                    } else if (result.isNotEmpty()) {
                        Text(result, fontSize = 14.sp, textAlign = TextAlign.Center)
                    }
                }
            }
            SectionFooter(
                label(
                    "This PC reconnects automatically until forgotten. Only pair your own PC. Connecting shares band history and saved routes and allows band control and settings changes.",
                    "Eşleşmeyi silene kadar otomatik bağlanır. Yalnızca kendi PC’ne bağlan. Bağlanınca bileklik geçmişi ve kayıtlı rotalar paylaşılır, PC bilekliği ve ayarlarını yönetebilir."
                )
            )
        }
        item {
            GroupedCard {
                if (active) {
                    TextButton(
                        onClick = { pc.stop() },
                        modifier = Modifier.fillMaxWidth().padding(8.dp),
                    ) {
                        Text(label("Forget PC", "PC’yi unut"), color = IosRed, fontSize = 16.sp)
                    }
                } else {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { manualOpen = !manualOpen }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(label("Enter code manually", "Kodu elle gir"), fontSize = 16.sp)
                        Chevron()
                    }
                    if (manualOpen) {
                        IosDivider()
                        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            OutlinedTextField(
                                value = code,
                                onValueChange = { code = it },
                                label = { Text(label("Session code", "Oturum kodu")) },
                                visualTransformation = PasswordVisualTransformation(),
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Button(
                                onClick = { pc.start(code); code = "" },
                                enabled = code.isNotBlank(),
                                modifier = Modifier.fillMaxWidth(),
                            ) { Text(label("Connect", "Bağlan")) }
                        }
                    }
                }
            }
        }
    }

    if (scanning) {
        QrScannerDialog(
            onResult = { scanned ->
                scanning = false
                pc.start(scanned)
            },
            onDismiss = { scanning = false },
        )
    }
}

// --- Display & Language Screen ---
@Composable
private fun DisplayScreen(band: DirectBand, onBack: () -> Unit) {
    val languages = listOf("tr-TR", "en-GB", "de-DE", "fr-FR", "es-ES", "it-IT", "pt-PT", "ru-RU", "ar-SA", "zh-CN", "ja-JP")
    var lang by remember { mutableStateOf("tr-TR") }
    var langMenu by remember { mutableStateOf(false) }
    var imperial by remember { mutableStateOf(false) }
    var dateFmt by remember { mutableIntStateOf(3) }
    var hours24 by remember { mutableStateOf(true) }
    val wristSupported by band.wristSupported.collectAsState()
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Display and language", "Ekran ve dil"), onBack) }
        if (opCtx == OperationContext.Display && progress.isNotEmpty()) {
            item { OperationStatusBanner(working, progress) }
        }
        item {
            SectionHeader(label("Band language", "Bileklik dili"))
            GroupedCard {
                Box {
                    Row(
                        modifier = Modifier.fillMaxWidth().clickable { langMenu = true }.padding(horizontal = 16.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(label("Language", "Dil"), fontSize = 16.sp)
                        Text(Locale.forLanguageTag(lang).displayName, color = IosBlue, fontSize = 15.sp)
                    }
                    DropdownMenu(expanded = langMenu, onDismissRequest = { langMenu = false }) {
                        for (code in languages) {
                            DropdownMenuItem(
                                text = { Text(Locale.forLanguageTag(code).displayName) },
                                onClick = { lang = code; langMenu = false },
                            )
                        }
                    }
                }
                IosDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Imperial units", "İngiliz ölçü birimleri"), fontSize = 16.sp)
                    IosSwitch(checked = imperial, onCheckedChange = { imperial = it }, enabled = band.canSync)
                }
                IosDivider()
                TextButton(
                    enabled = band.canSync,
                    onClick = {
                        band.writeSetting(12, 1, Wire.tlv(1, lang.toByteArray(Charsets.UTF_8)) + byteArrayOf(2, 1, if (imperial) 1 else 0))
                    },
                    modifier = Modifier.fillMaxWidth().padding(6.dp),
                ) { Text(label("Apply language and units", "Dili ve birimleri uygula")) }
            }
        }
        item {
            GroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Date", "Tarih"), fontSize = 15.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf(1 to "Y/M/D", 2 to "M/D/Y", 3 to "D/M/Y").forEach { (id, lbl) ->
                            Surface(
                                shape = RoundedCornerShape(8.dp),
                                color = if (dateFmt == id) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                                onClick = { dateFmt = id },
                            ) {
                                Text(lbl, color = if (dateFmt == id) Color.White else MaterialTheme.colorScheme.onSurface, fontSize = 12.sp, modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp))
                            }
                        }
                    }
                }
                IosDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("24-hour clock", "24 saat"), fontSize = 16.sp)
                    IosSwitch(checked = hours24, onCheckedChange = { hours24 = it }, enabled = band.canSync)
                }
                IosDivider()
                TextButton(
                    enabled = band.canSync,
                    onClick = {
                        band.writeSetting(1, 4, Wire.tlv(129, byteArrayOf(2, 1, dateFmt.toByte(), 3, 1, if (hours24) 2 else 1)))
                    },
                    modifier = Modifier.fillMaxWidth().padding(6.dp),
                ) { Text(label("Apply date and time format", "Tarih ve saat biçimini uygula")) }
            }
        }
        if (wristSupported == true) {
            item {
                val left = band.preferenceID?.let { band.store.getLeftWrist(it) }
                GroupedCard {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(label("Wrist", "Takılan bilek"), fontSize = 15.sp)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf(true to label("Left", "Sol"), false to label("Right", "Sağ")).forEach { (isLeft, t) ->
                                Surface(
                                    shape = RoundedCornerShape(8.dp),
                                    color = if (left == isLeft) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                                    onClick = { if (band.canSync) band.writeSetting(1, 26, byteArrayOf(1, 1, if (isLeft) 1 else 0)) },
                                ) {
                                    Text(t, color = if (left == isLeft) Color.White else MaterialTheme.colorScheme.onSurface, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// --- Notifications Screen (Android NotificationListenerService + Manual Test) ---
@Composable
private fun NotificationScreen(band: DirectBand, onBack: () -> Unit) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var forward by remember { mutableStateOf(band.store.forwardNotifications) }
    var excluded by remember { mutableStateOf(band.store.excludedNotificationApps) }
    var title by remember { mutableStateOf("") }
    var message by remember { mutableStateOf("") }
    var listenerEnabled by remember { mutableStateOf(BandNotificationListener.isEnabled(context)) }
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                listenerEnabled = BandNotificationListener.isEnabled(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Notifications", "Bildirimler"), onBack) }
        item {
            GroupedCard {
                SettingSwitchRow(band, BandSetting.NOTIFICATIONS)
                IosDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Forward Android notifications", "Android bildirimlerini ilet"), fontSize = 15.sp, modifier = Modifier.weight(1f))
                    IosSwitch(checked = forward, onCheckedChange = { forward = it; band.store.forwardNotifications = it })
                }
                IosDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable {
                            context.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
                        }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Notification & Media Access", "Bildirim ve Medya Erişimi"), fontSize = 15.sp)
                    Text(
                        if (listenerEnabled) label("Allowed", "İzin verildi") else label("Open Settings", "Ayarları aç"),
                        color = if (listenerEnabled) IosGreen else IosBlue,
                        fontSize = 14.sp,
                    )
                }
            }
            SectionFooter(
                label(
                    "Notification Access also enables universal music control (Spotify, YouTube Music, etc.) from your Band 10.",
                    "Bildirim Erişimi aynı zamanda Band 10 üzerinden tüm müzik uygulamalarını (Spotify, YouTube Music vb.) kontrol etmeni sağlar."
                )
            )
        }
        item {
            GroupedCard {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = excluded,
                        onValueChange = { excluded = it; band.store.excludedNotificationApps = it },
                        label = { Text(label("Excluded apps (comma separated)", "Hariç tutulan uygulamalar (virgülle)")) },
                        placeholder = { Text("spotify, discord") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        item {
            SectionHeader(label("Test notification", "Test bildirimi"))
            GroupedCard {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = title,
                        onValueChange = { title = it },
                        label = { Text(label("Title", "Başlık")) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = message,
                        onValueChange = { message = it },
                        label = { Text(label("Message", "Mesaj")) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        enabled = band.canSync && (title.isNotEmpty() || message.isNotEmpty()) &&
                            title.toByteArray(Charsets.UTF_8).size <= 64 && message.toByteArray(Charsets.UTF_8).size <= 256,
                        onClick = {
                            band.writeSetting(2, 1, PhoneNotification.payload(title, message, Random.nextInt(1, 65535)))
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(label("Send to band", "Bilekliğe gönder")) }
                }
            }
            if (opCtx == OperationContext.Notification && progress.isNotEmpty()) {
                OperationStatusBanner(working, progress)
            }
        }
    }
}

// --- Profile & Goals Screen ---
@Composable
private fun ProfileScreen(band: DirectBand, onBack: () -> Unit) {
    val context = LocalContext.current
    val profileId = band.preferenceID ?: band.store.savedBandAddress
    var goal by remember { mutableIntStateOf(band.store.stepGoal) }
    var profile by remember(profileId) { mutableStateOf(band.store.loadProfile(profileId) ?: BandProfile()) }
    var confirm by remember { mutableStateOf(false) }
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Profile and goals", "Profil ve hedefler"), onBack) }
        if (opCtx == OperationContext.Profile && progress.isNotEmpty()) {
            item { OperationStatusBanner(working, progress) }
        }
        item {
            GroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Step goal", "Adım hedefi") + " · $goal", fontSize = 16.sp)
                    Row {
                        IconButton(onClick = { goal = (goal - 500).coerceAtLeast(500); band.store.stepGoal = goal }) {
                            Icon(Icons.Rounded.Remove, null)
                        }
                        IconButton(onClick = { goal = (goal + 500).coerceAtMost(50_000); band.store.stepGoal = goal }) {
                            Icon(Icons.Rounded.Add, null)
                        }
                    }
                }
                IosDivider()
                TextButton(
                    enabled = band.canSync,
                    onClick = {
                        val field = byteArrayOf(3, 1, 1, 4, 1, 0) + Wire.tlv(5, Wire.big32(goal.toLong()))
                        band.writeSetting(7, 1, Wire.tlv(129, Wire.tlv(130, field)))
                    },
                    modifier = Modifier.fillMaxWidth().padding(6.dp),
                ) { Text(label("Send goal", "Hedefi gönder")) }
            }
        }
        item {
            GroupedCard {
                StepperRow("${profile.height} cm", { profile = profile.copy(height = (profile.height - 1).coerceAtLeast(80)) }, { profile = profile.copy(height = (profile.height + 1).coerceAtMost(240)) })
                IosDivider()
                StepperRow("${profile.weight} kg", { profile = profile.copy(weight = (profile.weight - 1).coerceAtLeast(20)) }, { profile = profile.copy(weight = (profile.weight + 1).coerceAtMost(250)) })
                IosDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable {
                            DatePickerDialog(context, { _, y, m, d ->
                                profile = profile.copy(birthYear = y, birthMonth = m + 1, birthDay = d)
                            }, profile.birthYear, profile.birthMonth - 1, profile.birthDay).show()
                        }
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(label("Birth date", "Doğum tarihi"), fontSize = 16.sp)
                    Text("%04d-%02d-%02d".format(profile.birthYear, profile.birthMonth, profile.birthDay), color = IosBlue, fontSize = 15.sp)
                }
                IosDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Gender", "Cinsiyet"), fontSize = 15.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf(0 to label("Omit", "Gönderme"), 1 to label("Male", "Erkek"), 2 to label("Female", "Kadın")).forEach { (g, t) ->
                            Surface(
                                shape = RoundedCornerShape(8.dp),
                                color = if (profile.gender == g) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                                onClick = { profile = profile.copy(gender = g) },
                            ) {
                                Text(t, color = if (profile.gender == g) Color.White else MaterialTheme.colorScheme.onSurface, fontSize = 12.sp, modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp))
                            }
                        }
                    }
                }
                IosDivider()
                TextButton(
                    enabled = band.canSync && profile.age() != null,
                    onClick = { confirm = true },
                    modifier = Modifier.fillMaxWidth().padding(6.dp),
                ) { Text(label("Send profile", "Profili gönder")) }
            }
            SectionFooter(label("Saved securely in Android Keystore for this band.", "Bu bilekliğe ait bilgiler Android Keystore içinde güvenle saklanır."))
        }
    }

    if (confirm) {
        AlertDialog(
            onDismissRequest = { confirm = false },
            title = { Text(label("Send these details to the band?", "Bu bilgiler bilekliğe gönderilsin mi?")) },
            confirmButton = {
                TextButton(onClick = {
                    confirm = false
                    val id = band.preferenceID ?: return@TextButton
                    band.store.saveProfile(profile, id)
                    band.store.setProfileSent(id, false)
                    runCatching { profile.packet(capabilities = band.deviceCapabilities) }.getOrNull()?.let {
                        band.writeSetting(7, 2, it)
                    }
                }) { Text(label("Send", "Gönder")) }
            },
            dismissButton = { TextButton(onClick = { confirm = false }) { Text(label("Cancel", "Vazgeç")) } },
        )
    }
}

@Composable
private fun StepperRow(title: String, onDec: () -> Unit, onInc: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(title, fontSize = 16.sp)
        Row {
            IconButton(onClick = onDec) { Icon(Icons.Rounded.Remove, null) }
            IconButton(onClick = onInc) { Icon(Icons.Rounded.Add, null) }
        }
    }
}

// --- Heart Rate Zones Screen ---
@Composable
private fun ZonesScreen(band: DirectBand, onBack: () -> Unit) {
    val profileId = band.preferenceID ?: band.store.savedBandAddress
    var custom by remember(profileId) { mutableStateOf(band.store.isZonesCustom(profileId)) }
    var zones by remember(profileId) { mutableStateOf(band.store.effectiveZones(profileId)) }
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()

    fun zoneRange(i: Int): String = if (i < 5) {
        "${zones.limits[i]}–${maxOf(zones.limits[i], zones.limits[i + 1] - if (i == 4) 0 else 1)} bpm"
    } else "${zones.limits[i]} bpm"

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Heart rate zones", "Nabız bölgeleri"), onBack) }
        if (opCtx == OperationContext.Zones && progress.isNotEmpty()) {
            item { OperationStatusBanner(working, progress) }
        }
        item {
            GroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Edit manually", "Elle düzenle"), fontSize = 16.sp)
                    IosSwitch(checked = custom, onCheckedChange = { enabled ->
                        custom = enabled
                        if (!enabled) {
                            val age = band.store.loadProfile(profileId)?.age() ?: 30
                            zones = Zones.forAge(age)
                            profileId?.let { band.store.setZonesCustom(it, false) }
                        }
                    })
                }
            }
            SectionFooter(
                label(
                    "By default, zones are calculated from your profile age and sent automatically on every sync.",
                    "Varsayılan olarak bölgeler profil yaşına göre hesaplanır ve her eşitlemede otomatik gönderilir."
                )
            )
        }
        if (custom) {
            item {
                SectionHeader(label("High heart rate warning", "Yüksek nabız uyarısı"))
                GroupedCard {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(label("Warning enabled", "Uyarı açık"), fontSize = 16.sp)
                        IosSwitch(checked = zones.warning, onCheckedChange = { zones = zones.copy(warning = it) })
                    }
                    IosDivider()
                    StepperRow(
                        label("Threshold", "Eşik") + " · ${zones.threshold} bpm",
                        { zones = zones.copy(threshold = (zones.threshold - 1).coerceAtLeast(100)) },
                        { zones = zones.copy(threshold = (zones.threshold + 1).coerceAtMost(220)) },
                    )
                }
            }
            item {
                SectionHeader(label("Workout zones", "Antrenman bölgeleri"))
                GroupedCard {
                    for (i in 0 until 6) {
                        if (i > 0) IosDivider()
                        val title = if (i == 5) label("Maximum", "Maksimum") else Zones.names[i]
                        StepperRow(
                            "$title · ${zoneRange(i)}",
                            {
                                val next = zones.limits.toMutableList()
                                next[i] = (next[i] - 1).coerceAtLeast(40)
                                zones = zones.copy(limits = next)
                            },
                            {
                                val next = zones.limits.toMutableList()
                                next[i] = (next[i] + 1).coerceAtMost(220)
                                zones = zones.copy(limits = next)
                            },
                        )
                    }
                    if (!zones.valid) {
                        Text(
                            label("Values must increase in order (40 ≤ Z1 < Z2 < Z3 < Z4 < Z5 < Max ≤ 220).", "Değerler artan sırada olmalı (40 ≤ B1 < B2 < B3 < B4 < B5 < Maks ≤ 220)."),
                            color = IosRed,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
            }
            item {
                GroupedCard {
                    TextButton(
                        onClick = {
                            val age = band.store.loadProfile(profileId)?.age() ?: 30
                            zones = Zones.forAge(age)
                        },
                        modifier = Modifier.fillMaxWidth().padding(4.dp),
                    ) { Text(label("Calculate from profile age", "Profil yaşına göre hesapla")) }
                    IosDivider()
                    TextButton(
                        enabled = band.canSync && zones.valid,
                        onClick = { band.applyZones(zones, custom = true) },
                        modifier = Modifier.fillMaxWidth().padding(4.dp),
                    ) { Text(label("Send to band", "Bilekliğe gönder")) }
                }
            }
        } else {
            item {
                SectionHeader(label("Automatic zones", "Otomatik bölgeler"))
                GroupedCard {
                    Row(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text(label("High heart rate warning", "Yüksek nabız uyarısı"), fontSize = 15.sp)
                        Text("${zones.threshold} bpm", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                    }
                    for (i in 0 until 6) {
                        IosDivider()
                        Row(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text(if (i == 5) label("Maximum", "Maksimum") else Zones.names[i], fontSize = 15.sp)
                            Text(zoneRange(i), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                        }
                    }
                    IosDivider()
                    TextButton(
                        enabled = band.canSync && zones.valid,
                        onClick = { band.applyZones(zones, custom = false) },
                        modifier = Modifier.fillMaxWidth().padding(4.dp),
                    ) { Text(label("Send to band now", "Şimdi bilekliğe gönder")) }
                }
            }
        }
    }
}

// --- Device Backup Screen ---
@Composable
private fun DeviceBackupScreen(band: DirectBand, onBack: () -> Unit) {
    val id = band.preferenceID
    var snapshot by remember(id) { mutableStateOf(id?.let { band.store.readSnapshot(it) }) }
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Band backup", "Bileklik yedeği"), onBack) }
        if (opCtx == OperationContext.Backup && progress.isNotEmpty()) {
            item { OperationStatusBanner(working, progress) }
        }
        item {
            GroupedCard {
                TextButton(
                    enabled = band.canSync,
                    onClick = { band.captureBackup { snapshot = it } },
                    modifier = Modifier.fillMaxWidth().padding(6.dp),
                ) { Text(label("Save band backup", "Bileklik yedeğini kaydet")) }
            }
            SectionFooter(
                label(
                    "Stored securely on this phone for this band. Includes alarms, active face and confirmed preferences. No pairing keys or personal profile.",
                    "Bu bileklik için telefonda şifreli olarak saklanır. Alarmlar, etkin kadran ve doğrulanan tercihler dahildir. Eşleşme anahtarı ve kişisel profil dahil değildir."
                )
            )
        }
        snapshot?.let { snap ->
            item {
                GroupedCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(formatDateTimeShort(snap.dateMillis / 1000L), fontWeight = FontWeight.SemiBold)
                        Text(label("Alarms", "Alarmlar") + ": ${snap.alarms.size}", fontSize = 14.sp)
                        snap.face?.let { Text(label("Watch face", "Kadran") + ": ${snap.faceTitle ?: it}", fontSize = 14.sp) }
                        snap.goal?.let { Text(label("Step goal", "Adım hedefi") + ": $it", fontSize = 14.sp) }
                        snap.zones?.let { Text(it.limits.joinToString(" · ") + " bpm", fontSize = 14.sp) }
                    }
                    IosDivider()
                    TextButton(
                        enabled = band.canSync,
                        onClick = { band.restoreBackup(snap) },
                        modifier = Modifier.fillMaxWidth().padding(6.dp),
                    ) { Text(label("Restore shown preferences", "Görünen tercihleri geri yükle")) }
                }
            }
        }
    }
}
