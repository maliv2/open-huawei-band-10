package com.mali.openhuaweiband10.ble

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.location.Location
import android.media.AudioAttributes
import android.media.Ringtone
import android.media.RingtoneManager
import androidx.core.app.NotificationCompat
import com.mali.openhuaweiband10.MainActivity
import com.mali.openhuaweiband10.OpenBandApp
import com.mali.openhuaweiband10.R
import android.os.Build
import android.os.SystemClock
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import androidx.core.content.ContextCompat
import com.mali.openhuaweiband10.health.ConnectionSchedule
import com.mali.openhuaweiband10.health.HealthArchive
import com.mali.openhuaweiband10.health.HealthDecoder
import com.mali.openhuaweiband10.health.LiveReading
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Sample
import com.mali.openhuaweiband10.protocol.BandAlarm
import com.mali.openhuaweiband10.protocol.BandCapture
import com.mali.openhuaweiband10.protocol.BandCipher
import com.mali.openhuaweiband10.protocol.BandDay
import com.mali.openhuaweiband10.protocol.BandError
import com.mali.openhuaweiband10.protocol.BandIdentity
import com.mali.openhuaweiband10.protocol.BandProfile
import com.mali.openhuaweiband10.protocol.BandReply
import com.mali.openhuaweiband10.protocol.BandSetting
import com.mali.openhuaweiband10.protocol.BandSetup
import com.mali.openhuaweiband10.protocol.BandSnapshot
import com.mali.openhuaweiband10.protocol.BandVolume
import com.mali.openhuaweiband10.protocol.Category
import com.mali.openhuaweiband10.protocol.DownloadWindow
import com.mali.openhuaweiband10.protocol.Face
import com.mali.openhuaweiband10.protocol.FaceTransfer
import com.mali.openhuaweiband10.protocol.Find
import com.mali.openhuaweiband10.protocol.GPSBatch
import com.mali.openhuaweiband10.protocol.GPSControl
import com.mali.openhuaweiband10.protocol.GPSSetup
import com.mali.openhuaweiband10.protocol.GalleryAlbumInfo
import com.mali.openhuaweiband10.protocol.GalleryBackgroundEntry
import com.mali.openhuaweiband10.protocol.GalleryFileTransfer
import com.mali.openhuaweiband10.protocol.GalleryPhoto
import com.mali.openhuaweiband10.protocol.HiChain
import com.mali.openhuaweiband10.protocol.MonitorAlert
import com.mali.openhuaweiband10.protocol.OperationContext
import com.mali.openhuaweiband10.protocol.OperationReply
import com.mali.openhuaweiband10.protocol.PhoneNotification
import com.mali.openhuaweiband10.protocol.SyncFailure
import com.mali.openhuaweiband10.protocol.WatchPackage
import com.mali.openhuaweiband10.protocol.WeatherEvent
import com.mali.openhuaweiband10.protocol.WeatherIssue
import com.mali.openhuaweiband10.protocol.Wire
import com.mali.openhuaweiband10.protocol.Zones
import com.mali.openhuaweiband10.storage.SecureStore
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.weather.City
import com.mali.openhuaweiband10.weather.Forecast
import com.mali.openhuaweiband10.weather.MarineReport
import com.mali.openhuaweiband10.weather.SavedWeather
import com.mali.openhuaweiband10.weather.WeatherApi
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import java.util.UUID
import kotlin.math.abs
import kotlin.random.Random

data class DiscoveredBand(
    val address: String,
    val name: String,
    val device: BluetoothDevice,
)

