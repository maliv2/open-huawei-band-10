package com.mali.openhuaweiband10.protocol

import android.os.Build
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Sample
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.TimeZone
import kotlin.math.abs
import kotlin.math.roundToInt

sealed class BandError(message: String) : Exception(message) {
    class Packet : BandError("packet")
    class Authentication : BandError("authentication")
    class Keychain : BandError("keychain")
    class Unsupported : BandError("unsupported")
}

sealed class SyncFailure(message: String) : Exception(message) {
    class Timeout : SyncFailure("timeout")
    class Declined(val code: Int) : SyncFailure("declined:$code")
    class NoSignal : SyncFailure("noSignal")
}

object BandVolume {
    const val MAXIMUM: Int = 15

    fun level(output: Float): Int =
        (output.coerceIn(0f, 1f) * MAXIMUM).roundToInt().coerceIn(0, MAXIMUM)

    fun target(fields: Map<Int, ByteArray>, current: Int): Int? {
        val button = fields[1]?.lastOrNull()?.toInt()?.and(0xff)
        if (button == 100) return null
        val absolute = fields[2]?.lastOrNull()?.toInt()?.and(0xff)
        if (absolute != null && absolute <= MAXIMUM) return absolute
        return when (button) {
            5 -> minOf(MAXIMUM, current + 1)
            6 -> if (current <= 0) 0 else current - 1
            else -> null
        }
    }

    fun metadata(level: Int): ByteArray =
        byteArrayOf(4, 1, MAXIMUM.toByte(), 5, 1, level.coerceIn(0, MAXIMUM).toByte())
}

object Wire {
    fun big16(value: Int): ByteArray = byteArrayOf(
        ((value ushr 8) and 0xff).toByte(),
        (value and 0xff).toByte(),
    )

    fun big32(value: Long): ByteArray = byteArrayOf(
        ((value ushr 24) and 0xff).toByte(),
        ((value ushr 16) and 0xff).toByte(),
        ((value ushr 8) and 0xff).toByte(),
        (value and 0xff).toByte(),
    )

    fun big64(value: Long): ByteArray = ByteArray(8) { i ->
        ((value ushr ((7 - i) * 8)) and 0xff).toByte()
    }

    fun le32(value: Int): ByteArray = byteArrayOf(
        (value and 0xff).toByte(),
        ((value ushr 8) and 0xff).toByte(),
        ((value ushr 16) and 0xff).toByte(),
        ((value ushr 24) and 0xff).toByte(),
    )

