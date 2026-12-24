package com.mali.openhuaweiband10.weather

import com.mali.openhuaweiband10.protocol.BandError
import com.mali.openhuaweiband10.protocol.Wire
import com.mali.openhuaweiband10.storage.label
import kotlinx.serialization.Serializable
import java.io.ByteArrayOutputStream
import kotlin.math.abs
import kotlin.math.asin
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

@Serializable
data class City(
    val id: Int,
    val name: String,
    val country: String? = null,
    val admin1: String? = null,
    val latitude: Double,
    val longitude: Double,
) {
    val title: String
        get() = listOfNotNull(name, admin1, country).filter { it.isNotBlank() }.joinToString(", ")

    fun named(names: List<String?>): City {
        for (candidate in names) {
            val trimmed = candidate?.trim() ?: continue
            if (trimmed.isNotEmpty() && trimmed.toByteArray(Charsets.UTF_8).size <= 120) {
                return City(id, trimmed, null, null, latitude, longitude)
            }
        }
        return this
    }

    fun matches(other: City): Boolean =
        id == other.id && latitude == other.latitude && longitude == other.longitude

    companion object {
        fun canReuseLocation(fixMillis: Long, nowMillis: Long): Boolean {
            val ageSec = (nowMillis - fixMillis) / 1000.0
            return ageSec >= 0 && ageSec < 12 * 3600
        }

        fun nearby(latitude: Double, longitude: Double): City = City(
            id = -1,
            name = label("My location", "Konumum"),
            latitude = (latitude * 100.0).roundToInt() / 100.0,
            longitude = (longitude * 100.0).roundToInt() / 100.0,
        )
    }
}

