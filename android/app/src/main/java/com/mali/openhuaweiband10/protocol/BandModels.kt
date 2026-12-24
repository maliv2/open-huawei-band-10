package com.mali.openhuaweiband10.protocol

import com.mali.openhuaweiband10.storage.label
import kotlinx.serialization.Serializable
import java.io.ByteArrayOutputStream
import java.util.Calendar
import kotlin.math.roundToInt

sealed class OperationContext {
    data object Device : OperationContext()
    data object Sync : OperationContext()
    data object Measurement : OperationContext()
    data object Alarms : OperationContext()
    data object Faces : OperationContext()
    data object Weather : OperationContext()
    data object Display : OperationContext()
    data object Notification : OperationContext()
    data object Profile : OperationContext()
    data object Zones : OperationContext()
    data object Backup : OperationContext()
    data object Clock : OperationContext()
    data object Find : OperationContext()
    data class Setting(val id: String, val value: Boolean) : OperationContext()

    fun requestedValue(forId: String): Boolean? =
        (this as? Setting)?.takeIf { it.id == forId }?.value
}

enum class Category {
    ACTIVITY, SLEEP, TRUE_SLEEP, STRESS, WORKOUTS;

    val title: String
        get() = when (this) {
            ACTIVITY -> label("Activity · 24 hours", "Aktivite · 24 saat")
            SLEEP -> label("Basic sleep · 48 hours", "Temel uyku · 48 saat")
            TRUE_SLEEP -> label("TruSleep · 7 days", "TruSleep · 7 gün")
            STRESS -> label("Stress · 7 days", "Stres · 7 gün")
            WORKOUTS -> label("Workouts · 30 days", "Antrenmanlar · 30 gün")
        }
}

enum class WeatherIssue(val code: Int) {
    NETWORK(0), LOCATION(1), DISABLED(2);

    val payload: ByteArray get() = Wire.tlv(0x81, byteArrayOf(2, 1, code.toByte()))
}

enum class MonitorAlert(val command: Int) {
    HIGH_PULSE(0x1d),
    LOW_PULSE(0x22),
    LOW_OXYGEN(0x25);

    val title: String
        get() = when (this) {
            HIGH_PULSE -> label("High heart rate", "Yüksek nabız")
            LOW_PULSE -> label("Low heart rate", "Düşük nabız")
            LOW_OXYGEN -> label("Low SpO₂", "Düşük SpO₂")
        }

    val choices: List<Int>
        get() = when (this) {
            HIGH_PULSE -> listOf(0, 100, 110, 120, 130, 140, 150)
            LOW_PULSE -> listOf(0, 40, 45, 50, 60)
            LOW_OXYGEN -> listOf(0, 75, 80, 85, 90, 92)
        }

    val defaultValue: Int
        get() = when (this) {
            HIGH_PULSE -> 100
            LOW_PULSE -> 60
            LOW_OXYGEN -> 92
        }

    fun selectionText(saved: Int?): String {
        if (saved != null && saved in choices) return display(saved)
        return display(defaultValue) + label(" (default)", " (varsayılan)")
    }

    fun display(value: Int): String {
        if (value == 0) return label("Off", "Kapalı")
        return value.toString() + if (this == LOW_OXYGEN) "%" else label(" bpm", " atım/dk")
    }

    fun payload(value: Int): ByteArray {
        if (value !in choices) throw BandError.Packet()
        return if (value == 0) byteArrayOf(1, 1, 0) else byteArrayOf(1, 1, 1, 2, 1, value.toByte())
    }
}