    fun leDouble(value: Double): ByteArray =
        ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN).putDouble(value).array()

    fun integer(data: ByteArray?): Int? {
        if (data == null || data.size !in 1..4) return null
        var acc = 0
        for (b in data) acc = (acc shl 8) or (b.toInt() and 0xff)
        return acc
    }

    fun u32(data: ByteArray?): Long? {
        if (data == null || data.size !in 1..4) return null
        var acc = 0L
        for (b in data) acc = (acc shl 8) or (b.toLong() and 0xff)
        return acc
    }

    fun tlv(tag: Int, value: ByteArray): ByteArray {
        val out = ByteArrayOutputStream(value.size + 4)
        out.write(tag and 0xff)
        var len = value.size
        if (len >= 128) {
            if (len >= 16384) {
                out.write(((len ushr 14) and 0x7f) or 0x80)
            }
            out.write(((len ushr 7) and 0x7f) or 0x80)
        }
        out.write(len and 0x7f)
        out.write(value)
        return out.toByteArray()
    }

    // Android link-parameter handshake (0x01/0x33) with phoneType=1 (Android).
    fun linkParams(
        client: String,
        pair: Boolean,
        model: String = safeDeviceModel(),
        gcm: Boolean = false,
    ): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(
            byteArrayOf(
                1, 1, 4,
                2, 1, if (pair) 1 else 2,
                3, 1, 1, // phoneType = 1 (Android)
                4, 1, 0,
            )
        )
        out.write(tlv(5, client.toByteArray(Charsets.UTF_8)))
        out.write(tlv(6, ByteArray(0)))
        out.write(tlv(7, (if (model.isBlank()) "Android" else model).take(32).toByteArray(Charsets.UTF_8)))
        if (gcm) out.write(byteArrayOf(13, 1, 1))
        return out.toByteArray()
    }

    private fun safeDeviceModel(): String = try {
        Build.MODEL?.takeIf { it.isNotBlank() } ?: "Android"
    } catch (_: Throwable) {
        "Android"
    }

    fun entries(bytes: ByteArray): List<Pair<Int, ByteArray>> {
        val result = ArrayList<Pair<Int, ByteArray>>()
        var i = 0
        while (i < bytes.size) {
            val tag = bytes[i++].toInt() and 0xff
            var size = 0
            while (true) {
                if (i >= bytes.size || size >= 128 * 128) throw BandError.Packet()
                val b = bytes[i++].toInt() and 0xff
                size = (size shl 7) + (b and 127)
                if (b < 128) break
            }
            if (i + size > bytes.size) throw BandError.Packet()
            result.add(tag to bytes.copyOfRange(i, i + size))
            i += size
        }
        return result
    }

    fun fields(bytes: ByteArray): Map<Int, ByteArray> {
        val map = LinkedHashMap<Int, ByteArray>()
        for ((k, v) in entries(bytes)) map[k] = v
        return map
    }

    fun crc(data: ByteArray, offset: Int = 0, length: Int = data.size): Int {
        var value = 0
        for (idx in offset until offset + length) {
            value = value xor ((data[idx].toInt() and 0xff) shl 8)
            repeat(8) {
                value = if ((value and 0x8000) != 0) {
                    ((value shl 1) xor 0x1021) and 0xffff
                } else {
                    (value shl 1) and 0xffff
                }
            }
        }
        return value
    }

    fun frames(body: ByteArray, limit: Int): List<ByteArray> {
        if (body.size !in 2..16378 || limit !in 20..512) throw BandError.Packet()
        fun makeFrame(content: ByteArray): ByteArray {
            val header = byteArrayOf(0x5a) + big16(content.size) + content
            return header + big16(crc(header))
        }
        if (body.size + 6 <= limit) {
            return listOf(makeFrame(byteArrayOf(0) + body))
        }
        val size = limit - 7
        val out = ArrayList<ByteArray>()
        var offset = 0
        while (offset < body.size) {
            val end = minOf(offset + size, body.size)
            val kind: Byte = when {
                offset == 0 -> 1
                end >= body.size -> 3
                else -> 2
            }
            val chunk = body.copyOfRange(offset, end)
            val seq = ((offset / size) and 0xff).toByte()
            out.add(makeFrame(byteArrayOf(kind, seq) + chunk))
            offset = end
        }
        return out
    }

    class Decoder {
        private val pending = ArrayList<Byte>()
        private val partial = ArrayList<Byte>()
        private var index = 0

        fun receive(data: ByteArray): List<ByteArray> {
            for (b in data) pending.add(b)
            val bodies = ArrayList<ByteArray>()
            while (pending.size >= 4) {
                if ((pending[0].toInt() and 0xff) != 0x5a) throw BandError.Packet()
                val size = ((pending[1].toInt() and 0xff) shl 8) + (pending[2].toInt() and 0xff) + 5
                if (size !in 8..16384) throw BandError.Packet()
                if (pending.size < size) break
                val frame = ByteArray(size) { pending[it] }
                pending.subList(0, size).clear()
                val expectedCrc = crc(frame, 0, size - 2)
                val actualCrc = ((frame[size - 2].toInt() and 0xff) shl 8) or (frame[size - 1].toInt() and 0xff)
                if (expectedCrc != actualCrc) throw BandError.Packet()
                when (val kind = frame[3].toInt() and 0xff) {
                    0 -> {
                        partial.clear()
                        bodies.add(frame.copyOfRange(4, size - 2))
                    }
                    1, 5 -> {
                        if ((frame[4].toInt() and 0xff) != 0 || size < 9) throw BandError.Packet()
                        partial.clear()
                        for (i in 5 until size - 2) partial.add(frame[i])
                        index = 1
                    }
                    2, 3, 6, 7 -> {
                        if (partial.isEmpty() || (frame[4].toInt() and 0xff) != (index and 0xff) ||
                            partial.size + size - 7 > 16378
                        ) throw BandError.Packet()
                        for (i in 5 until size - 2) partial.add(frame[i])
                        index = (index + 1) and 0xff
                        if (kind == 3 || kind == 7) {
                            bodies.add(partial.toByteArray())
                            partial.clear()
                        }
                    }
                    else -> throw BandError.Packet()
                }
            }
            return bodies
        }

        fun reset() {
            pending.clear()
            partial.clear()
            index = 0
        }
    }

    val ok: ByteArray = tlv(0x7f, big32(100_000L))

    fun phoneInfo(request: Map<Int, ByteArray>, major: String = safeAndroidRelease()): ByteArray {
        val out = ByteArrayOutputStream()
        val manufacturer = try { Build.MANUFACTURER ?: "Android" } catch (_: Throwable) { "Android" }
        val model = safeDeviceModel()
        for (tag in request.keys.sorted()) {
            when (tag) {
                2 -> out.write(tlv(tag, manufacturer.take(32).toByteArray(Charsets.UTF_8)))
                4 -> out.write(tlv(tag, model.take(32).toByteArray(Charsets.UTF_8)))
                8 -> out.write(tlv(tag, major.toByteArray(Charsets.UTF_8)))
                0x0f -> out.write(byteArrayOf(tag.toByte(), 1, 1))
                0x11 -> out.write(tlv(tag, big32(1_600_103_320L)))
                0x10, 0x13, 0x14, 0x15, 0x16 -> out.write(byteArrayOf(tag.toByte(), 1, 0))
            }
        }
        return out.toByteArray()
    }

    private fun safeAndroidRelease(): String = try {
        Build.VERSION.RELEASE?.takeIf { it.isNotBlank() } ?: "14"
    } catch (_: Throwable) {
        "14"
    }

    data class Fix(
        val time: Long,
        val latitude: Double,
        val longitude: Double,
        val altitude: Double,
        val speed: Double,
        val bearing: Double,
        val accuracy: Double,
    )

    fun gps(fix: Fix, since: Long, distance: Double, total: Double, mask: Int): ByteArray {
        val out = ByteArrayOutputStream()
        if ((mask and 1) != 0) {
            val spd = if (fix.speed in 0.0..300.0) fix.speed.toInt() else 0
            out.write(tlv(3, big16(spd)))
        }
        if ((mask and 2) != 0) out.write(tlv(4, big32(distance.toLong())))
        if ((mask and 4) != 0) {
            val alt = if (fix.altitude in -1000.0..20000.0) fix.altitude.toInt() else 0
            out.write(tlv(5, big16(alt)))
        }
        if ((mask and 8) != 0) out.write(tlv(6, big32(total.toLong())))
        out.write(tlv(7, big32(since)))
        out.write(tlv(8, big32(fix.time)))
        if ((mask and 16) != 0) {
            out.write(tlv(9, leDouble(fix.latitude)))
            out.write(tlv(10, leDouble(fix.longitude)))
        }
        if ((mask and 64) != 0) {
            val brg = if (fix.bearing in 0.0..360.0) fix.bearing else 0.0
            out.write(tlv(13, leDouble(brg)))
        }
        if ((mask and 128) != 0) {
            out.write(tlv(14, leDouble(fix.accuracy)))
        }
        return tlv(0x81, tlv(0x82, out.toByteArray()))
    }
}

