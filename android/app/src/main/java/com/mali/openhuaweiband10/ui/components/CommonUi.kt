package com.mali.openhuaweiband10.ui.components

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.util.Size
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.DirectionsBike
import androidx.compose.material.icons.automirrored.rounded.DirectionsRun
import androidx.compose.material.icons.automirrored.rounded.DirectionsWalk
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FitnessCenter
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Inventory2
import androidx.compose.material.icons.rounded.LocalFireDepartment
import androidx.compose.material.icons.rounded.Map
import androidx.compose.material.icons.rounded.MonitorHeart
import androidx.compose.material.icons.rounded.NightsStay
import androidx.compose.material.icons.rounded.Pool
import androidx.compose.material.icons.rounded.Rowing
import androidx.compose.material.icons.rounded.Terrain
import androidx.compose.material.icons.rounded.Watch
import androidx.compose.material.icons.rounded.WaterDrop
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.GlobalHistogramBinarizer
import com.google.zxing.common.HybridBinarizer
import com.mali.openhuaweiband10.health.BatteryLevel
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Sample
import com.mali.openhuaweiband10.health.WorkoutTrack
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.theme.IosBlue
import com.mali.openhuaweiband10.ui.theme.IosCyan
import com.mali.openhuaweiband10.ui.theme.IosGreen
import com.mali.openhuaweiband10.ui.theme.IosIndigo
import com.mali.openhuaweiband10.ui.theme.IosOrange
import com.mali.openhuaweiband10.ui.theme.IosPink
import com.mali.openhuaweiband10.ui.theme.IosPurple
import com.mali.openhuaweiband10.ui.theme.IosRed
import com.mali.openhuaweiband10.ui.theme.IosTeal
import com.mali.openhuaweiband10.ui.theme.IosYellow
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max

fun Metric.uiColor(): Color = when (this) {
    Metric.PULSE -> IosPink
    Metric.STRESS, Metric.ENERGY -> IosOrange
    Metric.SLEEP, Metric.STAGES, Metric.SCORE -> IosIndigo
    Metric.STEPS, Metric.DISTANCE -> IosTeal
    else -> IosBlue
}

fun Metric.uiIcon(): ImageVector = when (this) {
    Metric.RESTING -> Icons.Rounded.Favorite
    Metric.PULSE -> Icons.Rounded.Favorite
    Metric.STRESS -> Icons.Rounded.MonitorHeart
    Metric.ENERGY -> Icons.Rounded.LocalFireDepartment
    Metric.SLEEP, Metric.STAGES -> Icons.Rounded.NightsStay
    Metric.STEPS -> Icons.AutoMirrored.Rounded.DirectionsWalk
    Metric.DISTANCE -> Icons.Rounded.Map
    Metric.OXYGEN -> Icons.Rounded.WaterDrop
    Metric.WORKOUT -> Icons.AutoMirrored.Rounded.DirectionsRun
    else -> Icons.Rounded.BarChart
}

fun Sample.workoutUiIcon(): ImageVector = when (value) {
    1, 4 -> Icons.AutoMirrored.Rounded.DirectionsRun
    2 -> Icons.AutoMirrored.Rounded.DirectionsWalk
    3, 5 -> Icons.AutoMirrored.Rounded.DirectionsBike
    6, 7 -> Icons.Rounded.Pool
    11 -> Icons.Rounded.Terrain
    21 -> Icons.Rounded.Rowing
    else -> Icons.Rounded.FitnessCenter
}

fun Sample.workoutUiColor(): Color = when (value) {
    1, 4 -> IosOrange
    2, 11 -> IosTeal
    3, 5 -> IosIndigo
    6, 7, 21 -> IosBlue
    else -> IosPurple
}

fun stageColor(stage: String): Color = when (stage) {
    label("Awake", "Uyanık") -> IosOrange
    "REM" -> IosCyan
    label("Deep", "Derin") -> IosIndigo
    label("Light", "Hafif") -> IosBlue
    else -> IosTeal
}

fun formatTimeHHmm(unixSec: Long): String =
    SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(unixSec * 1000L))

fun formatDateTimeShort(unixSec: Long): String =
    SimpleDateFormat("d MMM yyyy, HH:mm", Locale.getDefault()).format(Date(unixSec * 1000L))

fun formatDateShort(unixSec: Long): String =
    SimpleDateFormat("d MMM yyyy", Locale.getDefault()).format(Date(unixSec * 1000L))