data class BandSetting(
    val titleEn: String,
    val titleTr: String,
    val service: Int,
    val command: Int,
    val isHealth: Boolean = false,
) {
    val id: String get() = "$service/$command"
    val title: String get() = label(titleEn, titleTr)

    fun data(on: Boolean): ByteArray {
        val value: Byte = if (on) 1 else 0
        if (service == 2 && command == 4) return Wire.tlv(129, byteArrayOf(2, 1, value, 3, 1, value))
        if (service == 2 && command == 8) return byteArrayOf(1, 1, if (on) 0 else 1)
        if (service == 32) {
            if (!on) return byteArrayOf(1, 1, 2)
            return stressCalibration(score = 45)
        }
        return if (command == 7) {
            Wire.tlv(129, byteArrayOf(2, 1, value, 3, 1, 60, 4, 2, 8, 0, 5, 2, 22, 0, 6, 1, 127))
        } else {
            byteArrayOf(1, 1, value)
        }
    }

    companion object {
        val NOTIFICATIONS = BandSetting("Sync phone notifications", "Telefon bildirimlerini eşitle", 2, 4)

        val ALL: List<BandSetting> = listOf(
            BandSetting("TruSleep", "TruSleep", 7, 22, isHealth = true),
            BandSetting("Automatic heart rate", "Otomatik nabız", 7, 23, isHealth = true),
            BandSetting("Automatic stress", "Otomatik stres", 32, 9, isHealth = true),
            BandSetting("Automatic SpO₂", "Otomatik SpO₂", 7, 36, isHealth = true),
            BandSetting("Mute when not worn", "Takılı değilken sessize al", 2, 8, isHealth = false),
            BandSetting("Raise to wake", "Kaldırınca uyandır", 1, 9, isHealth = false),
            BandSetting("Disconnect alert", "Bağlantı kesilme uyarısı", 11, 3, isHealth = false),
            BandSetting("Activity reminder · 08–22", "Hareket hatırlatıcısı · 08–22", 7, 7, isHealth = false),
        )

        val STRESS_BASELINE = floatArrayOf(
            19.381f, 5.5442f, 184.1779f, 33.4873f, 32.975f, 857.1f,
            0.4318f, 147.9991f, 208.3242f, 37.636f, 0f, 0f,
        )

        fun stressCalibration(
            score: Int,
            meanRR: Float? = null,
            timestamp: Long = System.currentTimeMillis() / 1000,
        ): ByteArray {
            val features = STRESS_BASELINE.copyOf()
            if (meanRR != null) features[5] = meanRR.coerceIn(300f, 1500f)
            val featureBytes = ByteArrayOutputStream(features.size * 4)
            for (f in features) featureBytes.write(Wire.big32(f.toBits().toLong() and 0xffffffffL))
            val clampedScore = score.coerceIn(1, 99).toByte()
            return byteArrayOf(1, 1, 1, 2, 1, clampedScore) +
                Wire.tlv(3, featureBytes.toByteArray()) +
                Wire.tlv(4, Wire.big32(timestamp))
        }
    }
}

@Serializable
data class BandAlarm(
    val id: Int = 0,
    val hour: Int = 7,
    val minute: Int = 0,
    val days: Int = 0,
    val enabled: Boolean = true,
    val name: String = "Alarm",
) {
    companion object {
        fun list(bytes: ByteArray): List<BandAlarm> {
            val output = ArrayList<BandAlarm>()
            for ((tag, item) in Wire.entries(bytes)) {
                if (tag != 130) continue
                val f = Wire.fields(item)
                if (f[5] == null && (f[4]?.firstOrNull()?.toInt() ?: 0) == 0) continue
                val time = f[5]
                val n = f[3]?.firstOrNull()?.toInt()?.and(0xff)
                if (time == null || time.size != 2 ||
                    (time[0].toInt() and 0xff) >= 24 || (time[1].toInt() and 0xff) >= 60 ||
                    n == null || n !in 1..5 || output.any { it.id == n }
                ) throw BandError.Packet()
                val title = String(f[7] ?: ByteArray(0), Charsets.UTF_8)
                output.add(
                    BandAlarm(
                        id = n,
                        hour = time[0].toInt() and 0xff,
                        minute = time[1].toInt() and 0xff,
                        days = f[6]?.firstOrNull()?.toInt()?.and(0xff) ?: 0,
                        enabled = f[4]?.contentEquals(byteArrayOf(1)) == true,
                        name = title,
                    )
                )
            }
            return output.sortedBy { it.id }
        }

        fun payload(rows: List<BandAlarm>): ByteArray {
            val list = ByteArrayOutputStream()
            for (alarm in rows) {
                val item = byteArrayOf(
                    3, 1, alarm.id.toByte(),
                    4, 1, if (alarm.enabled) 1 else 0,
                    5, 2, alarm.hour.toByte(), alarm.minute.toByte(),
                    6, 1, (alarm.days and 0x7f).toByte(),
                ) + Wire.tlv(7, alarm.name.toByteArray(Charsets.UTF_8))
                list.write(Wire.tlv(130, item))
            }
            val body = list.toByteArray()
            return Wire.tlv(129, if (body.isEmpty()) byteArrayOf(130.toByte(), 3, 3, 1, 1) else body)
        }
    }
}

