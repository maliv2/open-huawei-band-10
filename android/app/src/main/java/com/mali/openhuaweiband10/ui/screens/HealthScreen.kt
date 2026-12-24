package com.mali.openhuaweiband10.ui.screens

import android.app.DatePickerDialog
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mali.openhuaweiband10.ble.DirectBand
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Sample
import com.mali.openhuaweiband10.protocol.OperationContext
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.components.Chevron
import com.mali.openhuaweiband10.ui.components.GroupedCard
import com.mali.openhuaweiband10.ui.components.HourlyBarChart
import com.mali.openhuaweiband10.ui.components.IosDivider
import com.mali.openhuaweiband10.ui.components.IosSwitch
import com.mali.openhuaweiband10.ui.components.ReadingLineChart
import com.mali.openhuaweiband10.ui.components.SectionHeader
import com.mali.openhuaweiband10.ui.components.SleepStagesSection
import com.mali.openhuaweiband10.ui.components.TrendBarChart
import com.mali.openhuaweiband10.ui.components.formatDateShort
import com.mali.openhuaweiband10.ui.components.formatTimeHHmm
import com.mali.openhuaweiband10.ui.components.uiColor
import com.mali.openhuaweiband10.ui.components.uiIcon
import com.mali.openhuaweiband10.ui.theme.IosBlue
import kotlinx.coroutines.launch
import java.util.Calendar
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HealthScreen(
    band: DirectBand,
    initialMetric: Metric? = null,
    resetTick: Int = 0,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val displayRows by band.archive.displayRows.collectAsState()
    val working by band.working.collectAsState()
    val progress by band.progress.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val syncStatus by band.syncStatus.collectAsState()

    var dateMillis by remember { mutableLongStateOf(System.currentTimeMillis()) }
    var imported by remember { mutableStateOf(false) }
    var trendMetric by remember { mutableStateOf<Metric?>(initialMetric) }
    var refreshing by remember { mutableStateOf(false) }

    LaunchedEffect(initialMetric) {
        if (initialMetric != null) trendMetric = initialMetric
    }
    LaunchedEffect(resetTick) {
        if (resetTick > 0) trendMetric = null
    }
    BackHandler(enabled = trendMetric != null) {
        trendMetric = null
    }

    if (trendMetric != null) {
        TrendsScreen(
            allRows = displayRows,
            metric = trendMetric!!,
            imported = imported,
            initialDateMillis = dateMillis,
            onBack = { trendMetric = null },
        )
        return
    }

    val dayRows = remember(displayRows, dateMillis, imported) {
        Sample.daily(displayRows.filter { it.imported == imported }, dateMillis)
    }
    val available = remember(dayRows) {
        dayRows.map { if (it.kind == Metric.STAGES) Metric.SLEEP else it.kind }.toSet()
    }
    val hasImported = remember(displayRows) { displayRows.any { it.imported } }
    val summaries = Metric.summaries.filter { it in available }
    val charts = Metric.charts.filter { it in available }
    val missing = Metric.healthOrder.filter { it !in available }

    fun pickDate() {
        val cal = Calendar.getInstance().apply { timeInMillis = dateMillis }
        DatePickerDialog(
            context,
            { _, y, m, d ->
                cal.set(y, m, d)
                dateMillis = cal.timeInMillis
            },
            cal.get(Calendar.YEAR),
            cal.get(Calendar.MONTH),
            cal.get(Calendar.DAY_OF_MONTH),
        ).apply {
            datePicker.maxDate = System.currentTimeMillis()
        }.show()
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
                Text(
                    text = label("Health", "Sağlık"),
                    fontSize = 34.sp,
                    fontWeight = FontWeight.Bold,
                )
            }

            // Date & sync status card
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
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { pickDate() }
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(label("Date", "Tarih"), fontSize = 16.sp)
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = MaterialTheme.colorScheme.surfaceVariant,
                        ) {
                            Text(
                                text = formatDateShort(dateMillis / 1000L),
                                fontSize = 15.sp,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            )
                        }
                    }
                    if (hasImported) {
                        IosDivider()
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(label("Apple Health import", "Apple Sağlık kayıtları"), fontSize = 15.sp)
                            IosSwitch(checked = imported, onCheckedChange = { imported = it })
                        }
                    }
                }
            }

            // Sleep and rest summaries
            if (summaries.isNotEmpty()) {
                item {
                    SectionHeader(label("Sleep and rest", "Uyku ve dinlenme"))
                    GroupedCard {
                        summaries.forEachIndexed { idx, metric ->
                            if (idx > 0) IosDivider()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { trendMetric = metric }
                                    .padding(horizontal = 16.dp, vertical = 13.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(metric.uiIcon(), contentDescription = null, tint = metric.uiColor(), modifier = Modifier.size(20.dp))
                                Spacer(Modifier.width(12.dp))
                                Text(metric.title, color = metric.uiColor(), fontSize = 16.sp, modifier = Modifier.weight(1f))
                                Text(metric.summary(dayRows), fontSize = 16.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                Spacer(Modifier.width(6.dp))
                                Chevron()
                            }
                        }
                    }
                }
            }

            // Charts per available metric
            for (metric in charts) {
                item(key = metric.rawValue) {
                    val data = metric.subset(dayRows)
                    Column {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 4.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(metric.uiIcon(), contentDescription = null, tint = metric.uiColor(), modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text(metric.title, color = metric.uiColor(), fontSize = 17.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
                            Text(metric.summary(dayRows), color = metric.uiColor(), fontSize = 17.sp, fontWeight = FontWeight.Bold)
                        }
                        GroupedCard {
                            Column(modifier = Modifier.padding(16.dp)) {
                                when {
                                    metric == Metric.SLEEP -> SleepStagesSection(rows = data, summaries = emptyList(), showHeader = true)
                                    metric.cumulative -> HourlyBarChart(rows = data, metric = metric)
                                    data.size > 1 -> {
                                        ReadingLineChart(rows = data, metric = metric)
                                        Spacer(Modifier.height(10.dp))
                                        IosDivider(startIndent = false)
                                        val vals = data.map { it.value }
                                        Row(
                                            modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                        ) {
                                            Text(label("Min / Avg / Max", "En az / Ort. / En çok"), fontSize = 15.sp)
                                            Text(
                                                "${vals.min()} / ${vals.sum() / vals.size} / ${vals.max()}",
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                                fontSize = 15.sp,
                                            )
                                        }
                                    }
                                    data.isNotEmpty() -> {
                                        val last = data.last()
                                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                            Text(metric.display(last.value), fontSize = 16.sp)
                                            Text(formatTimeHHmm(last.start), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                                        }
                                    }
                                }
                            }
                            IosDivider()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { trendMetric = metric }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(label("Trends", "Eğilimler"), fontSize = 15.sp)
                                Chevron()
                            }
                        }
                    }
                }
            }

            // Missing metrics
            if (missing.isNotEmpty()) {
                item {
                    SectionHeader(label("No readings on this date", "Bu tarihte kayıt yok"))
                    GroupedCard {
                        missing.forEachIndexed { idx, metric ->
                            if (idx > 0) IosDivider()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { trendMetric = metric }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(metric.uiIcon(), contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(12.dp))
                                Text(metric.title, color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp, modifier = Modifier.weight(1f))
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
fun TrendsScreen(
    allRows: List<Sample>,
    metric: Metric,
    imported: Boolean,
    initialDateMillis: Long,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    var dateMillis by remember { mutableLongStateOf(initialDateMillis) }
    var days by remember { mutableIntStateOf(7) }

    val points = remember(allRows, metric, imported, dateMillis, days) {
        val subset = metric.subset(allRows.filter { it.imported == imported })
        val cal = Calendar.getInstance()
        val out = ArrayList<Sample>()
        for (delta in (1 - days)..0) {
            cal.timeInMillis = dateMillis
            cal.set(Calendar.HOUR_OF_DAY, 0); cal.set(Calendar.MINUTE, 0)
            cal.set(Calendar.SECOND, 0); cal.set(Calendar.MILLISECOND, 0)
            cal.add(Calendar.DAY_OF_MONTH, delta)
            val stamp = cal.timeInMillis
            val recs = Sample.daily(subset, stamp)
            if (recs.isEmpty()) continue
            val value = when {
                metric == Metric.SLEEP -> Sample.asleep(recs)
                metric.cumulative -> recs.sumOf { it.value }
                else -> (recs.sumOf { it.value }.toDouble() / recs.size).roundToInt()
            }
            val sec = stamp / 1000L
            out.add(Sample(kind = metric, start = sec, end = sec, value = value, estimated = recs.any { it.estimated == true }))
        }
        out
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
                Text(metric.title, fontSize = 24.sp, fontWeight = FontWeight.Bold)
            }
        }
        item {
            GroupedCard {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable {
                            val cal = Calendar.getInstance().apply { timeInMillis = dateMillis }
                            DatePickerDialog(context, { _, y, m, d ->
                                cal.set(y, m, d)
                                dateMillis = cal.timeInMillis
                            }, cal.get(Calendar.YEAR), cal.get(Calendar.MONTH), cal.get(Calendar.DAY_OF_MONTH))
                                .apply { datePicker.maxDate = System.currentTimeMillis() }.show()
                        }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Through", "Bitiş"), fontSize = 15.sp)
                    Text(formatDateShort(dateMillis / 1000L), color = IosBlue, fontSize = 15.sp)
                }
                IosDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    for (n in listOf(7, 30, 90)) {
                        Surface(
                            modifier = Modifier.weight(1f),
                            shape = RoundedCornerShape(10.dp),
                            color = if (days == n) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                            onClick = { days = n },
                        ) {
                            Text(
                                "$n " + label("days", "gün"),
                                color = if (days == n) Color.White else MaterialTheme.colorScheme.onSurface,
                                fontSize = 14.sp,
                                modifier = Modifier.padding(vertical = 8.dp).fillMaxWidth(),
                                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                            )
                        }
                    }
                }
            }
        }
        if (points.isEmpty()) {
            item {
                Text(label("No reading", "Kayıt yok"), color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            }
        } else {
            item {
                GroupedCard {
                    Column(modifier = Modifier.padding(16.dp)) {
                        TrendBarChart(points = points, metric = metric)
                        Spacer(Modifier.height(10.dp))
                        Text(
                            if (metric.cumulative || metric == Metric.SLEEP) label("Daily totals", "Günlük toplamlar")
                            else label("Daily averages", "Günlük ortalamalar"),
                            fontSize = 13.sp,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
            item {
                GroupedCard {
                    points.asReversed().forEachIndexed { idx, pt ->
                        if (idx > 0) IosDivider()
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(formatDateShort(pt.start), fontSize = 15.sp)
                            val prefix = if (pt.estimated == true) label("Estimated ", "Tahmini ") else ""
                            Text(prefix + metric.display(pt.value), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                        }
                    }
                }
            }
        }
    }
}
