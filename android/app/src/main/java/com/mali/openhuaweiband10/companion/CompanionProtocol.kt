package com.mali.openhuaweiband10.companion

import com.mali.openhuaweiband10.ble.DirectBand
import com.mali.openhuaweiband10.ble.RouteRecorder
import com.mali.openhuaweiband10.health.EnergyEstimate
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Sample
import com.mali.openhuaweiband10.protocol.BandCipher
import com.mali.openhuaweiband10.protocol.BandError
import com.mali.openhuaweiband10.protocol.BandSetting
import com.mali.openhuaweiband10.protocol.Wire
import com.mali.openhuaweiband10.protocol.hexToBytes
import com.mali.openhuaweiband10.protocol.toLowerHex
import com.mali.openhuaweiband10.storage.SecureStore
import com.mali.openhuaweiband10.storage.label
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
import kotlinx.coroutines.withContext
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.DataInputStream
import java.io.RandomAccessFile
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket
import java.net.SocketTimeoutException
import java.util.Base64
import java.util.UUID

class PCInvite(text: String) {
    val host: String
    val port: Int
    val key: ByteArray
    val route: String
    val hello: ByteArray
    private val secretHex: String

    val code: String get() = "BR2:$host:$port:$secretHex"
    val discoveryProbe: ByteArray get() = "BR2? $route\n".toByteArray(Charsets.UTF_8)
    val discoveryReply: ByteArray get() = "BR2! $route\n".toByteArray(Charsets.UTF_8)

    fun withHost(newHost: String): PCInvite? {
        if (!isPrivateIPv4(newHost)) return null
        return runCatching { PCInvite("BR2:$newHost:$port:$secretHex") }.getOrNull()
    }

    init {
        val parts = text.trim().split(":")
        if (parts.size != 4 || parts[0] != "BR2" || parts[3].length != 64) throw BandError.Packet()
        val parsedPort = parts[2].toIntOrNull()
        if (parsedPort == null || parsedPort !in 1..65535) throw BandError.Packet()
        if (!isPrivateIPv4(parts[1])) throw BandError.Packet()
        val secret = parts[3].hexToBytes()
        if (secret.size != 32) throw BandError.Packet()
        host = parts[1]
        port = parsedPort
        key = secret
        secretHex = parts[3].lowercase()
        route = BandCipher.sha256(secret).copyOfRange(0, 16).toLowerHex()
        hello = "BR2 $route\n".toByteArray(Charsets.UTF_8)
    }

    companion object {
        fun isPrivateIPv4(host: String): Boolean {
            val octets = host.split(".").mapNotNull { it.toIntOrNull()?.takeIf { n -> n in 0..255 } }
            if (octets.size != 4 || octets.joinToString(".") != host) return false
            return octets[0] == 10 ||
                (octets[0] == 172 && octets[1] in 16..31) ||
                (octets[0] == 192 && octets[1] == 168)
        }
    }
}

@Serializable
data class PCPair(
    val code: String,
    val client: String,
)

class PCSchedule {
    private var nextMillis: Long = Long.MIN_VALUE

    fun take(nowMillis: Long, forced: Boolean): Boolean {
        if (!forced && nowMillis < nextMillis) return false
        nextMillis = nowMillis + 15 * 60 * 1000L
        return true
    }
}

@Serializable
data class PCRequest(
    val remember: Boolean? = true,
    val background: Boolean? = null,
    val client: String,
    val from: Long = 0,
    val to: Long = 0,
    val rows: List<Sample> = emptyList(),
    val gps: String? = null, // Base64 like Swift Data Codable
    val battery: Int? = null,
    val connected: Boolean = false,
    val control: Boolean = false,
    val settings: Boolean = false,
    val close: Boolean = false,
    val done: Int = 0,
    val message: String = "",
    val options: Map<String, Boolean>? = null,
    val liveReading: Boolean? = null,
)

@Serializable
data class PCReply(
    val estimates: List<EnergyEstimate>? = null,
    val rows: List<Sample> = emptyList(),
    val added: Int = 0,
    val id: Int = 0,
    val action: String = "",
    val expires: Long = 0,
    val remembered: Boolean? = null,
)