class BandSetup(val mode: Mode) {
    enum class Mode { SESSION, OFFLINE, ACTIVATE }
    enum class Step {
        PRODUCT, CLOCK, BATTERY, SERVICES, COMMANDS, EXTENDED, ACCOUNT_SUPPORT, OFFLINE,
        SETTINGS, AGREEMENT_SUPPORT, AGREEMENT, REVERSE, WEAR, GPS_SUPPORT, CONNECTED
    }

    val steps: MutableList<Step> = if (mode == Mode.ACTIVATE) {
        mutableListOf(Step.PRODUCT, Step.CLOCK, Step.SERVICES, Step.COMMANDS)
    } else {
        mutableListOf(Step.CLOCK, Step.BATTERY, Step.COMMANDS)
    }

    var capabilities: ByteArray = ByteArray(0)
        private set
    private var commands: ByteArray = ByteArray(0)
    var gpsCommands: Set<Int> = emptySet()
        private set
    var accepted: Boolean = false
        private set

    fun supports(bit: Int): Boolean =
        capabilities.size > bit / 8 && ((capabilities[bit / 8].toInt() and 0xff) and (1 shl (bit % 8))) != 0

    fun packet(nowMillis: Long = System.currentTimeMillis(), zone: TimeZone = TimeZone.getDefault()): Triple<Int, Int, ByteArray>? {
        val step = steps.firstOrNull() ?: return null
        fun query(service: Int, ids: ByteArray): ByteArray =
            Wire.tlv(0x81, byteArrayOf(2, 1, service.toByte()) + Wire.tlv(3, ids))

        return when (step) {
            Step.PRODUCT -> {
                val tags = intArrayOf(1, 2, 7, 10, 17, 18, 22, 26, 29, 30, 31, 32, 33, 34, 35)
                val buf = ByteArray(tags.size * 2)
                for (i in tags.indices) {
                    buf[i * 2] = tags[i].toByte()
                    buf[i * 2 + 1] = 0
                }
                Triple(1, 7, buf)
            }
            Step.CLOCK -> {
                val offsetSec = zone.getOffset(nowMillis) / 1000
                val hour = (abs(offsetSec) / 3600) or (if (offsetSec < 0) 128 else 0)
                val min = (abs(offsetSec) / 60) % 60
                Triple(
                    1, 5,
                    Wire.tlv(1, Wire.big32(nowMillis / 1000)) + byteArrayOf(2, 2, hour.toByte(), min.toByte())
                )
            }
            Step.BATTERY -> Triple(1, 8, byteArrayOf(1, 0))
            Step.SERVICES -> {
                val svcs = ((2..27).toList() + listOf(29, 32, 34, 35, 36, 37, 38, 39, 42, 43, 45, 46, 48, 50, 51, 52, 53))
                    .map { it.toByte() }.toByteArray()
                Triple(1, 2, Wire.tlv(1, svcs))
            }
            Step.COMMANDS -> Triple(1, 3, query(1, byteArrayOf(0x31, 0x35, 0x37)))
            Step.EXTENDED -> Triple(1, 0x37, byteArrayOf(1, 0))
            Step.ACCOUNT_SUPPORT -> Triple(1, 3, query(0x1a, byteArrayOf(5, 6)))
            Step.OFFLINE -> Triple(0x1a, 5, if (supports(172)) byteArrayOf(1, 1, 0, 3, 1, 1) else byteArrayOf(1, 1, 0))
            Step.SETTINGS -> Triple(1, 0x31, byteArrayOf(1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0))
            Step.AGREEMENT_SUPPORT -> Triple(1, 3, query(1, byteArrayOf(0x30)))
            Step.AGREEMENT -> {
                val stamp = nowMillis.toString().toByteArray(Charsets.UTF_8)
                val list = ByteArrayOutputStream()
                for (name in listOf(
                    "software_update_service_statement",
                    "device_information_management",
                    "user_license_agreement",
                )) {
                    val item = Wire.tlv(3, name.toByteArray(Charsets.UTF_8)) +
                        byteArrayOf(4, 1, 1) +
                        Wire.tlv(5, "20230508-20230508-0-0".toByteArray(Charsets.UTF_8)) +
                        Wire.tlv(6, stamp)
                    list.write(Wire.tlv(0x82, item))
                }
                Triple(1, 0x30, Wire.tlv(0x81, list.toByteArray()))
            }
            Step.REVERSE -> Triple(
                1, 0x3f,
                byteArrayOf(1, 9, 0xd5.toByte(), 0x7f, 0x43, 0x76, 0x80.toByte(), 0xa0.toByte(), 0xef.toByte(), 0x6b, 0x04)
            )
            Step.WEAR -> Triple(1, 0x3d, byteArrayOf(1, 0))
            Step.GPS_SUPPORT -> Triple(1, 3, query(0x18, byteArrayOf(4, 6, 7)))
            Step.CONNECTED -> Triple(1, 0x35, byteArrayOf(1, 1, 1))
        }
    }

