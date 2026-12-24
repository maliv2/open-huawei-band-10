package com.mali.openhuaweiband10.ui.screens

import android.app.TimePickerDialog
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Alarm
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.mali.openhuaweiband10.ble.DirectBand
import com.mali.openhuaweiband10.ble.RouteRecorder
import com.mali.openhuaweiband10.ble.WorkoutLocationAccess
import com.mali.openhuaweiband10.protocol.BandAlarm
import com.mali.openhuaweiband10.protocol.Face
import com.mali.openhuaweiband10.protocol.GalleryCrop
import com.mali.openhuaweiband10.protocol.GalleryPhoto
import com.mali.openhuaweiband10.protocol.GallerySourceImage
import com.mali.openhuaweiband10.protocol.OperationContext
import com.mali.openhuaweiband10.protocol.WatchPackage
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.components.GroupedCard
import com.mali.openhuaweiband10.ui.components.IosDivider
import com.mali.openhuaweiband10.ui.components.IosSwitch
import com.mali.openhuaweiband10.ui.components.OperationStatusBanner
import com.mali.openhuaweiband10.ui.components.SectionFooter
import com.mali.openhuaweiband10.ui.components.SectionHeader
import com.mali.openhuaweiband10.ui.components.formatDateShort
import com.mali.openhuaweiband10.ui.components.formatDateTimeShort
import com.mali.openhuaweiband10.ui.theme.IosBlue
import com.mali.openhuaweiband10.ui.theme.IosGreen
import com.mali.openhuaweiband10.ui.theme.IosRed
import com.mali.openhuaweiband10.weather.City
import com.mali.openhuaweiband10.weather.Lunar
import com.mali.openhuaweiband10.weather.MarineReport
import com.mali.openhuaweiband10.weather.WeatherApi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.text.DateFormatSymbols
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import kotlin.math.roundToInt