fun formatHms(seconds: Int): String {
    val s = maxOf(0, seconds)
    return String.format(Locale.US, "%d:%02d:%02d", s / 3600, (s / 60) % 60, s % 60)
}

@Composable
fun GroupedCard(
    modifier: Modifier = Modifier,
    backgroundColor: Color = MaterialTheme.colorScheme.surface,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        color = backgroundColor,
    ) {
        Column(content = content)
    }
}

@Composable
fun IosDivider(startIndent: Boolean = true) {
    HorizontalDivider(
        modifier = Modifier.padding(start = if (startIndent) 16.dp else 0.dp),
        thickness = 0.5.dp,
        color = MaterialTheme.colorScheme.outline.copy(alpha = 0.7f),
    )
}

@Composable
fun SectionHeader(text: String) {
    Text(
        text = text,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        fontSize = 14.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier.padding(start = 16.dp, top = 16.dp, bottom = 6.dp),
    )
}

@Composable
fun SectionFooter(text: String) {
    Text(
        text = text,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
    )
}

@Composable
fun IosSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    enabled: Boolean = true,
) {
    Switch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        enabled = enabled,
        colors = SwitchDefaults.colors(
            checkedThumbColor = Color.White,
            checkedTrackColor = IosGreen,
            uncheckedThumbColor = Color.White,
            uncheckedTrackColor = MaterialTheme.colorScheme.surfaceVariant,
            uncheckedBorderColor = Color.Transparent,
        ),
    )
}

@Composable
fun Chevron() {
    Icon(
        imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
        contentDescription = null,
        tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.65f),
        modifier = Modifier.size(20.dp),
    )
}

@Composable
fun BatteryIcon(level: Int, tint: Color = MaterialTheme.colorScheme.onSurface) {
    val info = BatteryLevel(level)
    val fillColor = when (info.tone) {
        BatteryLevel.Tone.CRITICAL -> IosRed
        BatteryLevel.Tone.LOW -> IosYellow
        BatteryLevel.Tone.NORMAL -> IosGreen
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(
            modifier = Modifier
                .width(26.dp)
                .height(14.dp)
                .border(1.25.dp, tint.copy(alpha = 0.65f), RoundedCornerShape(3.5.dp))
                .padding(2.5.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            val fillFraction = info.fraction.coerceIn(0f, 1f)
            if (info.percent > 0) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(fillFraction.coerceAtLeast(0.1f))
                        .height(9.dp)
                        .clip(RoundedCornerShape(1.5.dp))
                        .background(fillColor)
                )
            }
        }
        Spacer(Modifier.width(1.5.dp))
        Box(
            modifier = Modifier
                .width(2.dp)
                .height(5.dp)
                .clip(RoundedCornerShape(1.dp))
                .background(tint.copy(alpha = 0.65f))
        )
    }
}