@Serializable
data class Forecast(
    val current: Current,
    val hourly: Hourly,
    val daily: Daily,
    val utc_offset_seconds: Int? = null,
    val air: Air? = null,
) {
    @Serializable
    data class Current(
        val time: Long,
        val temperature_2m: Double,
        val weather_code: Int,
        val relative_humidity_2m: Double? = null,
        val apparent_temperature: Double? = null,
        val wind_speed_10m: Double? = null,
        val wind_direction_10m: Double? = null,
    )

    @Serializable
    data class Hourly(
        val time: List<Long>,
        val temperature_2m: List<Double>,
        val weather_code: List<Int>,
        val uv_index: List<Double?>? = null,
        val precipitation_probability: List<Double?>? = null,
    )

    @Serializable
    data class Daily(
        val time: List<Long>,
        val sunrise: List<Long?>? = null,
        val sunset: List<Long?>? = null,
        val temperature_2m_min: List<Double>,
        val temperature_2m_max: List<Double>,
        val weather_code: List<Int>,
    )

    @Serializable
    data class Air(
        val pm2_5: Double? = null,
        val european_aqi: Double? = null,
    )

    val valid: Boolean
        get() {
            val n = daily.time.size
            val m = hourly.time.size
            return n > 0 && n == daily.temperature_2m_min.size && n == daily.temperature_2m_max.size &&
                n == daily.weather_code.size && m == hourly.temperature_2m.size && m == hourly.weather_code.size
        }

    // Verified against Huawei Health's CN weather icon table (0F/06 bit 2) and global fallback.
    fun icon(code: Int, cn: Boolean = true): Byte = when (code) {
        0 -> 0
        1, 2 -> 1
        3 -> 2
        45, 48 -> 18
        51, 53, 55, 61 -> 7
        56, 57, 66, 67 -> 19
        63, 81 -> 8
        65 -> if (cn) 9 else 8
        71, 77 -> if (cn) 14 else 13
        73 -> 15
        75 -> if (cn) 16 else 15
        80 -> 3
        82 -> if (cn) 10 else 8
        85, 86 -> 13
        95 -> 4
        96, 99 -> if (cn) 5 else 4
        else -> 99
    }.toByte()

    fun temp(t: Double): Byte = t.roundToInt().coerceIn(-127, 127).toByte()

    private fun byteVal(value: Double?, maxLimit: Double): Byte? {
        if (value == null || !value.isFinite() || value < 0) return null
        return minOf(maxLimit, value.roundToInt().toDouble()).toInt().toByte()
    }

    val startHour: Long
        get() {
            val local = current.time + (utc_offset_seconds ?: 0)
            val mod = ((local % 3600) + 3600) % 3600
            return maxOf(0L, current.time - mod)
        }

    val uv: Int?
        get() {
            val indices = hourly.time.indices.filter { hourly.time[it] >= startHour }.take(24)
            for (i in indices) {
                val n = byteVal(hourly.uv_index?.getOrNull(i), 15.0)
                if (n != null) return n.toInt() and 0xff
            }
            return null
        }

    fun currentPacket(
        city: String,
        basic: Int,
        extended: Int,
        capabilities: ByteArray,
        updatedAt: Long? = null,
    ): ByteArray {
        val cityBytes = city.toByteArray(Charsets.UTF_8)
        if (!valid || cityBytes.size > 120) throw BandError.Packet()
        fun has(bit: Int): Boolean =
            capabilities.size > bit / 8 && ((capabilities[bit / 8].toInt() and 0xff) and (1 shl (bit % 8))) != 0

        val useCnIcons = (extended and 4) != 0
        val now = ByteArrayOutputStream()
        val conditions = ByteArrayOutputStream()
        if ((basic and 1) != 0) {
            conditions.write(byteArrayOf(2, 1, icon(current.weather_code, cn = useCnIcons)))
        }
        val kmh = current.wind_speed_10m?.takeIf { it.isFinite() && it >= 0 }?.let { minOf(500, it.roundToInt()) }
        if ((basic and 2) != 0 && (kmh != null || current.wind_direction_10m != null)) {
            val limits = intArrayOf(1, 6, 12, 20, 29, 39, 50, 62, 75, 89, 103, 118)
            val force = limits.indexOfFirst { (kmh ?: 0) < it }.let { if (it < 0) 12 else it }
            var direction = 0
            val deg = current.wind_direction_10m
            if (deg != null && deg in 0.0..360.0) {
                val n = (deg.roundToInt() / 45.0).roundToInt() % 8
                direction = if (n == 0) 8 else n
            }
            conditions.write(byteArrayOf(3, 2, direction.toByte(), force.toByte()))
        }
        val condBytes = conditions.toByteArray()
        if (condBytes.isNotEmpty()) now.write(Wire.tlv(129, condBytes))
        if ((basic and 8) != 0) {
            val cur = current.temperature_2m.roundToInt().toDouble()
            val low = minOf(daily.temperature_2m_min[0].roundToInt().toDouble(), cur)
            val high = maxOf(daily.temperature_2m_max[0].roundToInt().toDouble(), cur)
            now.write(Wire.tlv(133, byteArrayOf(6, 1, temp(low), 7, 1, temp(high))))
        }
        if ((basic and 16) != 0) now.write(Wire.tlv(8, cityBytes))
        if ((basic and 32) != 0) now.write(byteArrayOf(9, 1, temp(current.temperature_2m)))
        if ((basic and 64) != 0) now.write(byteArrayOf(10, 1, 0))
        if ((extended and 1) != 0) {
            now.write(Wire.tlv(12, Wire.big32(updatedAt ?: current.time)))
            now.write(Wire.tlv(13, byteArrayOf(0, 0, 0, 0)))
        }
        if (has(47)) {
            uv?.let { now.write(byteArrayOf(15, 1, it.toByte())) }
        }
        val out = now.toByteArray()
        if (out.isEmpty()) throw BandError.Unsupported()
        return out
    }

    fun forecastPacket(
        basic: Int,
        extended: Int,
        sky: Int,
        capabilities: ByteArray,
        location: City?,
    ): ByteArray {
        if (!valid) throw BandError.Packet()
        val detailed = capabilities.size > 24 && ((capabilities[24].toInt() and 0xff) and 1) != 0
        val useCnIcons = (extended and 4) != 0
        val includeIcons = (basic and 1) != 0 || useCnIcons

        val hours = ByteArrayOutputStream()
        val futureHours = hourly.time.indices.filter { hourly.time[it] > current.time }
        val hourIndices = (if (futureHours.size >= 24) futureHours else hourly.time.indices.filter { hourly.time[it] >= startHour }).take(24)
        for (i in hourIndices) {
            val h = ByteArrayOutputStream()
            h.write(Wire.tlv(3, Wire.big32(hourly.time[i])))
            if (includeIcons) h.write(byteArrayOf(4, 1, icon(hourly.weather_code[i], cn = useCnIcons)))
            if ((basic and 40) != 0) h.write(byteArrayOf(5, 1, temp(hourly.temperature_2m[i])))
            if (detailed) {
                byteVal(hourly.precipitation_probability?.getOrNull(i), 100.0)?.let { h.write(byteArrayOf(6, 1, it)) }
                byteVal(hourly.uv_index?.getOrNull(i), 15.0)?.let { h.write(byteArrayOf(7, 1, it)) }
            }
            hours.write(Wire.tlv(130, h.toByteArray()))
        }

        fun minuteStamp(t: Long): Long = (t / 60L) * 60L
        val days = ByteArrayOutputStream()
        for (i in daily.time.indices.take(8)) {
            val day = daily.time[i]
            val stamp = day + 7L * 3600L
            if (stamp < 0 || stamp > 0xffffffffL) throw BandError.Packet()
            val d = ByteArrayOutputStream()
            d.write(Wire.tlv(18, Wire.big32(stamp)))
            if (includeIcons) d.write(byteArrayOf(19, 1, icon(daily.weather_code[i], cn = useCnIcons)))
            if ((basic and 8) != 0) {
                d.write(byteArrayOf(20, 1, temp(daily.temperature_2m_max[i]), 21, 1, temp(daily.temperature_2m_min[i])))
            }
            if ((sky and 1) != 0) {
                daily.sunrise?.getOrNull(i)?.takeIf { it > 0 }?.let { d.write(Wire.tlv(22, Wire.big32(minuteStamp(it)))) }
                daily.sunset?.getOrNull(i)?.takeIf { it > 0 }?.let { d.write(Wire.tlv(23, Wire.big32(minuteStamp(it)))) }
                if (location != null) {
                    val (rise, set) = Lunar.events(day, location)
                    rise?.let { d.write(Wire.tlv(26, Wire.big32(minuteStamp(it)))) }
                    set?.let { d.write(Wire.tlv(27, Wire.big32(minuteStamp(it)))) }
                }
            }
            if ((sky and 2) != 0) {
                d.write(byteArrayOf(30, 1, Lunar.phase(day + 43200L).toByte()))
            }
            days.write(Wire.tlv(145, d.toByteArray()))
        }
        val hBytes = hours.toByteArray()
        return (if (hBytes.isEmpty()) ByteArray(0) else Wire.tlv(129, hBytes)) + Wire.tlv(144, days.toByteArray())
    }
}

