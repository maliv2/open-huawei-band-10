package com.mali.openhuaweiband10.ble

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.Looper
import androidx.core.content.ContextCompat
import com.mali.openhuaweiband10.health.Packets
import com.mali.openhuaweiband10.health.RouteBuffer
import com.mali.openhuaweiband10.protocol.BandCapture
import com.mali.openhuaweiband10.storage.SecureStore
import com.mali.openhuaweiband10.storage.label
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File
import java.io.RandomAccessFile
import kotlin.math.abs

enum class WorkoutLocationAccess {
    UNKNOWN, BLOCKED, APPROXIMATE, WHEN_IN_USE, ALWAYS;

    val title: String
        get() = when (this) {
            UNKNOWN -> label("Not requested", "İstenmedi")
            BLOCKED -> label("Unavailable", "İzin yok")
            APPROXIMATE -> label("Precise Location off", "Tam Konum kapalı")
            WHEN_IN_USE -> label("While Using the App", "Kullanırken")
            ALWAYS -> label("Always · Precise", "Her Zaman · Tam")
        }
}

class RouteRecorder(
    private val context: Context,
    private val store: SecureStore,
) : LocationListener {

    private val locationManager = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
    val file: File = File(context.filesDir, "route.bin")

    private val _access = MutableStateFlow(WorkoutLocationAccess.UNKNOWN)
    val access: StateFlow<WorkoutLocationAccess> = _access.asStateFlow()

    private val _running = MutableStateFlow(false)
    val running: StateFlow<Boolean> = _running.asStateFlow()

    private val _count = MutableStateFlow(0)
    val count: StateFlow<Int> = _count.asStateFlow()

    private val _error = MutableStateFlow("")
    val error: StateFlow<String> = _error.asStateFlow()

    var starts: MutableList<Int> = store.getWorkoutStarts().toMutableList()
        private set
    var breaks: MutableList<Int> = store.getRouteBreaks().toMutableList()
        private set

    var onFix: ((Location) -> Unit)? = null
    var onRecording: ((Boolean) -> Unit)? = null

    private var buffer = RouteBuffer()
    private var newRoute = true
    private var startMillis: Long? = null
    private var lastLocation: Location? = null
    private var lastGpsFixMs: Long = 0L
    private var updating = false

    init {
        if (!file.exists()) {
            runCatching { file.createNewFile() }
        }
        _count.value = (file.length() / 12L).toInt()
        refreshAccess()
    }

    fun refreshAccess() {
        val fine = ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        val coarse = ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED
        val bg = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_BACKGROUND_LOCATION) == PackageManager.PERMISSION_GRANTED
        } else true
        _access.value = when {
            fine && bg -> WorkoutLocationAccess.ALWAYS
            fine -> WorkoutLocationAccess.WHEN_IN_USE
            coarse -> WorkoutLocationAccess.APPROXIMATE
            else -> WorkoutLocationAccess.BLOCKED
        }
    }

    fun clear() {
        if (_running.value) return
        runCatching {
            file.writeBytes(ByteArray(0))
            starts.clear()
            breaks.clear()
            store.setWorkoutStarts(emptyList())
            store.setRouteBreaks(emptyList())
            _count.value = 0
        }.onFailure { _error.value = it.localizedMessage ?: "Error" }
    }

    fun follow(state: BandCapture) {
        val want = state == BandCapture.ACTIVE
        if (want != _running.value) toggle()
    }

    private fun persist(bytes: ByteArray) {
        if (bytes.isEmpty()) return
        RandomAccessFile(file, "rw").use { raf ->
            val offset = raf.length()
            raf.seek(offset)
            if (newRoute) {
                if (starts.lastOrNull() != _count.value) starts.add(_count.value)
                store.setWorkoutStarts(starts)
                newRoute = false
            }
            raf.write(bytes)
        }
        _count.value += bytes.size / 12
    }

    @SuppressLint("MissingPermission")
    private fun toggle() {
        _error.value = ""
        val next = !_running.value
        _running.value = next
        onRecording?.invoke(next)
        lastLocation = null
        if (next) {
            buffer = RouteBuffer()
            newRoute = true
            startMillis = System.currentTimeMillis()
            refreshAccess()
            if (_access.value != WorkoutLocationAccess.ALWAYS && _access.value != WorkoutLocationAccess.WHEN_IN_USE) {
                _running.value = false
                onRecording?.invoke(false)
                startMillis = null
                _error.value = label("Allow precise location in Settings.", "Ayarlardan tam konum izni ver.")
                return
            }
            if (!updating) {
                updating = true
                lastGpsFixMs = 0L
                runCatching {
                    var registered = 0
                    if (locationManager.isProviderEnabled(LocationManager.GPS_PROVIDER)) {
                        locationManager.requestLocationUpdates(
                            LocationManager.GPS_PROVIDER, 1000L, 0f, this, Looper.getMainLooper()
                        )
                        registered += 1
                    }
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                        runCatching { locationManager.isProviderEnabled(LocationManager.FUSED_PROVIDER) }.getOrDefault(false)
                    ) {
                        locationManager.requestLocationUpdates(
                            LocationManager.FUSED_PROVIDER, 1000L, 0f, this, Looper.getMainLooper()
                        )
                        registered += 1
                    } else if (locationManager.isProviderEnabled(LocationManager.NETWORK_PROVIDER)) {
                        locationManager.requestLocationUpdates(
                            LocationManager.NETWORK_PROVIDER, 1000L, 0f, this, Looper.getMainLooper()
                        )
                        registered += 1
                    }
                    if (registered == 0) {
                        _error.value = label("Enable GPS in Android Settings.", "Android ayarlarından GPS'i aç.")
                    } else {
                        // Seed band GPS immediately if a recent (< 30s) fix is already available
                        lastKnownLocation()?.takeIf { abs(System.currentTimeMillis() - it.time) <= 30_000L && it.accuracy <= 100f }?.let {
                            onFix?.invoke(it)
                        }
                    }
                }.onFailure { _error.value = it.localizedMessage ?: "GPS error" }
            }
        } else {
            val s = startMillis
            if (s != null) {
                val elapsed = (System.currentTimeMillis() - s) / 1000.0
                runCatching { persist(buffer.drain(elapsed)) }.onFailure { _error.value = it.localizedMessage ?: "" }
            }
            buffer = RouteBuffer()
            startMillis = null
            stopUpdates()
        }
    }

    private fun stopUpdates() {
        if (!updating) return
        updating = false
        runCatching { locationManager.removeUpdates(this) }
    }

    override fun onLocationChanged(location: Location) {
        val start = startMillis ?: return
        if (!_running.value) return
        val now = System.currentTimeMillis()
        if (location.accuracy < 0f || abs(now - location.time) >= 60_000L) return
        val isGps = location.provider == LocationManager.GPS_PROVIDER
        if (isGps) {
            lastGpsFixMs = now
        } else if (lastGpsFixMs > 0L && now - lastGpsFixMs < 5_000L) {
            // Prefer real satellite GPS fixes once locked
            return
        }
        // Forward fixes up to 100m accuracy to the band so initial GPS lock triggers quickly
        if (location.accuracy <= 100f) {
            onFix?.invoke(location)
        }
        if (location.time < start || location.accuracy > 50f) return
        val prev = lastLocation
        if (prev != null) {
            val elapsed = (location.time - prev.time) / 1000.0
            if (elapsed < 0.9 || (elapsed <= 60.0 && location.distanceTo(prev) > elapsed * 40.0)) return
        }
        runCatching {
            val sample = Packets.sample(location.time / 1000.0, location.latitude, location.longitude)
            val ready = buffer.append(sample, (location.time - start) / 1000.0)
            persist(ready)
            lastLocation = location
            _error.value = ""
        }.onFailure {
            stopUpdates()
            startMillis = null
            _running.value = false
            onRecording?.invoke(false)
            _error.value = it.localizedMessage ?: "Write error"
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
    override fun onProviderEnabled(provider: String) {}
    override fun onProviderDisabled(provider: String) {}

    fun hasAnyLocationPermission(): Boolean {
        refreshAccess()
        return _access.value != WorkoutLocationAccess.BLOCKED && _access.value != WorkoutLocationAccess.UNKNOWN
    }

    @SuppressLint("MissingPermission")
    fun lastKnownLocation(): Location? {
        if (!hasAnyLocationPermission()) return null
        val providers = buildList {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) add(LocationManager.FUSED_PROVIDER)
            add(LocationManager.GPS_PROVIDER)
            add(LocationManager.NETWORK_PROVIDER)
            add(LocationManager.PASSIVE_PROVIDER)
        }
        return providers.mapNotNull { p ->
            runCatching { locationManager.getLastKnownLocation(p) }.getOrNull()
        }.maxByOrNull { it.time }
    }

    @SuppressLint("MissingPermission")
    suspend fun currentLocation(timeoutMs: Long = 8_000L): Location? {
        if (!hasAnyLocationPermission()) return null
        val cached = lastKnownLocation()
        val now = System.currentTimeMillis()
        if (cached != null && abs(now - cached.time) <= 10 * 60_000L) {
            return cached
        }
        val activeProviders = buildList {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                runCatching { locationManager.isProviderEnabled(LocationManager.FUSED_PROVIDER) }.getOrDefault(false)
            ) add(LocationManager.FUSED_PROVIDER)
            if (runCatching { locationManager.isProviderEnabled(LocationManager.NETWORK_PROVIDER) }.getOrDefault(false)) {
                add(LocationManager.NETWORK_PROVIDER)
            }
            if (runCatching { locationManager.isProviderEnabled(LocationManager.GPS_PROVIDER) }.getOrDefault(false)) {
                add(LocationManager.GPS_PROVIDER)
            }
        }
        if (activeProviders.isEmpty()) return cached

        val deferred = CompletableDeferred<Location?>()
        val signals = ArrayList<CancellationSignal>()
        val listeners = ArrayList<LocationListener>()
        val executor = ContextCompat.getMainExecutor(context)

        for (provider in activeProviders) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val signal = CancellationSignal()
                signals.add(signal)
                runCatching {
                    locationManager.getCurrentLocation(provider, signal, executor) { loc ->
                        if (loc != null && !deferred.isCompleted) {
                            deferred.complete(loc)
                        }
                    }
                }
            } else {
                val listener = object : LocationListener {
                    override fun onLocationChanged(location: Location) {
                        if (!deferred.isCompleted) deferred.complete(location)
                    }
                    @Deprecated("Deprecated in Java")
                    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
                    override fun onProviderEnabled(provider: String) {}
                    override fun onProviderDisabled(provider: String) {}
                }
                listeners.add(listener)
                @Suppress("DEPRECATION")
                runCatching {
                    locationManager.requestSingleUpdate(provider, listener, Looper.getMainLooper())
                }
            }
        }

        val fresh = withTimeoutOrNull(timeoutMs) { deferred.await() }
        for (s in signals) runCatching { s.cancel() }
        for (l in listeners) runCatching { locationManager.removeUpdates(l) }
        return fresh ?: cached
    }
}