@Composable
fun BatteryBadge(level: Int, color: Color = MaterialTheme.colorScheme.onSurface) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        BatteryIcon(level, tint = color)
        Text(
            text = "${BatteryLevel(level).percent}%",
            color = color,
            fontSize = 15.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
fun FloatingTabBar(
    selectedTab: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val items = listOf(
        Triple(0, label("Today", "Bugün"), Icons.Rounded.Home),
        Triple(1, label("Health", "Sağlık"), Icons.Rounded.Favorite),
        Triple(2, label("Workouts", "Antrenmanlar"), Icons.AutoMirrored.Rounded.DirectionsRun),
        Triple(3, label("Band", "Bileklik"), Icons.Rounded.Watch),
        Triple(4, label("Archive", "Arşiv"), Icons.Rounded.Inventory2),
    )
    Box(
        modifier = modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = 12.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Surface(
            shape = RoundedCornerShape(32.dp),
            color = MaterialTheme.colorScheme.surface.copy(alpha = 0.94f),
            tonalElevation = 8.dp,
            shadowElevation = 12.dp,
            modifier = Modifier
                .fillMaxWidth()
                .border(0.7.dp, MaterialTheme.colorScheme.outline.copy(alpha = 0.6f), RoundedCornerShape(32.dp)),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 6.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                for ((idx, title, icon) in items) {
                    val active = selectedTab == idx
                    val tint = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.72f)
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(24.dp))
                            .background(
                                if (active) MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.85f)
                                else Color.Transparent
                            )
                            .clickable { onSelect(idx) }
                            .padding(vertical = 6.dp, horizontal = 2.dp),
                    ) {
                        Icon(icon, contentDescription = title, tint = tint, modifier = Modifier.size(22.dp))
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = title,
                            color = tint,
                            fontSize = 10.sp,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun SleepStagesSection(
    rows: List<Sample>,
    summaries: List<Sample>,
    showHeader: Boolean = true,
) {
    val context = LocalContext.current
    var focusSec by remember(rows.firstOrNull()?.start) { mutableStateOf<Long?>(null) }
    val allOrder = listOf(
        label("Awake", "Uyanık"),
        "REM",
        label("Light", "Hafif"),
        label("Deep", "Derin"),
        label("Nap", "Şekerleme"),
        label("Asleep", "Uykuda"),
    )
    val stages = remember(rows) { allOrder.filter { s -> rows.any { it.stage == s } } }

    if (rows.isNotEmpty()) {
        if (showHeader) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(label("Sleep stages", "Uyku evreleri"), fontSize = 18.sp, fontWeight = FontWeight.Bold)
                IconButton(onClick = {
                    val lines = mutableListOf(Metric.SLEEP.title + " · " + Metric.SLEEP.summary(rows))
                    for (s in stages) {
                        val total = rows.filter { it.stage == s }.sumOf { maxOf(0L, it.end - it.start).toInt() }
                        lines.add("$s · ${Metric.SLEEP.display(total)}")
                    }
                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                    cm.setPrimaryClip(ClipData.newPlainText("Sleep", lines.joinToString("\n")))
                }) {
                    Icon(Icons.Rounded.ContentCopy, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
                }
            }
        }

        val first = rows.first()
        val last = rows.last()
        val span = maxOf(1L, last.end - first.start)
        val dividerColor = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f)
        val primaryColor = MaterialTheme.colorScheme.onSurface

        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height((maxOf(1, stages.size) * 34).dp)
                .pointerInput(rows) {
                    detectTapGestures { offset ->
                        val frac = (offset.x / max(1f, size.width.toFloat())).coerceIn(0f, 1f)
                        focusSec = first.start + ((span - 1) * frac).toLong()
                    }
                }
        ) {
            val lane = size.height / maxOf(1, stages.size).toFloat()
            fun x(time: Long): Float = size.width * (time - first.start).toFloat() / span.toFloat()
            fun y(row: Sample): Float = lane * (stages.indexOf(row.stage).coerceAtLeast(0) + 0.5f)

            stages.forEachIndexed { idx, s ->
                drawRoundRect(
                    color = stageColor(s).copy(alpha = 0.12f),
                    topLeft = Offset(0f, idx * lane + 3f),
                    size = androidx.compose.ui.geometry.Size(size.width, lane - 6f),
                    cornerRadius = CornerRadius(12f, 12f),
                )
            }
            for (i in 0 until rows.size - 1) {
                val a = rows[i]
                val b = rows[i + 1]
                if (a.end == b.start) {
                    drawLine(
                        color = dividerColor,
                        start = Offset(x(a.end), y(a)),
                        end = Offset(x(b.start), y(b)),
                        strokeWidth = 3f,
                    )
                }
            }
            for (row in rows) {
                val x1 = x(row.start)
                val w = max(3f, x(row.end) - x1)
                val cy = y(row)
                val barH = lane * 0.62f
                drawRoundRect(
                    color = stageColor(row.stage),
                    topLeft = Offset(x1, cy - barH / 2f),
                    size = androidx.compose.ui.geometry.Size(w, barH),
                    cornerRadius = CornerRadius(minOf(10f, w / 2f), minOf(10f, w / 2f)),
                )
            }
            focusSec?.let { f ->
                val fx = x(f)
                drawLine(primaryColor, Offset(fx, 0f), Offset(fx, size.height), strokeWidth = 2.5f)
            }
        }

        Spacer(Modifier.height(6.dp))
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(formatTimeHHmm(first.start), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(formatTimeHHmm(first.start + span / 2), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(formatTimeHHmm(last.end), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        focusSec?.let { f ->
            rows.firstOrNull { f in it.start until it.end }?.let { pt ->
                Spacer(Modifier.height(4.dp))
                Text(
                    "${pt.stage} · ${formatTimeHHmm(pt.start)} – ${formatTimeHHmm(pt.end)}",
                    fontSize = 13.sp,
                    color = stageColor(pt.stage),
                    fontWeight = FontWeight.Medium,
                )
            }
        }

        Spacer(Modifier.height(8.dp))
        for (stage in stages) {
            val sec = rows.filter { it.stage == stage }.sumOf { maxOf(0L, it.end - it.start).toInt() }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 5.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(9.dp).clip(CircleShape).background(stageColor(stage)))
                Spacer(Modifier.width(10.dp))
                Text(stage, modifier = Modifier.weight(1f), fontSize = 15.sp)
                Text(Metric.SLEEP.display(sec), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
            }
        }
    }

    for (kind in Metric.overnight) {
        val sample = summaries.lastOrNull { it.kind == kind } ?: continue
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(kind.title, modifier = Modifier.weight(1f), fontSize = 15.sp)
            Text(kind.display(sample.value), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
        }
    }
}

@Composable
fun ReadingLineChart(
    rows: List<Sample>,
    metric: Metric,
    gapSec: Long = 900L,
) {
    if (rows.isEmpty()) return
    var selected by remember(rows.first().id) { mutableStateOf<Sample?>(null) }
    val active = selected ?: rows.last()
    val color = metric.uiColor()
    val gridColor = MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)
    val lo = rows.minOf { it.value }
    val hi = rows.maxOf { it.value }
    val pad = maxOf(3, (hi - lo) / 10)
    val yMin = maxOf(0, lo - pad).toFloat()
    val yMax = (hi + pad).toFloat().coerceAtLeast(yMin + 1f)
    val tMin = rows.first().start
    val tMax = maxOf(tMin + 60L, rows.last().start)

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(metric.display(active.value), fontSize = 17.sp, fontWeight = FontWeight.Bold, color = color)
            Text(formatTimeHHmm(active.start), fontSize = 15.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(165.dp)
                .pointerInput(rows) {
                    detectTapGestures { offset ->
                        val frac = (offset.x / max(1f, size.width.toFloat())).coerceIn(0f, 1f)
                        val target = tMin + ((tMax - tMin) * frac).toLong()
                        selected = rows.minByOrNull { abs(it.start - target) }
                    }
                }
        ) {
            val leftPad = 4f
            val chartW = size.width - leftPad * 2
            val chartH = size.height - 8f
            fun x(t: Long) = leftPad + chartW * ((t - tMin).toFloat() / (tMax - tMin).toFloat())
            fun y(v: Int) = 4f + chartH * (1f - (v - yMin) / (yMax - yMin))

            for (g in 0..3) {
                val gy = 4f + chartH * g / 3f
                drawLine(gridColor, Offset(leftPad, gy), Offset(size.width - leftPad, gy), strokeWidth = 1f)
            }

            var path = Path()
            var segCount = 0
            for (i in rows.indices) {
                val r = rows[i]
                val leftBreak = i == 0 || (r.start - rows[i - 1].start) > gapSec
                val rightBreak = i == rows.lastIndex || (rows[i + 1].start - r.start) > gapSec
                val px = x(r.start)
                val py = y(r.value)
                if (leftBreak && rightBreak) {
                    drawCircle(color, radius = 5f, center = Offset(px, py))
                } else {
                    if (leftBreak) {
                        if (segCount > 1) {
                            drawPath(path, color, style = Stroke(width = 4f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                        }
                        path = Path()
                        path.moveTo(px, py)
                        segCount = 1
                    } else {
                        path.lineTo(px, py)
                        segCount += 1
                    }
                }
            }
            if (segCount > 1) {
                drawPath(path, color, style = Stroke(width = 4f, cap = StrokeCap.Round, join = StrokeJoin.Round))
            }

            selected?.let { s ->
                val sx = x(s.start)
                val sy = y(s.value)
                drawLine(gridColor.copy(alpha = 0.9f), Offset(sx, 0f), Offset(sx, size.height), strokeWidth = 2f)
                drawCircle(color, radius = 9f, center = Offset(sx, sy))
            }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(formatTimeHHmm(tMin), fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(formatTimeHHmm((tMin + tMax) / 2), fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(formatTimeHHmm(tMax), fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
fun HourlyBarChart(rows: List<Sample>, metric: Metric) {
    val buckets = remember(rows) {
        val arr = DoubleArray(24)
        val cal = Calendar.getInstance()
        val scale = if (metric == Metric.STEPS) 1.0 else 1000.0
        for (r in rows) {
            cal.timeInMillis = r.start * 1000L
            val h = cal.get(Calendar.HOUR_OF_DAY)
            if (h in 0..23) arr[h] += r.value / scale
        }
        arr
    }
    var selectedHour by remember(rows.firstOrNull()?.id) { mutableStateOf<Int?>(null) }
    val maxVal = buckets.maxOrNull()?.coerceAtLeast(1.0) ?: 1.0
    val color = metric.uiColor()
    val gridColor = MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)
    val scaleInt = if (metric == Metric.STEPS) 1.0 else 1000.0

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        selectedHour?.let { h ->
            val rawVal = (buckets[h] * scaleInt).toInt()
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(metric.display(rawVal), fontSize = 15.sp, fontWeight = FontWeight.Bold, color = color)
                Text(String.format(Locale.US, "%02d:00–%02d:59", h, h), fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(145.dp)
                .pointerInput(rows) {
                    detectTapGestures { offset ->
                        val h = ((offset.x / max(1f, size.width.toFloat())) * 24f).toInt().coerceIn(0, 23)
                        selectedHour = if (selectedHour == h) null else h
                    }
                }
        ) {
            val slotW = size.width / 24f
            val barW = (slotW * 0.68f).coerceAtLeast(4f)
            for (g in 0..3) {
                val gy = size.height * g / 3f
                drawLine(gridColor, Offset(0f, gy), Offset(size.width, gy), strokeWidth = 1f)
            }
            for (h in 0..23) {
                val v = buckets[h]
                if (v <= 0.0) continue
                val bh = (v / maxVal * (size.height - 6f)).toFloat().coerceAtLeast(4f)
                val x = h * slotW + (slotW - barW) / 2f
                val alpha = if (selectedHour == null || selectedHour == h) 1f else 0.35f
                drawRoundRect(
                    brush = Brush.verticalGradient(listOf(color.copy(alpha = alpha), color.copy(alpha = alpha * 0.65f))),
                    topLeft = Offset(x, size.height - bh),
                    size = androidx.compose.ui.geometry.Size(barW, bh),
                    cornerRadius = CornerRadius(6f, 6f),
                )
            }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("00", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text("06", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text("12", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text("18", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
fun TrendBarChart(points: List<Sample>, metric: Metric) {
    if (points.isEmpty()) return
    var selectedIdx by remember(points.firstOrNull()?.id, points.size) { mutableStateOf<Int?>(null) }
    val color = metric.uiColor()
    val maxVal = points.maxOf { it.value }.coerceAtLeast(1).toFloat()
    val gridColor = MaterialTheme.colorScheme.outline.copy(alpha = 0.5f)
    val active = selectedIdx?.let { points.getOrNull(it) } ?: points.last()

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(metric.display(active.value), fontSize = 16.sp, fontWeight = FontWeight.Bold, color = color)
            Text(formatDateShort(active.start), fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(200.dp)
                .pointerInput(points) {
                    detectTapGestures { offset ->
                        val idx = ((offset.x / max(1f, size.width.toFloat())) * points.size).toInt().coerceIn(0, points.lastIndex)
                        selectedIdx = if (selectedIdx == idx) null else idx
                    }
                }
        ) {
            val slotW = size.width / points.size.toFloat()
            val barW = (slotW * 0.65f).coerceIn(3f, 28f)
            for (g in 0..3) {
                val gy = size.height * g / 3f
                drawLine(gridColor, Offset(0f, gy), Offset(size.width, gy), strokeWidth = 1f)
            }
            points.forEachIndexed { i, p ->
                val bh = (p.value / maxVal * (size.height - 8f)).coerceAtLeast(4f)
                val x = i * slotW + (slotW - barW) / 2f
                val alpha = if (selectedIdx == null || selectedIdx == i) 1f else 0.35f
                drawRoundRect(
                    color = color.copy(alpha = alpha),
                    topLeft = Offset(x, size.height - bh),
                    size = androidx.compose.ui.geometry.Size(barW, bh),
                    cornerRadius = CornerRadius(6f, 6f),
                )
            }
        }
    }
}

@Composable
fun RoutePreviewCanvas(fixes: List<WorkoutTrack.Fix>, gaps: Set<Int>) {
    if (fixes.isEmpty()) return
    Canvas(
        modifier = Modifier
            .fillMaxWidth()
            .height(150.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(IosTeal.copy(alpha = 0.08f))
            .padding(10.dp)
    ) {
        val origin = fixes.first()
        val scale = cos(origin.latitude * Math.PI / 180.0)
        val pts = fixes.map { p ->
            ((p.longitude - origin.longitude) * scale) to (origin.latitude - p.latitude)
        }
        val minX = pts.minOf { it.first }
        val maxX = pts.maxOf { it.first }
        val minY = pts.minOf { it.second }
        val maxY = pts.maxOf { it.second }
        val w = maxOf(0.00001, maxX - minX)
        val h = maxOf(0.00001, maxY - minY)
        val zoom = minOf((size.width - 20f) / w, (size.height - 20f) / h)
        val path = Path()
        var startPt = Offset.Zero
        var endPt = Offset.Zero
        pts.forEachIndexed { i, (px, py) ->
            val vx = (size.width / 2f + (px - minX - w / 2.0) * zoom).toFloat()
            val vy = (size.height / 2f + (py - minY - h / 2.0) * zoom).toFloat()
            if (i == 0) startPt = Offset(vx, vy)
            if (i == pts.lastIndex) endPt = Offset(vx, vy)
            if (i == 0 || i in gaps || (fixes[i].time - fixes[i - 1].time) > 60) {
                path.moveTo(vx, vy)
            } else {
                path.lineTo(vx, vy)
            }
        }
        drawPath(path, IosTeal, style = Stroke(width = 5f, cap = StrokeCap.Round, join = StrokeJoin.Round))
        drawCircle(IosGreen, radius = 9f, center = startPt)
        drawCircle(IosOrange, radius = 9f, center = endPt)
    }
}

@Composable
fun OperationStatusBanner(working: Boolean, message: String) {
    if (message.isEmpty() && !working) return
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (working) {
            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
        }
        Text(
            text = message,
            fontSize = 13.sp,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
fun QrScannerDialog(
    onResult: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val lifecycleOwner = LocalLifecycleOwner.current
    var handled by remember { mutableStateOf(false) }
    val executor = remember { Executors.newSingleThreadExecutor() }
    var boundProvider by remember { mutableStateOf<ProcessCameraProvider?>(null) }

    DisposableEffect(Unit) {
        onDispose {
            runCatching { boundProvider?.unbindAll() }
            runCatching { executor.shutdown() }
        }
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = Color.Black,
        ) {
            Box(modifier = Modifier.fillMaxSize()) {
                AndroidView(
                    modifier = Modifier.fillMaxSize(),
                    factory = { ctx ->
                        val previewView = PreviewView(ctx)
                        val cameraProviderFuture = ProcessCameraProvider.getInstance(ctx)
                        val reader = MultiFormatReader().apply {
                            setHints(
                                mapOf(
                                    DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
                                    DecodeHintType.TRY_HARDER to true,
                                )
                            )
                        }
                        cameraProviderFuture.addListener({
                            val cameraProvider = cameraProviderFuture.get()
                            boundProvider = cameraProvider
                            val preview = Preview.Builder().build().also {
                                it.surfaceProvider = previewView.surfaceProvider
                            }
                            @Suppress("DEPRECATION")
                            val analysis = ImageAnalysis.Builder()
                                .setTargetResolution(Size(1280, 720))
                                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                                .build()
                            analysis.setAnalyzer(executor) { imageProxy ->
                                try {
                                    if (!handled) {
                                        val plane = imageProxy.planes[0]
                                        val buf = plane.buffer
                                        val bytes = ByteArray(buf.remaining())
                                        buf.get(bytes)
                                        val source = PlanarYUVLuminanceSource(
                                            bytes, plane.rowStride, imageProxy.height,
                                            0, 0, imageProxy.width, imageProxy.height, false
                                        )
                                        val bitmap = BinaryBitmap(HybridBinarizer(source))
                                        val decoded = runCatching { reader.decodeWithState(bitmap) }.getOrNull()
                                            ?: runCatching {
                                                reader.reset()
                                                reader.decodeWithState(BinaryBitmap(GlobalHistogramBinarizer(source)))
                                            }.getOrNull()
                                        reader.reset()
                                        val text = decoded?.text
                                        if (text != null && text.startsWith("BR2:")) {
                                            handled = true
                                            ContextCompat.getMainExecutor(ctx).execute {
                                                onResult(text)
                                            }
                                        }
                                    }
                                } finally {
                                    imageProxy.close()
                                }
                            }
                            runCatching {
                                cameraProvider.unbindAll()
                                cameraProvider.bindToLifecycle(
                                    lifecycleOwner,
                                    CameraSelector.DEFAULT_BACK_CAMERA,
                                    preview,
                                    analysis,
                                )
                            }
                        }, ContextCompat.getMainExecutor(ctx))
                        previewView
                    }
                )
                TextButton(
                    onClick = onDismiss,
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .padding(top = 48.dp, start = 16.dp),
                ) {
                    Text(label("Cancel", "Vazgeç"), color = Color.White, fontSize = 17.sp)
                }
            }
        }
    }
}