    fun skipOptionalRead(): Boolean {
        val step = steps.firstOrNull() ?: return false
        if (step !in setOf(Step.PRODUCT, Step.SETTINGS, Step.WEAR, Step.GPS_SUPPORT)) return false
        steps.removeAt(0)
        return true
    }

    fun advance(f: Map<Int, ByteArray>) {
        val step = steps.firstOrNull() ?: throw BandError.Packet()
        val code = Wire.integer(f[127])
        fun flags(service: Int, count: Int): ByteArray {
            val reply = Wire.fields(f[0x81] ?: ByteArray(0))
            val svc = reply[2]
            val result = reply[4]
            if (svc == null || svc.size != 1 || (svc[0].toInt() and 0xff) != service || result == null || result.size != count) {
                throw BandError.Packet()
            }
            return result
        }
        if (step == Step.GPS_SUPPORT) {
            if (f[127] == null || code == 100_000) {
                val support = runCatching { flags(0x18, 3) }.getOrNull()
                if (support != null) {
                    val ids = intArrayOf(4, 6, 7)
                    gpsCommands = ids.indices.filter { support[it].toInt() != 0 }.map { ids[it] }.toSet()
                }
            }
            steps.removeAt(0)
            return
        }
        if (f[127] != null && code != 100_000) throw BandError.Unsupported()
        when (step) {
            Step.COMMANDS -> {
                commands = flags(1, 3)
                if (commands[1].toInt() == 0 || commands[2].toInt() == 0) throw BandError.Unsupported()
                if (mode == Mode.ACTIVATE && commands[0].toInt() != 0) steps.add(Step.SETTINGS)
                steps.add(Step.EXTENDED)
            }
            Step.EXTENDED -> {
                val bits = f[1]
                if (bits == null || bits.isEmpty()) throw BandError.Packet()
                capabilities = bits
                if (mode == Mode.ACTIVATE) {
                    if (supports(182)) steps.add(Step.REVERSE)
                    steps.addAll(listOf(Step.ACCOUNT_SUPPORT, Step.OFFLINE, Step.AGREEMENT_SUPPORT, Step.AGREEMENT, Step.BATTERY))
                } else {
                    if (mode == Mode.OFFLINE) steps.addAll(listOf(Step.ACCOUNT_SUPPORT, Step.OFFLINE))
                    if (commands[0].toInt() != 0) steps.add(Step.SETTINGS)
                    if (supports(182)) steps.add(Step.REVERSE)
                }
                if (supports(109)) steps.add(Step.WEAR)
                steps.add(Step.GPS_SUPPORT)
                steps.add(Step.CONNECTED)
            }
            Step.ACCOUNT_SUPPORT -> {
                if (flags(0x1a, 2).any { it.toInt() == 0 }) throw BandError.Unsupported()
            }
            Step.OFFLINE -> {
                if (Wire.integer(f[2]) != 0) throw BandError.Authentication()
            }
            Step.AGREEMENT_SUPPORT -> {
                if (flags(1, 1)[0].toInt() == 0) throw BandError.Unsupported()
            }
            Step.AGREEMENT -> {
                if (code != 100_000) throw BandError.Authentication()
                accepted = true
            }
            Step.CONNECTED -> {
                if (code != 100_000) throw BandError.Authentication()
            }
            else -> {}
        }
        steps.removeAt(0)
    }
}

