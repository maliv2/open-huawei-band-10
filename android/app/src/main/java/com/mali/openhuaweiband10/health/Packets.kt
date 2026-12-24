package com.mali.openhuaweiband10.health

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

object Packets {
    data class Point(val time: Long, val lat: Double, val lon: Double)

    fun sample(timeSec: Double, latitude: Double, longitude: Double): ByteArray {
        val buf = ByteBuffer.allocate(12).order(ByteOrder.LITTLE_ENDIAN)
        buf.putInt(timeSec.toLong().toInt())
        buf.putInt((latitude * 1e7).roundToInt())
        buf.putInt((longitude * 1e7).roundToInt())
        return buf.array()
    }

    fun decode(data: ByteArray, offset: Int): Point? {
        if (offset < 0 || offset > data.size - 12) return null
        val buf = ByteBuffer.wrap(data, offset, 12).order(ByteOrder.LITTLE_ENDIAN)
        val time = buf.int.toLong() and 0xffffffffL
        val lat = buf.int / 1e7
        val lon = buf.int / 1e7
        if (abs(lat) > 90.0 || abs(lon) > 180.0) return null
        return Point(time, lat, lon)
    }

    fun haversineMeters(lat1: Double, lon1: Double, lat2: Double, lon2: Double): Double {
        val rad = Math.PI / 180.0
        val dLat = (lat2 - lat1) * rad
        val dLon = (lon2 - lon1) * rad
        val a = sin(dLat / 2) * sin(dLat / 2) +
            cos(lat1 * rad) * cos(lat2 * rad) * sin(dLon / 2) * sin(dLon / 2)
        val c = 2 * atan2(sqrt(a), sqrt(maxOf(0.0, 1.0 - a)))
        return 6_371_000.0 * c
    }
}

class RouteBuffer {
    private val pending = ByteArrayOutputStream()
    private var lastSecond: Long? = null

    fun append(point: ByteArray, elapsedSec: Double): ByteArray {
        val time = Packets.decode(point, 0)?.time ?: return ByteArray(0)
        if (lastSecond != null && time <= lastSecond!!) return ByteArray(0)
        lastSecond = time
        pending.write(point)
        return drain(elapsedSec)
    }

    fun drain(elapsedSec: Double): ByteArray {
        if (elapsedSec < 60.0) return ByteArray(0)
        val out = pending.toByteArray()
        pending.reset()
        return out
    }
}

class WorkoutTrack(
    data: ByteArray,
    starts: List<Int>,
    breaks: Set<Int>,
    window: LongRange,
) {
    data class Fix(val time: Long, val latitude: Double, val longitude: Double)
    data class Speed(val id: Long, var meters: Double = 0.0, var seconds: Int = 0) {
        val kmh: Double get() = if (seconds > 0) meters * 3.6 / seconds else 0.0
    }

    val fixes = ArrayList<Fix>()
    val gaps = HashSet<Int>()
    var meters: Double = 0.0
        private set
    var seconds: Int = 0
        private set
    val speeds = ArrayList<Speed>()

    init {
        val count = data.size / 12
        val edges = (starts.filter { it in 1 until count } + listOf(0, count)).toSortedSet().toList()
        for (idx in 0 until edges.size - 1) {
            val first = edges[idx]
            val end = edges[idx + 1]
            if (first >= end) continue
            val a = Packets.decode(data, first * 12)
            val b = Packets.decode(data, (end - 1) * 12)
            if (a != null && b != null && a.time <= b.time &&
                (b.time < window.first || a.time > window.last)
            ) continue
            var previous: Fix? = null
            for (i in first until end) {
                val sample = Packets.decode(data, i * 12)
                if (sample == null || sample.time !in window) {
                    previous = null
                    continue
                }
                val point = Fix(sample.time, sample.lat, sample.lon)
                val last = previous
                if (last == null || i in breaks) {
                    if (fixes.isNotEmpty()) gaps.add(fixes.size)
                } else {
                    val elapsed = (point.time - last.time).toInt()
                    val length = Packets.haversineMeters(last.latitude, last.longitude, point.latitude, point.longitude)
                    if (elapsed in 1..60 && length <= elapsed * 40.0) {
                        seconds += elapsed
                        meters += length
                        val minute = window.first + ((last.time - window.first) / 60) * 60
                        if (speeds.lastOrNull()?.id != minute) speeds.add(Speed(minute))
                        speeds.last().meters += length
                        speeds.last().seconds += elapsed
                    } else {
                        gaps.add(fixes.size)
                    }
                }
                previous = point
                fixes.add(point)
            }
        }
    }
}