object PhoneNotification {
    fun payload(title: String, body: String, id: Int, packageName: String = "com.mali.openhuaweiband10"): ByteArray {
        val texts = ByteArrayOutputStream()
        for ((type, text) in listOf(3 to title, 1 to body)) {
            if (text.isNotEmpty()) {
                texts.write(
                    Wire.tlv(
                        141,
                        byteArrayOf(14, 1, type.toByte(), 15, 1, 2) +
                            Wire.tlv(16, text.toByteArray(Charsets.UTF_8))
                    )
                )
            }
        }
        val packet = Wire.tlv(1, Wire.big16(id and 0xffff)) +
            byteArrayOf(2, 1, 127, 3, 1, 1) +
            Wire.tlv(132, Wire.tlv(140, texts.toByteArray()))
        return packet + Wire.tlv(17, packageName.take(64).toByteArray(Charsets.UTF_8))
    }
}

data class Face(
    val id: String,
    val version: String,
    val current: Boolean,
    val factory: Boolean,
    val title: String? = null,
) {
    val displayName: String
        get() = title ?: if (id.firstOrNull()?.isDigit() == true) {
            label("Unnamed watch face", "Adsız kadran")
        } else id

    val activate: ByteArray
        get() {
            val parts = id.split("_", limit = 2)
            val split = version.isEmpty() && parts.size == 2
            val name = if (split) parts[0] else id
            val ver = if (split) parts[1] else version
            return Wire.tlv(1, name.toByteArray(Charsets.UTF_8)) +
                Wire.tlv(2, ver.toByteArray(Charsets.UTF_8)) +
                byteArrayOf(3, 1, 1)
        }

    companion object {
        fun namesRequest(faces: List<Face>): ByteArray? {
            val items = ByteArrayOutputStream()
            for (face in faces) {
                val name = face.id.toByteArray(Charsets.UTF_8)
                if (name.size >= 16380) return null
                items.write(Wire.tlv(131, Wire.tlv(4, name)))
                if (items.size() >= 16384) return null
            }
            if (items.size() == 0) return null
            return byteArrayOf(1, 1, 1) + Wire.tlv(130, items.toByteArray())
        }

        fun named(faces: List<Face>, entries: ByteArray): List<Face> {
            val names = HashMap<String, String>()
            for ((tag, item) in Wire.entries(entries)) {
                if (tag != 131) continue
                val fields = runCatching { Wire.fields(item) }.getOrNull() ?: continue
                val id = fields[4]?.let { String(it, Charsets.UTF_8) } ?: continue
                val name = fields[5]?.let { String(it, Charsets.UTF_8) }
                    ?.trim { it.isWhitespace() || it.isISOControl() }
                    ?.takeIf { it.isNotEmpty() } ?: continue
                names[id] = name
            }
            return faces.map { it.copy(title = names[it.id]) }
        }

        fun list(bytes: ByteArray): List<Face> {
            val faces = ArrayList<Face>()
            for ((tag, item) in Wire.entries(bytes)) {
                if (tag != 0x82) continue
                val f = Wire.fields(item)
                val name = f[3]?.let { String(it, Charsets.UTF_8) }?.takeIf { it.isNotEmpty() } ?: continue
                val flags = f[5]?.firstOrNull()?.toInt()?.and(0xff) ?: continue
                faces.add(
                    Face(
                        id = name,
                        version = f[4]?.let { String(it, Charsets.UTF_8) } ?: "",
                        current = (flags and 1) != 0,
                        factory = (flags and 2) != 0,
                    )
                )
            }
            return faces
        }
    }
}