@Serializable
data class MarineReport(
    val latitude: Double,
    val longitude: Double,
    val hourly: Hourly,
) {
    @Serializable
    data class Hourly(
        val time: List<Long>,
        val sea_level_height_msl: List<Double?>,
    )

    data class Turn(val time: Long, val high: Boolean, val metres: Double)

    fun turns(near: City, after: Long, days: Int = 1): List<Turn> {
        val rad = Math.PI / 180.0
        val a = sin((latitude - near.latitude) * rad / 2.0).pow(2) +
            cos(latitude * rad) * cos(near.latitude * rad) * sin((longitude - near.longitude) * rad / 2.0).pow(2)
        if (a !in 0.0..1.0 || 12742.0 * asin(sqrt(a)) > 20.0) return emptyList()
        val t = hourly.time
        val levels = hourly.sea_level_height_msl
        if (t.size != levels.size || t.size < 5) return emptyList()
        val span = maxOf(1, days) * 86400L
        val result = ArrayList<Turn>()
        for (i in 2 until t.size - 2) {
            if (t[i] < after || t[i] >= after + span) continue
            val okTimes = (-2..2).all { d -> t[i + d] == t[i] + d * 3600L }
            if (!okTimes) continue
            val h = (-2..2).mapNotNull { d -> levels[i + d]?.takeIf { it.isFinite() } }
            if (h.size != 5) continue
            val maxH = h.max()
            val minH = h.min()
            val high = h[2] > h[1] && h[2] >= h[3] && h[2] == maxH
            val low = h[2] < h[1] && h[2] <= h[3] && h[2] == minH
            if ((!high && !low) || (maxH - minH) < 0.0199) continue
            val turn = Turn(t[i], high, h[2])
            val prev = result.lastOrNull()
            if (prev != null && prev.high == high) {
                if (if (high) turn.metres > prev.metres else turn.metres < prev.metres) {
                    result[result.lastIndex] = turn
                }
            } else {
                result.add(turn)
            }
        }
        return result
    }

    // CRITICAL INVARIANT: 0x84 (tides) MUST appear BEFORE 0x03 (station name).
    fun tidePacket(station: String, near: City, from: Long, days: Int = 8): ByteArray {
        val points = turns(near, from, days).take(40)
        if (points.isEmpty()) return byteArrayOf(0x81.toByte(), 0)
        val nameOut = ByteArrayOutputStream()
        var i = 0
        while (i < station.length) {
            val cp = station.codePointAt(i)
            val charBytes = String(Character.toChars(cp)).toByteArray(Charsets.UTF_8)
            if (nameOut.size() + charBytes.size > 60) break
            nameOut.write(charBytes)
            i += Character.charCount(cp)
        }
        val name = nameOut.toByteArray()
        if (name.isEmpty()) return byteArrayOf(0x81.toByte(), 0)
        val entries = ByteArrayOutputStream()
        for (point in points) {
            if (point.time < 0 || point.time > 0xffffffffL) continue
            val cm = (point.metres * 100.0).roundToInt().coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt())
            val height = Wire.big16(cm and 0xffff)
            val item = Wire.tlv(6, Wire.big32(point.time)) +
                byteArrayOf(7, 1, if (point.high) 2 else 1) +
                Wire.tlv(8, height)
            entries.write(Wire.tlv(0x85, item))
        }
        val entryBytes = entries.toByteArray()
        if (entryBytes.isEmpty()) return byteArrayOf(0x81.toByte(), 0)
        val group = Wire.tlv(0x84, entryBytes) + Wire.tlv(3, name)
        return Wire.tlv(0x81, Wire.tlv(0x82, group))
    }
}

