package com.mali.openhuaweiband10.ui.screens

import android.content.Intent
import android.net.Uri
import android.provider.Settings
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AccountCircle
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Remove
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Watch
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mali.openhuaweiband10.ble.DirectBand
import com.mali.openhuaweiband10.ble.RouteRecorder
import com.mali.openhuaweiband10.ble.WorkoutLocationAccess
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Sample
import com.mali.openhuaweiband10.protocol.OperationContext
import com.mali.openhuaweiband10.storage.SecureStore
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.components.BatteryBadge
import com.mali.openhuaweiband10.ui.components.Chevron
import com.mali.openhuaweiband10.ui.components.GroupedCard
import com.mali.openhuaweiband10.ui.components.IosDivider
import com.mali.openhuaweiband10.ui.components.SectionHeader
import com.mali.openhuaweiband10.ui.components.SleepStagesSection
import com.mali.openhuaweiband10.ui.components.formatDateTimeShort
import com.mali.openhuaweiband10.ui.components.formatTimeHHmm
import com.mali.openhuaweiband10.ui.components.uiColor
import com.mali.openhuaweiband10.ui.components.uiIcon
import com.mali.openhuaweiband10.ui.theme.IosBlue
import com.mali.openhuaweiband10.ui.theme.IosRed
import com.mali.openhuaweiband10.ui.theme.IosTeal
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TodayScreen(
    band: DirectBand,
    recorder: RouteRecorder,
    store: SecureStore,
    onSelectTab: (Int) -> Unit,
    onOpenMetricDetail: (Metric) -> Unit,
    onOpenProfile: () -> Unit,
    onLanguageChanged: (String) -> Unit,
    onThemeChanged: (String) -> Unit,
    onRequestLocationPermission: () -> Unit,
    onRequestBackgroundLocationPermission: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val displayRows by band.archive.displayRows.collectAsState()
    val archiveError by band.archive.error.collectAsState()
    val confirmed by band.confirmed.collectAsState()
    val needsSetup by band.needsSetup.collectAsState()
    val battery by band.battery.collectAsState()
    val working by band.working.collectAsState()
    val progress by band.progress.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val syncStatus by band.syncStatus.collectAsState()

    var showSettings by remember { mutableStateOf(false) }
    var goal by remember { mutableIntStateOf(store.stepGoal) }
    var refreshing by remember { mutableStateOf(false) }

    val nowMillis = System.currentTimeMillis()
    val nowSec = nowMillis / 1000L
    val nativeRows = remember(displayRows) { displayRows.filter { !it.imported } }
    val todayRows = remember(nativeRows, nowMillis / 60_000L) { Sample.today(nativeRows, nowMillis) }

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
            // Top bar with large iOS title "Bugün" + circular gear button
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = label("Today", "Bugün"),
                        fontSize = 34.sp,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onBackground,
                    )
                    Surface(
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.surface,
                        modifier = Modifier.size(40.dp),
                        onClick = { showSettings = true },
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                Icons.Rounded.Settings,
                                contentDescription = label("Settings", "Ayarlar"),
                                tint = MaterialTheme.colorScheme.onSurface,
                                modifier = Modifier.size(22.dp),
                            )
                        }
                    }
                }
            }

            // Band status header row (matches iOS screenshot)
            item {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .clickable { onSelectTab(3) }
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        Icons.Rounded.Watch,
                        contentDescription = null,
                        tint = IosBlue,
                        modifier = Modifier.size(32.dp),
                    )
                    Spacer(Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Huawei Band 10", fontWeight = FontWeight.Bold, fontSize = 17.sp, color = IosBlue)
                        Text(
                            text = if (confirmed) label("Connected", "Bağlı") else label("Band settings", "Bileklik ayarları"),
                            fontSize = 13.sp,
                            color = IosBlue.copy(alpha = 0.85f),
                        )
                    }
                    battery?.let {
                        BatteryBadge(level = it, color = IosBlue)
                        Spacer(Modifier.width(6.dp))
                    }
                    Chevron()
                }
            }

            // Sync status
            if ((opCtx == OperationContext.Sync && working) || syncStatus.isNotEmpty()) {
                item {
                    if (opCtx == OperationContext.Sync && working) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                            Text(progress, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    } else {
                        Text(syncStatus, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }

            // Profile check prompt
            val prefId = band.preferenceID
            if (confirmed && !needsSetup && prefId != null && !store.isProfileSent(prefId)) {
                item {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .clickable { onOpenProfile() }
                            .padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(Icons.Rounded.AccountCircle, contentDescription = null, tint = IosBlue, modifier = Modifier.size(20.dp))
                        Text(
                            label("Check your profile for calorie estimates", "Kalori hesabı için profilini kontrol et"),
                            color = IosBlue,
                            fontSize = 15.sp,
                        )
                    }
                }
            }

            // Live measurement banner
            if (opCtx == OperationContext.Measurement && progress.isNotEmpty()) {
                item {
                    GroupedCard {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            if (working) {
                                CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp)
                                Text(progress, modifier = Modifier.weight(1f), fontSize = 14.sp)
                                TextButton(onClick = { band.interrupt() }) {
                                    Text(label("Stop", "Durdur"), color = IosRed)
                                }
                            } else {
                                Text(progress, fontWeight = FontWeight.SemiBold, fontSize = 16.sp)
                            }
                        }
                    }
                }
            }

            if (archiveError) {
                item {
                    Text(label("Archive unavailable", "Arşiv açılamadı"), color = IosRed, fontSize = 14.sp)
                }
            }

            if (todayRows.isEmpty()) {
                item {
                    Text(
                        label("Connect your band and sync to see today’s readings.", "Bugünün ölçümleri için bilekliği bağlayıp eşitle."),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        fontSize = 14.sp,
                    )
                }
            }

            // 2-column metric cards grid (exact iPhone layout!)
            item {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    for (pair in Metric.todayGrid.chunked(2)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            for (kind in pair) {
                                val latest = Sample.latest(kind, displayRows, nowSec)
                                val previous = if (kind.subset(todayRows).isEmpty()) latest else null
                                val valueText = previous?.let { kind.display(it.value) } ?: kind.summary(todayRows)
                                val timeText = when {
                                    previous != null -> label("Last", "Son") + " · " + formatDateTimeShort(previous.start)
                                    latest != null -> formatTimeHHmm(latest.start)
                                    else -> ""
                                }
                                Surface(
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(112.dp),
                                    shape = RoundedCornerShape(18.dp),
                                    color = MaterialTheme.colorScheme.surface,
                                    onClick = { onOpenMetricDetail(kind) },
                                ) {
                                    Column(
                                        modifier = Modifier
                                            .fillMaxSize()
                                            .padding(12.dp),
                                        verticalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        ) {
                                            if (kind == Metric.PULSE || kind == Metric.STRESS) {
                                                Box(
                                                    modifier = Modifier
                                                        .size(34.dp)
                                                        .clip(CircleShape)
                                                        .background(kind.uiColor().copy(alpha = 0.16f))
                                                        .clickable(enabled = band.canSync) {
                                                            band.measure(stress = kind == Metric.STRESS)
                                                        },
                                                    contentAlignment = Alignment.Center,
                                                ) {
                                                    Icon(
                                                        kind.uiIcon(),
                                                        contentDescription = null,
                                                        tint = if (band.canSync) kind.uiColor() else kind.uiColor().copy(alpha = 0.4f),
                                                        modifier = Modifier.size(18.dp),
                                                    )
                                                }
                                            } else {
                                                Icon(
                                                    kind.uiIcon(),
                                                    contentDescription = null,
                                                    tint = kind.uiColor(),
                                                    modifier = Modifier.size(18.dp),
                                                )
                                            }
                                            Text(
                                                text = kind.title,
                                                color = kind.uiColor(),
                                                fontSize = 14.sp,
                                                fontWeight = FontWeight.Medium,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        Text(
                                            text = valueText,
                                            fontSize = 24.sp,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        if (timeText.isNotEmpty()) {
                                            Text(
                                                text = timeText,
                                                fontSize = 11.sp,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                maxLines = 1,
                                            )
                                        } else {
                                            Spacer(Modifier.height(14.dp))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Workouts summary card
            item {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(18.dp),
                    color = MaterialTheme.colorScheme.surface,
                    onClick = { onSelectTab(2) },
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Metric.WORKOUT.uiIcon(), contentDescription = null, tint = Metric.WORKOUT.uiColor(), modifier = Modifier.size(20.dp))
                        Spacer(Modifier.width(10.dp))
                        Text(Metric.WORKOUT.title, color = Metric.WORKOUT.uiColor(), fontSize = 16.sp, modifier = Modifier.weight(1f))
                        Text(Metric.WORKOUT.summary(todayRows), fontWeight = FontWeight.Bold, fontSize = 16.sp)
                        Spacer(Modifier.width(6.dp))
                        Chevron()
                    }
                }
            }

            // Step goal bar
            item {
                val steps = todayRows.filter { it.kind == Metric.STEPS }.sumOf { it.value }
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        label("Step goal", "Adım hedefi") + " · $steps / $goal",
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    LinearProgressIndicator(
                        progress = { (steps.toFloat() / maxOf(1, goal)).coerceIn(0f, 1f) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                            .clip(RoundedCornerShape(3.dp)),
                        color = IosTeal,
                        trackColor = MaterialTheme.colorScheme.surfaceVariant,
                    )
                }
            }

            // Sleep stages & overnight summary
            item {
                val sleepRows = Metric.SLEEP.subset(todayRows)
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    SleepStagesSection(rows = sleepRows, summaries = todayRows, showHeader = true)
                    if (sleepRows.isEmpty()) {
                        Text(
                            label(
                                "No recognized sleep stages. Sync your band for the nightly report.",
                                "Tanınan uyku evresi yok. Gece raporu için bilekliği eşitle."
                            ),
                            fontSize = 13.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }

    if (showSettings) {
        SettingsSheet(
            store = store,
            recorder = recorder,
            goal = goal,
            onGoalChange = { goal = it; store.stepGoal = it },
            onLanguageChanged = onLanguageChanged,
            onThemeChanged = onThemeChanged,
            onRequestLocation = onRequestLocationPermission,
            onRequestBackgroundLocation = onRequestBackgroundLocationPermission,
            onDismiss = { showSettings = false },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SettingsSheet(
    store: SecureStore,
    recorder: RouteRecorder,
    goal: Int,
    onGoalChange: (Int) -> Unit,
    onLanguageChanged: (String) -> Unit,
    onThemeChanged: (String) -> Unit,
    onRequestLocation: () -> Unit,
    onRequestBackgroundLocation: () -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var lang by remember { mutableStateOf(store.language) }
    var theme by remember { mutableStateOf(store.theme) }
    val locAccess by recorder.access.collectAsState()
    val routeCount by recorder.count.collectAsState()
    val routeRunning by recorder.running.collectAsState()
    val routeError by recorder.error.collectAsState()
    var confirmDelete by remember { mutableStateOf(false) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.background,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(label("Settings", "Ayarlar"), fontSize = 22.sp, fontWeight = FontWeight.Bold)
                TextButton(onClick = onDismiss) {
                    Text(label("Done", "Bitti"), fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                }
            }

            GroupedCard {
                // Language picker row
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(label("Language", "Dil"), fontSize = 15.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("system" to label("System", "Sistem"), "tr" to "TR", "en" to "EN").forEach { (k, t) ->
                            Surface(
                                shape = RoundedCornerShape(10.dp),
                                color = if (lang == k) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                                onClick = { lang = k; store.language = k; onLanguageChanged(k) },
                            ) {
                                Text(
                                    t,
                                    color = if (lang == k) Color.White else MaterialTheme.colorScheme.onSurface,
                                    fontSize = 13.sp,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                )
                            }
                        }
                    }
                }
                IosDivider()
                // Theme picker row
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(label("Theme", "Tema"), fontSize = 15.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("system" to label("System", "Sistem"), "light" to label("Light", "Açık"), "dark" to label("Dark", "Koyu")).forEach { (k, t) ->
                            Surface(
                                shape = RoundedCornerShape(10.dp),
                                color = if (theme == k) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                                onClick = { theme = k; store.theme = k; onThemeChanged(k) },
                            ) {
                                Text(
                                    t,
                                    color = if (theme == k) Color.White else MaterialTheme.colorScheme.onSurface,
                                    fontSize = 13.sp,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                )
                            }
                        }
                    }
                }
                IosDivider()
                // Step goal stepper
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(label("Step goal", "Adım hedefi") + " · $goal", fontSize = 15.sp)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = { onGoalChange((goal - 500).coerceAtLeast(500)) }) {
                            Icon(Icons.Rounded.Remove, contentDescription = null)
                        }
                        IconButton(onClick = { onGoalChange((goal + 500).coerceAtMost(50_000)) }) {
                            Icon(Icons.Rounded.Add, contentDescription = null)
                        }
                    }
                }
                IosDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(label("Automatic sync", "Otomatik eşitleme"), fontSize = 15.sp)
                    Text(label("Every 15 min", "15 dakikada bir"), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                }
            }

            SectionHeader(label("Workout recording", "Antrenman kaydı"))
            GroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(label("Location access", "Konum izni"), fontSize = 15.sp)
                    Text(locAccess.title, color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                }
                if (locAccess != WorkoutLocationAccess.ALWAYS) {
                    IosDivider()
                    TextButton(
                        onClick = {
                            when (locAccess) {
                                WorkoutLocationAccess.WHEN_IN_USE -> onRequestBackgroundLocation()
                                else -> onRequestLocation()
                            }
                        },
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    ) {
                        Text(
                            if (locAccess == WorkoutLocationAccess.WHEN_IN_USE) {
                                label("Allow background location (Always)", "Arka plan konum izni ver (Her zaman)")
                            } else {
                                label("Allow precise location", "Tam konum izni ver")
                            }
                        )
                    }
                    IosDivider()
                    TextButton(
                        onClick = {
                            context.startActivity(
                                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
                                    data = Uri.fromParts("package", context.packageName, null)
                                }
                            )
                        },
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    ) {
                        Text(label("Open Android app settings", "Android uygulama ayarlarını aç"))
                    }
                }
                if (routeError.isNotEmpty()) {
                    Text(routeError, color = IosRed, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp))
                }
                if (routeCount > 0) {
                    IosDivider()
                    TextButton(
                        onClick = { confirmDelete = true },
                        enabled = !routeRunning,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    ) {
                        Text(label("Delete recorded routes", "Kayıtlı rotaları sil"), color = IosRed)
                    }
                }
            }
        }
    }

    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            title = { Text(label("Delete all GPS points?", "Tüm GPS noktaları silinsin mi?")) },
            confirmButton = {
                TextButton(onClick = { confirmDelete = false; recorder.clear() }) {
                    Text(label("Delete", "Sil"), color = IosRed)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = false }) { Text(label("Cancel", "Vazgeç")) }
            },
        )
    }
}