enum class GPSControl {
    START, STOP, IGNORE;

    companion object {
        fun parse(command: Int, fields: Map<Int, ByteArray>): GPSControl {
            if (fields[127] != null) return IGNORE
            val f1 = fields[1]
            if (command == 2 && f1?.contentEquals(byteArrayOf(1)) == true) return START
            if ((command == 2 || command == 8) && f1?.contentEquals(byteArrayOf(0)) == true) return STOP
            return IGNORE
        }
    }
}

class GPSSetup {
    private var commands: Set<Int> = emptySet()
    private var awaitingStart = false
    private var requested = false
    private var accepted = false
    var pendingUpdates: Int = 0
        private set

    fun reset() {
        commands = emptySet()
        awaitingStart = false
        requested = false
        accepted = false
        pendingUpdates = 0
    }

    fun start(supported: Set<Int>): ByteArray? {
        reset()
        if (4 !in supported) return null
        commands = supported
        awaitingStart = true
        return Wire.tlv(1, ByteArray(8) { 1 }) + byteArrayOf(2, 1, 1)
    }

    fun expects(cmd: Int): Boolean =
        (cmd == 4 && awaitingStart) || (cmd == 7 && pendingUpdates > 0)

    fun update(nowSec: Long = System.currentTimeMillis() / 1000, location: Pair<Double, Double>): ByteArray? {
        if (!accepted || 7 !in commands) return null
        pendingUpdates += 1
        return locationPayload(nowSec, location)
    }