object PCWire {
    const val LIMIT = 16 * 1024 * 1024
    @OptIn(ExperimentalSerializationApi::class)
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    fun seal(input: PCRequest, key: ByteArray, challenge: ByteArray): ByteArray {
        val raw = json.encodeToString(input).toByteArray(Charsets.UTF_8)
        if (challenge.size != 16 || raw.size > LIMIT - 28) throw BandError.Packet()
        val iv = BandCipher.random(12)
        val cipherText = BandCipher.seal(raw, key, iv, challenge + byteArrayOf(0))
        val combined = iv + cipherText
        return Wire.big32(combined.size.toLong()) + combined
    }

    fun open(data: ByteArray, key: ByteArray, challenge: ByteArray): PCReply {
        if (data.size < 28 || challenge.size != 16) throw BandError.Packet()
        val iv = data.copyOfRange(0, 12)
        val cipherText = data.copyOfRange(12, data.size)
        val plain = BandCipher.open(cipherText, key, iv, challenge + byteArrayOf(1))
        return json.decodeFromString(String(plain, Charsets.UTF_8))
    }
}

object PCTransport {
    suspend fun exchange(input: PCRequest, peer: PCInvite): PCReply = withContext(Dispatchers.IO) {
        Socket().use { socket ->
            socket.soTimeout = 15_000
            socket.connect(InetSocketAddress(peer.host, peer.port), 15_000)
            val out = socket.getOutputStream()
            val inp = DataInputStream(socket.getInputStream())
            out.write(peer.hello)
            out.flush()
            val challenge = ByteArray(16)
            inp.readFully(challenge)
            val frame = PCWire.seal(input, peer.key, challenge)
            out.write(frame)
            out.flush()
            val size = inp.readInt()
            if (size !in 28..PCWire.LIMIT) throw BandError.Packet()
            val payload = ByteArray(size)
            inp.readFully(payload)
            PCWire.open(payload, peer.key, challenge)
        }
    }

    private fun localPrivateSubnets(): List<IntArray> {
        val seen = HashSet<String>()
        val result = ArrayList<IntArray>()
        val ifaces = runCatching { NetworkInterface.getNetworkInterfaces() }.getOrNull() ?: return result
        while (ifaces.hasMoreElements()) {
            val iface = ifaces.nextElement()
            val isUp = runCatching { iface.isUp && !iface.isLoopback }.getOrDefault(false)
            if (!isUp) continue
            val name = iface.name.lowercase()
            if (name.startsWith("rmnet") || name.startsWith("ccmni") || name.startsWith("pdp")) continue
            val addrs = iface.inetAddresses
            while (addrs.hasMoreElements()) {
                val addr = addrs.nextElement()
                if (addr !is Inet4Address) continue
                val b = addr.address
                val b0 = b[0].toInt() and 0xff
                val b1 = b[1].toInt() and 0xff
                val b2 = b[2].toInt() and 0xff
                val b3 = b[3].toInt() and 0xff
                val isPrivate = b0 == 10 || (b0 == 172 && b1 in 16..31) || (b0 == 192 && b1 == 168)
                if (!isPrivate) continue
                val prefix = "$b0.$b1.$b2"
                if (seen.add(prefix)) {
                    result.add(intArrayOf(b0, b1, b2, b3))
                }
            }
        }
        return result
    }