// --- Weather Screen (Forecast + Air Quality + Moon Phase + Coastal Tides) ---
@Composable
fun WeatherScreen(
    band: DirectBand,
    recorder: RouteRecorder,
    onRequestLocation: ((() -> Unit)?) -> Unit,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val weatherReports by band.weatherReports.collectAsState()
    val weatherBusy by band.weatherBusy.collectAsState()
    val weatherNote by band.weatherNote.collectAsState()
    val weatherDetails by band.weatherPacketDetails.collectAsState()
    val weatherRev by band.weatherRevision.collectAsState()
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()
    val locAccess by recorder.access.collectAsState()

    var fixed by remember { mutableStateOf(band.store.fixedWeather) }
    var query by remember { mutableStateOf("") }
    var cities by remember { mutableStateOf<List<City>>(emptyList()) }
    var searching by remember { mutableStateOf(false) }
    var searchError by remember { mutableStateOf("") }
    var detailsExpanded by remember { mutableStateOf(true) }
    var packetExpanded by remember { mutableStateOf(false) }
    var askedLocationOnce by remember { mutableStateOf(false) }

    val hasLocationPerm = locAccess != WorkoutLocationAccess.BLOCKED && locAccess != WorkoutLocationAccess.UNKNOWN
    val saved = remember(fixed, weatherRev) { band.store.currentWeather() }

    LaunchedEffect(weatherReports, fixed, hasLocationPerm) {
        if (!weatherReports || weatherBusy) return@LaunchedEffect
        if (!fixed && !hasLocationPerm && !askedLocationOnce) {
            askedLocationOnce = true
            onRequestLocation { band.refreshWeather(send = band.confirmed.value) }
            return@LaunchedEffect
        }
        if (saved?.fresh != true || saved.forecast.hourly.uv_index == null) {
            band.refreshWeather(send = band.confirmed.value)
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Weather", "Hava durumu"), onBack) }
        item {
            GroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(label("Weather reports", "Hava raporları"), fontSize = 16.sp)
                    IosSwitch(checked = weatherReports, onCheckedChange = { band.setWeatherReports(it) })
                }
                if (!weatherReports) {
                    IosDivider()
                    Text(
                        label("Automatic weather updates and location checks for weather are off.", "Otomatik hava güncellemeleri ve hava için konum sorguları kapalı."),
                        fontSize = 13.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(16.dp),
                    )
                }
                if (opCtx == OperationContext.Weather && progress.isNotEmpty()) {
                    IosDivider()
                    OperationStatusBanner(working, progress)
                }
            }
        }

        if (weatherReports) {
            item {
                GroupedCard {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(12.dp)
                            .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(12.dp))
                            .padding(3.dp),
                    ) {
                        listOf(false to label("Automatic", "Otomatik"), true to label("Fixed city", "Sabit şehir")).forEach { (isFixed, title) ->
                            val active = fixed == isFixed
                            Surface(
                                modifier = Modifier.weight(1f),
                                shape = RoundedCornerShape(10.dp),
                                color = if (active) MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.45f) else Color.Transparent,
                                onClick = {
                                    fixed = isFixed
                                    band.store.fixedWeather = isFixed
                                    searchError = ""
                                    if (!isFixed && !recorder.hasAnyLocationPermission()) {
                                        onRequestLocation { band.refreshWeather(send = band.confirmed.value) }
                                    } else {
                                        band.refreshWeather(send = band.confirmed.value)
                                    }
                                },
                            ) {
                                Text(title, textAlign = TextAlign.Center, fontSize = 14.sp, modifier = Modifier.padding(vertical = 7.dp))
                            }
                        }
                    }
                    if (fixed) {
                        IosDivider()
                        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedTextField(
                                value = query,
                                onValueChange = { query = it },
                                label = { Text(label("City", "Şehir")) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Button(
                                enabled = query.trim().length >= 2 && !searching,
                                onClick = {
                                    val name = query.trim()
                                    scope.launch {
                                        searching = true
                                        searchError = ""
                                        cities = emptyList()
                                        try {
                                            cities = WeatherApi.search(name)
                                            if (cities.isEmpty()) searchError = label("No results", "Sonuç yok")
                                        } catch (_: Throwable) {
                                            searchError = label("Weather unavailable", "Hava durumu alınamadı")
                                        } finally {
                                            searching = false
                                        }
                                    }
                                },
                                modifier = Modifier.fillMaxWidth(),
                            ) { Text(label("Search", "Ara")) }
                            for (c in cities) {
                                TextButton(onClick = {
                                    query = ""
                                    cities = emptyList()
                                    band.refreshWeather(c, send = band.confirmed.value)
                                }) { Text(c.title, modifier = Modifier.fillMaxWidth()) }
                            }
                        }
                    }
                    if (!fixed && !hasLocationPerm) {
                        IosDivider()
                        TextButton(
                            onClick = { onRequestLocation { band.refreshWeather(send = true) } },
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                        ) {
                            Text(label("Allow location access", "Konum izni ver"), color = IosBlue)
                        }
                    }
                    if (!fixed || band.store.chosenCity() != null) {
                        IosDivider()
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = !searching && !weatherBusy) {
                                    if (!fixed && !recorder.hasAnyLocationPermission()) {
                                        onRequestLocation { band.refreshWeather(send = true) }
                                    } else {
                                        band.refreshWeather(send = true)
                                    }
                                }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            if (searching || weatherBusy) CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp)
                            else Icon(Icons.Rounded.Refresh, contentDescription = null, tint = IosBlue)
                            Text(label("Refresh", "Yenile"), color = IosBlue, fontSize = 16.sp)
                        }
                    }
                    if (searchError.isNotEmpty()) Text(searchError, color = IosRed, fontSize = 13.sp, modifier = Modifier.padding(16.dp))
                    if (weatherNote.isNotEmpty()) Text(weatherNote, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(16.dp))
                }
            }

            saved?.let { item ->
                val f = item.forecast
                val offset = f.utc_offset_seconds ?: 0
                fun clock(sec: Long?): String {
                    if (sec == null || sec <= 0) return "—"
                    val fmt = SimpleDateFormat("HH:mm", Locale.getDefault()).apply {
                        timeZone = TimeZone.getTimeZone("GMT").also { it.rawOffset = offset * 1000 }
                    }
                    return fmt.format(Date(sec * 1000L))
                }
                item {
                    SectionHeader(item.city.title)
                    GroupedCard {
                        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(String.format(Locale.US, "%.1f °C", f.current.temperature_2m), fontSize = 36.sp, fontWeight = FontWeight.Bold)
                            Text(formatDateTimeShort(f.current.time), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            f.uv?.let { uv ->
                                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                    Text(label("UV index", "UV indeksi"), fontSize = 15.sp)
                                    Text(uv.toString(), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                                }
                            }
                        }
                        if (weatherDetails.isNotEmpty()) {
                            IosDivider()
                            Row(
                                modifier = Modifier.fillMaxWidth().clickable { packetExpanded = !packetExpanded }.padding(horizontal = 16.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(label("Band forecast details", "Bileklik tahmin ayrıntıları"), fontSize = 15.sp)
                                Text(if (packetExpanded) "▲" else "▼", color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            if (packetExpanded) {
                                Text(weatherDetails, fontFamily = FontFamily.Monospace, fontSize = 12.sp, modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
                            }
                        }
                        IosDivider()
                        Row(
                            modifier = Modifier.fillMaxWidth().clickable { detailsExpanded = !detailsExpanded }.padding(horizontal = 16.dp, vertical = 12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(label("Weather details", "Hava durumu ayrıntıları"), fontSize = 15.sp, fontWeight = FontWeight.Medium)
                            Text(if (detailsExpanded) "▲" else "▼", color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        if (detailsExpanded) {
                            Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                f.current.apparent_temperature?.let { WeatherRow(label("Feels like", "Hissedilen"), String.format(Locale.US, "%.1f °C", it)) }
                                f.current.relative_humidity_2m?.let { WeatherRow(label("Humidity", "Nem"), String.format(Locale.US, "%.0f%%", it)) }
                                f.current.wind_speed_10m?.let { WeatherRow(label("Wind", "Rüzgâr"), String.format(Locale.US, "%.1f km/h", it)) }
                                f.air?.european_aqi?.let { WeatherRow(label("Air quality index", "Hava kalitesi indeksi"), String.format(Locale.US, "%.0f", it)) }
                                f.daily.time.firstOrNull()?.let { t ->
                                    val (rise, set) = Lunar.events(t, item.city)
                                    WeatherRow(label("Sunrise / sunset", "Güneş doğuş / batış"), "${clock(f.daily.sunrise?.firstOrNull())} / ${clock(f.daily.sunset?.firstOrNull())}")
                                    WeatherRow(label("Moonrise / moonset", "Ay doğuş / batış"), "${clock(rise)} / ${clock(set)}")
                                }
                                val (illum, lunarDay) = Lunar.details(f.current.time, offset)
                                val phases = listOf(
                                    label("New moon", "Yeni ay"), label("Waxing crescent", "Büyüyen hilal"),
                                    label("First quarter", "İlk dördün"), label("Waxing gibbous", "Büyüyen şişkin ay"),
                                    label("Full moon", "Dolunay"), label("Waning gibbous", "Küçülen şişkin ay"),
                                    label("Last quarter", "Son dördün"), label("Waning crescent", "Küçülen hilal"),
                                )
                                val phaseName = phases[(Lunar.phase(f.current.time) - 1).coerceIn(0, 7)]
                                WeatherRow(label("Moon phase", "Ay evresi"), phaseName)
                                WeatherRow(label("Illumination", "Ay ışığı"), "$illum%")
                                WeatherRow(label("Lunar cycle day", "Ay döngüsü günü"), lunarDay.toString())

                                val turns = item.marine?.turns(item.city, System.currentTimeMillis() / 1000L) ?: emptyList()
                                if (turns.isNotEmpty()) {
                                    Spacer(Modifier.height(4.dp))
                                    Text(label("Tides · Next 24h", "Gelgit · 24 saat"), fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                                    for (turn in turns) {
                                        val kind = if (turn.high) label("High", "Yüksek") else label("Low", "Alçak")
                                        WeatherRow("$kind · ${clock(turn.time)}", String.format(Locale.US, "%+.2f m", turn.metres))
                                    }
                                }
                            }
                        }
                    }
                }
                item {
                    GroupedCard {
                        f.daily.time.indices.forEach { i ->
                            if (i > 0) IosDivider()
                            Row(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                                Text(formatDateShort(f.daily.time[i] + 43200L), fontSize = 15.sp)
                                Text(
                                    String.format(Locale.US, "%.0f° / %.0f°", f.daily.temperature_2m_min[i], f.daily.temperature_2m_max[i]),
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    fontSize = 15.sp,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun WeatherRow(k: String, v: String) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(k, fontSize = 14.sp)
        Text(v, color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp)
    }
}

// --- Watch Faces & Gallery Wallpaper Screen ---
@Composable
fun FacesScreen(band: DirectBand, onBack: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val faces by band.faces.collectAsState()
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()

    var pkg by remember { mutableStateOf<WatchPackage?>(null) }
    var hwtError by remember { mutableStateOf("") }
    var confirmInstall by remember { mutableStateOf(false) }
    var deletingFace by remember { mutableStateOf<Face?>(null) }
    var editingPhoto by remember { mutableStateOf<GallerySourceImage?>(null) }
    var photoError by remember { mutableStateOf("") }

    LaunchedEffect(Unit) {
        if (band.canSync && faces.isEmpty()) band.readFaces()
    }

    val photoPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        photoError = ""
        scope.launch {
            try {
                val bytes = withContext(Dispatchers.IO) {
                    context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: throw IllegalStateException()
                }
                val title = label("Adjust photo", "Fotoğrafı ayarla")
                editingPhoto = withContext(Dispatchers.Default) { GallerySourceImage.decode(bytes, title) }
            } catch (_: Throwable) {
                photoError = label("Could not load photo.", "Fotoğraf açılamadı.")
            }
        }
    }

    val hwtPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        hwtError = ""
        pkg = null
        scope.launch {
            try {
                val bytes = withContext(Dispatchers.IO) {
                    context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: throw IllegalStateException()
                }
                pkg = withContext(Dispatchers.Default) { WatchPackage(bytes) }
            } catch (_: Throwable) {
                hwtError = label("Invalid or incompatible .hwt", "Geçersiz veya uyumsuz .hwt")
            }
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Watch faces", "Kadranlar"), onBack) }
        if (opCtx == OperationContext.Faces && progress.isNotEmpty()) {
            item { OperationStatusBanner(working, progress) }
        }
        item {
            SectionHeader(label("Gallery wallpaper", "Galeri duvar kağıdı"))
            GroupedCard {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(enabled = !working) {
                            photoPicker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                        }
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(Icons.Rounded.PhotoLibrary, contentDescription = null, tint = IosBlue)
                    Text(label("Choose photo…", "Fotoğraf seç…"), color = IosBlue, fontSize = 16.sp)
                }
                if (photoError.isNotEmpty()) {
                    Text(photoError, color = IosRed, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
                }
            }
            SectionFooter(label("Replace the built-in Gallery watch face with your own photo (194 × 368).", "Bileklikteki yerleşik Galeri kadranını kendi fotoğrafınla değiştir (194 × 368)."))
        }
        item {
            GroupedCard {
                TextButton(enabled = band.canSync, onClick = { band.readFaces() }, modifier = Modifier.fillMaxWidth().padding(4.dp)) {
                    Text(label("Read watch faces", "Kadranları oku"))
                }
                IosDivider()
                TextButton(enabled = !working, onClick = { hwtPicker.launch(arrayOf("*/*")) }, modifier = Modifier.fillMaxWidth().padding(4.dp)) {
                    Text(label("Choose .hwt", ".hwt seç"))
                }
                if (hwtError.isNotEmpty()) Text(hwtError, color = IosRed, fontSize = 13.sp, modifier = Modifier.padding(16.dp))
                pkg?.let { p ->
                    IosDivider()
                    Column(modifier = Modifier.padding(16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        p.cover?.let { cov ->
                            val bmp = remember(cov) { BitmapFactory.decodeByteArray(cov, 0, cov.size) }
                            bmp?.let { Image(it.asImageBitmap(), contentDescription = null, modifier = Modifier.height(160.dp)) }
                        }
                        Text("${p.title} · ${p.data.size} B", fontSize = 14.sp)
                        Button(enabled = band.canSync, onClick = { confirmInstall = true }) {
                            Text(label("Install and activate", "Yükle ve etkinleştir"))
                        }
                    }
                }
            }
            SectionFooter(label("Use only trusted Band 10 packages (194 × 368).", "Yalnızca güvendiğin Band 10 paketlerini kullan (194 × 368)."))
        }
        if (faces.isNotEmpty()) {
            item {
                GroupedCard {
                    faces.forEachIndexed { idx, face ->
                        if (idx > 0) IosDivider()
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(face.displayName, fontSize = 16.sp, fontWeight = FontWeight.Medium)
                                Text(if (face.factory) label("Factory", "Fabrika") else label("Custom", "Özel"), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            if (face.current) {
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Icon(Icons.Rounded.CheckCircle, contentDescription = null, tint = IosGreen, modifier = Modifier.size(18.dp))
                                    Text(label("Active", "Etkin"), color = IosGreen, fontSize = 14.sp)
                                }
                            } else {
                                TextButton(enabled = band.canSync, onClick = { band.readFaces(activate = face) }) {
                                    Text(label("Activate", "Etkinleştir"))
                                }
                                if (!face.factory) {
                                    TextButton(enabled = band.canSync, onClick = { deletingFace = face }) {
                                        Text(label("Delete", "Sil"), color = IosRed)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (confirmInstall && pkg != null) {
        AlertDialog(
            onDismissRequest = { confirmInstall = false },
            title = { Text(label("Install this face on your band? Keep the app open.", "Bu kadran bilekliğe kurulsun mu? Uygulamayı açık tut.")) },
            confirmButton = {
                TextButton(onClick = { confirmInstall = false; pkg?.let { band.installWatchPackage(it) } }) {
                    Text(label("Install", "Yükle"))
                }
            },
            dismissButton = { TextButton(onClick = { confirmInstall = false }) { Text(label("Cancel", "Vazgeç")) } },
        )
    }

    deletingFace?.let { face ->
        AlertDialog(
            onDismissRequest = { deletingFace = null },
            title = { Text(label("Delete watch face?", "Kadran silinsin mi?")) },
            text = { Text(face.displayName) },
            confirmButton = {
                TextButton(onClick = { deletingFace = null; band.readFaces(activate = face, delete = true) }) {
                    Text(label("Delete", "Sil"), color = IosRed)
                }
            },
            dismissButton = { TextButton(onClick = { deletingFace = null }) { Text(label("Cancel", "Vazgeç")) } },
        )
    }

    editingPhoto?.let { source ->
        GalleryCropDialog(
            band = band,
            source = source,
            onDismiss = { editingPhoto = null },
            onUpload = { photo ->
                editingPhoto = null
                band.installGalleryPhoto(photo)
            },
        )
    }
}

@Composable
private fun GalleryCropDialog(
    band: DirectBand,
    source: GallerySourceImage,
    onDismiss: () -> Unit,
    onUpload: (GalleryPhoto) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var crop by remember { mutableStateOf(GalleryCrop()) }
    var preparing by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }
    val imageBitmap = remember(source) { source.bitmap.asImageBitmap() }

    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Column(
                modifier = Modifier.fillMaxSize().statusBarsPadding().padding(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onClick = onDismiss) { Text(label("Cancel", "Vazgeç")) }
                    Text(source.title, fontWeight = FontWeight.Bold, fontSize = 18.sp)
                    TextButton(onClick = { crop = GalleryCrop() }) { Text(label("Center", "Ortala")) }
                }

                Box(
                    modifier = Modifier
                        .size(width = 194.dp, height = 368.dp)
                        .clip(RoundedCornerShape(28.dp))
                        .background(Color.Black)
                        .border(1.5.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(28.dp))
                        .pointerInput(source) {
                            detectTransformGestures { _, pan, zoom, _ ->
                                val next = crop.copy(zoom = crop.zoom * zoom)
                                    .applyDrag(
                                        pan.x.toDouble(), pan.y.toDouble(),
                                        size.width.toDouble(), size.height.toDouble(),
                                        source.bitmap.width, source.bitmap.height,
                                    )
                                crop = next
                            }
                        }
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val rect = crop.cropRect(source.bitmap.width, source.bitmap.height)
                        drawImage(
                            image = imageBitmap,
                            srcOffset = IntOffset(rect.x.roundToInt(), rect.y.roundToInt()),
                            srcSize = IntSize(rect.width.roundToInt().coerceAtLeast(1), rect.height.roundToInt().coerceAtLeast(1)),
                            dstSize = IntSize(size.width.roundToInt(), size.height.roundToInt()),
                        )
                    }
                }

                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                    Text(label("Zoom", "Yakınlaştır"), fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Spacer(Modifier.width(10.dp))
                    Slider(
                        value = crop.zoom.toFloat(),
                        onValueChange = { crop = crop.copy(zoom = it.toDouble()).clamped() },
                        valueRange = 1f..4f,
                        modifier = Modifier.weight(1f),
                    )
                }

                Text(
                    label("194 × 368 · Drag to pan, pinch or slide to zoom.", "194 × 368 · Sürükleyerek kaydır, kıstırarak veya çubukla yakınlaştır."),
                    fontSize = 12.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )

                if (error.isNotEmpty()) Text(error, color = IosRed, fontSize = 13.sp)

                Button(
                    enabled = band.canSync && !preparing,
                    onClick = {
                        preparing = true
                        error = ""
                        val currentCrop = crop
                        scope.launch {
                            try {
                                val rendered = withContext(Dispatchers.Default) { source.render(crop = currentCrop) }
                                onUpload(rendered)
                            } catch (_: Throwable) {
                                error = label("Could not prepare photo.", "Fotoğraf hazırlanamadı.")
                            } finally {
                                preparing = false
                            }
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                    colors = ButtonDefaults.buttonColors(containerColor = IosBlue),
                ) {
                    if (preparing) CircularProgressIndicator(modifier = Modifier.size(18.dp), color = Color.White, strokeWidth = 2.dp)
                    else Text(label("Upload wallpaper", "Duvar kağıdını yükle"))
                }
            }
        }
    }
}

// --- Alarms Screen & Editor ---
@Composable
fun AlarmsScreen(band: DirectBand, onBack: () -> Unit) {
    val alarms by band.alarms.collectAsState()
    val working by band.working.collectAsState()
    val opCtx by band.operationContext.collectAsState()
    val progress by band.progress.collectAsState()
    var editing by remember { mutableStateOf<BandAlarm?>(null) }

    LaunchedEffect(Unit) {
        if (band.canSync && alarms == null) band.changeAlarm()
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item { SubScreenHeader(label("Alarms", "Alarmlar"), onBack) }
        if (opCtx == OperationContext.Alarms && progress.isNotEmpty()) {
            item { OperationStatusBanner(working, progress) }
        }
        item {
            GroupedCard {
                TextButton(enabled = band.canSync, onClick = { band.changeAlarm() }, modifier = Modifier.fillMaxWidth().padding(4.dp)) {
                    Text(label("Read alarms", "Alarmları oku"))
                }
                alarms?.forEach { alarm ->
                    IosDivider()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(enabled = band.canSync) { editing = alarm }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(
                            Icons.Rounded.Alarm,
                            contentDescription = null,
                            tint = if (alarm.enabled) IosBlue else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Text(String.format(Locale.US, "%02d:%02d · %s", alarm.hour, alarm.minute, alarm.name), fontSize = 16.sp)
                    }
                }
                if (alarms != null && alarms!!.size < 5) {
                    IosDivider()
                    TextButton(enabled = band.canSync, onClick = { editing = BandAlarm() }, modifier = Modifier.fillMaxWidth().padding(4.dp)) {
                        Text(label("Add alarm", "Alarm ekle"))
                    }
                }
            }
        }
    }

    editing?.let { alarm ->
        AlarmEditorDialog(
            band = band,
            initial = alarm,
            onDismiss = { editing = null },
        )
    }
}

@Composable
private fun AlarmEditorDialog(
    band: DirectBand,
    initial: BandAlarm,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    var alarm by remember { mutableStateOf(initial) }
    val weekdays = remember {
        val syms = DateFormatSymbols.getInstance(Locale.getDefault()).shortWeekdays
        // Mon..Sun (Calendar.MONDAY=2 .. Calendar.SUNDAY=1)
        listOf(syms[2], syms[3], syms[4], syms[5], syms[6], syms[7], syms[1])
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Alarm") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = alarm.name,
                    onValueChange = { alarm = alarm.copy(name = it) },
                    label = { Text(label("Name", "Ad")) },
                    singleLine = true,
                )
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Text(label("Enabled", "Etkin"))
                    IosSwitch(checked = alarm.enabled, onCheckedChange = { alarm = alarm.copy(enabled = it) })
                }
                OutlinedButton(
                    onClick = {
                        TimePickerDialog(context, { _, h, m ->
                            alarm = alarm.copy(hour = h, minute = m)
                        }, alarm.hour, alarm.minute, true).show()
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(label("Time", "Saat") + String.format(Locale.US, ": %02d:%02d", alarm.hour, alarm.minute))
                }
                Text(label("Repeat · none for once", "Tekrar · tek sefer için boş bırak"), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    weekdays.forEachIndexed { i, dayName ->
                        val bit = 1 shl i
                        val selected = (alarm.days and bit) != 0
                        Surface(
                            modifier = Modifier.weight(1f),
                            shape = RoundedCornerShape(8.dp),
                            color = if (selected) IosBlue else MaterialTheme.colorScheme.surfaceVariant,
                            onClick = {
                                val nextDays = if (selected) alarm.days and bit.inv() else alarm.days or bit
                                alarm = alarm.copy(days = nextDays)
                            },
                        ) {
                            Text(
                                dayName.take(2),
                                color = if (selected) Color.White else MaterialTheme.colorScheme.onSurface,
                                fontSize = 11.sp,
                                textAlign = TextAlign.Center,
                                modifier = Modifier.padding(vertical = 6.dp),
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            Row {
                if (alarm.id != 0) {
                    TextButton(enabled = band.canSync, onClick = { band.changeAlarm(alarm, delete = true); onDismiss() }) {
                        Text(label("Delete", "Sil"), color = IosRed)
                    }
                }
                TextButton(
                    enabled = band.canSync && alarm.name.toByteArray(Charsets.UTF_8).size <= 24,
                    onClick = { band.changeAlarm(alarm); onDismiss() },
                ) { Text(label("Save", "Kaydet")) }
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(label("Cancel", "Vazgeç")) } },
    )
}