    fun receive(
        cmd: Int,
        fields: Map<Int, ByteArray>,
        nowSec: Long = System.currentTimeMillis() / 1000,
        location: Pair<Double, Double>? = null,
    ): List<Pair<Int, ByteArray>> {
        val writes = ArrayList<Pair<Int, ByteArray>>()
        when {
            cmd == 4 && awaitingStart -> {
                awaitingStart = false
                accepted = Wire.integer(fields[127]) == 100_000
            }
            cmd == 6 && fields.size == 1 && fields[1]?.contentEquals(byteArrayOf(2)) == true -> {
                writes.add(6 to Wire.ok)
                if (requested) return writes
                requested = true
            }
            cmd == 7 && pendingUpdates > 0 && fields[127] != null -> {
                pendingUpdates -= 1
                return emptyList()
            }
            else -> return emptyList()
        }
        if (!accepted || 7 !in commands) return writes
        val update = locationPayload(nowSec, location)
        val count = if (cmd == 4 && requested) 2 else 1
        pendingUpdates += count
        repeat(count) { writes.add(7 to update) }
        return writes
    }

    companion object {
        fun locationPayload(nowSec: Long = System.currentTimeMillis() / 1000, location: Pair<Double, Double>? = null): ByteArray {
            val stamp = Wire.tlv(1, Wire.big32(nowSec.coerceAtLeast(0)))
            val lat = location?.first?.takeIf { it.isFinite() && it in -90.0..90.0 } ?: 0.0
            val lon = location?.second?.takeIf { it.isFinite() && it in -180.0..180.0 } ?: 0.0
            return stamp + Wire.tlv(2, Wire.leDouble(lat)) + Wire.tlv(3, Wire.leDouble(lon))
        }
    }
}

class GPSBatch(options: Map<Int, ByteArray> = emptyMap()) {
    val limit: Int = run {
        val req = if (options[3]?.firstOrNull()?.toInt() == 2) {
            options[4]?.firstOrNull()?.toInt()?.and(0xff) ?: 1
        } else 1
        req.coerceIn(1, 16)
    }
    var count: Int = 0
        private set
    private val samples = ByteArrayOutputStream()

    fun add(point: ByteArray): ByteArray? {
        val sample = Wire.fields(point)[0x81]
        if (sample == null || sample.isEmpty() || (sample[0].toInt() and 0xff) != 0x82) {
            throw BandError.Packet()
        }
        samples.write(sample)
        count += 1
        if (count < limit) return null
        val result = Wire.tlv(0x81, samples.toByteArray())
        count = 0
        samples.reset()
        return result
    }
}

sealed class BandReply {
    data object Ignored : BandReply()
    data object Expired : BandReply()
    data class Fields(val fields: Map<Int, ByteArray>) : BandReply()

    companion object {
        fun decode(
            body: ByteArray,
            key: ByteArray,
            setup: BandSetup?,
            awaitingGPS: Boolean = false,
            closingGPS: Boolean = false,
            gpsSetup: GPSSetup = GPSSetup(),
        ): BandReply {
            if (body.size < 2) throw BandError.Packet()
            val service = body[0].toInt() and 0xff
            val cmd = body[1].toInt() and 0xff
            val fields = Wire.fields(body.copyOfRange(2, body.size))
            val encrypted = fields[0x7e]
            val iv = fields[0x7d]
            if (encrypted != null && iv != null) {
                return Fields(Wire.fields(BandCipher.open(encrypted, key, iv)))
            }
            if (fields[0x7e] != null || fields[0x7d] != null || fields[0x7c]?.contentEquals(byteArrayOf(1)) == true) {
                throw BandError.Packet()
            }
            if (awaitingGPS && body.contentEquals(byteArrayOf(0x18, 3) + Wire.ok)) return Fields(fields)
            if (closingGPS && body.contentEquals(byteArrayOf(0x18, 3) + Wire.tlv(127, Wire.big32(0x1e465L)))) {
                return Fields(fields)
            }
            if (service == 0x18 && gpsSetup.expects(cmd) && body.size == 8 && fields[127]?.size == 4) {
                return Fields(fields)
            }
            val expected = setup?.packet()
            val matches = expected?.first == service && expected.second == cmd
            val battery = service == 1 && cmd == 8
            if ((matches || battery) && Wire.integer(fields[127]) == 0x186a4) return Expired
            val unsolicitedEvent = (service == 1 && cmd == 0x10) ||
                (service == 15 && cmd == 4) ||
                (service == 11 && cmd == 1) ||
                (service == 55 && cmd == 1) ||
                (service == 0x25 && cmd in 1..3)
            if (!(matches || battery || unsolicitedEvent)) {
                return Ignored
            }
            return Fields(fields)
        }
    }
}