object Lunar {
    private fun elongation(time: Double): Double {
        val d = time / 86400.0 - 10957.5
        val rad = Math.PI / 180.0
        val sun = (357.5291 + 0.98560028 * d) * rad
        val moon = (134.9634 + 13.064993 * d) * rad
        val f = (93.2721 + 13.229350 * d) * rad
        val mean = 297.8502 + 12.19074912 * d
        val twice = 2.0 * mean * rad
        val solar = 1.9146 * sin(sun) + 0.0200 * sin(2.0 * sun)
        val lunar = 6.289 * sin(moon) + 1.274 * sin(twice - moon) + 0.658 * sin(twice) +
            0.214 * sin(2.0 * moon) - 0.185 * sin(sun) - 0.114 * sin(2.0 * f) +
            0.059 * sin(twice - 2.0 * moon) + 0.057 * sin(twice - sun - moon) +
            0.053 * sin(twice + moon) + 0.046 * sin(twice - sun)
        val angle = mean + lunar - solar
        return angle - 360.0 * floor(angle / 360.0)
    }

    fun details(timeSec: Long, offsetSec: Int = 0): Pair<Int, Int> {
        val now = timeSec.toDouble()
        val angle = elongation(now)
        val fraction = (1.0 - cos(angle * Math.PI / 180.0)) / 2.0
        var start = now - angle / 360.0 * 29.53058867 * 86400.0
        repeat(6) {
            val delta = elongation(start)
            start -= (if (delta > 180.0) delta - 360.0 else delta) * 86400.0 / 12.19
        }
        val today = floor((now + offsetSec) / 86400.0)
        val first = floor((start + offsetSec) / 86400.0)
        val illumination = (fraction * 100.0).roundToInt()
        val day = (1 + (today - first).toInt()).coerceIn(1, 30)
        return illumination to day
    }

    fun phase(timeSec: Long): Int {
        val degrees = elongation(timeSec.toDouble()).roundToInt()
        val bounds = intArrayOf(6, 83, 96, 173, 186, 263, 276, 353)
        val idx = bounds.indexOfFirst { degrees <= it }
        return if (idx >= 0) idx + 1 else 1
    }

    fun events(daySec: Long, city: City): Pair<Long?, Long?> {
        val rad = Math.PI / 180.0
        val lat = city.latitude * rad
        fun altitude(time: Long): Double {
            val d = time / 86400.0 - 10957.5
            val m = (134.963 + 13.064993 * d) * rad
            val f = (93.272 + 13.229350 * d) * rad
            val lon = (218.316 + 13.176396 * d + 6.289 * sin(m)) * rad
            val b = 5.128 * rad * sin(f)
            val eps = (23.4397 - 0.0000004 * d) * rad
            val ra = atan2(sin(lon) * cos(eps) - tan(b) * sin(eps), cos(lon))
            val dec = asin(sin(b) * cos(eps) + cos(b) * sin(eps) * sin(lon))
            val hour = (280.46061837 + 360.98564736629 * d + city.longitude) * rad - ra
            val a = sin(lat) * sin(dec) + cos(lat) * cos(dec) * cos(hour)
            return asin(a.coerceIn(-1.0, 1.0)) / rad - 0.125
        }
        fun firstCrossing(from: Long, rising: Boolean): Long? {
            var previous = altitude(from)
            for (i in 1..96) {
                val t = from + 900L * i
                val a = altitude(t)
                if ((previous < 0) != (a < 0) && (a >= 0) == rising) {
                    val crossing = t - 900L + (-previous / (a - previous) * 900.0).roundToInt()
                    return if (crossing in 0..0xffffffffL) crossing else null
                }
                previous = a
            }
            return null
        }
        val rise = firstCrossing(daySec, rising = true)
        val set = firstCrossing(rise ?: daySec, rising = false)
        return rise to set
    }
}

@Serializable
data class SavedWeather(
    val city: City,
    val forecast: Forecast,
    val locationTimeMillis: Long? = null,
    val marine: MarineReport? = null,
) {
    val fresh: Boolean
        get() = forecast.valid && abs(System.currentTimeMillis() / 1000.0 - forecast.current.time) <= 7200.0
}