@Serializable
data class BandProfile(
    val height: Int = 170,
    val weight: Int = 70,
    val birthYear: Int = 1996,
    val birthMonth: Int = 1,
    val birthDay: Int = 1,
    val gender: Int = 0, // 0 = omit, 1 = male, 2 = female
) {
    fun age(nowMillis: Long = System.currentTimeMillis()): Int? {
        val now = Calendar.getInstance().apply { timeInMillis = nowMillis }
        var years = now.get(Calendar.YEAR) - birthYear
        val m = now.get(Calendar.MONTH) + 1
        val d = now.get(Calendar.DAY_OF_MONTH)
        if (m < birthMonth || (m == birthMonth && d < birthDay)) years -= 1
        return years.takeIf { it in 1..120 }
    }

    fun packet(nowMillis: Long = System.currentTimeMillis(), capabilities: ByteArray = ByteArray(0)): ByteArray {
        val age = age(nowMillis) ?: throw BandError.Packet()
        val out = ByteArrayOutputStream()
        out.write(byteArrayOf(1, 1, height.toByte(), 2, 1, weight.toByte(), 3, 1, age.toByte()))
        out.write(Wire.tlv(4, Wire.big32((birthYear.toLong() shl 16) or (birthMonth.toLong() shl 8) or birthDay.toLong())))
        if (gender != 0) out.write(byteArrayOf(5, 1, gender.toByte()))
        out.write(
            byteArrayOf(
                6, 1, (height * 0.42f).roundToInt().toByte(),
                7, 1, (height * 0.83f).roundToInt().toByte(),
            )
        )
        if (capabilities.size > 0xB3 / 8 && ((capabilities[0xB3 / 8].toInt() and 0xff) and 0x08) != 0) {
            out.write(Wire.tlv(0x0B, Wire.big32(weight.toLong() * 100L)))
        }
        return out.toByteArray()
    }

    companion object {
        fun pairing(
            heightText: String,
            weightText: String,
            year: Int,
            month: Int,
            day: Int,
            gender: Int,
            nowMillis: Long = System.currentTimeMillis(),
        ): BandProfile? {
            val h = heightText.toIntOrNull() ?: return null
            val w = weightText.toIntOrNull() ?: return null
            if (h !in 100..230 || w !in 30..200 || gender !in setOf(1, 2)) return null
            val profile = BandProfile(h, w, year, month, day, gender)
            val age = profile.age(nowMillis) ?: return null
            if (age !in 5..120) return null
            return profile
        }
    }
}