object OperationReply {
    private val clearWritePairs = setOf(
        12 to 1, 1 to 4, 1 to 26, 1 to 5, 1 to 9, 1 to 11, 1 to 12, 1 to 27,
        7 to 1, 7 to 2, 7 to 7, 7 to 19, 7 to 22, 7 to 23, 7 to 29, 7 to 33, 7 to 34, 7 to 36, 7 to 37,
        2 to 1, 2 to 4, 2 to 8, 11 to 3, 32 to 9, 8 to 1,
        15 to 1, 15 to 5, 15 to 8, 15 to 9, 15 to 11, 15 to 12, 39 to 3
    )

    private val clearReadPairs = setOf(
        15 to 10, 15 to 2, 15 to 6, 39 to 6, 39 to 8, 39 to 9,
        1 to 3, 1 to 49, 1 to 53, 1 to 55,
        7 to 10, 7 to 11, 7 to 12, 7 to 13,
        23 to 7, 23 to 8, 25 to 1, 25 to 5,
        44 to 1, 44 to 3, 44 to 7, 52 to 1, 8 to 3, 39 to 1, 39 to 2
    )

    fun payload(service: Int, cmd: Int, bytes: ByteArray, key: ByteArray): ByteArray {
        val fields = runCatching { Wire.fields(bytes) }.getOrNull()
        val cipher = fields?.get(126)
        val iv = fields?.get(125)
        if (cipher != null && iv != null) {
            return BandCipher.open(cipher, key, iv)
        }
        if (service == 44 && cmd == 5) {
            if (bytes.size <= 6) throw BandError.Packet()
            return bytes
        }
        if (fields == null || fields[126] != null || fields[125] != null ||
            fields[124]?.contentEquals(byteArrayOf(1)) == true
        ) {
            throw BandError.Packet()
        }
        val pair = service to cmd
        if (pair in clearWritePairs) {
            val code = Wire.integer(fields[127])
            if (service == 15 && cmd == 9 && code == 0x186a3) return ByteArray(0)
            if (service == 39 && cmd == 3 && code == 0) return ByteArray(0)
            if (fields[127] != null && code != 100_000) {
                throw SyncFailure.Declined(code ?: 0)
            }
            return ByteArray(0)
        }
        if (pair in clearReadPairs || (service == 40 && cmd in 1..8)) {
            return bytes
        }
        val code = Wire.integer(fields[127])
        if (code != null && code != 100_000 && code != 0) {
            throw SyncFailure.Declined(code)
        }
        throw BandError.Packet()
    }
}

class DownloadWindow(
    val id: Int,
    val start: Int,
    length: Int,
) {
    private val bytes = ByteArray(length)
    private val present = BooleanArray(length)
    var remaining: Int = length
        private set

    fun add(block: ByteArray) {
        if (block.size <= 6 || (block[0].toInt() and 0xff) != id) throw BandError.Packet()
        val blockOffset = Wire.integer(block.copyOfRange(1, 5)) ?: throw BandError.Packet()
        val offset = blockOffset - start
        if (offset < 0 || offset + block.size - 6 > bytes.size) throw BandError.Packet()
        for (i in 6 until block.size) {
            val at = offset + (i - 6)
            val byte = block[i]
            if (present[at]) {
                if (bytes[at] != byte) throw BandError.Packet()
            } else {
                bytes[at] = byte
                present[at] = true
                remaining -= 1
            }
        }
    }

    val complete: ByteArray? get() = if (remaining == 0) bytes else null
}

enum class WeatherEvent {
    REFRESH, ACKNOWLEDGE, IGNORE;

    companion object {
        val ack: ByteArray = Wire.ok

        fun parse(fields: Map<Int, ByteArray>): WeatherEvent {
            if (Wire.integer(fields[127]) == 0x186aa) return REFRESH
            val f1 = fields[1]
            if (f1?.contentEquals(byteArrayOf(1)) == true || f1?.contentEquals(byteArrayOf(2)) == true) {
                return REFRESH
            }
            if (Wire.integer(fields[1]) == 100_000 || Wire.integer(fields[127]) == 100_000) return IGNORE
            return ACKNOWLEDGE
        }
    }
}