class DirectBand(
    private val context: Context,
    val store: SecureStore,
    val archive: HealthArchive,
    private val recorder: RouteRecorder,
) {
    companion object {
        private val SERVICE_UUID = UUID.fromString("0000fe86-0000-1000-8000-00805f9b34fb")
        private val WRITE_UUID = UUID.fromString("0000fe01-0000-1000-8000-00805f9b34fb")
        private val NOTIFY_UUID = UUID.fromString("0000fe02-0000-1000-8000-00805f9b34fb")
        private val CCCD_UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")
        private const val FIND_PHONE_CHANNEL_ID = "open_band_find_phone"
        private const val FIND_PHONE_NOTIFICATION_ID = 1002
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val btManager = context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager
    private val adapter: BluetoothAdapter? get() = btManager?.adapter

    // Public UI StateFlows
    private val _devices = MutableStateFlow<List<DiscoveredBand>>(emptyList())
    val devices: StateFlow<List<DiscoveredBand>> = _devices.asStateFlow()

    private val _busy = MutableStateFlow(false)
    val busy: StateFlow<Boolean> = _busy.asStateFlow()

    private val _status = MutableStateFlow("")
    val status: StateFlow<String> = _status.asStateFlow()

    private val _confirmPair = MutableStateFlow(false)
    val confirmPair: StateFlow<Boolean> = _confirmPair.asStateFlow()

    private val _offerRePair = MutableStateFlow(false)
    val offerRePair: StateFlow<Boolean> = _offerRePair.asStateFlow()

    private val _ready = MutableStateFlow(false)
    val ready: StateFlow<Boolean> = _ready.asStateFlow()

    private val _confirmed = MutableStateFlow(false)
    val confirmed: StateFlow<Boolean> = _confirmed.asStateFlow()

    private val _configuring = MutableStateFlow(false)
    val configuring: StateFlow<Boolean> = _configuring.asStateFlow()

    private val _needsSetup = MutableStateFlow(false)
    val needsSetup: StateFlow<Boolean> = _needsSetup.asStateFlow()

    private val _battery = MutableStateFlow<Int?>(null)
    val battery: StateFlow<Int?> = _battery.asStateFlow()

    private val _working = MutableStateFlow(false)
    val working: StateFlow<Boolean> = _working.asStateFlow()

    private val _progress = MutableStateFlow("")
    val progress: StateFlow<String> = _progress.asStateFlow()

    private val _context = MutableStateFlow<OperationContext>(OperationContext.Device)
    val operationContext: StateFlow<OperationContext> = _context.asStateFlow()

    private val _syncStatus = MutableStateFlow("")
    val syncStatus: StateFlow<String> = _syncStatus.asStateFlow()

    private val _diagnostic = MutableStateFlow("")
    val diagnostic: StateFlow<String> = _diagnostic.asStateFlow()

    private val _pairingStages = MutableStateFlow<List<String>>(emptyList())
    val pairingStages: StateFlow<List<String>> = _pairingStages.asStateFlow()

    private val _locating = MutableStateFlow(false)
    val locating: StateFlow<Boolean> = _locating.asStateFlow()

    private val _ringing = MutableStateFlow(false)
    val ringing: StateFlow<Boolean> = _ringing.asStateFlow()

    private val _alarms = MutableStateFlow<List<BandAlarm>?>(null)
    val alarms: StateFlow<List<BandAlarm>?> = _alarms.asStateFlow()

    private val _faces = MutableStateFlow<List<Face>>(emptyList())
    val faces: StateFlow<List<Face>> = _faces.asStateFlow()

    private val _wristSupported = MutableStateFlow<Boolean?>(null)
    val wristSupported: StateFlow<Boolean?> = _wristSupported.asStateFlow()

    private val _weatherBusy = MutableStateFlow(false)
    val weatherBusy: StateFlow<Boolean> = _weatherBusy.asStateFlow()

    private val _weatherNote = MutableStateFlow("")
    val weatherNote: StateFlow<String> = _weatherNote.asStateFlow()

    private val _weatherPacketDetails = MutableStateFlow("")
    val weatherPacketDetails: StateFlow<String> = _weatherPacketDetails.asStateFlow()

    private val _weatherReports = MutableStateFlow(store.weatherReportsEnabled)
    val weatherReports: StateFlow<Boolean> = _weatherReports.asStateFlow()

    private val _weatherRevision = MutableStateFlow(0)
    val weatherRevision: StateFlow<Int> = _weatherRevision.asStateFlow()

    private val _settingsRevision = MutableStateFlow(0)
    val settingsRevision: StateFlow<Int> = _settingsRevision.asStateFlow()

    private val _reconnect = MutableStateFlow(store.automaticBand)
    val reconnect: StateFlow<Boolean> = _reconnect.asStateFlow()

    private val _gpsStatus = MutableStateFlow("")
    val gpsStatus: StateFlow<String> = _gpsStatus.asStateFlow()

    private val _capture = MutableStateFlow(BandCapture.IDLE)
    val capture: StateFlow<BandCapture> = _capture.asStateFlow()

    var onCaptureChanged: ((BandCapture) -> Unit)? = null
    var onMeasurementSaved: ((Sample, String) -> Unit)? = null
    var onSyncCompleted: (() -> Unit)? = null

    val preferenceID: String? get() = selectedDevice?.address
    val canSync: Boolean
        get() = _confirmed.value && _ready.value && !_configuring.value && !recording &&
            !_working.value && !_locating.value && _capture.value == BandCapture.IDLE

    // Internal BLE / protocol state
    private var gatt: BluetoothGatt? = null
    private var selectedDevice: BluetoothDevice? = null
    private var writer: BluetoothGattCharacteristic? = null
    private var writeWithResponse = false
    private val writeQueue = ArrayDeque<ByteArray>()
    val congested: Boolean get() = writeQueue.size > 12
    private var writeInFlight = false
    private val decoder = Wire.Decoder()
    private var slice = 20
    private var mtu = 23

    private var watchdogJob: Job? = null
    private var setupTimerJob: Job? = null
    private var pollJob: Job? = null
    private var alertTimerJob: Job? = null
    private var ringJob: Job? = null
    private var weatherJob: Job? = null
    private var activeRingtone: Ringtone? = null

    private var scanning = false
    private var manuallyStopped = false
    private var automaticTarget: String? = null
    private var rePairTarget: BluetoothDevice? = null
    private var forcePair = false
    private var pairingProfile: Pair<String, BandProfile>? = null

    private var phase = 0
    private var gcm = false
    private var client = ""
    private var identity: BandIdentity? = null
    private var exchange: HiChain? = null
    private var key = ByteArray(0)
    private var pendingMode: BandSetup.Mode? = null
    private var renewed = false
    private var setup: BandSetup? = null
    private var reconnects = 0

    var deviceCapabilities = ByteArray(0)
        private set
    private var canLocate = false
    private var stopAttempts = 0
    private var schedule = ConnectionSchedule()
    private var pendingSync = false
    private var needsPreferenceSync = true
    private var weatherCommands: Set<Int>? = null
    private var weatherRequested = false
    private var lastWeatherRequestMs: Long? = null
    private var pendingWeatherIssue: WeatherIssue? = null

    // GPS relay state
    private val gpsSetup = GPSSetup()
    private var closingGPS = false
    private var gpsRequested = false
    private var gpsDeadlineJob: Job? = null
    private var recording = false
    private var gpsMask: Int? = null
    private var gpsBatch = GPSBatch()
    private var lastFix: Location? = null
    private var recentFix: Location? = null
    private var totalDistance = 0.0
    private var pendingGPS = 0
    private var acknowledgedGPS = 0

    // Music state
    private var musicOpen = false
    private var lastTrack = ByteArray(0)

    // Active serialized operation
    private var activeOperation: BandSync? = null

    fun setReconnect(enabled: Boolean) {
        _reconnect.value = enabled
        store.automaticBand = enabled
    }

    fun hasBluetoothPermissions(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_SCAN) == PackageManager.PERMISSION_GRANTED &&
                ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED
        } else {
            ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        }
    }

    @SuppressLint("MissingPermission")
    fun resumeSavedBand() {
        if (!_reconnect.value || manuallyStopped || _offerRePair.value || _busy.value || gatt != null) return
        if (!hasBluetoothPermissions()) return
        val savedAddr = store.savedBandAddress ?: return
        if (store.readIdentity(savedAddr) == null) return
        val bt = adapter ?: return
        if (!bt.isEnabled) return
        val dev = runCatching { bt.getRemoteDevice(savedAddr) }.getOrNull() ?: return
        automaticTarget = savedAddr
        _busy.value = true
        _status.value = label("Connecting…", "Bağlanıyor…")
        select(dev)
    }

    @SuppressLint("MissingPermission")
    fun scan(targetAddress: String? = null) {
        if (_busy.value) return
        if (!hasBluetoothPermissions()) {
            _status.value = label("Allow Bluetooth permissions first.", "Önce Bluetooth izinlerini ver.")
            return
        }
        val bt = adapter
        if (bt == null || !bt.isEnabled) {
            _status.value = label("Allow Bluetooth and switch it on.", "Bluetooth izni ver ve Bluetooth’u aç.")
            return
        }
        if (!forcePair) {
            _offerRePair.value = false
            rePairTarget = null
        }
        _pairingStages.value = emptyList()
        manuallyStopped = false
        automaticTarget = targetAddress
        _diagnostic.value = ""
        _devices.value = emptyList()
        _busy.value = true
        _status.value = label("Searching for Band 10…", "Band 10 aranıyor…")

        // Also surface already-bonded Band 10 devices
        runCatching {
            bt.bondedDevices?.forEach { dev ->
                addDiscovered(dev, dev.name)
            }
        }

        val scanner = bt.bluetoothLeScanner
        if (scanner != null) {
            scanning = true
            val settings = ScanSettings.Builder()
                .setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY)
                .build()
            runCatching { scanner.startScan(null, settings, scanCallback) }
        }
        setWatchdog(45_000L)
    }

    private val scanCallback = object : ScanCallback() {
        @SuppressLint("MissingPermission")
        override fun onScanResult(callbackType: Int, result: ScanResult) {
            scope.launch {
                val name = result.scanRecord?.deviceName ?: result.device.name
                addDiscovered(result.device, name)
            }
        }
    }

    @SuppressLint("MissingPermission")
    private fun stopScanOnly() {
        if (!scanning) return
        scanning = false
        runCatching { adapter?.bluetoothLeScanner?.stopScan(scanCallback) }
    }

    private fun addDiscovered(device: BluetoothDevice, name: String?) {
        val target = automaticTarget
        if (target != null) {
            if (selectedDevice == null && device.address.equals(target, ignoreCase = true)) {
                select(device)
            }
            return
        }
        if (selectedDevice != null) return
        if (name == null || !name.uppercase().contains("BAND 10")) return
        val current = _devices.value
        if (current.any { it.address == device.address }) return
        _devices.value = current + DiscoveredBand(device.address, name, device)
        _status.value = label("Select your band", "Bilekliğini seç")
    }

    fun select(device: BluetoothDevice) {
        stopScanOnly()
        _devices.value = emptyList()
        selectedDevice = device
        if (forcePair) {
            identity = null
            connectGatt()
            return
        }
        identity = store.readIdentity(device.address)
        if (identity == null) {
            if (automaticTarget != null) {
                stop(label("Select your band", "Bilekliğini seç"))
                return
            }
            watchdogJob?.cancel()
            _confirmPair.value = true
        } else {
            connectGatt()
        }
    }

    fun pair(profile: BandProfile, reset: Boolean) {
        store.saveProfile(profile)
        if (!reset) {
            val dev = selectedDevice ?: return
            if (identity != null) return
            _confirmPair.value = false
            pairingProfile = dev.address to profile
            pendingMode = BandSetup.Mode.ACTIVATE
            connectGatt()
            return
        }
        val target = rePairTarget ?: return
        if (_busy.value) return
        _offerRePair.value = false
        pairingProfile = target.address to profile
        pendingMode = BandSetup.Mode.ACTIVATE
        forcePair = true
        _busy.value = true
        selectedDevice = target
        connectGatt()
    }

    fun dismissPairPrompt() {
        _confirmPair.value = false
        disconnect()
    }

    @SuppressLint("MissingPermission")
    private fun connectGatt() {
        val dev = selectedDevice ?: return
        if ((forcePair || identity == null) && pairingProfile?.first != dev.address) {
            stop(label("Enter your profile before pairing.", "Eşleştirmeden önce profilini gir."))
            return
        }
        _status.value = label("Connecting…", "Bağlanıyor…")
        setWatchdog(35_000L)
        gatt?.close()
        gatt = dev.connectGatt(context, false, gattCallback, BluetoothDevice.TRANSPORT_LE)
    }

    fun disconnect() {
        manuallyStopped = true
        stop()
    }

    @SuppressLint("MissingPermission")
    fun stop(message: String = "") {
        stopScanOnly()
        automaticTarget = null
        pendingMode = null
        renewed = false
        clearSession()
        runCatching { gatt?.disconnect() }
        runCatching { gatt?.close() }
        gatt = null
        selectedDevice = null
        _devices.value = emptyList()
        identity = null
        client = ""
        _confirmPair.value = false
        pairingProfile = null
        forcePair = false
        _busy.value = false
        _status.value = message
        reconnects = 0
        BandForegroundService.stop(context)
    }

    private fun clearSession() {
        weatherJob?.cancel(); weatherJob = null
        _weatherBusy.value = false
        weatherRequested = false
        lastWeatherRequestMs = null
        _weatherPacketDetails.value = ""
        weatherCommands = null
        pendingWeatherIssue = null
        deviceCapabilities = ByteArray(0)
        if (_locating.value) runCatching { send(55, 1, Find.payload(false)) }
        alertTimerJob?.cancel()
        phoneAlert(false)
        _locating.value = false
        canLocate = false
        cancelCapture()
        interrupt()
        schedule.disconnect()
        pendingSync = false
        needsPreferenceSync = true
        _wristSupported.value = null
        _faces.value = emptyList()
        _alarms.value = null
        watchdogJob?.cancel()
        pollJob?.cancel()
        setupTimerJob?.cancel()
        setup = null
        _configuring.value = false
        _confirmed.value = false
        _needsSetup.value = false
        writeQueue.clear()
        writeInFlight = false
        decoder.reset()
        writer = null
        phase = 0
        slice = 20
        exchange = null
        key = ByteArray(0)
        _battery.value = null
        _ready.value = false
        gpsDeadlineJob?.cancel()
        gpsSetup.reset()
        closingGPS = false
        gpsRequested = false
        gpsMask = null
        pendingGPS = 0
        _gpsStatus.value = ""
        lastFix = null
        musicOpen = false
        lastTrack = ByteArray(0)
    }

    private fun setWatchdog(ms: Long) {
        watchdogJob?.cancel()
        watchdogJob = scope.launch {
            delay(ms)
            stop(
                label(
                    "Timed out. Check Bluetooth and disconnect the previous host.",
                    "Süre doldu. Bluetooth’u kontrol et ve önceki bağlantıyı kapat."
                )
            )
        }
    }

    private fun notePairing(stage: String) {
        if (pairingProfile == null) return
        _pairingStages.value = (_pairingStages.value + stage).takeLast(24)
    }

    private fun fail(error: Throwable) {
        when (error) {
            is BandError.Keychain -> stop(label("Keychain unavailable", "Anahtarlığa erişilemedi"))
            is BandError.Unsupported -> stop(label("Unsupported Band 10 protocol", "Bileklik protokolü desteklenmiyor"))
            else -> {
                val stage = "%02X".format(phase)
                stop(label("Band session failed", "Bileklik oturumu açılamadı") + " · $stage")
            }
        }
    }

    private val gattCallback = object : BluetoothGattCallback() {
        @SuppressLint("MissingPermission")
        override fun onConnectionStateChange(g: BluetoothGatt, status: Int, newState: Int) {
            scope.launch {
                if (g !== gatt) return@launch
                if (newState == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS) {
                    runCatching { g.requestMtu(247) }.onFailure { g.discoverServices() }
                } else {
                    notePairing("↓")
                    clearSession()
                    runCatching { g.close() }
                    gatt = null
                    if (pendingMode != null && identity != null) {
                        connectGatt()
                    } else if (_reconnect.value && identity != null && reconnects < 3 && !manuallyStopped) {
                        reconnects += 1
                        delay(800)
                        connectGatt()
                    } else {
                        stop(label("Band disconnected", "Bileklik bağlantısı kesildi"))
                    }
                }
            }
        }

        @SuppressLint("MissingPermission")
        override fun onMtuChanged(g: BluetoothGatt, newMtu: Int, status: Int) {
            scope.launch {
                if (g !== gatt) return@launch
                if (status == BluetoothGatt.GATT_SUCCESS && newMtu >= 23) mtu = newMtu
                g.discoverServices()
            }
        }

        @SuppressLint("MissingPermission")
        override fun onServicesDiscovered(g: BluetoothGatt, status: Int) {
            scope.launch {
                if (g !== gatt) return@launch
                val svc = g.getService(SERVICE_UUID)
                val tx = svc?.getCharacteristic(WRITE_UUID)
                val rx = svc?.getCharacteristic(NOTIFY_UUID)
                if (svc == null || tx == null || rx == null) {
                    fail(BandError.Unsupported())
                    return@launch
                }
                writer = tx
                writeWithResponse = (tx.properties and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE) == 0
                g.setCharacteristicNotification(rx, true)
                val cccd = rx.getDescriptor(CCCD_UUID)
                if (cccd != null) {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        g.writeDescriptor(cccd, BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE)
                    } else {
                        @Suppress("DEPRECATION")
                        cccd.value = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
                        @Suppress("DEPRECATION")
                        g.writeDescriptor(cccd)
                    }
                } else {
                    beginHandshake()
                }
            }
        }

        override fun onDescriptorWrite(g: BluetoothGatt, descriptor: BluetoothGattDescriptor, status: Int) {
            scope.launch {
                if (g !== gatt) return@launch
                if (status != BluetoothGatt.GATT_SUCCESS) {
                    fail(BandError.Unsupported())
                    return@launch
                }
                beginHandshake()
            }
        }

        override fun onCharacteristicWrite(g: BluetoothGatt, ch: BluetoothGattCharacteristic, status: Int) {
            scope.launch {
                if (g !== gatt) return@launch
                writeInFlight = false
                if (status != BluetoothGatt.GATT_SUCCESS) {
                    fail(BandError.Packet())
                    return@launch
                }
                pump()
            }
        }

        @Deprecated("Deprecated in API 33")
        override fun onCharacteristicChanged(g: BluetoothGatt, ch: BluetoothGattCharacteristic) {
            @Suppress("DEPRECATION")
            val data = ch.value?.copyOf() ?: return
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                scope.launch { if (g === gatt && ch.uuid == NOTIFY_UUID) onNotifyBytes(data) }
            }
        }

        override fun onCharacteristicChanged(g: BluetoothGatt, ch: BluetoothGattCharacteristic, value: ByteArray) {
            val data = value.copyOf()
            scope.launch { if (g === gatt && ch.uuid == NOTIFY_UUID) onNotifyBytes(data) }
        }
    }

    private fun beginHandshake() {
        runCatching {
            request(1, byteArrayOf(1, 0, 2, 0, 3, 0, 4, 0, 0x0d, 0))
        }.onFailure { fail(it) }
    }

    @SuppressLint("MissingPermission")
    private fun pump() {
        val g = gatt ?: return
        val tx = writer ?: return
        if (writeInFlight || writeQueue.isEmpty()) return
        val frame = writeQueue.removeFirst()
        writeInFlight = true
        val type = if (writeWithResponse) {
            BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
        } else {
            BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
        }
        val ok = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            g.writeCharacteristic(tx, frame, type) == BluetoothGatt.GATT_SUCCESS
        } else {
            @Suppress("DEPRECATION")
            tx.writeType = type
            @Suppress("DEPRECATION")
            tx.value = frame
            @Suppress("DEPRECATION")
            g.writeCharacteristic(tx)
        }
        if (!ok) {
            writeInFlight = false
            fail(BandError.Packet())
        }
    }

    fun send(service: Int, command: Int, data: ByteArray, clear: Boolean = false) {
        if (writeQueue.size >= 256) throw BandError.Packet()
        val payload = if (key.isEmpty() || clear) data else BandCipher.wrap(data, key)
        val body = byteArrayOf(service.toByte(), command.toByte()) + payload
        val frames = Wire.frames(body, limit = slice)
        for (f in frames) writeQueue.addLast(f)
        pump()
    }

    private fun request(command: Int, data: ByteArray, timeoutMs: Long = 15_000L) {
        if (command != 0x28) notePairing("01/%02X".format(command))
        phase = command
        setWatchdog(timeoutMs)
        send(1, command, data)
    }

    private fun onNotifyBytes(data: ByteArray) {
        try {
            for (body in decoder.receive(data)) {
                if (body.size < 2) continue
                val service = body[0].toInt() and 0xff
                val cmd = body[1].toInt() and 0xff
                if (!_ready.value && (service != 1 || cmd != phase)) continue

                val op = activeOperation
                if (_ready.value && op != null && op.expects(service, cmd)) {
                    runCatching {
                        val payload = body.copyOfRange(2, body.size)
                        val plain = OperationReply.payload(service, cmd, payload, key)
                        val routed = when {
                            service == 39 && cmd == 5 -> 255
                            service == 39 && cmd == 9 -> 254
                            else -> cmd
                        }
                        op.receive(routed, plain)
                    }.onFailure { op.reject(it) }
                    continue
                }

                if (_ready.value && service !in setOf(1, 11, 15, 55, 0x18, 0x1a, 0x25)) continue
                if (_ready.value) {
                    val reply = BandReply.decode(body, key, setup, pendingGPS > 0, closingGPS, gpsSetup)
                    when (reply) {
                        BandReply.Ignored -> continue
                        BandReply.Expired -> {
                            val stage = "%02X/%02X · 0x000186A4".format(service, cmd)
                            _diagnostic.value = stage
                            if (renewed || !_reconnect.value || setup?.steps?.firstOrNull() == BandSetup.Step.AGREEMENT) {
                                stop(label("Session rejected", "Oturum reddedildi") + " · $stage")
                                return
                            }
                            val mode = when {
                                setup?.mode == BandSetup.Mode.ACTIVATE && _needsSetup.value -> BandSetup.Mode.ACTIVATE
                                _needsSetup.value -> BandSetup.Mode.SESSION
                                else -> BandSetup.Mode.OFFLINE
                            }
                            renewed = true
                            restart(mode)
                            return
                        }
                        is BandReply.Fields -> {
                            handlePacket(service, cmd, reply.fields)
                            if (!_ready.value) return
                        }
                    }
                } else {
                    authenticate(cmd, Wire.fields(body.copyOfRange(2, body.size)))
                }
            }
        } catch (e: Throwable) {
            fail(e)
        } finally {
            checkSchedule()
        }
    }

    private fun beginHiChain(secret: ByteArray, first: Boolean) {
        notePairing(if (first) "01/28 P" else "01/28 S")
        val auth = HiChain(client, secret, first)
        exchange = auth
        if (first) _status.value = label("Confirm on the band", "Bileklikte eşleştirmeyi onayla")
        request(0x28, auth.start(), timeoutMs = if (first) 90_000L else 15_000L)
    }

    private fun authenticate(cmd: Int, f: Map<Int, ByteArray>) {
        val dev = selectedDevice ?: return
        when (cmd) {
            1 -> {
                val f5 = f[5]
                val f7 = f[7]
                if (f5 == null || f5.size < 2 || f5[1].toInt() != 1 || f7?.contentEquals(byteArrayOf(4)) != true) {
                    throw BandError.Unsupported()
                }
                val peerSlice = Wire.integer(f[2]) ?: 20
                slice = minOf(244, peerSlice, maxOf(20, mtu - 3)).coerceAtLeast(20)
                gcm = f[12]?.contentEquals(byteArrayOf(1)) == true
                client = (if (forcePair) null else identity)?.client ?: HiChain.newClient()
                val params = Wire.linkParams(
                    client = client,
                    pair = forcePair || identity == null || pendingMode == BandSetup.Mode.ACTIVATE,
                    gcm = gcm,
                )
                request(0x33, params)
            }
            0x33 -> {
                val method = Wire.integer(f[127])
                    ?: Wire.integer(f[2])?.let { if (f[1]?.contentEquals(byteArrayOf(4)) == true) it xor 4 else it }
                    ?: if (f[1]?.contentEquals(byteArrayOf(1)) == true) 100_000 else -1
                val saved = identity
                if (saved != null && !forcePair) {
                    if (method != 6 && method != 100_000) {
                        rePairTarget = dev
                        _offerRePair.value = true
                        stop(
                            label(
                                "Band rejected the saved key. If the band was reset, pair it again.",
                                "Bileklik kayıtlı anahtarı reddetti. Bileklik sıfırlandıysa yeniden eşleştir."
                            )
                        )
                        return
                    }
                    beginHiChain(saved.token, first = false)
                } else {
                    if (method != 5 && method != 100_000) throw BandError.Authentication()
                    request(0x2c, byteArrayOf(1, 0), timeoutMs = 35_000L)
                }
            }
            0x2c -> beginHiChain(BandCipher.pin(f, gcm = gcm), first = true)
            0x28 -> {
                val auth = exchange ?: throw BandError.Authentication()
                when (val next = auth.advance(f)) {
                    HiChain.Result.Ignore -> {}
                    is HiChain.Result.Send -> request(0x28, next.bytes)
                    is HiChain.Result.Paired -> {
                        store.saveIdentity(dev.address, next.identity)
                        pairingProfile?.takeIf { it.first == dev.address }?.let {
                            store.saveProfile(it.second, dev.address)
                        }
                        store.setProfileSent(dev.address, false)
                        store.setOfflineConfirmed(client, false)
                        forcePair = false
                        rePairTarget = null
                        _offerRePair.value = false
                        identity = next.identity
                        exchange = null
                        notePairing("HiChain ✓")
                        restart(BandSetup.Mode.ACTIVATE)
                    }
                    is HiChain.Result.Session -> {
                        exchange = null
                        key = next.key
                        watchdogJob?.cancel()
                        _ready.value = true
                        resetGPS()
                        phase = 0
                        store.savedBandAddress = dev.address
                        _needsSetup.value = !store.isOfflineConfirmed(client)
                        val mode = pendingMode ?: if (_needsSetup.value) BandSetup.Mode.SESSION else BandSetup.Mode.OFFLINE
                        pendingMode = null
                        BandForegroundService.start(context)
                        startSetup(mode)
                        startPollLoop()
                    }
                }
            }
            else -> throw BandError.Packet()
        }
    }

    fun activate() {
        if (!_ready.value || !_needsSetup.value || _configuring.value || recording) return
        _diagnostic.value = ""
        renewed = false
        restart(BandSetup.Mode.ACTIVATE)
    }

    @SuppressLint("MissingPermission")
    private fun restart(mode: BandSetup.Mode) {
        if (selectedDevice == null || identity == null) return
        pendingMode = mode
        clearSession()
        _status.value = label("Renewing HiChain…", "HiChain yenileniyor…")
        setWatchdog(15_000L)
        runCatching { gatt?.disconnect() }
        runCatching { gatt?.close() }
        gatt = null
        scope.launch {
            delay(500)
            connectGatt()
        }
    }

    private fun startSetup(mode: BandSetup.Mode) {
        _confirmed.value = false
        _configuring.value = true
        setup = BandSetup(mode)
        runCatching { sendNextSetup() }.onFailure { fail(it) }
    }

    private fun endSetup(message: String) {
        setupTimerJob?.cancel()
        setup = null
        _configuring.value = false
        _status.value = message
    }

    @SuppressLint("MissingPermission")
    private fun sendNextSetup() {
        val current = setup ?: return
        val pkt = current.packet()
        if (pkt == null) {
            notePairing("✓")
            _confirmed.value = true
            gpsSetup.start(current.gpsCommands)?.let { send(0x18, 4, it) }
            deviceCapabilities = current.capabilities
            canLocate = current.supports(79) && current.supports(83)
            preferenceID?.let { id ->
                if (store.hasPendingStop(id)) {
                    _locating.value = true
                    stopAttempts = 0
                    stopAlert()
                }
            }
            reconnects = 0
            endSetup(
                if (_needsSetup.value) {
                    label("Complete account-free setup to finish pairing", "Eşleştirmeyi bitirmek için hesapsız kurulumu tamamla")
                } else {
                    label("Band confirmed connection status", "Bileklik bağlantı durumunu onayladı")
                }
            )
            if (!_needsSetup.value) {
                ensureSystemBond()
                if (gpsRequested && !recording) followBand(true)
                schedule.connect(System.currentTimeMillis())
                checkSchedule()
                scope.launch {
                    delay(1_500)
                    if (_confirmed.value && !_needsSetup.value && !_working.value) {
                        runCatching { pushMusicTrack(force = true) }
                    }
                }
            }
            return
        }
        val (service, cmd, payload) = pkt
        val stage = "%02X/%02X".format(service, cmd)
        notePairing(stage)
        _status.value = label("HiChain connected · Setup", "HiChain bağlı · Kurulum") + " $stage"
        if (current.steps.firstOrNull() == BandSetup.Step.WEAR) {
            val name = selectedDevice?.name ?: "Android"
            send(1, 0x3e, byteArrayOf(1, 1, 1) + Wire.tlv(2, name.toByteArray(Charsets.UTF_8)) + byteArrayOf(3, 1, 0))
            setupTimerJob?.cancel()
            setupTimerJob = scope.launch {
                delay(50)
                runCatching { sendSetupPacket(service, cmd, payload, stage) }.onFailure { fail(it) }
            }
        } else {
            sendSetupPacket(service, cmd, payload, stage)
        }
    }

    private fun sendSetupPacket(service: Int, cmd: Int, data: ByteArray, stage: String) {
        send(service, cmd, data)
        setupTimerJob?.cancel()
        setupTimerJob = scope.launch {
            delay(8_000)
            _diagnostic.value = stage + " · " + label("Timeout", "Zaman aşımı")
            if (setup?.skipOptionalRead() == true) {
                runCatching { sendNextSetup() }.onFailure { fail(it) }
            } else {
                endSetup(label("No setup response", "Kurulum yanıtı gelmedi") + " · $stage")
            }
        }
    }

    private fun startPollLoop() {
        pollJob?.cancel()
        pollJob = scope.launch {
            var ticks = 0
            while (isActive && _ready.value) {
                delay(5_000)
                checkSchedule()
                ticks += 1
                if (!_configuring.value && !_needsSetup.value && ticks % 5 == 0) {
                    runCatching { send(1, 8, byteArrayOf(1, 0)) }
                }
                if (_confirmed.value && !_needsSetup.value && !_working.value && (musicOpen || lastTrack.isEmpty())) {
                    runCatching { pushMusicTrack(force = lastTrack.isEmpty()) }
                }
            }
        }
    }

    private fun handlePacket(service: Int, cmd: Int, f: Map<Int, ByteArray>) {
        val current = setup
        val expected = current?.packet()
        if (current != null && expected != null && expected.first == service && expected.second == cmd) {
            setupTimerJob?.cancel()
            try {
                val wasAccepted = current.accepted
                current.advance(f)
                if (current.accepted && !wasAccepted) {
                    store.setOfflineConfirmed(client, true)
                    _needsSetup.value = false
                }
                sendNextSetup()
            } catch (_: Throwable) {
                val code = Wire.integer(f[127])?.let { " · 0x%08X".format(it) } ?: ""
                _diagnostic.value = "%02X/%02X".format(service, cmd) + code
                endSetup(label("Setup not confirmed", "Kurulum onaylanmadı") + " · %02X/%02X".format(service, cmd) + code)
            }
        }

        when (service to cmd) {
            11 to 1, 55 to 1 -> {
                val startPhone = Find.phone(service, f)
                if (startPhone != null) {
                    phoneAlert(startPhone)
                    send(service, cmd, Wire.ok)
                } else if (service == 55 && _locating.value && stopAttempts > 0) {
                    val f1 = f[1]?.let { String(it, Charsets.UTF_8) }
                    val f2 = f[2]?.let { String(it, Charsets.UTF_8) }
                    if (Wire.integer(f[127]) == 100_000 || f1 == "findDevice" || f2 == "findDevice") {
                        alertTimerJob?.cancel()
                        _locating.value = false
                        preferenceID?.let { store.setPendingStop(it, false) }
                        _progress.value = label("Find alert stopped", "Bulma uyarısı durdu")
                    }
                }
            }
            1 to 8 -> {
                val res = Wire.integer(f[127])
                if (res != null && res != 100_000) {
                    _diagnostic.value = label("Battery query declined", "Pil sorgusu reddedildi") + " · 01/08 · 0x%08X".format(res)
                    return
                }
                val level = (f[1] ?: f[2])?.firstOrNull()?.toInt()?.and(0xff)
                if (level != null && level <= 100) _battery.value = level
            }
            1 to 0x10 -> if (f[127] == null) {
                val reply = Wire.phoneInfo(f)
                if (reply.isNotEmpty()) send(1, 0x10, reply)
            }
            15 to 4 -> if (_confirmed.value) {
                when (WeatherEvent.parse(f)) {
                    WeatherEvent.REFRESH -> {
                        send(15, 4, WeatherEvent.ack)
                        requestBandWeather(fromBand = true)
                    }
                    WeatherEvent.ACKNOWLEDGE -> send(15, 4, WeatherEvent.ack)
                    WeatherEvent.IGNORE -> {}
                }
            }
            0x18 to 4, 0x18 to 6, 0x18 to 7 -> {
                val city = store.currentWeather()?.city ?: store.chosenCity()
                val coords = city?.let { it.latitude to it.longitude }
                for ((c, payload) in gpsSetup.receive(cmd, f, location = coords)) {
                    send(0x18, c, payload)
                }
            }
            0x18 to 2, 0x18 to 8 -> {
                when (GPSControl.parse(cmd, f)) {
                    GPSControl.IGNORE -> {}
                    GPSControl.STOP -> {
                        if (!gpsRequested) return
                        closingGPS = pendingGPS > 0
                        gpsRequested = false
                        resetGPS()
                        followBand(false)
                    }
                    GPSControl.START -> {
                        closingGPS = false
                        send(0x18, 2, Wire.ok)
                        if (gpsRequested && recording) return
                        gpsRequested = true
                        resetGPS()
                        if (recording) requestGPS() else followBand(true)
                    }
                }
            }
            0x18 to 3 -> {
                if (closingGPS && Wire.integer(f[127]) == 0x1e465) {
                    closingGPS = false
                    _gpsStatus.value = label("Band GPS session ended", "Bileklik GPS oturumu sona erdi")
                } else if (gpsMask != null && pendingGPS > 0) {
                    pendingGPS -= 1
                    if (Wire.integer(f[127]) == 100_000) {
                        acknowledgedGPS += 1
                        _gpsStatus.value = label("GPS packet acknowledged", "GPS paketi onaylandı") + " · $acknowledgedGPS"
                    } else {
                        gpsMask = null
                        pendingGPS = 0
                        _gpsStatus.value = label("Band declined GPS", "Bileklik GPS verisini reddetti")
                    }
                }
            }
            0x18 to 1 -> if (gpsRequested && recording) {
                gpsDeadlineJob?.cancel()
                val options = runCatching { Wire.fields(f[0x81] ?: ByteArray(0)) }.getOrNull()
                val bits = options?.get(2)?.firstOrNull()?.toInt()?.and(0xff)
                val fmt = options?.get(3)?.firstOrNull()?.toInt()?.and(0xff) ?: 1
                if (options == null || bits == null || fmt > 2 || (bits and 0xdf) == 0) {
                    _gpsStatus.value = label("Unsupported GPS format", "GPS biçimi desteklenmiyor")
                    return
                }
                gpsBatch = GPSBatch(options)
                gpsMask = bits
                _gpsStatus.value = label("Band requested GPS · Waiting for a fix", "Bileklik GPS istedi · Konum bekleniyor")
                recentFix?.let { onLocationFix(it) }
            }
            0x25 to 1, 0x25 to 2, 0x25 to 3 -> handleMedia(cmd, f)
        }
    }

    // --- GPS Relay ---
    private fun followBand(enabled: Boolean) {
        val (next, _) = _capture.value.next(enabled, _confirmed.value && _ready.value)
        if (next != _capture.value) {
            _capture.value = next
            onCaptureChanged?.invoke(next)
        }
    }

    fun cancelCapture() {
        if (_capture.value != BandCapture.IDLE) {
            _capture.value = BandCapture.IDLE
            onCaptureChanged?.invoke(BandCapture.IDLE)
        }
    }

    private fun requestGPS() {
        _gpsStatus.value = label("Checking band GPS support…", "GPS desteği sorgulanıyor…")
        send(0x18, 1, byteArrayOf(0x81.toByte(), 0))
        gpsDeadlineJob?.cancel()
        gpsDeadlineJob = scope.launch {
            delay(10_000)
            _gpsStatus.value = label("No GPS parameters from the band. Recording on phone.", "Bileklik GPS bilgisi vermedi. Kayıt telefonda sürüyor.")
        }
    }

    private fun resetGPS() {
        gpsDeadlineJob?.cancel()
        gpsMask = null
        pendingGPS = 0
        gpsBatch = GPSBatch()
        totalDistance = 0.0
        acknowledgedGPS = 0
        lastFix = null
        _gpsStatus.value = if (gpsRequested) {
            label("Start GPS recording", "GPS kaydını başlat")
        } else {
            label("Waiting for a band GPS request", "Bileklikten GPS isteği bekleniyor")
        }
    }

    fun setRecording(enabled: Boolean) {
        recentFix = null
        if (enabled) interrupt()
        recording = enabled
        if (!enabled && _capture.value == BandCapture.ACTIVE) cancelCapture()
        resetGPS()
        if (_ready.value && enabled && gpsRequested) {
            runCatching { requestGPS() }.onFailure { fail(it) }
        }
    }

    fun onLocationFix(p: Location) {
        if (recording) recentFix = p
        val mask = gpsMask ?: return
        if (!_ready.value || !recording || !gpsRequested || writeQueue.size >= 8) return
        if (abs(System.currentTimeMillis() - p.time) > 10_000L) return
        val endSec = p.time / 1000L
        var startSec = endSec - 1
        var distance = 0.0
        val prev = lastFix
        if (prev != null) {
            val elapsed = (p.time - prev.time) / 1000.0
            if (elapsed < 1.0) return
            if (elapsed <= 60.0) {
                distance = p.distanceTo(prev).toDouble()
                if (distance > 40.0 * elapsed) return
                startSec = prev.time / 1000L
            }
        }
        totalDistance += distance
        lastFix = p
        val fix = Wire.Fix(
            time = endSec,
            latitude = p.latitude,
            longitude = p.longitude,
            altitude = if (p.hasAltitude()) p.altitude else Double.NaN,
            speed = if (p.hasSpeed()) p.speed.toDouble() else 0.0,
            bearing = if (p.hasBearing()) p.bearing.toDouble() else 0.0,
            accuracy = p.accuracy.toDouble(),
        )
        runCatching {
            val point = Wire.gps(fix, startSec, distance, totalDistance, mask)
            val packet = gpsBatch.add(point)
            if (packet == null) {
                _gpsStatus.value = label("Collecting GPS points", "GPS noktaları toplanıyor") + " · ${gpsBatch.count}/${gpsBatch.limit}"
                return
            }
            send(0x18, 3, packet)
            pendingGPS += 1
            if (acknowledgedGPS == 0) {
                _gpsStatus.value = label("GPS sent · awaiting reply", "GPS gönderildi · yanıt bekleniyor")
            }
        }.onFailure { fail(it) }
    }

    // --- Notifications & Media ---
    fun forwardNotification(title: String, body: String, packageName: String) {
        if (!_confirmed.value || !_ready.value || _working.value) return
        scope.launch {
            runCatching {
                val id = Random.nextInt(1, 65535)
                send(2, 1, PhoneNotification.payload(title, body, id, packageName))
            }
        }
    }

    private fun handleMedia(cmd: Int, fields: Map<Int, ByteArray>) {
        if (cmd == 2) {
            if (Wire.integer(fields[127]) == 0x186a4) {
                musicOpen = false
            }
            return
        }
        send(0x25, cmd, Wire.ok)
        val button = fields[1]?.lastOrNull()?.toInt()?.and(0xff)
        if (cmd == 3 && button == 100) {
            musicOpen = false
            return
        }
        musicOpen = true
        if (cmd == 3) {
            val vol = BandVolume.target(fields, BandNotificationListener.currentVolumeLevel(context))
            BandNotificationListener.controlMedia(context, button, vol)
        }
        scope.launch {
            delay(120)
            runCatching { pushMusicTrack(force = true) }
        }
    }

    fun onMediaChanged() {
        if (_confirmed.value && !_needsSetup.value && !_working.value) {
            scope.launch { runCatching { pushMusicTrack(force = false) } }
        }
    }

    private fun pushMusicTrack(force: Boolean) {
        val state = BandNotificationListener.currentMusic(context)
        val playByte: Byte = when {
            state.playing -> 3
            state.paused -> 2
            else -> 1
        }
        val info = Wire.tlv(1, state.artist.toByteArray(Charsets.UTF_8)) +
            Wire.tlv(2, state.title.toByteArray(Charsets.UTF_8)) +
            byteArrayOf(3, 1, playByte) +
            BandVolume.metadata(state.volume)
        if (force || !info.contentEquals(lastTrack)) {
            send(0x25, 2, info)
            lastTrack = info
        }
    }

    @SuppressLint("MissingPermission")
    fun ensureSystemBond() {
        val dev = selectedDevice ?: return
        if (!hasBluetoothPermissions()) return
        runCatching {
            if (dev.bondState == BluetoothDevice.BOND_NONE) {
                dev.createBond()
            }
        }
    }

    // --- Find Band / Find Phone ---
    fun phoneAlert(start: Boolean, notifyBand: Boolean = false) {
        ringJob?.cancel()
        ringJob = null
        runCatching { activeRingtone?.stop() }
        activeRingtone = null
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
        val wasRinging = _ringing.value
        _ringing.value = start
        if (!start) {
            if (notifyBand && wasRinging && _ready.value) {
                runCatching { send(11, 1, byteArrayOf(1, 1, 2)) }
            }
            runCatching { nm?.cancel(FIND_PHONE_NOTIFICATION_ID) }
            return
        }
        val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM)
            ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
        activeRingtone = runCatching {
            RingtoneManager.getRingtone(context, uri)?.apply {
                audioAttributes = AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build()
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                    isLooping = true
                }
            }
        }.getOrNull()
        runCatching { activeRingtone?.play() }

        runCatching {
            if (nm != null) {
                val ch = NotificationChannel(
                    FIND_PHONE_CHANNEL_ID,
                    label("Find my phone", "Telefonu bul"),
                    NotificationManager.IMPORTANCE_HIGH,
                )
                nm.createNotificationChannel(ch)
                val openIntent = PendingIntent.getActivity(
                    context, 10,
                    Intent(context, MainActivity::class.java).apply { flags = Intent.FLAG_ACTIVITY_SINGLE_TOP },
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
                val silenceIntent = PendingIntent.getBroadcast(
                    context, 11,
                    Intent(context, FindPhoneSilenceReceiver::class.java),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
                val notif = NotificationCompat.Builder(context, FIND_PHONE_CHANNEL_ID)
                    .setSmallIcon(R.drawable.ic_stat_band)
                    .setContentTitle(label("Huawei Band 10 · Find phone", "Huawei Band 10 · Telefonu bul"))
                    .setContentText(label("Tap to silence the alert.", "Uyarıyı susturmak için dokun."))
                    .setPriority(NotificationCompat.PRIORITY_HIGH)
                    .setCategory(NotificationCompat.CATEGORY_ALARM)
                    .setOngoing(true)
                    .setContentIntent(openIntent)
                    .addAction(0, label("Silence", "Sustur"), silenceIntent)
                    .build()
                nm.notify(FIND_PHONE_NOTIFICATION_ID, notif)
            }
        }

        val vibrator = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            (context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager)?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        }
        ringJob = scope.launch {
            repeat(15) {
                runCatching {
                    if (activeRingtone?.isPlaying == false) activeRingtone?.play()
                    vibrator?.vibrate(VibrationEffect.createOneShot(700, VibrationEffect.DEFAULT_AMPLITUDE))
                }
                delay(1500)
            }
            phoneAlert(false)
        }
    }

    fun findBand() {
        val id = preferenceID ?: return
        if (!canSync) return
        _context.value = OperationContext.Find
        _progress.value = ""
        if (!canLocate) {
            _progress.value = label("Find not supported", "Bulma desteklenmiyor")
            return
        }
        if (store.hasPendingStop(id)) {
            _locating.value = true
            stopAttempts = 0
            stopAlert()
            return
        }
        store.setPendingStop(id, true)
        _locating.value = true
        stopAttempts = 0
        runCatching {
            send(55, 1, Find.payload(true))
            alertTimerJob?.cancel()
            alertTimerJob = scope.launch {
                delay(5000)
                stopAlert()
            }
        }.onFailure { stopAlert() }
    }

    fun stopAlert() {
        if (!_locating.value || !_ready.value) return
        _context.value = OperationContext.Find
        alertTimerJob?.cancel()
        if (stopAttempts >= 3) {
            _locating.value = false
            _progress.value = label(
                "Stop unconfirmed. Will retry stop on reconnect.",
                "Durdurma doğrulanmadı. Yeniden bağlanınca durdurma tekrar denenecek."
            )
            return
        }
        stopAttempts += 1
        runCatching { send(55, 1, Find.payload(false)) }
        alertTimerJob = scope.launch {
            delay(2000)
            stopAlert()
        }
    }

    // --- Schedule & Operations ---
    fun checkSchedule() {
        if (!_confirmed.value || _needsSetup.value) return
        val pendingPair = pairingProfile
        if (pendingPair != null) {
            if (!canSync || pendingPair.first != preferenceID) return
            pairingProfile = null
            runCatching { pendingPair.second.packet(capabilities = deviceCapabilities) }.getOrNull()?.let { payload ->
                writeSetting(7, 2, payload)
            }
            return
        }
        sendPendingWeatherIssue()
        if (schedule.takeDue(System.currentTimeMillis(), available = true)) {
            pendingSync = true
            requestBandWeather()
        }
        if (pendingSync && canSync) {
            pendingSync = false
            sync()
            return
        }
        if (needsPreferenceSync && canSync) {
            needsPreferenceSync = false
            syncSavedPreferences()
        }
    }

    fun interrupt() {
        activeOperation?.cancel()
        activeOperation = null
        _working.value = false
        _progress.value = ""
        _context.value = OperationContext.Device
    }

    fun runOperation(
        scopeCtx: OperationContext = OperationContext.Device,
        action: suspend (BandSync) -> String,
    ): Job? {
        if (!canSync) return null
        val job = BandSync(this)
        activeOperation = job
        _context.value = scopeCtx
        _working.value = true
        _progress.value = label("Working…", "İşlem sürüyor…")
        return scope.launch {
            val message = try {
                action(job)
            } catch (e: Throwable) {
                job.describe(e)
            }
            if (activeOperation !== job) return@launch
            _progress.value = message
            if (scopeCtx == OperationContext.Sync) {
                _syncStatus.value = message
                onSyncCompleted?.invoke()
            }
            activeOperation = null
            _working.value = false
            _settingsRevision.value += 1
        }
    }

    fun sync(): Job? = runOperation(OperationContext.Sync) { job ->
        var total = 0
        for (category in Category.entries) {
            job.ensureActive()
            _progress.value = category.title
            try {
                val rows = job.download(category)
                job.ensureActive()
                archive.merge(rows)
                total += rows.size
            } catch (_: Throwable) {
                job.ensureActive()
                if (job.partial.isNotEmpty()) {
                    archive.merge(job.partial)
                    total += job.partial.size
                }
            }
        }
        if (_wristSupported.value == null) {
            job.ensureActive()
            _progress.value = label("Checking band features", "Bileklik özellikleri denetleniyor")
            val flags = runCatching { job.deviceCommands() }.getOrNull()
            job.ensureActive()
            _wristSupported.value = flags?.contains(26)
        }
        val id = preferenceID
        if (id != null) {
            job.ensureActive()
            if (needsPreferenceSync) {
                needsPreferenceSync = false
                reapplySavedPreferences(job, id)
            }
            job.ensureActive()
            runCatching { sendZones(store.effectiveZones(id), job, id, custom = null) }
        }
        label("Read", "Okunan") + " · $total"
    }

    suspend fun refresh() {
        if (!canSync) {
            if (!_confirmed.value) _syncStatus.value = label("Connect your band first", "Önce bilekliği bağlayın")
            return
        }
        sync()?.join()
    }

    fun syncSavedPreferences() {
        val id = preferenceID ?: return
        runOperation(OperationContext.Device) { job ->
            reapplySavedPreferences(job, id)
            job.ensureActive()
            runCatching { sendZones(store.effectiveZones(id), job, id, custom = null) }
            label("Settings synced", "Ayarlar eşitlendi")
        }
    }

    private suspend fun reapplySavedPreferences(job: BandSync, id: String) {
        for (item in BandSetting.ALL) {
            val on = store.getSetting(id, item.id) ?: continue
            job.ensureActive()
            runCatching {
                job.require(item.service, byteArrayOf(item.command.toByte()))
                job.ask(item.service, item.command, item.data(on))
            }
            job.ensureActive()
        }
        for (alert in MonitorAlert.entries) {
            val v = store.getAlert(id, alert.command) ?: continue
            job.ensureActive()
            runCatching {
                val data = alert.payload(v)
                job.require(7, byteArrayOf(alert.command.toByte()))
                job.ask(7, alert.command, data)
            }
            job.ensureActive()
        }
        store.getBandGoal(id)?.takeIf { it in 500..50_000 }?.let { goal ->
            job.ensureActive()
            runCatching {
                job.require(7, byteArrayOf(1))
                val field = byteArrayOf(3, 1, 1, 4, 1, 0) + Wire.tlv(5, Wire.big32(goal.toLong()))
                job.ask(7, 1, Wire.tlv(129, Wire.tlv(130, field)))
            }
            job.ensureActive()
        }
    }

    fun applySetting(setting: BandSetting, on: Boolean) = runOperation(OperationContext.Setting(setting.id, on)) { job ->
        job.require(setting.service, byteArrayOf(setting.command.toByte()))
        val f = try {
            job.ask(setting.service, setting.command, setting.data(on))
        } catch (e: SyncFailure.Timeout) {
            if (setting.service == 32 && setting.command == 9) {
                job.ensureActive()
                return@runOperation label(
                    "No confirmation. Check automatic stress on the band.",
                    "Onay gelmedi. Otomatik stresi bileklikten kontrol edin."
                )
            }
            throw e
        }
        preferenceID?.let { store.setSetting(it, setting.id, on) }
        if (f[127] == null) setting.title + " · " + label("Sent to band", "Bilekliğe gönderildi")
        else setting.title + " · " + if (on) label("On", "Açık") else label("Off", "Kapalı")
    }

    fun setMonitorAlert(alert: MonitorAlert, value: Int) = runOperation(OperationContext.Setting("alert.${alert.command}", value != 0)) { job ->
        val data = alert.payload(value)
        job.require(7, byteArrayOf(alert.command.toByte()))
        val reply = job.ask(7, alert.command, data)
        if (reply.isNotEmpty() && Wire.integer(reply[127]) != 100_000) throw BandError.Packet()
        job.ensureActive()
        preferenceID?.let { store.setAlert(it, alert.command, value) }
        alert.title + " · " + alert.display(value) + " · " + label("Sent", "Gönderildi")
    }

    fun writeSetting(service: Int, command: Int, payload: ByteArray) {
        val ctx = when (service) {
            2 -> OperationContext.Notification
            7 -> OperationContext.Profile
            else -> OperationContext.Display
        }
        runOperation(ctx) { job ->
            if (service == 1 && command == 26) {
                if (26 !in job.deviceCommands()) throw BandError.Unsupported()
            } else {
                job.require(service, byteArrayOf(command.toByte()))
            }
            val reply = job.ask(service, command, payload)
            val id = preferenceID
            if (service == 1 && command == 26 && reply[127] != null && id != null) {
                store.setLeftWrist(id, payload.lastOrNull()?.toInt() == 1)
            }
            if (service == 7 && command == 2 && id != null && Wire.integer(reply[127]) == 100_000) {
                store.setProfileSent(id, true)
                if (!store.isZonesCustom(id)) {
                    val age = runCatching { Wire.fields(payload)[3]?.firstOrNull()?.toInt()?.and(0xff) }.getOrNull()
                    if (age != null) {
                        val defaults = Zones.forAge(age)
                        if (runCatching { sendZones(defaults, job, id, custom = false) }.isSuccess) {
                            return@runOperation label("Profile and heart rate zones synced", "Profil ve nabız bölgeleri eşitlendi")
                        }
                    }
                }
            }
            if (service == 7 && command == 1 && id != null) {
                runCatching {
                    val goal = Wire.integer(Wire.fields(Wire.fields(Wire.fields(payload)[129]!!)[130]!!)[5])
                    if (goal != null) store.setBandGoal(id, goal)
                }
            }
            if (reply[127] == null) label("Sent to band", "Bilekliğe gönderildi")
            else label("Confirmed by band", "Bileklik onayladı")
        }
    }

    private suspend fun sendZones(zones: Zones, job: BandSync, id: String?, custom: Boolean?) {
        if (Zones.supportsP2PTrack(deviceCapabilities)) {
            val reply = job.ask(52, 1, zones.p2pTrackPayload())
            if (reply[1]?.contentEquals(byteArrayOf(3)) == true) {
                val code = Wire.integer(reply[8]) ?: 0
                if ((code and 0xff) != 0xca) throw SyncFailure.Declined(code)
            }
        } else {
            val cmds = job.commands(7, byteArrayOf(19, 33))
            val ext = 33 in cmds
            if (!ext && 19 !in cmds) throw BandError.Unsupported()
            val reply = job.ask(7, if (ext) 33 else 19, zones.payload(ext))
            if (reply.isNotEmpty() && Wire.integer(reply[127]) != 100_000) throw BandError.Packet()
        }
        if (id != null) {
            if (custom != null) store.setZonesCustom(id, custom)
            if (custom != false) store.saveZones(id, zones)
        }
    }

    fun applyZones(zones: Zones, custom: Boolean) = runOperation(OperationContext.Zones) { job ->
        sendZones(zones, job, preferenceID, custom)
        label("Heart rate zones updated", "Nabız bölgeleri güncellendi")
    }

    fun syncClock() = runOperation(OperationContext.Clock) { job ->
        job.require(1, byteArrayOf(5))
        val tmp = BandSetup(BandSetup.Mode.ACTIVATE)
        tmp.advance(emptyMap())
        val pkt = tmp.packet() ?: throw BandError.Packet()
        val f = job.ask(1, 5, pkt.third)
        if (f[127] == null) label("Clock sent", "Saat gönderildi") else label("Clock synced", "Saat eşitlendi")
    }

    fun measure(stress: Boolean) = runOperation(OperationContext.Measurement) { job ->
        val kind = if (stress) Metric.STRESS else Metric.PULSE
        val reading = try {
            job.measureReading(stress)
        } catch (e: Throwable) {
            job.ensureActive()
            if (e is SyncFailure.NoSignal || (e is SyncFailure.Declined && e.code == 125002)) {
                return@runOperation label("Please put on your band.", "Lütfen bilekliği takın.")
            }
            val reason = job.describe(e)
            val now = System.currentTimeMillis() / 1000
            val min = now - if (stress) 7L * 86400L else 1800L
            val last = archive.rows.value.lastOrNull { !it.imported && it.kind == kind && it.start in min..now }
            return@runOperation if (last != null) {
                "$reason\n${label("Last saved", "Son kayıt")} · ${kind.display(last.value)}"
            } else reason
        }
        val (value, meanRR) = reading
        val time = System.currentTimeMillis() / 1000
        val id = preferenceID
        if (stress && id != null && store.getSetting(id, "32/9") == true) {
            val payload = BandSetting.stressCalibration(value, meanRR, time)
            runCatching { job.ask(32, 9, payload) }
            job.ensureActive()
        }
        val sample = Sample(kind = kind, start = time, end = time, value = value, details = mapOf(200 to 1))
        archive.merge(listOf(sample))
        job.ensureActive()
        val result = (if (stress) label("Estimated stress", "Tahmini stres") else label("Heart rate", "Nabız")) +
            " · " + kind.display(value)
        onMeasurementSaved?.invoke(sample, result)
        result
    }

    // --- Alarms ---
    fun changeAlarm(change: BandAlarm? = null, delete: Boolean = false) {
        val previous = _alarms.value
        runOperation(OperationContext.Alarms) { job ->
            if (change != null) job.require(8, byteArrayOf(1))
            val rows = job.readAlarms().toMutableList()
            _alarms.value = rows.toList()
            if (change != null) {
                if (previous != rows) {
                    return@runOperation label("Alarms changed. Check again.", "Alarmlar değişti. Tekrar kontrol et.")
                }
                if (change.id == 0) {
                    if (delete) throw BandError.Packet()
                    val nextId = (1..5).firstOrNull { n -> rows.none { it.id == n } } ?: throw BandError.Packet()
                    rows.add(change.copy(id = nextId))
                } else {
                    val idx = rows.indexOfFirst { it.id == change.id }
                    if (idx < 0) throw BandError.Packet()
                    if (delete) {
                        rows.removeAt(idx)
                        for (j in rows.indices) rows[j] = rows[j].copy(id = j + 1)
                    } else {
                        rows[idx] = change
                    }
                }
                rows.sortBy { it.id }
                job.ask(8, 1, BandAlarm.payload(rows))
                job.verifyAlarms(rows)
            }
            label("Alarms", "Alarmlar") + " · ${rows.size}"
        }
    }

    // --- Faces & Gallery ---
    fun readFaces(activate: Face? = null, delete: Boolean = false) = runOperation(OperationContext.Faces) { job ->
        val fresh = job.inventory()
        _faces.value = fresh
        if (activate != null) {
            val current = fresh.firstOrNull { it.id == activate.id }
            if (current == null || current.version != activate.version || current.current || (delete && current.factory)) {
                throw BandError.Packet()
            }
            val payload = activate.activate.copyOf()
            if (delete) payload[payload.lastIndex] = 2
            job.ask(39, 3, payload)
            val updated = job.inventory()
            _faces.value = updated
            val match = updated.firstOrNull { it.id == activate.id }
            if (if (delete) match != null else match?.current != true) throw BandError.Packet()
        }
        label("Watch faces", "Kadranlar") + " · ${_faces.value.size}"
    }

    fun installWatchPackage(pkg: WatchPackage) = runOperation(OperationContext.Faces) { job ->
        job.install(pkg)
        label("Installed and active", "Yüklendi ve etkin")
    }

    fun installGalleryPhoto(photo: GalleryPhoto) = runOperation(OperationContext.Faces) { job ->
        job.installGallery(photo)
        label("Wallpaper uploaded", "Duvar kağıdı yüklendi")
    }

    // --- Band Backup / Restore ---
    fun captureBackup(onSaved: (BandSnapshot) -> Unit) {
        val id = preferenceID ?: return
        runOperation(OperationContext.Backup) { job ->
            val alarmsList = job.readAlarms()
            val inv = job.inventory()
            val switches = HashMap<String, Boolean>()
            for (item in BandSetting.ALL) {
                store.getSetting(id, item.id)?.let { switches[item.id] = it }
            }
            val copy = BandSnapshot(
                dateMillis = System.currentTimeMillis(),
                alarms = alarmsList,
                face = inv.firstOrNull { it.current }?.id,
                faceTitle = inv.firstOrNull { it.current }?.displayName,
                switches = switches,
                goal = store.getBandGoal(id),
                zones = store.savedZones(id),
            )
            store.saveSnapshot(id, copy)
            onSaved(copy)
            label("Backup saved", "Yedek kaydedildi")
        }
    }

    fun restoreBackup(snapshot: BandSnapshot) = runOperation(OperationContext.Backup) { job ->
        val failed = ArrayList<String>()
        runCatching {
            val latest = job.readAlarms()
            val updated = snapshot.addingMissing(latest)
            if (latest != updated) {
                job.require(8, byteArrayOf(1))
                job.ask(8, 1, BandAlarm.payload(updated))
                job.verifyAlarms(updated)
            }
        }.onFailure { failed.add(label("Alarms", "Alarmlar")) }

        for (item in BandSetting.ALL) {
            val on = snapshot.switches[item.id] ?: continue
            runCatching {
                job.require(item.service, byteArrayOf(item.command.toByte()))
                val res = job.ask(item.service, item.command, item.data(on))
                if (res[127] == null) throw BandError.Packet()
                preferenceID?.let { store.setSetting(it, item.id, on) }
            }.onFailure { failed.add(item.title) }
        }
        snapshot.goal?.takeIf { it in 500..50_000 }?.let { n ->
            runCatching {
                job.require(7, byteArrayOf(1))
                val field = byteArrayOf(3, 1, 1, 4, 1, 0) + Wire.tlv(5, Wire.big32(n.toLong()))
                if (job.ask(7, 1, Wire.tlv(129, Wire.tlv(130, field)))[127] == null) throw BandError.Packet()
                store.stepGoal = n
            }.onFailure { failed.add(label("Goal", "Hedef")) }
        }
        snapshot.zones?.let { z ->
            runCatching { sendZones(z, job, preferenceID, custom = true) }
                .onFailure { failed.add(label("Zones", "Bölgeler")) }
        }
        snapshot.face?.let { name ->
            runCatching {
                val list = job.inventory()
                val face = list.firstOrNull { it.id == name } ?: throw BandError.Packet()
                if (!face.current) {
                    job.ask(39, 3, face.activate)
                    val updated = job.inventory()
                    _faces.value = updated
                    if (updated.none { it.id == name && it.current }) throw BandError.Packet()
                }
            }.onFailure { failed.add(label("Watch face", "Kadran")) }
        }
        if (failed.isEmpty()) label("Restored", "Geri yüklendi")
        else label("Not confirmed", "Doğrulanamadı") + " · " + failed.joinToString(", ")
    }

    // --- Weather ---
    fun setWeatherReports(enabled: Boolean) {
        if (_weatherReports.value == enabled) return
        _weatherReports.value = enabled
        store.weatherReportsEnabled = enabled
        stopPCWeather()
        pendingWeatherIssue = null
        lastWeatherRequestMs = null
        _weatherNote.value = ""
        if (enabled) {
            refreshWeather(send = _confirmed.value)
        } else if (_confirmed.value) {
            queueWeatherIssue(WeatherIssue.DISABLED)
        }
    }

    private fun queueWeatherIssue(issue: WeatherIssue) {
        if (!_confirmed.value || _needsSetup.value) return
        pendingWeatherIssue = issue
        sendPendingWeatherIssue()
    }

    private fun sendPendingWeatherIssue() {
        val issue = pendingWeatherIssue ?: return
        if (!canSync) return
        pendingWeatherIssue = null
        runOperation(OperationContext.Weather) { job ->
            job.require(15, byteArrayOf(12))
            job.ask(15, 12, issue.payload)
            if (issue == WeatherIssue.DISABLED) label("Weather reports off", "Hava raporları kapalı")
            else label("Weather unavailable · band notified", "Hava alınamadı · bilekliğe bildirildi")
        }
    }

    private fun requestBandWeather(fromBand: Boolean = false) {
        if (!_weatherReports.value) {
            if (fromBand) queueWeatherIssue(WeatherIssue.DISABLED)
            return
        }
        if (_weatherBusy.value) {
            weatherRequested = true
            return
        }
        val now = SystemClock.elapsedRealtime()
        if (!fromBand && lastWeatherRequestMs != null && now - lastWeatherRequestMs!! < 30_000L) return
        lastWeatherRequestMs = now
        refreshWeather(send = true)
    }

    fun stopPCWeather() {
        weatherJob?.cancel()
        weatherJob = null
        _weatherBusy.value = false
        weatherRequested = false
        if (_working.value && _context.value == OperationContext.Weather) interrupt()
    }

    fun refreshWeather(selection: City? = null, send: Boolean) {
        if (!_weatherReports.value) {
            _weatherNote.value = label("Weather reports off", "Hava raporları kapalı")
            return
        }
        pendingWeatherIssue = null
        val fixed = store.fixedWeather
        if (fixed && selection != null) store.saveChosenCity(selection)
        weatherJob?.cancel()
        if (_working.value && _context.value == OperationContext.Weather) interrupt()
        weatherRequested = send || weatherRequested
        _weatherBusy.value = true
        _weatherNote.value = ""
        val source = preferenceID

        weatherJob = scope.launch {
            try {
                val city: City
                var locTime: Long? = null
                if (fixed) {
                    city = store.chosenCity() ?: run {
                        _weatherNote.value = label("Choose a city.", "Bir şehir seçin.")
                        if (weatherRequested && source != null && preferenceID == source) queueWeatherIssue(WeatherIssue.LOCATION)
                        return@launch
                    }
                } else {
                    val fix = recorder.currentLocation()
                    if (fix != null) {
                        locTime = fix.time
                        val prev = store.currentWeather()?.city
                        val base = City.nearby(fix.latitude, fix.longitude)
                        val fallback = if (prev?.matches(base) == true) prev.name else null
                        city = WeatherApi.reverseGeocode(context, fix.latitude, fix.longitude, fallback)
                    } else {
                        val cached = store.currentWeather()
                        if (cached != null && cached.city.id == -1 && cached.locationTimeMillis != null &&
                            City.canReuseLocation(cached.locationTimeMillis, System.currentTimeMillis())
                        ) {
                            city = cached.city
                            locTime = cached.locationTimeMillis
                            _weatherNote.value = label("Forecast for last known location.", "Son bilinen konum için tahmin.")
                        } else {
                            _weatherNote.value = label(
                                "Location unavailable. Allow location access or choose a fixed city.",
                                "Konum alınamadı. Konum izni verin veya sabit şehir seçin."
                            )
                            if (weatherRequested && source != null && preferenceID == source) queueWeatherIssue(WeatherIssue.LOCATION)
                            return@launch
                        }
                    }
                }

                var updateSec: Long? = null
                val item = try {
                    val fresh = WeatherApi.fetch(city).copy(locationTimeMillis = locTime)
                    store.saveWeather(fresh, fixed)
                    _weatherRevision.value += 1
                    updateSec = System.currentTimeMillis() / 1000
                    fresh
                } catch (_: Throwable) {
                    val cached = store.currentWeather()
                    if (weatherRequested && cached != null && cached.city.matches(city) && cached.fresh) {
                        _weatherNote.value = label("Using the last saved forecast.", "Son kaydedilen tahmin kullanılıyor.")
                        cached
                    } else {
                        _weatherNote.value = label("Weather unavailable. Check your connection.", "Hava durumu alınamadı. Bağlantınızı kontrol edin.")
                        if (weatherRequested && source != null && preferenceID == source) queueWeatherIssue(WeatherIssue.NETWORK)
                        return@launch
                    }
                }

                if (!weatherRequested || source == null || preferenceID != source) return@launch
                while (!canSync) {
                    if (!isActive || !_confirmed.value || preferenceID != source) return@launch
                    delay(250)
                }
                if (!item.fresh) return@launch
                weatherRequested = false
                pushWeatherToBand(item.forecast, item.city, item.marine, updateSec)?.join()
            } finally {
                _weatherBusy.value = false
                weatherRequested = false
                weatherJob = null
                checkSchedule()
            }
        }
    }

    fun pushWeatherToBand(
        forecast: Forecast,
        city: City,
        marine: MarineReport? = null,
        updatedAt: Long? = null,
    ): Job? = runOperation(OperationContext.Weather) { job ->
        _weatherPacketDetails.value = ""
        val firstForecast = weatherCommands == null
        val ids = weatherCommands ?: run {
            val discovered = job.commands(15, byteArrayOf(1, 2, 5, 6, 8, 9, 10, 11))
            job.ensureActive()
            if (1 !in discovered || 2 !in discovered) throw BandError.Unsupported()
            discovered
        }
        val query = byteArrayOf(1, 0)
        suspend fun exchange(command: Int, data: ByteArray): Map<Int, ByteArray> {
            val f = job.ask(15, command, data)
            job.ensureActive()
            _weatherPacketDetails.value += "0F/%02X · %d B\n".format(command, data.size)
            return f
        }
        _progress.value = city.name + " · " + label("Sending", "Gönderiliyor")
        if (firstForecast) {
            val initSteps = if (5 in ids) listOf(9 to 3, 5 to 0) else listOf(9 to 3)
            for ((c, v) in initSteps) {
                if (runCatching { exchange(c, byteArrayOf(1, 1, v.toByte())) }.isFailure) {
                    job.ensureActive()
                    _weatherPacketDetails.value += "0F/%02X · —\n".format(c)
                }
            }
            weatherCommands = ids
        }
        val basicFields = exchange(2, query)
        val basic = Wire.integer(basicFields[1]) ?: throw BandError.Packet()
        val ext = if (6 in ids) Wire.integer(exchange(6, query)[1]) ?: 0 else 0
        val sky = if (10 in ids) {
            runCatching { Wire.integer(exchange(10, query)[1]) }.getOrNull()
        } else null

        val current = forecast.currentPacket(city.name, basic, ext, deviceCapabilities, updatedAt)
        exchange(1, current)
        // Send 18/07 coordinates right after 0F/01 for band lunar/location context
        gpsSetup.update(location = city.latitude to city.longitude)?.let {
            runCatching { send(0x18, 7, it) }
        }
        if (8 !in ids) {
            return@runOperation city.name + " · " + label("Current weather sent", "Güncel hava gönderildi")
        }
        val future = forecast.forecastPacket(basic, ext, sky ?: 0, deviceCapabilities, city)
        exchange(8, future)
        if (11 in ids) {
            val tideStart = (forecast.daily.time.firstOrNull() ?: forecast.current.time) - 86400L
            val tides = marine?.tidePacket(city.name, city, tideStart, days = 8) ?: byteArrayOf(0x81.toByte(), 0)
            if (runCatching { exchange(11, tides) }.isFailure) {
                job.ensureActive()
                _weatherPacketDetails.value += "0F/0B · —\n"
            }
        }
        city.name + " · " + label("Forecast sent", "Tahmin gönderildi")
    }

    // --- Inner BandSync class (serialized 1-at-a-time exchange) ---
    inner class BandSync(private val band: DirectBand) {
        private var expected: Pair<Int, Int>? = null
        private val buffered = ArrayDeque<Pair<Int, ByteArray>>()
        private var waiting: CompletableDeferred<ByteArray>? = null
        private var cancelled = false
        private var streamError: Throwable? = null
        private var measuring = false
        private var uploading = false
        private var clearBlocks = false
        private var blockTimeoutMs = 12_000L
        val partial = ArrayList<Sample>()

        fun describe(error: Throwable): String {
            val stage = expected?.let { " · %02X/%02X".format(it.first, it.second) } ?: ""
            val reason = when (error) {
                is SyncFailure.Timeout -> label("Timed out", "Zaman aşımı")
                is SyncFailure.NoSignal -> label("No usable signal. Keep your wrist still.", "Geçerli sinyal yok. Bileğini sabit tut.")
                is SyncFailure.Declined -> (if (error.code == 125002) label("No signal", "Sinyal yok") else label("Declined", "Reddedildi")) +
                    " · %08X".format(error.code)
                is BandError.Unsupported -> label("Not supported", "Desteklenmiyor")
                is BandError.Packet -> label("Unexpected reply", "Beklenmeyen yanıt")
                is CancellationException -> label("Interrupted", "Kesildi")
                else -> return label("Could not complete operation", "İşlem tamamlanamadı")
            }
            return reason + stage
        }

        fun expects(service: Int, command: Int): Boolean {
            if (uploading) {
                return (service == 40 && command in 1..8) || (service == 39 && (command == 5 || command == 9))
            }
            val exp = expected ?: return false
            if (exp.first != service) return false
            return (measuring && service == 25 && command == 1) || exp.second == command ||
                (service == 44 && exp.second == 1 && command == 7)
        }

        fun receive(cmd: Int, data: ByteArray) {
            if (uploading) {
                val packet = byteArrayOf(cmd.toByte()) + data
                val w = waiting
                if (w != null) {
                    waiting = null
                    w.complete(packet)
                } else if (buffered.size < 32) {
                    buffered.addLast(0 to packet)
                } else {
                    cancel()
                }
                return
            }
            if (measuring && cmd == 1) {
                val code = runCatching { Wire.integer(Wire.fields(data)[127]) }.getOrNull()
                if (code != null && code != 100_000) reject(SyncFailure.Declined(code))
                return
            }
            val w = waiting
            if (w != null && expected?.second == cmd) {
                waiting = null
                w.complete(data)
            } else if (buffered.size < 512) {
                buffered.addLast(cmd to data)
            } else {
                cancel()
            }
        }

        fun reject(error: Throwable = BandError.Packet()) {
            if (measuring) streamError = error
            waiting?.completeExceptionally(error)
            waiting = null
        }

        fun cancel() {
            stopMeasurement()
            cancelled = true
            reject(CancellationException())
        }

        fun ensureActive() {
            if (cancelled || band.activeOperation !== this || !band._ready.value) throw CancellationException()
        }

        private suspend fun read(service: Int, cmd: Int, timeoutMs: Long? = null): ByteArray {
            ensureActive()
            if (measuring && streamError != null) throw streamError!!
            expected = service to cmd
            if (uploading && buffered.isNotEmpty()) return buffered.removeFirst().second
            val idx = buffered.indexOfFirst { it.first == cmd }
            if (idx >= 0) {
                val item = buffered.elementAt(idx)
                buffered.removeAt(idx)
                return item.second
            }
            val deferred = CompletableDeferred<ByteArray>()
            waiting = deferred
            val limit = timeoutMs ?: if (uploading) (if (cmd == 255) 6_000L else 30_000L) else if (cmd == 7) 30_000L else 12_000L
            return try {
                withTimeout(limit) { deferred.await() }
            } catch (_: kotlinx.coroutines.TimeoutCancellationException) {
                if (waiting === deferred) waiting = null
                throw SyncFailure.Timeout()
            }
        }

        suspend fun ask(service: Int, cmd: Int, bytes: ByteArray): Map<Int, ByteArray> {
            ensureActive()
            buffered.clear()
            expected = service to cmd
            band.send(service, cmd, bytes)
            val raw = read(service, cmd, timeoutMs = if (service == 32 && cmd == 9) 3_000L else null)
            val fields = Wire.fields(raw)
            ensureActive()
            val code = Wire.integer(fields[127])
            if (fields[127] != null && code != 100_000) {
                if (service == 39 && (cmd == 3 || cmd == 8) && code == 0) return fields
                if (service == 15 && cmd == 9 && code == 0x186a3) return fields
                if (service == 44 && cmd == 1 && code == 0x23281) return fields
                throw SyncFailure.Declined(code ?: 0)
            }
            return fields
        }

        suspend fun require(service: Int, ids: ByteArray) {
            val candidates = when (service) {
                1 -> byteArrayOf(4, 5, 9, 10, 11, 12, 26, 27, 55)
                7 -> byteArrayOf(1, 2, 7, 19, 22, 23, 33, 36)
                2 -> byteArrayOf(1, 8)
                else -> ids
            }
            val query = if (ids.all { it in candidates }) candidates else ids
            val supported = commands(service, query)
            if (!ids.all { (it.toInt() and 0xff) in supported }) throw BandError.Unsupported()
        }

        suspend fun deviceCommands(): Set<Int> = commands(1, byteArrayOf(4, 9, 10, 11, 12, 26, 27, 55))

        suspend fun commands(service: Int, ids: ByteArray): Set<Int> {
            val f = ask(1, 3, Wire.tlv(129, byteArrayOf(2, 1, service.toByte()) + Wire.tlv(3, ids)))
            var matched = false
            for ((tag, value) in Wire.entries(f[129] ?: ByteArray(0))) {
                if (tag == 2) matched = value.firstOrNull()?.toInt()?.and(0xff) == service
                if (tag == 4 && matched) {
                    val out = HashSet<Int>()
                    for (i in 0 until minOf(ids.size, value.size)) {
                        if (value[i].toInt() != 0) out.add(ids[i].toInt() and 0xff)
                    }
                    return out
                }
            }
            throw BandError.Unsupported()
        }

        suspend fun download(category: Category): List<Sample> {
            partial.clear()
            val end = System.currentTimeMillis() / 1000
            val days = when (category) {
                Category.WORKOUTS -> 30L
                Category.SLEEP -> 2L
                Category.ACTIVITY -> 1L
                else -> 7L
            }
            val start = end - days * 86400L
            val a = Wire.big32(start)
            val b = Wire.big32(end)
            val interval = Wire.tlv(3, a) + Wire.tlv(4, b)
            when (category) {
                Category.ACTIVITY -> {
                    val day = BandDay(start, end)
                    try {
                        while (true) {
                            val req = day.request ?: break
                            val response = ask(req.first, req.second, req.third)
                            day.accept(response)
                        }
                    } catch (e: Throwable) {
                        partial.addAll(day.samples)
                        throw e
                    }
                    return day.samples
                }
                Category.SLEEP -> {
                    require(7, byteArrayOf(12, 13))
                    val reply = ask(7, 12, byteArrayOf(129.toByte(), 0) + interval)
                    val info = reply[129]?.let { Wire.fields(it) } ?: reply
                    if (info[2] == null && (reply.isEmpty() || reply[127] != null || reply[129]?.isEmpty() == true)) {
                        return emptyList()
                    }
                    val count = Wire.integer(info[2]) ?: throw BandError.Packet()
                    if (count > 144) throw BandError.Packet()
                    for (i in 0 until count) {
                        val f = ask(7, 13, Wire.tlv(129, Wire.tlv(2, Wire.big16(i))))
                        partial.addAll(HealthDecoder.sleep(f[129] ?: ByteArray(0), i, start..end))
                    }
                }
                Category.WORKOUTS -> {
                    require(23, byteArrayOf(7, 8))
                    val response = ask(23, 7, Wire.tlv(129, interval))
                    if (response.isEmpty() || (response[129] == null && response[127] != null)) return emptyList()
                    val ids = when {
                        response[129] != null -> HealthDecoder.workoutIDs(response[129]!!)
                        response[2]?.isEmpty() == true || Wire.integer(response[2]) == 0 -> emptyList()
                        else -> throw BandError.Packet()
                    }
                    for (id in ids) {
                        val f = ask(23, 8, Wire.tlv(129, Wire.tlv(2, Wire.big16(id))))
                        f[129]?.let { partial.add(HealthDecoder.workout(it)) }
                    }
                }
                Category.STRESS, Category.TRUE_SLEEP -> {
                    val stress = category == Category.STRESS
                    if (!stress) {
                        val flags = ask(1, 49, byteArrayOf(1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0))
                        if (((flags[2]?.firstOrNull()?.toInt() ?: 0) and 2) == 0) throw BandError.Unsupported()
                    }
                    ask(1, 53, byteArrayOf(1, 1, 1))
                    val raw = downloadFile(stress, a, b)
                    return HealthDecoder.file(raw, stress, start..end)
                }
            }
            return partial.toList()
        }

        private suspend fun downloadFile(stress: Boolean, a: ByteArray, b: ByteArray): ByteArray {
            val name = (if (stress) "rrisqi_data.bin" else "sequence_data").toByteArray(Charsets.UTF_8)
            val type: Byte = if (stress) 16 else 22
            val dictionary = Wire.big32(700_013L)
            var initData = Wire.tlv(1, name) + byteArrayOf(2, 1, type) + Wire.tlv(5, a) + Wire.tlv(6, b)
            if (!stress) initData += Wire.tlv(12, dictionary)
            var meta = ask(44, 1, initData)
            if (Wire.integer(meta[127]) == 0x23281) return ByteArray(0)
            val incoming = meta[3] == null && meta[127] != null
            if (incoming) meta = Wire.fields(read(44, 7))
            ensureActive()
            val id = meta[3]?.firstOrNull()?.toInt()?.and(0xff) ?: throw BandError.Packet()
            val size = Wire.integer(meta[4]) ?: throw BandError.Packet()
            if (size < 0 || size > 8_388_608) throw BandError.Packet()
            if (incoming) {
                var ack = Wire.tlv(1, meta[1] ?: name) + byteArrayOf(2, 1, type, 3, 1, id.toByte()) +
                    Wire.tlv(4, Wire.big32(size.toLong()))
                for (tag in intArrayOf(8, 9, 10, 11)) {
                    meta[tag]?.let { ack += Wire.tlv(tag, it) }
                }
                band.send(44, 7, ack + byteArrayOf(13, 1, 0))
            }
            val out = java.io.ByteArrayOutputStream(size)
            try {
                if (size > 0) {
                    val info = ask(44, 3, byteArrayOf(1, 1, id.toByte(), 2, 0, 3, 0, 4, 0, 5, 0))
                    val limit = (Wire.integer(info[4]) ?: 4096).coerceIn(1, 4096)
                    blockTimeoutMs = maxOf(8, info[2]?.firstOrNull()?.toInt()?.and(0xff) ?: 12) * 1000L
                    clearBlocks = (info[5]?.firstOrNull()?.toInt() ?: 0) != 0
                    while (out.size() < size) {
                        val length = minOf(size - out.size(), limit)
                        val window = DownloadWindow(id, out.size(), length)
                        var req = byteArrayOf(1, 1, id.toByte()) +
                            Wire.tlv(2, Wire.big32(out.size().toLong())) +
                            Wire.tlv(3, Wire.big32(length.toLong()))
                        if (!stress) req += Wire.tlv(4, dictionary)
                        expected = 44 to 5
                        band.send(44, 4, req, clear = clearBlocks)
                        val deadline = SystemClock.elapsedRealtime() + blockTimeoutMs
                        while (window.remaining > 0) {
                            val left = deadline - SystemClock.elapsedRealtime()
                            if (left <= 0) throw SyncFailure.Timeout()
                            val block = read(44, 5, timeoutMs = left)
                            ensureActive()
                            if ((block.firstOrNull()?.toInt()?.and(0xff)) != id) continue
                            window.add(block)
                        }
                        out.write(window.complete ?: throw BandError.Packet())
                    }
                }
                band.send(44, 6, byteArrayOf(1, 1, id.toByte(), 2, 1, 1))
                return out.toByteArray()
            } finally {
                clearBlocks = false
            }
        }

        private fun stopMeasurement() {
            if (!measuring) return
            measuring = false
            if (band.activeOperation === this && band._ready.value) {
                runCatching { band.send(25, 1, byteArrayOf(1, 1, 4)) }
            }
        }

        suspend fun measureReading(stress: Boolean): Pair<Int, Float?> {
            require(25, byteArrayOf(1))
            val end = SystemClock.elapsedRealtime() + if (stress) 65_000L else 60_000L
            try {
                for (attempt in 0..1) {
                    ensureActive()
                    buffered.clear()
                    streamError = null
                    measuring = true
                    expected = 25 to 5
                    band._progress.value = if (attempt == 0) {
                        label("Measuring · keep still", "Ölçülüyor · sabit dur")
                    } else {
                        label("No packets · retrying once", "Paket gelmedi · tekrar deneniyor")
                    }
                    band.send(25, 1, byteArrayOf(1, 1, 3))
                    val reading = LiveReading()
                    var received = false
                    val first = SystemClock.elapsedRealtime() + 15_000L
                    while (SystemClock.elapsedRealtime() < end) {
                        val left = (if (received) end else minOf(end, first)) - SystemClock.elapsedRealtime()
                        if (left <= 0) break
                        val data = try {
                            read(25, 5, timeoutMs = left)
                        } catch (_: SyncFailure.Timeout) {
                            if (!received && attempt == 0) break
                            throw SyncFailure.NoSignal()
                        }
                        ensureActive()
                        streamError?.let { throw it }
                        received = true
                        val fields = Wire.fields(data)
                        val code = Wire.integer(fields[127])
                        if (code != null && code != 100_000) throw SyncFailure.Declined(code)
                        reading.append(fields)
                        band._progress.value = label("Valid beats", "Geçerli atım") +
                            " · ${reading.intervals.size}" + if (stress) " / 40+" else " / 20+"
                        if (stress) {
                            reading.stressMetrics()?.let { return it }
                        } else {
                            reading.result(false)?.let { return it to null }
                        }
                    }
                    if (received || attempt > 0) throw SyncFailure.NoSignal()
                    stopMeasurement()
                    expected = null
                    delay(1000)
                }
                throw SyncFailure.NoSignal()
            } finally {
                stopMeasurement()
            }
        }

        suspend fun readAlarms(): List<BandAlarm> {
            val f = ask(8, 3, byteArrayOf(1, 0))
            if (f[129] == null && f[127] == null) throw BandError.Packet()
            return BandAlarm.list(f[129] ?: ByteArray(0))
        }

        suspend fun verifyAlarms(rows: List<BandAlarm>) {
            for (ms in longArrayOf(0, 300, 600, 1200)) {
                if (ms > 0) delay(ms)
                ensureActive()
                val actual = readAlarms()
                band._alarms.value = actual
                if (actual.size == rows.size && actual.zip(rows).all { (a, b) ->
                        a.id == b.id && a.enabled == b.enabled && a.hour == b.hour && a.minute == b.minute &&
                            (a.days and 127) == (b.days and 127) && a.name.trim() == b.name.trim()
                    }
                ) return
            }
            throw BandError.Packet()
        }

        suspend fun inventory(): List<Face> {
            val response = ask(39, 2, byteArrayOf(1, 0, 6, 1, 3))
            val list = response[129] ?: throw BandError.Packet()
            val faces = Face.list(list)
            val req = Face.namesRequest(faces)
            if (req != null) {
                val entries = runCatching { ask(39, 6, req)[130] }.getOrNull()
                if (entries != null) {
                    runCatching { Face.named(faces, entries) }.getOrNull()?.let { return it }
                }
            }
            ensureActive()
            return faces
        }

        suspend fun install(pkg: WatchPackage) {
            val params = ask(39, 1, byteArrayOf(1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 14, 0, 15, 0))
            if (Wire.integer(params[2]) != 194 || Wire.integer(params[3]) != 368 || (Wire.integer(params[4]) ?: 0) <= 0) {
                throw BandError.Unsupported()
            }
            band._faces.value = inventory()
            if (band._faces.value.isEmpty()) throw BandError.Packet()
            var id: String
            do {
                id = "2%08d".format(Random.nextInt(0, 100_000_000))
            } while (band._faces.value.any { it.id.substringBefore("_") == id })
            val state = FaceTransfer(id.toByteArray(Charsets.UTF_8), pkg.data)
            uploading = true
            try {
                buffered.clear()
                band.send(40, 2, state.info)
                val deadline = SystemClock.elapsedRealtime() + 600_000L
                while (true) {
                    val packet = try {
                        read(40, if (state.completed) 255 else 0)
                    } catch (e: Throwable) {
                        ensureActive()
                        if (state.completed) break
                        throw e
                    }
                    ensureActive()
                    if (packet.isEmpty() || SystemClock.elapsedRealtime() >= deadline) throw BandError.Packet()
                    val cmd = packet[0].toInt() and 0xff
                    val replies = state.handle(cmd, Wire.fields(packet.copyOfRange(1, packet.size)))
                    for (payload in replies) {
                        while (band.congested) {
                            delay(20)
                            ensureActive()
                            if (SystemClock.elapsedRealtime() >= deadline) throw BandError.Packet()
                        }
                        if (cmd == 255) band.send(39, 5, payload)
                        else band.send(40, if (cmd == 5) 6 else cmd, payload, clear = cmd == 5 && state.clear)
                    }
                    band._progress.value = label("Uploading", "Yükleniyor") + " · ${state.sent * 98 / maxOf(1, state.data.size)}%"
                    if (cmd == 255) break
                }
            } finally {
                uploading = false
            }
            var activated = false
            for (ms in longArrayOf(300, 800, 1500, 2000)) {
                delay(ms)
                band._faces.value = inventory()
                val face = band._faces.value.firstOrNull { !it.factory && it.id.substringBefore("_") == id }
                if (face != null) {
                    if (face.current) return
                    if (!activated) {
                        ask(39, 3, face.activate)
                        activated = true
                    }
                }
            }
            throw BandError.Packet()
        }

        suspend fun installGallery(photo: GalleryPhoto, fileName: String? = null) {
            val queryFields = ask(39, 8, byteArrayOf(1, 0, 2, 0, 3, 0, 4, 0, 8, 0, 9, 0))
            val info = GalleryAlbumInfo.parse(queryFields)
            val baseIndex = info.backgrounds.firstOrNull()?.let { if (it.index == 0) 0 else 1 } ?: 1
            val targetName = fileName ?: "bg_%08x.png".format(Random.nextInt())
            val first = info.backgrounds.firstOrNull()
            val entry = GalleryBackgroundEntry(
                index = baseIndex,
                name = targetName,
                portPositionIndex = first?.portPositionIndex ?: 0xff,
                portraitMode = first?.portraitMode ?: 0xff,
                timeStyleIndex = first?.timeStyleIndex ?: 0xff,
                timeColor = first?.timeColor ?: "",
                backgroundColor = first?.backgroundColor ?: "",
                timeSizeIndex = first?.timeSizeIndex ?: 0xff,
            )
            val updatedInfo = info.copy(backgrounds = listOf(entry))
            uploading = true
            try {
                buffered.clear()
                band.send(39, 9, updatedInfo.encode())
                val deadline = SystemClock.elapsedRealtime() + 600_000L
                var needTransfer: Int? = null
                var queuedRequest: ByteArray? = null
                while (needTransfer == null) {
                    val packet = read(39, 254, timeoutMs = 20_000L)
                    ensureActive()
                    if (packet.isEmpty() || SystemClock.elapsedRealtime() >= deadline) throw BandError.Packet()
                    val cmd = packet[0].toInt() and 0xff
                    if (cmd == 254) {
                        val fields = Wire.fields(packet.copyOfRange(1, packet.size))
                        val code = Wire.integer(fields[0x7f])
                        if (code != null && code != 0 && code != 100_000) throw SyncFailure.Declined(code)
                        needTransfer = Wire.integer(fields[8]) ?: 0
                    } else if (cmd == 1) {
                        queuedRequest = packet
                    }
                }
                val remaining = needTransfer ?: 0
                if (remaining == 0) {
                    band._progress.value = label("Uploading", "Yükleniyor") + " · 100%"
                    return
                }
                repeat(remaining) {
                    val reqPacket = queuedRequest?.also { queuedRequest = null } ?: run {
                        var found: ByteArray? = null
                        while (found == null) {
                            val packet = read(40, 1, timeoutMs = 25_000L)
                            ensureActive()
                            if (packet.isEmpty() || SystemClock.elapsedRealtime() >= deadline) throw BandError.Packet()
                            if ((packet[0].toInt() and 0xff) == 1) found = packet
                        }
                        found!!
                    }
                    val fields = Wire.fields(reqPacket.copyOfRange(1, reqPacket.size))
                    val reqNameBytes = fields[1]?.takeIf { it.isNotEmpty() } ?: throw BandError.Packet()
                    val reqType = fields[2]?.lastOrNull()?.toInt()?.and(0xff) ?: 3
                    val reqFormat = fields[5]?.lastOrNull()?.toInt()?.and(0xff)
                    var ack = Wire.tlv(1, reqNameBytes) + Wire.tlv(2, byteArrayOf(reqType.toByte()))
                    if (reqFormat != null) ack += Wire.tlv(5, byteArrayOf(reqFormat.toByte()))
                    ack += Wire.ok
                    band.send(40, 1, ack)

                    val usePng = reqFormat == 1 || (reqFormat == null && info.imageType != 2)
                    val payload = if (usePng) photo.png else photo.encodeBin(info.imageOption)
                    val transfer = GalleryFileTransfer(reqNameBytes, reqType, payload)
                    band.send(40, 2, transfer.info)
                    while (!transfer.completed) {
                        val packet = read(40, 0)
                        ensureActive()
                        if (packet.isEmpty() || SystemClock.elapsedRealtime() >= deadline) throw BandError.Packet()
                        val cmd = packet[0].toInt() and 0xff
                        if (cmd == 254 || cmd == 255) continue
                        expected = 40 to cmd
                        val replies = transfer.handle(cmd, Wire.fields(packet.copyOfRange(1, packet.size)))
                        for (chunk in replies) {
                            while (band.congested) {
                                delay(20)
                                ensureActive()
                                if (SystemClock.elapsedRealtime() >= deadline) throw BandError.Packet()
                            }
                            band.send(40, if (cmd == 5) 6 else cmd, chunk, clear = cmd == 5 && transfer.clear)
                        }
                        val pct = transfer.sent * 98 / maxOf(1, transfer.data.size)
                        band._progress.value = label("Uploading", "Yükleniyor") + " · $pct%"
                    }
                }
                band._progress.value = label("Uploading", "Yükleniyor") + " · 100%"
            } finally {
                uploading = false
            }
        }
    }
}
