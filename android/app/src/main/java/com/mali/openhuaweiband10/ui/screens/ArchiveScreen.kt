package com.mali.openhuaweiband10.ui.screens

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.FileDownload
import androidx.compose.material.icons.rounded.FileUpload
import androidx.compose.material.icons.rounded.UnfoldMore
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.mali.openhuaweiband10.health.AIExportRange
import com.mali.openhuaweiband10.health.AIHealthExport
import com.mali.openhuaweiband10.health.AIUserContext
import com.mali.openhuaweiband10.health.HealthArchive
import com.mali.openhuaweiband10.health.HealthFile
import com.mali.openhuaweiband10.storage.AppStrings
import com.mali.openhuaweiband10.storage.SecureStore
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.components.GroupedCard
import com.mali.openhuaweiband10.ui.components.IosDivider
import com.mali.openhuaweiband10.ui.components.IosSwitch
import com.mali.openhuaweiband10.ui.components.SectionFooter
import com.mali.openhuaweiband10.ui.components.SectionHeader
import com.mali.openhuaweiband10.ui.theme.IosBlue
import com.mali.openhuaweiband10.ui.theme.IosRed
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

@Composable
fun ArchiveScreen(
    archive: HealthArchive,
    store: SecureStore,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val rows by archive.rows.collectAsState()
    val displayRows by archive.displayRows.collectAsState()

    var aiRange by remember { mutableStateOf(AIExportRange.DAYS30) }
    var rangeMenuOpen by remember { mutableStateOf(false) }
    var format by remember { mutableStateOf(HealthFile.JSON) }
    var encrypt by remember { mutableStateOf(false) }
    var password by remember { mutableStateOf("") }
    var confirmation by remember { mutableStateOf("") }
    var pendingEncrypted by remember { mutableStateOf<Pair<HealthFile, ByteArray>?>(null) }
    var unlockPassword by remember { mutableStateOf("") }
    var pendingExportBytes by remember { mutableStateOf<ByteArray?>(null) }
    var message by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }

    val isTurkish = AppStrings.isTurkish()

    fun formatSize(bytes: Int): String =
        if (bytes < 1024) "$bytes B" else String.format(Locale.US, "%.1f KB", bytes / 1024.0)

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri: Uri? ->
        val data = pendingExportBytes
        pendingExportBytes = null
        if (uri == null || data == null) return@rememberLauncherForActivityResult
        scope.launch {
            busy = true
            try {
                withContext(Dispatchers.IO) {
                    context.contentResolver.openOutputStream(uri)?.use { it.write(data) }
                        ?: throw IllegalStateException("Cannot write")
                }
                if (message.isEmpty()) message = label("Exported", "Dışa aktarıldı")
            } catch (_: Throwable) {
                message = label("Export failed", "Dışa aktarılamadı")
            } finally {
                busy = false
            }
        }
    }

    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            busy = true
            message = ""
            try {
                val mime = context.contentResolver.getType(uri).orEmpty()
                val displayName = withContext(Dispatchers.IO) {
                    var found = uri.lastPathSegment.orEmpty()
                    runCatching {
                        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                            if (c.moveToFirst()) {
                                val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                                if (idx >= 0) found = c.getString(idx).orEmpty()
                            }
                        }
                    }
                    found
                }
                val bytes = withContext(Dispatchers.IO) {
                    context.contentResolver.openInputStream(uri)?.use { HealthFile.readBounded(it) }
                        ?: throw IllegalStateException("Cannot open")
                }
                val type = HealthFile.detect(displayName, mime, bytes)
                val isEnc = withContext(Dispatchers.Default) { type.encryptedPayload(bytes) != null }
                if (isEnc) {
                    pendingEncrypted = type to bytes
                } else {
                    val decoded = withContext(Dispatchers.Default) { type.decode(bytes) }
                    archive.merge(decoded, overwrite = false)
                    message = label("Records read", "Okunan kayıt") + " · ${decoded.size}"
                }
            } catch (_: Throwable) {
                message = label("Check the file or password", "Dosyayı veya şifreyi kontrol et")
            } finally {
                busy = false
            }
        }
    }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .statusBarsPadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 110.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item {
            Text(label("Archive", "Arşiv"), fontSize = 34.sp, fontWeight = FontWeight.Bold)
        }

        if (busy || message.isNotEmpty()) {
            item {
                GroupedCard {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        if (busy) CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                        if (message.isNotEmpty()) Text(message, fontSize = 14.sp)
                    }
                }
            }
        }

        // Export for AI section
        item {
            SectionHeader(label("Export for AI", "Yapay zeka için dışa aktar"))
            GroupedCard {
                Box {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { rangeMenuOpen = true }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(label("Date range", "Tarih aralığı"), fontSize = 16.sp)
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(aiRange.title(isTurkish), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 15.sp)
                            Icon(Icons.Rounded.UnfoldMore, contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(18.dp))
                        }
                    }
                    DropdownMenu(expanded = rangeMenuOpen, onDismissRequest = { rangeMenuOpen = false }) {
                        for (opt in AIExportRange.entries) {
                            DropdownMenuItem(
                                text = { Text(opt.title(isTurkish)) },
                                onClick = { aiRange = opt; rangeMenuOpen = false },
                            )
                        }
                    }
                }
                IosDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(enabled = !busy && displayRows.isNotEmpty()) {
                            scope.launch {
                                busy = true
                                message = ""
                                val ctx = AIUserContext.from(store.loadProfile(), store.stepGoal)
                                val report = withContext(Dispatchers.Default) {
                                    AIHealthExport.build(displayRows, aiRange, ctx, turkish = isTurkish)
                                }
                                pendingExportBytes = report.data
                                message = label("AI report", "Yapay zeka raporu") +
                                    " · ${formatSize(report.bytes)} · ${report.days} " + label("days", "gün")
                                busy = false
                                exportLauncher.launch(aiRange.filename())
                            }
                        }
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val tint = if (displayRows.isNotEmpty()) IosBlue else IosBlue.copy(alpha = 0.4f)
                    Icon(Icons.Rounded.AutoAwesome, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(12.dp))
                    Text(label("Export .md for AI", "Yapay zeka için .md dışa aktar"), color = tint, fontSize = 16.sp)
                }
                IosDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(enabled = !busy && displayRows.isNotEmpty()) {
                            scope.launch {
                                busy = true
                                val ctx = AIUserContext.from(store.loadProfile(), store.stepGoal)
                                val report = withContext(Dispatchers.Default) {
                                    AIHealthExport.build(displayRows, aiRange, ctx, turkish = isTurkish)
                                }
                                val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                val copied = runCatching {
                                    cm.setPrimaryClip(ClipData.newPlainText("AI Health Report", report.markdown))
                                }.isSuccess
                                message = if (copied) {
                                    label("Copied", "Kopyalandı") +
                                        " · ${formatSize(report.bytes)} · ${report.days} " + label("days", "gün")
                                } else {
                                    label("Report too large for clipboard. Export as .md instead.", "Rapor pano için çok büyük. .md olarak dışa aktar.")
                                }
                                busy = false
                            }
                        }
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val tint = if (displayRows.isNotEmpty()) IosBlue else IosBlue.copy(alpha = 0.4f)
                    Icon(Icons.Rounded.ContentCopy, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(12.dp))
                    Text(label("Copy for AI", "Yapay zeka için kopyala"), color = tint, fontSize = 16.sp)
                }
            }
            SectionFooter(
                label(
                    "Compact Markdown (< 1 MB) with a built-in prompt in the app language. Upload it directly to ChatGPT, Claude, or Gemini. Unencrypted.",
                    "Uygulama dilinde hazır prompt içeren kompakt Markdown (< 1 MB). Doğrudan ChatGPT, Claude veya Gemini’ye yükleyebilirsin. Şifresizdir."
                )
            )
        }

        // Import section
        item {
            SectionHeader(label("Import", "İçe aktar"))
            GroupedCard {
                val pending = pendingEncrypted
                if (pending != null) {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        OutlinedTextField(
                            value = unlockPassword,
                            onValueChange = { unlockPassword = it },
                            label = { Text(label("File password", "Dosya şifresi")) },
                            visualTransformation = PasswordVisualTransformation(),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            TextButton(
                                enabled = unlockPassword.isNotEmpty() && !busy,
                                onClick = {
                                    val secret = unlockPassword
                                    unlockPassword = ""
                                    scope.launch {
                                        busy = true
                                        try {
                                            val decoded = withContext(Dispatchers.Default) {
                                                pending.first.decode(pending.second, password = secret)
                                            }
                                            archive.merge(decoded, overwrite = false)
                                            pendingEncrypted = null
                                            message = label("Records read", "Okunan kayıt") + " · ${decoded.size}"
                                        } catch (_: Throwable) {
                                            message = label("Check the file or password", "Dosyayı veya şifreyi kontrol et")
                                        } finally {
                                            busy = false
                                        }
                                    }
                                }
                            ) { Text(label("Unlock and import", "Şifreyi çöz ve içe aktar")) }
                            TextButton(onClick = { pendingEncrypted = null; unlockPassword = ""; message = "" }) {
                                Text(label("Cancel", "Vazgeç"), color = IosRed)
                            }
                        }
                    }
                } else {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable(enabled = !busy) {
                                message = ""
                                importLauncher.launch(arrayOf("application/json", "text/csv", "text/comma-separated-values", "*/*"))
                            }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.FileDownload, contentDescription = null, tint = IosBlue, modifier = Modifier.size(20.dp))
                        Spacer(Modifier.width(12.dp))
                        Text(label("Choose JSON or CSV", "JSON veya CSV seç"), color = IosBlue, fontSize = 16.sp)
                    }
                }
            }
        }

        // Export section
        item {
            SectionHeader(label("Export", "Dışa aktar"))
            GroupedCard {
                // Segmented JSON / CSV picker
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp)
                        .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(12.dp))
                        .padding(3.dp),
                ) {
                    listOf(HealthFile.JSON to "JSON", HealthFile.CSV to "CSV").forEach { (fmt, title) ->
                        val active = format == fmt
                        Surface(
                            modifier = Modifier.weight(1f),
                            shape = RoundedCornerShape(10.dp),
                            color = if (active) MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.45f) else Color.Transparent,
                            onClick = { format = fmt },
                        ) {
                            Text(
                                title,
                                textAlign = TextAlign.Center,
                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                fontSize = 14.sp,
                                modifier = Modifier.padding(vertical = 7.dp),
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
                    Text(label("Protect with password", "Şifreyle koru"), fontSize = 16.sp)
                    IosSwitch(
                        checked = encrypt,
                        onCheckedChange = { encrypt = it; password = ""; confirmation = "" },
                    )
                }
                if (encrypt) {
                    IosDivider()
                    Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = password,
                            onValueChange = { password = it },
                            label = { Text(label("Password", "Şifre")) },
                            visualTransformation = PasswordVisualTransformation(),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OutlinedTextField(
                            value = confirmation,
                            onValueChange = { confirmation = it },
                            label = { Text(label("Confirm password", "Şifreyi doğrula")) },
                            visualTransformation = PasswordVisualTransformation(),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        if (confirmation.isNotEmpty() && password != confirmation) {
                            Text(label("Passwords do not match", "Şifreler eşleşmiyor"), color = IosRed, fontSize = 13.sp)
                        }
                    }
                }
                IosDivider()
                val canExport = !busy && rows.isNotEmpty() && (!encrypt || (password.isNotEmpty() && password == confirmation))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(enabled = canExport) {
                            val secret = if (encrypt) password else null
                            val filename = (if (encrypt) "health-encrypted." else "health.") + format.ext
                            scope.launch {
                                busy = true
                                message = ""
                                try {
                                    val encoded = withContext(Dispatchers.Default) { format.encode(rows, password = secret) }
                                    if (encoded.size > HealthFile.TRANSFER_LIMIT) throw IllegalStateException("Too large")
                                    pendingExportBytes = encoded
                                    password = ""; confirmation = ""
                                    busy = false
                                    exportLauncher.launch(filename)
                                } catch (_: Throwable) {
                                    message = label("Export failed", "Dışa aktarılamadı")
                                    busy = false
                                }
                            }
                        }
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val tint = if (canExport) IosBlue else IosBlue.copy(alpha = 0.4f)
                    Icon(Icons.Rounded.FileUpload, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(12.dp))
                    Text(label("Export", "Dışa aktar"), color = tint, fontSize = 16.sp)
                }
            }
            SectionFooter(
                if (encrypt) label("Keep your password safe. It cannot be recovered.", "Şifreni sakla. Unutursan kurtarılamaz.")
                else label("The file contains unencrypted health data.", "Dosya şifresiz sağlık verisi içerir.")
            )
        }

        item {
            GroupedCard {
                Text(
                    label("Maximum file size for imports and exports is 128 MiB.", "İçe ve dışa aktarmada dosya boyutu en fazla 128 MiB olabilir."),
                    fontSize = 13.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(16.dp),
                )
            }
        }
    }
}