    suspend fun discoverHost(peer: PCInvite): String? = withContext(Dispatchers.IO) {
        val subnets = localPrivateSubnets()
        if (subnets.isEmpty()) return@withContext null
        val probe = peer.discoveryProbe
        val expected = peer.discoveryReply
        runCatching {
            DatagramSocket(0).use { sock ->
                sock.soTimeout = 100
                sock.broadcast = true
                fun sendProbes() {
                    for (sub in subnets) {
                        val b0 = sub[0].toByte()
                        val b1 = sub[1].toByte()
                        val b2 = sub[2].toByte()
                        val selfHost = sub[3]
                        for (host in 1..254) {
                            if (host == selfHost) continue
                            if (!isActive) return
                            val addr = InetAddress.getByAddress(byteArrayOf(b0, b1, b2, host.toByte()))
                            runCatching { sock.send(DatagramPacket(probe, probe.size, addr, peer.port)) }
                        }
                    }
                }
                sendProbes()
                val buf = ByteArray(64)
                val rx = DatagramPacket(buf, buf.size)
                for (tick in 0 until 15) {
                    if (!isActive) return@use null
                    if (tick == 5) sendProbes()
                    try {
                        sock.receive(rx)
                        if (rx.length == expected.size && buf.copyOfRange(0, rx.length).contentEquals(expected)) {
                            val ip = rx.address.hostAddress ?: continue
                            if (PCInvite.isPrivateIPv4(ip)) return@use ip
                        }
                    } catch (_: SocketTimeoutException) {
                        // continue polling
                    }
                }
                null
            }
        }.getOrNull()
    }
}

