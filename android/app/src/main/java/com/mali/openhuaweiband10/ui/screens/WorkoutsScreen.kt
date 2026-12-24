package com.mali.openhuaweiband10.ui.screens

import androidx.activity.compose.BackHandler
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.DirectionsWalk
import androidx.compose.material.icons.rounded.LocationOn
import androidx.compose.material.icons.rounded.Map
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mali.openhuaweiband10.ble.DirectBand
import com.mali.openhuaweiband10.ble.RouteRecorder
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Sample
import com.mali.openhuaweiband10.health.WorkoutTrack
import com.mali.openhuaweiband10.protocol.OperationContext
import com.mali.openhuaweiband10.protocol.Zones
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.components.Chevron
import com.mali.openhuaweiband10.ui.components.GroupedCard
import com.mali.openhuaweiband10.ui.components.IosDivider
import com.mali.openhuaweiband10.ui.components.ReadingLineChart
import com.mali.openhuaweiband10.ui.components.RoutePreviewCanvas
import com.mali.openhuaweiband10.ui.components.SectionHeader
import com.mali.openhuaweiband10.ui.components.formatDateTimeShort
import com.mali.openhuaweiband10.ui.components.formatHms
import com.mali.openhuaweiband10.ui.components.uiColor
import com.mali.openhuaweiband10.ui.components.uiIcon
import com.mali.openhuaweiband10.ui.components.workoutUiColor
import com.mali.openhuaweiband10.ui.components.workoutUiIcon
import com.mali.openhuaweiband10.ui.theme.IosBlue
import com.mali.openhuaweiband10.ui.theme.IosOrange
import com.mali.openhuaweiband10.ui.theme.IosPink
import com.mali.openhuaweiband10.ui.theme.IosRed
import com.mali.openhuaweiband10.ui.theme.IosTeal
import com.mali.openhuaweiband10.ui.theme.IosYellow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WorkoutsScreen(
    band: DirectBand,
    recorder: RouteRecorder,
) {
    val scope = rememberCoroutineScope()
    val displayRows by band.archive.displayRows.collectAsState()
    val working by band.working.collectAsState()
    val progress by band.progress.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val syncStatus by band.syncStatus.collectAsState()
    val routeRunning by recorder.running.collectAsState()
    val routeError by recorder.error.collectAsState()

    var selectedWorkout by remember { mutableStateOf<Sample?>(null) }
    var refreshing by remember { mutableStateOf(false) }

    BackHandler(enabled = selectedWorkout != null) {
        selectedWorkout = null
    }

    if (selectedWorkout != null) {
        WorkoutDetailScreen(
            row = selectedWorkout!!,
            allRows = displayRows,
            band = band,
            recorder = recorder,
            onBack = { selectedWorkout = null },
        )
        return
    }

    val workouts = remember(displayRows) {
        displayRows.filter { it.kind == Metric.WORKOUT }.asReversed()
    }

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
                Text(label("Workouts", "Antrenmanlar"), fontSize = 34.sp, fontWeight = FontWeight.Bold)
            }

            if (routeRunning) {
                item {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(Icons.Rounded.LocationOn, contentDescription = null, tint = IosTeal)
                        Text(label("Recording route", "Rota kaydediliyor"), color = IosTeal, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
            if (routeError.isNotEmpty()) {
                item { Text(routeError, color = IosRed, fontSize = 13.sp) }
            }

            if (workouts.isEmpty()) {
                item {
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 48.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(Icons.AutoMirrored.Rounded.DirectionsWalk, contentDescription = null, tint = IosTeal, modifier = Modifier.size(44.dp))
                        Text(label("No workouts yet", "Henüz antrenman yok"), fontSize = 18.sp, fontWeight = FontWeight.Bold)
                        Text(
                            label("Finish a workout on your band, then pull down to sync.", "Bileklikte antrenmanı bitirdikten sonra eşitlemek için aşağı çek."),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            fontSize = 14.sp,
                            textAlign = TextAlign.Center,
                        )
                    }
                }
            } else {
                item {
                    GroupedCard {
                        if ((opCtx == OperationContext.Sync && working) || syncStatus.isNotEmpty()) {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                if (opCtx == OperationContext.Sync && working) {
                                    CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                                    Text(progress, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                } else {
                                    Text(syncStatus, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                            }
                            IosDivider()
                        }
                        workouts.forEachIndexed { idx, row ->
                            if (idx > 0) IosDivider()
                            val color = row.workoutUiColor()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { selectedWorkout = row }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(48.dp)
                                        .clip(CircleShape)
                                        .background(color.copy(alpha = 0.15f)),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(row.workoutUiIcon(), contentDescription = null, tint = color, modifier = Modifier.size(24.dp))
                                }
                                Spacer(Modifier.width(14.dp))
                                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                    Text(row.workoutName, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                                    Text(
                                        formatDateTimeShort(row.start) + if (row.imported) " · Apple Health" else "",
                                        fontSize = 12.sp,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Icon(Icons.Rounded.Timer, contentDescription = null, tint = color, modifier = Modifier.size(15.dp))
                                        Text(formatHms(row.workoutSeconds), color = color, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                                        row.details[7]?.takeIf { it > 0 }?.let { m ->
                                            Text(Metric.DISTANCE.display(m), color = color, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                                        }
                                    }
                                }
                                Chevron()
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun WorkoutDetailScreen(
    row: Sample,
    allRows: List<Sample>,
    band: DirectBand,
    recorder: RouteRecorder,
    onBack: () -> Unit,
) {
    val d = row.details
    val seconds = row.workoutSeconds
    val readings = remember(row, allRows) { row.workoutReadings(allRows) }
    val zones = remember(band.preferenceID) { band.store.effectiveZones(band.preferenceID ?: band.store.savedBandAddress) }
    val pulse = remember(readings) { Sample.minutes(readings, Metric.PULSE) }
    val zoneTimes = remember(pulse, row, zones) { Sample.zoneTimes(pulse, row, zones.limits) }
    val zoneColors = listOf(IosBlue, IosTeal, IosYellow, IosOrange, IosPink)

    var track by remember(row.id) { mutableStateOf<WorkoutTrack?>(null) }
    LaunchedEffect(row.id) {
        if (!row.imported && recorder.file.exists()) {
            track = withContext(Dispatchers.IO) {
                val data = runCatching { recorder.file.readBytes() }.getOrDefault(ByteArray(0))
                WorkoutTrack(data, recorder.starts, recorder.breaks.toSet(), row.workoutWindow)
            }
        }
    }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = null)
                }
                Text(row.workoutName, fontSize = 24.sp, fontWeight = FontWeight.Bold)
            }
        }

        // Core workout metrics card
        item {
            GroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(row.workoutUiIcon(), contentDescription = null, tint = row.workoutUiColor())
                    Text(formatDateTimeShort(row.start), fontWeight = FontWeight.Bold, color = row.workoutUiColor(), fontSize = 16.sp)
                }
                IosDivider()
                DetailRow(label("Duration", "Süre"), formatHms(seconds))
                d[7]?.takeIf { it > 0 }?.let { m ->
                    IosDivider()
                    DetailRow(Metric.DISTANCE.title, Metric.DISTANCE.display(m))
                    if (seconds > 0) {
                        IosDivider()
                        val pace = seconds * 1000 / m
                        DetailRow(label("Pace", "Tempo"), String.format(Locale.US, "%d:%02d / km", pace / 60, pace % 60))
                    }
                }
                d[6]?.let { kcal ->
                    IosDivider()
                    DetailRow(
                        if (row.estimated == true) label("Estimated workout calories", "Tahmini antrenman kalorisi")
                        else label("Workout calories", "Antrenman kalorisi"),
                        "$kcal kcal",
                    )
                }
                val lo = d[101]; val hi = d[102]
                if (lo != null && hi != null) {
                    IosDivider()
                    DetailRow(Metric.PULSE.title, "$lo–$hi bpm")
                }
                d[13]?.let { load ->
                    IosDivider()
                    DetailRow(label("Load", "Yük"), load.toString())
                }
                d[17]?.takeIf { it > 0 }?.let { rec ->
                    IosDivider()
                    DetailRow(label("Recovery", "Toparlanma"), "$rec " + label("min", "dk"))
                }
            }
        }

        // GPS Route section
        track?.takeIf { it.seconds > 0 }?.let { t ->
            item {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(Icons.Rounded.Map, contentDescription = null, tint = IosTeal, modifier = Modifier.size(18.dp))
                    Text(label("Route and speed", "Rota ve hız"), color = IosTeal, fontWeight = FontWeight.Bold, fontSize = 17.sp)
                }
                Spacer(Modifier.height(6.dp))
                GroupedCard {
                    Column(modifier = Modifier.padding(14.dp)) {
                        RoutePreviewCanvas(fixes = t.fixes, gaps = t.gaps)
                    }
                    IosDivider()
                    DetailRow(label("GPS distance", "GPS mesafesi"), String.format(Locale.US, "%.2f km", t.meters / 1000.0))
                    IosDivider()
                    DetailRow(label("Recorded time", "Kayıt süresi"), formatHms(t.seconds))
                    IosDivider()
                    DetailRow(label("GPS points", "GPS noktaları"), t.fixes.size.toString())
                    IosDivider()
                    DetailRow(
                        label("Average speed", "Ortalama hız"),
                        String.format(Locale.US, "%.1f ", t.meters * 3.6 / t.seconds) + label("km/h", "km/sa"),
                    )
                }
            }
        }

        // Heart rate zones breakdown
        if (pulse.isNotEmpty()) {
            item {
                SectionHeader(label("Heart rate zones", "Nabız bölgeleri"))
                GroupedCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        val windowSec = maxOf(1, (row.workoutWindow.last - row.workoutWindow.first + 1).toInt())
                        for (i in 4 downTo 0) {
                            val range = if (i == 4) "≥ ${zones.limits[i]}" else "${zones.limits[i]}–${zones.limits[i + 1] - 1}"
                            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                    Text(Zones.names[i], fontWeight = FontWeight.Medium, fontSize = 14.sp)
                                    Spacer(Modifier.width(6.dp))
                                    Text("$range bpm", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
                                    Text(String.format(Locale.US, "%02d:%02d", zoneTimes[i] / 60, zoneTimes[i] % 60), fontSize = 14.sp)
                                }
                                LinearProgressIndicator(
                                    progress = { (zoneTimes[i].toFloat() / windowSec).coerceIn(0f, 1f) },
                                    modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)),
                                    color = zoneColors[i],
                                    trackColor = MaterialTheme.colorScheme.surfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
        }

        // Per-minute workout sensor charts
        for (metric in listOf(Metric.PULSE, Metric.OXYGEN, Metric.STEPS, Metric.DISTANCE, Metric.ENERGY, Metric.STRESS)) {
            val values = if (metric == Metric.PULSE) pulse else Sample.minutes(readings, metric)
            if (values.isNotEmpty()) {
                item(key = "wk_${metric.rawValue}") {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(metric.uiIcon(), contentDescription = null, tint = metric.uiColor(), modifier = Modifier.size(18.dp))
                        Text(
                            metric.title + if (metric.cumulative) label(" per minute", " · Dakikalık") else "",
                            color = metric.uiColor(),
                            fontWeight = FontWeight.Bold,
                            fontSize = 16.sp,
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    GroupedCard {
                        Column(modifier = Modifier.padding(16.dp)) {
                            ReadingLineChart(rows = values, metric = metric, gapSec = 120L)
                            Spacer(Modifier.height(8.dp))
                            IosDivider(startIndent = false)
                            if (metric.cumulative) {
                                Row(modifier = Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                                    Text(label("Total", "Toplam"), fontSize = 14.sp)
                                    Text(metric.summary(readings), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp)
                                }
                            } else {
                                val vals = values.map { it.value }
                                Row(modifier = Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                                    Text(label("Min / Avg / Max", "En az / Ort. / En çok"), fontSize = 14.sp)
                                    Text("${vals.min()} / ${vals.sum() / vals.size} / ${vals.max()}", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DetailRow(title: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(title, fontSize = 15.sp)
        Text(value, color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
    }
}