@Serializable
data class Zones(
    val limits: List<Int> = listOf(95, 114, 133, 152, 171, 190),
    val warning: Boolean = true,
    val threshold: Int = 180,
) {
    val valid: Boolean
        get() = limits.size == 6 && limits[0] >= 40 && limits[5] <= 220 &&
            (0 until 5).all { limits[it] < limits[it + 1] } &&
            threshold in 100..220

    private fun sportShifted(correction: Int): List<Int> {
        val out = ArrayList<Int>(6)
        for ((i, v) in limits.withIndex()) {
            val shifted = if (v > correction) v - correction else 0
            val floorVal = if (i == 0) 40 else out[i - 1] + 1
            val ceilingVal = if (i == 5) 220 else 219
            out.add(shifted.coerceIn(floorVal, ceilingVal))
        }
        return out
    }

    fun payload(extended: Boolean): ByteArray {
        if (!valid) throw BandError.Packet()
        val f = ByteArrayOutputStream()
        f.write(byteArrayOf(8, 1, if (warning) 1 else 0, 9, 1, threshold.toByte()))
        for ((i, n) in limits.withIndex()) f.write(byteArrayOf((i + 2).toByte(), 1, n.toByte()))
        f.write(byteArrayOf(11, 1, limits[5].toByte()))
        if (extended) {
            val (rest, hrr) = hrrThresholds(limits[5], DEFAULT_REST_HR)
            for ((i, n) in hrr.withIndex()) f.write(byteArrayOf((0x0d + i).toByte(), 1, n.toByte()))
            f.write(byteArrayOf(10, 1, 0, 12, 1, rest.toByte()))
        }
        return Wire.tlv(129, f.toByteArray())
    }

    fun p2pTrackData(messageId: Int = 1): ByteArray {
        if (!valid) throw BandError.Packet()
        val tlv = ByteArrayOutputStream()
        val warnEn: Byte = if (warning) 1 else 0
        for ((i, n) in limits.withIndex()) tlv.write(byteArrayOf((i + 2).toByte(), 1, n.toByte()))
        tlv.write(byteArrayOf(0x08, 1, warnEn, 0x09, 1, threshold.toByte(), 0x0a, 1, 0, 0x0b, 1, limits[5].toByte()))
        val (rest, hrr) = hrrThresholds(limits[5], DEFAULT_REST_HR)
        tlv.write(byteArrayOf(0x0c, 1, rest.toByte()))
        for ((i, n) in hrr.withIndex()) tlv.write(byteArrayOf((0x0d + i).toByte(), 1, n.toByte()))
        val (lthr, lthrZones) = lthrThresholds(limits[5], DEFAULT_REST_HR)
        tlv.write(byteArrayOf(0x3f, 1, lthr.toByte()))
        for ((i, n) in lthrZones.withIndex()) tlv.write(byteArrayOf((0x40 + i).toByte(), 1, n.toByte()))
        for ((correction, base) in listOf(6 to 0x12, 10 to 0x21, 5 to 0x30)) {
            val shifted = sportShifted(correction)
            val (sRest, sHrr) = hrrThresholds(shifted[5], DEFAULT_REST_HR)
            tlv.write(byteArrayOf(base.toByte(), 1, warnEn, (base + 1).toByte(), 1, 0, (base + 2).toByte(), 1, threshold.toByte()))
            for ((i, n) in shifted.withIndex()) tlv.write(byteArrayOf((base + 3 + i).toByte(), 1, n.toByte()))
            tlv.write(byteArrayOf((base + 9).toByte(), 1, sRest.toByte()))
            for ((i, n) in sHrr.withIndex()) tlv.write(byteArrayOf((base + 10 + i).toByte(), 1, n.toByte()))
        }
        val tlvBytes = tlv.toByteArray()
        val total = 36 + tlvBytes.size
        return Wire.le32(2) + Wire.le32(1) + Wire.le32(total) + Wire.le32(0) +
            Wire.le32(messageId) + ByteArray(16) + tlvBytes
    }

    fun p2pTrackPayload(seq: Int = 1): ByteArray {
        val data = p2pTrackData(seq)
        return byteArrayOf(1, 1, 2, 2, 2, ((seq ushr 8) and 0xff).toByte(), (seq and 0xff).toByte()) +
            Wire.tlv(3, "hw.unitedevice.track".toByteArray(Charsets.UTF_8)) +
            Wire.tlv(4, "hw.watch.health.p2p".toByteArray(Charsets.UTF_8)) +
            Wire.tlv(5, "UniteDeviceManagement".toByteArray(Charsets.UTF_8)) +
            Wire.tlv(6, "SystemApp".toByteArray(Charsets.UTF_8)) +
            Wire.tlv(7, data)
    }

    companion object {
        const val DEFAULT_REST_HR = 60

        val names: List<String>
            get() = listOf(
                label("Warm-up", "Isınma"),
                label("Fat burning", "Yağ Yakma"),
                label("Aerobic", "Aerobik"),
                label("Anaerobic", "Anaerobik"),
                label("Extreme", "Ekstrem"),
            )

        fun forAge(age: Int): Zones {
            val clampedAge = age.coerceIn(5, 120)
            val maxHR = (220 - clampedAge).coerceIn(100, 220)
            fun pct(p: Int) = (maxHR * p + 50) / 100
            return Zones(
                limits = listOf(pct(50), pct(60), pct(70), pct(80), pct(90), maxHR),
                warning = true,
                threshold = maxHR,
            )
        }

        fun supportsP2PTrack(capabilities: ByteArray): Boolean =
            capabilities.size > 6 && ((capabilities[6].toInt() and 0xff) and 0x40) != 0

        private fun hrrThresholds(maxHR: Int, restHR: Int): Pair<Int, List<Int>> {
            val rest = minOf(restHR, if (maxHR > 10) maxHR - 10 else 0)
            val reserve = maxHR - rest
            fun pct(p: Int) = minOf(219, rest + (reserve * p + 50) / 100)
            return rest to listOf(pct(59), pct(74), pct(84), pct(88), pct(95))
        }

        private fun lthrThresholds(maxHR: Int, restHR: Int): Pair<Int, List<Int>> {
            val rest = minOf(restHR, if (maxHR > 10) maxHR - 10 else 0)
            val reserve = maxHR - rest
            val lthr = minOf(219, rest + (reserve * 85 + 50) / 100)
            fun pct(p: Int) = minOf(219, (lthr * p + 50) / 100)
            return lthr to listOf(pct(102), pct(97), pct(89), pct(80), pct(67))
        }
    }
}