class PCSession(
    private val store: SecureStore,
    private val band: DirectBand,
    private val recorder: RouteRecorder,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val _active = MutableStateFlow(false)
    val active: StateFlow<Boolean> = _active.asStateFlow()

    private val _note = MutableStateFlow("")
    val note: StateFlow<String> = _note.asStateFlow()

    private val _result = MutableStateFlow("")
    val result: StateFlow<String> = _result.asStateFlow()

    private var pending = false
    private var invite: PCInvite? = null
    private var loopJob: Job? = null
    private var clientID: String = UUID.randomUUID().toString()
    private var saved = false
    private var command = 0
    private var done = 0
    private var outcome = ""
    private var lastID = 0
    private var remoteAction = ""
    private var liveReading = false
    private val savedReadings = ArrayDeque<Sample>()
    private var generation = UUID.randomUUID()

    fun requestSync() {
        if (_active.value) pending = true
    }

    fun resume() {
        if (_active.value) {
            requestSync()
            return
        }
        val pair = store.readPCPair() ?: return
        start(pair.code, restoredClient = pair.client)
    }

    fun stop() {
        store.deletePCPair()
        saved = false
        val currentInvite = invite
        if (currentInvite != null) {
            val goodbye = PCRequest(client = clientID, close = true)
            scope.launch { runCatching { PCTransport.exchange(goodbye, currentInvite) } }
            invite = null
        }
        generation = UUID.randomUUID()
        savedReadings.clear()
        loopJob?.cancel()
        loopJob = null
        cancelCommand()
        _active.value = false
        _note.value = ""
        _result.value = ""
        pending = false
    }

    private fun cancelCommand() {
        if (command > 0) {
            if (band.working.value) band.interrupt()
            if (remoteAction == "find" && band.locating.value) band.stopAlert()
            if (remoteAction == "weather") band.stopPCWeather()
        }
        command = 0
        remoteAction = ""
    }

    private fun respond(id: Int, message: String) {
        done = id
        outcome = message
        _result.value = message
        command = 0
        remoteAction = ""
    }

    private suspend fun mergeReply(reply: PCReply, input: PCRequest) {
        reply.estimates?.takeIf { it.size <= 1 }?.let {
            band.archive.setEstimate(it.firstOrNull())
        }
        if (reply.rows.isEmpty()) return
        val valid = reply.rows.all { r ->
            !r.imported && r.start in input.from until input.to &&
                r.end in r.start..(r.start + 604800) &&
                r.value >= 0 && r.details.values.all { it >= 0 }
        }
        if (!valid) throw BandError.Packet()
        band.archive.merge(reply.rows, overwrite = false)
    }

    private fun process(reply: PCReply) {
        val now = System.currentTimeMillis() / 1000
        if (command > 0) {
            if (reply.id != command || now >= reply.expires || !band.confirmed.value) {
                cancelCommand()
            } else if (!band.working.value && !band.locating.value && !band.weatherBusy.value) {
                val msg = when {
                    remoteAction == "sync" || remoteAction.startsWith("sync:") -> band.syncStatus.value
                    remoteAction == "weather" && band.weatherNote.value.isNotEmpty() -> band.weatherNote.value
                    else -> band.progress.value
                }
                respond(command, msg.ifEmpty { label("No confirmation", "Onay alınamadı") })
                pending = true
            }
            return
        }
        if (reply.id <= lastID || !band.confirmed.value) return
        if (now >= reply.expires || reply.expires > now + 120) {
            lastID = reply.id
            respond(reply.id, label("Check device clocks", "Cihaz saatlerini kontrol et"))
            return
        }
        if (!band.canSync || band.weatherBusy.value) return
        lastID = reply.id
        liveReading = false
        command = reply.id
        remoteAction = reply.action
        _result.value = label("PC request in progress", "PC isteği işleniyor")
        when (reply.action) {
            "pulse", "stress" -> band.measure(stress = reply.action == "stress")
            "sync" -> band.sync()
            "clock" -> band.syncClock()
            "find" -> band.findBand()
            "weather" -> band.refreshWeather(send = true)
            else -> {
                val parts = reply.action.split(":")
                if (parts.size == 2 && parts[0] == "sync") {
                    band.sync()
                } else if (parts.size == 3 && parts[0] == "set" && parts[2] in setOf("0", "1")) {
                    val setting = BandSetting.ALL.firstOrNull { it.id == parts[1] }
                    if (setting != null) {
                        band.applySetting(setting, on = parts[2] == "1")
                    } else {
                        respond(reply.id, label("Unsupported request or permission denied", "Desteklenmeyen istek veya izin yok"))
                    }
                } else {
                    respond(reply.id, label("Unsupported request or permission denied", "Desteklenmeyen istek veya izin yok"))
                }
            }
        }
    }

    fun start(code: String, restoredClient: String? = null) {
        if (_active.value) return
        val peer = runCatching { PCInvite(code) }.getOrNull() ?: run {
            _note.value = label("Invalid session code", "Geçersiz oturum kodu")
            return
        }
        clientID = restoredClient ?: UUID.randomUUID().toString()
        saved = restoredClient != null
        band.onMeasurementSaved = { sample, message ->
            if (_active.value) {
                if (command > 0) {
                    liveReading = true
                    respond(command, message)
                }
                savedReadings.addLast(sample)
            }
        }
        invite = peer
        _active.value = true
        pending = true
        done = 0
        lastID = 0
        outcome = ""
        _note.value = label("Connecting…", "Bağlanıyor…")
        val token = UUID.randomUUID()
        generation = token

        loopJob = scope.launch {
            var activePeer = peer
            var upper = 0L
            var lower = 0L
            val schedule = PCSchedule()
            var failures = 0
            var gpsOffset = 0
            var gpsEnd = 0
            var full = true
            while (isActive && generation == token) {
                try {
                    if (command > 0 && !band.confirmed.value) cancelCommand()
                    if (savedReadings.isEmpty() && upper == 0L && command == 0 &&
                        schedule.take(System.currentTimeMillis(), pending)
                    ) {
                        band.archive.merge(emptyList())
                        upper = System.currentTimeMillis() / 1000 + 1
                        lower = upper - (if (full || pending) 30L else 1L) * 86400L
                        pending = false
                        full = false
                        if (!recorder.running.value) {
                            gpsEnd = recorder.count.value * 12
                            if (gpsEnd < gpsOffset) gpsOffset = 0
                        }
                    }

                    val options = if (band.confirmed.value && band.preferenceID != null) {
                        val id = band.preferenceID!!
                        BandSetting.ALL.mapNotNull { s ->
                            store.getSetting(id, s.id)?.let { s.id to it }
                        }.toMap()
                    } else null

                    val reading = savedReadings.firstOrNull()
                    var fromVal = 0L
                    var toVal = 0L
                    var rowsVal = emptyList<Sample>()
                    if (reading != null) {
                        fromVal = reading.start
                        toVal = reading.start + 1
                        rowsVal = listOf(reading)
                    } else if (upper > 0) {
                        fromVal = maxOf(lower, upper - 7L * 86400L)
                        toVal = upper
                        rowsVal = band.archive.rows.value.filter {
                            !it.imported && it.kind != Metric.EMOTION && it.start in fromVal until upper
                        }
                    }

                    var gpsChunkB64: String? = null
                    var gpsChunkLen = 0
                    if (reading == null && gpsOffset < gpsEnd && !recorder.running.value && recorder.file.exists()) {
                        val toRead = minOf(1_200_000, gpsEnd - gpsOffset)
                        val chunk = withContext(Dispatchers.IO) {
                            RandomAccessFile(recorder.file, "r").use { raf ->
                                raf.seek(gpsOffset.toLong())
                                val buf = ByteArray(toRead)
                                val n = raf.read(buf)
                                if (n > 0) buf.copyOf(n) else ByteArray(0)
                            }
                        }
                        if (chunk.isNotEmpty()) {
                            gpsChunkB64 = Base64.getEncoder().encodeToString(chunk)
                            gpsChunkLen = chunk.size
                        } else {
                            gpsEnd = 0
                            gpsOffset = 0
                        }
                    }

                    val input = PCRequest(
                        client = clientID,
                        from = fromVal,
                        to = toVal,
                        rows = rowsVal,
                        gps = gpsChunkB64,
                        battery = band.battery.value,
                        connected = band.confirmed.value,
                        control = true,
                        settings = true,
                        done = done,
                        message = outcome,
                        options = options,
                        liveReading = liveReading,
                    )

                    val reply = PCTransport.exchange(input, activePeer)
                    if (!isActive || generation != token) return@launch
                    if (!saved && reply.remembered == true) {
                        store.savePCPair(PCPair(activePeer.code, clientID))
                        saved = true
                    }
                    mergeReply(reply, input)
                    if (!isActive || generation != token) return@launch
                    if (failures > 0 && input.to == 0L) pending = true
                    failures = 0
                    gpsOffset += gpsChunkLen
                    if (reading != null) {
                        savedReadings.removeFirstOrNull()
                    } else {
                        upper = if (input.from > lower) input.from else 0L
                    }
                    _note.value = if (!saved) {
                        label("Connected · pairing not saved", "Bağlı · eşleşme kaydedilmedi")
                    } else if (upper == 0L) {
                        label("Connected", "Bağlı")
                    } else {
                        label("Syncing…", "Eşitleniyor…")
                    }
                    process(reply)
                    if (savedReadings.isEmpty() && upper == 0L && (gpsOffset >= gpsEnd || recorder.running.value)) {
                        delay(2000)
                    }
                } catch (e: Exception) {
                    if (!isActive || generation != token) return@launch
                    failures += 1
                    if (e !is BandError.Authentication) {
                        _note.value = label("Searching for computer on local network…", "Yerel ağda bilgisayar aranıyor…")
                        val discovered = PCTransport.discoverHost(activePeer)
                        if (!isActive || generation != token) return@launch
                        if (discovered != null && discovered != activePeer.host) {
                            val updated = activePeer.withHost(discovered)
                            if (updated != null) {
                                activePeer = updated
                                invite = updated
                                if (saved) store.savePCPair(PCPair(updated.code, clientID))
                                pending = true
                                continue
                            }
                        }
                    }
                    val problem = if (e is BandError.Authentication) {
                        label("Session code changed. Scan the new QR code.", "Oturum kodu değişti. Yeni QR kodunu okut.")
                    } else {
                        label(
                            "No reply on port ${activePeer.port}. Check Local Network permission and the computer session.",
                            "${activePeer.port} portundan yanıt alınamadı. Yerel Ağ bağlantısını ve bilgisayar oturumunu kontrol et."
                        )
                    }
                    if (saved) {
                        _note.value = label("Waiting for computer · retrying", "Bilgisayar bekleniyor · tekrar deneniyor")
                        pending = true
                        delay(if (failures < 4) 2000L else 10_000L)
                        continue
                    }
                    _note.value = "$problem ($failures/4)"
                    if (failures >= 4) {
                        stop()
                        _note.value = problem
                        return@launch
                    }
                    delay(2000)
                }
            }
        }
    }
}