enum class BandCapture {
    IDLE, ACTIVE;

    fun next(enabled: Boolean, confirmed: Boolean): Pair<BandCapture, Boolean> {
        if (!enabled) return IDLE to false
        return if (this == IDLE && confirmed) ACTIVE to true else this to false
    }
}

class BandDay(val start: Long, val end: Long) {
    var index: Int = 0
        private set
    var count: Int? = null
        private set
    private var supported = false
    val readings = HashMap<Int, HashMap<Long, Int>>()

    val request: Triple<Int, Int, ByteArray>?
        get() {
            if (!supported) return Triple(1, 3, Wire.tlv(0x81, byteArrayOf(2, 1, 7, 3, 2, 10, 11)))
            val total = count ?: return Triple(
                7, 10,
                byteArrayOf(0x81.toByte(), 0) + Wire.tlv(3, Wire.big32(start)) + Wire.tlv(4, Wire.big32(end))
            )
            if (index >= total) return null
            return Triple(7, 11, Wire.tlv(0x81, Wire.tlv(2, Wire.big16(index))))
        }

    fun accept(fields: Map<Int, ByteArray>) {
        if (fields[127] != null && Wire.integer(fields[127]) != 100_000) {
            throw BandError.Unsupported()
        }
        val container = fields[0x81]
        val nested = container?.let { Wire.fields(it) } ?: fields
        if (!supported) {
            val svc = nested[2]
            val flags = nested[4]
            if (svc?.contentEquals(byteArrayOf(7)) != true || flags == null || flags.size != 2 || flags.any { it.toInt() == 0 }) {
                throw BandError.Unsupported()
            }
            supported = true
            return
        }
        val f2 = nested[2]
        if (f2 == null || f2.size != 2) throw BandError.Packet()
        val number = Wire.integer(f2) ?: throw BandError.Packet()
        if (count == null) {
            if (number > 144) throw BandError.Packet()
            count = number
            return
        }
        val baseBytes = nested[3]
        if (request == null || number != index || container == null || baseBytes == null || baseBytes.size != 4) {
            throw BandError.Packet()
        }
        val base = Wire.u32(baseBytes) ?: throw BandError.Packet()
        for ((tag, data) in Wire.entries(container)) {
            if (tag != 0x84) continue
            val item = Wire.fields(data)
            val offBytes = item[5]
            val features = item[6]
            if (offBytes == null || offBytes.size != 1 || features == null || features.isEmpty()) {
                throw BandError.Packet()
            }
            val offset = offBytes[0].toInt() and 0xff
            val time = base + offset * 60L
            if (time < start || time > end) continue
            var pos = 0
            val first = features[pos++].toInt() and 0xff
            var mask = first and 127
            if ((first and 128) != 0) {
                if (pos >= features.size) throw BandError.Packet()
                val extra = features[pos++].toInt() and 0xff
                mask = mask or (extra shl 8)
            }
            for (bit in 0 until 16) {
                if ((mask and (1 shl bit)) == 0) continue
                val width = if (bit < 5) 2 else 1
                if (pos + width > features.size) throw BandError.Packet()
                val value = Wire.integer(features.copyOfRange(pos, pos + width)) ?: throw BandError.Packet()
                pos += width
                val keep = bit in setOf(1, 2, 3) ||
                    (bit in setOf(6, 9) && value in 20..250) ||
                    (bit == 8 && value in 1..100)
                if (keep) {
                    readings.getOrPut(bit) { HashMap() }[time] = value
                }
            }
        }
        index += 1
    }

    val samples: List<Sample>
        get() {
            val metrics = mapOf(
                1 to Metric.STEPS,
                2 to Metric.ENERGY,
                3 to Metric.DISTANCE,
                6 to Metric.PULSE,
                8 to Metric.OXYGEN,
                9 to Metric.RESTING,
            )
            val out = ArrayList<Sample>()
            for ((bit, values) in readings) {
                val metric = metrics[bit] ?: continue
                for ((time, v) in values) {
                    out.add(Sample(kind = metric, start = time, end = time + 60, value = v))
                }
            }
            return out
        }
}