object Find {
    fun payload(start: Boolean): ByteArray {
        val names = Wire.tlv(1, "hw.unitedevice.finddevice".toByteArray(Charsets.UTF_8)) +
            Wire.tlv(2, "findDevice".toByteArray(Charsets.UTF_8))
        val item = Wire.tlv(5, Wire.big32(900_100_002L)) + byteArrayOf(6, 1, if (start) 2 else 1)
        return names + Wire.tlv(131, Wire.tlv(132, item))
    }

    fun phone(service: Int, f: Map<Int, ByteArray>): Boolean? {
        if (service == 11) {
            return when {
                f[1]?.contentEquals(byteArrayOf(1)) == true -> true
                f[1]?.contentEquals(byteArrayOf(0)) == true || f[1]?.contentEquals(byteArrayOf(2)) == true -> false
                else -> null
            }
        }
        if (service != 55) return null
        val match = listOf(1, 2).any { tag ->
            f[tag]?.let { String(it, Charsets.UTF_8).lowercase().contains("findphone") } == true
        }
        if (!match) return null
        val list = runCatching { Wire.fields(f[131] ?: ByteArray(0)) }.getOrNull()
        val item = list?.get(132)?.let { runCatching { Wire.fields(it) }.getOrNull() }
        val action = item?.get(6)?.firstOrNull()?.toInt()?.and(0xff)
        return if (action != null) action == 2 else true
    }
}

@Serializable
data class BandSnapshot(
    val dateMillis: Long = System.currentTimeMillis(),
    val alarms: List<BandAlarm> = emptyList(),
    val face: String? = null,
    val faceTitle: String? = null,
    val switches: Map<String, Boolean> = emptyMap(),
    val goal: Int? = null,
    val zones: Zones? = null,
) {
    fun addingMissing(to: List<BandAlarm>): List<BandAlarm> {
        val rows = to.toMutableList()
        for (alarm in alarms) {
            if (rows.any { it.hour == alarm.hour && it.minute == alarm.minute && it.days == alarm.days }) {
                continue
            }
            val id = (1..5).firstOrNull { n -> rows.none { it.id == n } } ?: throw BandError.Unsupported()
            rows.add(alarm.copy(id = id))
        }
        return rows.sortedBy { it.id }
    }
}
