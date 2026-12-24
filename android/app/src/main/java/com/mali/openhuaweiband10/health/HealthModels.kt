package com.mali.openhuaweiband10.health

import com.mali.openhuaweiband10.protocol.BandError
import com.mali.openhuaweiband10.protocol.Wire
import com.mali.openhuaweiband10.storage.label
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.util.Calendar
import java.util.Locale
import kotlin.math.ln
import kotlin.math.roundToInt
import kotlin.math.sqrt

@Serializable
enum class Metric(val rawValue: String) {
    @SerialName("steps") STEPS("steps"),
    @SerialName("energy") ENERGY("energy"),
    @SerialName("distance") DISTANCE("distance"),
    @SerialName("pulse") PULSE("pulse"),
    @SerialName("oxygen") OXYGEN("oxygen"),
    @SerialName("sleep") SLEEP("sleep"),
    @SerialName("stages") STAGES("stages"),
    @SerialName("stress") STRESS("stress"),
    @SerialName("score") SCORE("score"),
    @SerialName("hrv") HRV("hrv"),
    @SerialName("breathing") BREATHING("breathing"),
    @SerialName("efficiency") EFFICIENCY("efficiency"),
    @SerialName("wakes") WAKES("wakes"),
    @SerialName("workout") WORKOUT("workout"),
    @SerialName("emotion") EMOTION("emotion"),
    @SerialName("resting") RESTING("resting"),
    @SerialName("sleepHeart") SLEEP_HEART("sleepHeart"),
    @SerialName("sleepOxygen") SLEEP_OXYGEN("sleepOxygen"),
    @SerialName("latency") LATENCY("latency"),
    @SerialName("hrvMin") HRV_MIN("hrvMin"),
    @SerialName("hrvMax") HRV_MAX("hrvMax"),
    @SerialName("hrvChange") HRV_CHANGE("hrvChange");

    val cumulative: Boolean get() = this in setOf(STEPS, ENERGY, DISTANCE)

    val title: String
        get() = when (this) {
            EMOTION -> label("Emotions", "Duygular")
            RESTING -> label("Resting heart rate", "Dinlenme nabzı")
            SLEEP_HEART -> label("Sleep heart rate", "Uykuda nabız")
            SLEEP_OXYGEN -> label("Sleep SpO₂", "Uykuda SpO₂")
            LATENCY -> label("Sleep latency · raw", "Uykuya dalma · ham")
            HRV_MIN -> label("HRV baseline min", "HRV referans alt sınırı")
            HRV_MAX -> label("HRV baseline max", "HRV referans üst sınırı")
            HRV_CHANGE -> label("HRV change · raw", "HRV değişimi · ham")
            STEPS -> label("Steps", "Adım")
            ENERGY -> label("Active calories", "Aktif kalori")
            DISTANCE -> label("Distance", "Mesafe")
            PULSE -> label("Heart rate", "Nabız")
            OXYGEN -> label("Blood oxygen", "Kan oksijeni")
            SLEEP, STAGES -> label("Sleep", "Uyku")
            STRESS -> label("Stress", "Stres")
            SCORE -> label("Sleep score", "Uyku puanı")
            HRV -> "HRV"
            BREATHING -> label("Breathing rate", "Solunum hızı")
            EFFICIENCY -> label("Sleep efficiency", "Uyku verimliliği")
            WAKES -> label("Wake count", "Uyanma sayısı")
            WORKOUT -> label("Workouts", "Antrenmanlar")
        }

    fun display(n: Int): String = when (this) {
        EMOTION -> when (n) {
            1 -> label("Unpleasant", "Olumsuz")
            2 -> label("Calm", "Sakin")
            3 -> label("Pleasant", "Olumlu")
            else -> "#$n"
        }
        PULSE, RESTING, SLEEP_HEART -> "$n bpm"
        ENERGY -> String.format(Locale.US, "%.1f kcal", n / 1000.0)
        DISTANCE -> String.format(Locale.US, "%.2f km", n / 1000.0)
        OXYGEN, SLEEP_OXYGEN, EFFICIENCY -> "$n%"
        HRV, HRV_MIN, HRV_MAX -> "$n ms"
        SLEEP, STAGES -> String.format(Locale.US, "%d:%02d", n / 3600, (n / 60) % 60)
        else -> n.toString()
    }

    fun subset(rows: List<Sample>): List<Sample> =
        rows.filter { it.kind == this || (this == SLEEP && it.kind == STAGES) }

    fun summary(rows: List<Sample>): String {
        val data = subset(rows)
        val last = data.lastOrNull() ?: return "—"
        if (this == SLEEP) {
            val seconds = Sample.asleep(data)
            return if (seconds == 0) "—" else display(seconds)
        }
        if (this == WORKOUT) return data.size.toString()
        val result = display(if (cumulative) data.sumOf { it.value } else last.value)
        return if (data.any { it.estimated == true }) {
            label("Estimated ", "Tahmini ") + result
        } else result
    }

    companion object {
        val overnight = listOf(SCORE, SLEEP_HEART, SLEEP_OXYGEN, HRV, BREATHING, EFFICIENCY)
        val summaries = overnight + RESTING
        val charts = listOf(SLEEP, PULSE, OXYGEN, STRESS, STEPS, ENERGY, DISTANCE)
        val healthOrder = charts + summaries
        val todayGrid = listOf(PULSE, STRESS, OXYGEN, SLEEP, STEPS, ENERGY, DISTANCE, RESTING)

        fun fromRaw(raw: String): Metric? = entries.firstOrNull { it.rawValue == raw }
    }
}

@Serializable
data class EnergyEstimate(
    val workout: Long,
    val total: Int,
    val energy: Map<String, Int>,
) {
    fun display(rows: List<Sample>): List<Sample> {
        if (total !in 1..100_000 || energy.size > 1440 ||
            energy.values.any { it !in 0..65535 } ||
            rows.none { !it.imported && it.kind == Metric.WORKOUT && it.start == workout }
        ) return rows
        return rows.map { original ->
            if (original.imported) return@map original
            when {
                original.kind == Metric.WORKOUT && original.start == workout ->
                    original.copy(details = original.details + (6 to total), estimated = true)
                original.kind == Metric.ENERGY && energy.containsKey(original.start.toString()) ->
                    original.copy(value = energy.getValue(original.start.toString()), estimated = true)
                else -> original
            }
        }
    }
}

@Serializable
data class Sample(
    val kind: Metric,
    val start: Long,
    val end: Long,
    val value: Int,
    val details: Map<Int, Int> = emptyMap(),
    val imported: Boolean = false,
    val estimated: Boolean? = null,
) {
    val id: String get() = "$imported-${kind.rawValue}-$start"

    val knownStage: Boolean
        get() = if (kind == Metric.SLEEP) value in setOf(6, 7) else kind == Metric.STAGES && value in 1..5

    val stage: String
        get() = when {
            (kind == Metric.SLEEP && value == 6) || (kind == Metric.STAGES && value == 1) -> label("Light", "Hafif")
            (kind == Metric.SLEEP && value == 7) || (kind == Metric.STAGES && value == 3) -> label("Deep", "Derin")
            kind == Metric.STAGES && value == 2 -> "REM"
            kind == Metric.STAGES && value == 4 -> label("Awake", "Uyanık")
            kind == Metric.STAGES && value == 5 -> if (imported) label("Asleep", "Uykuda") else label("Nap", "Şekerleme")
            else -> "#$value"
        }

    val workoutName: String
        get() = when (value) {
            1 -> label("Outdoor run", "Açık alan koşusu")
            2 -> label("Walk", "Yürüyüş")
            3 -> label("Cycling", "Bisiklet")
            4 -> label("Treadmill", "Koşu bandı")
            5 -> label("Indoor cycling", "İç mekan bisikleti")
            6 -> label("Pool swim", "Havuz yüzmesi")
            7 -> label("Open water", "Açık su")
            11 -> label("Hike", "Doğa yürüyüşü")
            16 -> label("Free training", "Serbest antrenman")
            20 -> label("Elliptical", "Eliptik")
            21 -> label("Rowing", "Kürek")
            else -> label("Workout", "Antrenman")
        }

    val workoutSeconds: Int
        get() = listOfNotNull(details[18], details[9]).firstOrNull { it > 0 }
            ?: maxOf(0L, end - start).toInt()

    val workoutWindow: LongRange
        get() = start until (if (end > start) end else start + workoutSeconds)

    fun workoutReadings(samples: List<Sample>): List<Sample> {
        val window = workoutWindow
        return samples.filter { it.imported == imported && it.start in window }
    }

    companion object {
        fun merged(old: List<Sample>, new: List<Sample>, overwrite: Boolean = true): List<Sample> {
            val map = LinkedHashMap<String, Sample>(old.size + new.size)
            for (row in old) map[row.id] = row
            for (row in new) {
                if (overwrite || !map.containsKey(row.id)) map[row.id] = row
            }
            return map.values.sortedWith(compareBy<Sample> { it.start }.thenBy { it.id })
        }

        private fun dayRangeSec(dayMillis: Long, calendar: Calendar = Calendar.getInstance()): Pair<Long, Long> {
            val cal = (calendar.clone() as Calendar).apply {
                timeInMillis = dayMillis
                set(Calendar.HOUR_OF_DAY, 0)
                set(Calendar.MINUTE, 0)
                set(Calendar.SECOND, 0)
                set(Calendar.MILLISECOND, 0)
            }
            val start = cal.timeInMillis / 1000
            cal.add(Calendar.DAY_OF_MONTH, 1)
            val end = cal.timeInMillis / 1000
            return start to end
        }

        fun today(rows: List<Sample>, dayMillis: Long, calendar: Calendar = Calendar.getInstance()): List<Sample> {
            val output = daily(rows, dayMillis, calendar).toMutableList()
            var cursor = dayRangeSec(dayMillis, calendar).first
            if (output.none { it.knownStage && it.start == cursor }) return output
            val prevCal = (calendar.clone() as Calendar).apply {
                timeInMillis = dayMillis
                add(Calendar.DAY_OF_MONTH, -1)
            }
            val prefix = ArrayList<Sample>()
            for (part in daily(rows, prevCal.timeInMillis, calendar).asReversed()) {
                if (!part.knownStage) continue
                if (part.end != cursor) break
                prefix.add(part)
                cursor = part.start
            }
            output.addAll(0, prefix.asReversed())
            return output
        }

        fun daily(rows: List<Sample>, dayMillis: Long, calendar: Calendar = Calendar.getInstance()): List<Sample> {
            val (a, b) = dayRangeSec(dayMillis, calendar)
            val result = rows.filter {
                it.kind != Metric.SLEEP && it.kind != Metric.STAGES && it.start in a until b
            }.toMutableList()
            val sleep = rows.filter {
                it.knownStage && it.start < b && it.end > a && it.end > it.start
            }
            data class Event(val time: Long, val index: Int, val entering: Boolean)
            val events = ArrayList<Event>(sleep.size * 2)
            for ((i, row) in sleep.withIndex()) {
                events.add(Event(maxOf(a, row.start), i, true))
                events.add(Event(minOf(b, row.end), i, false))
            }
            events.sortBy { it.time }
            val active = HashSet<Int>()
            var previous = a
            for (event in events) {
                if (previous < event.time && active.isNotEmpty()) {
                    val bestIdx = active.maxWith(Comparator { left, right ->
                        val x = sleep[left]
                        val y = sleep[right]
                        if (x.kind == y.kind) x.start.compareTo(y.start)
                        else if (x.kind == Metric.SLEEP) -1 else 1
                    })
                    val part = sleep[bestIdx].copy(start = previous, end = event.time)
                    val last = result.lastOrNull()
                    if (last != null && last.kind == part.kind && last.value == part.value && last.end == part.start) {
                        result[result.lastIndex] = last.copy(end = part.end)
                    } else {
                        result.add(part)
                    }
                }
                if (event.entering) active.add(event.index) else active.remove(event.index)
                previous = event.time
            }
            return result.sortedBy { it.start }
        }

        fun asleep(rows: List<Sample>): Int = rows.sumOf { row ->
            val isAsleep = if (row.kind == Metric.STAGES) {
                row.value in setOf(1, 2, 3, 5)
            } else {
                row.kind == Metric.SLEEP && row.value in setOf(6, 7)
            }
            if (isAsleep) maxOf(0L, row.end - row.start).toInt() else 0
        }

        fun minutes(readings: List<Sample>, kind: Metric): List<Sample> {
            return readings.filter { it.kind == kind }
                .groupBy { it.start / 60 }
                .map { (minute, rows) ->
                    val v = if (kind.cumulative) {
                        rows.sumOf { it.value }
                    } else {
                        (rows.sumOf { it.value }.toDouble() / rows.size).roundToInt()
                    }
                    Sample(kind = kind, start = minute * 60, end = minute * 60 + 60, value = v)
                }
                .sortedBy { it.start }
        }

        fun zoneTimes(minutes: List<Sample>, workout: Sample, limits: List<Int>): IntArray {
            val zones = IntArray(5)
            val windowEnd = workout.workoutWindow.last + 1
            for (point in minutes) {
                val i = limits.take(5).indexOfLast { it <= point.value }
                if (i >= 0) {
                    val dur = maxOf(0L, minOf(point.end, windowEnd) - maxOf(point.start, workout.start))
                    zones[i] += dur.toInt()
                }
            }
            return zones
        }

        fun latest(kind: Metric, rows: List<Sample>, nowSec: Long = System.currentTimeMillis() / 1000): Sample? {
            if (kind !in setOf(Metric.PULSE, Metric.RESTING, Metric.STRESS, Metric.OXYGEN, Metric.EMOTION)) return null
            val minTime = nowSec - 7 * 86400L
            return rows.lastOrNull { !it.imported && it.kind == kind && it.start in minTime..nowSec }
                ?: if (kind == Metric.RESTING) rows.lastOrNull { it.kind == kind && it.start in minTime..nowSec } else null
        }
    }
}

object HealthDecoder {
    fun summaryNumber(bytes: ByteArray?): Long? {
        if (bytes == null || bytes.size !in 1..8) return null
        var v = 0L
        for (b in bytes) v = (v shl 8) or (b.toLong() and 0xff)
        return if (v <= 0xffffffffL) v else null
    }

    fun number(bytes: ByteArray, offset: Int, length: Int = 4): Long {
        if (offset < 0 || offset + length > bytes.size) throw BandError.Packet()
        var v = 0L
        for (i in offset until offset + length) v = (v shl 8) or (bytes[i].toLong() and 0xff)
        return v
    }

    fun sleep(data: ByteArray, index: Int, window: LongRange): List<Sample> {
        if (Wire.integer(Wire.fields(data)[2]) != index) throw BandError.Packet()
        val rows = ArrayList<Sample>()
        for ((tag, item) in Wire.entries(data)) {
            if (tag != 0x83) continue
            val f = Wire.fields(item)
            val t = f[5]
            val stage = f[4]
            if (t == null || t.size != 6 || stage == null || stage.size != 1) throw BandError.Packet()
            val start = number(t, 0, 4)
            val end = start + number(t, 4, 2) * 60L
            if (end > start && end <= 0xffffffffL && start <= window.last && end > window.first) {
                rows.add(Sample(kind = Metric.SLEEP, start = start, end = end, value = stage[0].toInt() and 0xff))
            }
        }
        return rows
    }

    fun workoutIDs(data: ByteArray): List<Int> {
        if (data.isEmpty()) return emptyList()
        val fields = Wire.fields(data)
        val count: Int = when {
            fields[2] != null -> {
                val raw = fields[2]!!
                if (raw.isEmpty()) 0 else {
                    val parsed = Wire.integer(raw) ?: throw BandError.Packet()
                    if (parsed > 1024) throw BandError.Packet()
                    parsed
                }
            }
            fields[0x85] == null -> return emptyList()
            else -> throw BandError.Packet()
        }
        val ids = ArrayList<Int>()
        for ((tag, item) in Wire.entries(data)) {
            if (tag != 0x85) continue
            val n = Wire.integer(Wire.fields(item)[6]) ?: throw BandError.Packet()
            if (n !in 0..65535) throw BandError.Packet()
            ids.add(n)
        }
        if (ids.size > 1024 || (if (count == 0) ids.isNotEmpty() else ids.isEmpty())) {
            throw BandError.Packet()
        }
        return ids
    }

    fun workout(data: ByteArray): Sample {
        val f = Wire.fields(data)
        val start = Wire.u32(f[4]) ?: throw BandError.Packet()
        if (start <= 0) throw BandError.Packet()
        val end = Wire.u32(f[5]) ?: start
        if (end < start) throw BandError.Packet()
        val values = HashMap<Int, Int>()
        for (i in intArrayOf(6, 7, 9, 13, 18)) {
            Wire.integer(f[i])?.let { values[i] = it }
        }
        f[12]?.let { hr ->
            if (hr.size >= 2) {
                val lo = hr[0].toInt() and 0xff
                val hi = hr[1].toInt() and 0xff
                if (lo > 0 && hi >= lo) {
                    values[101] = lo
                    values[102] = hi
                }
            }
        }
        Wire.integer(f[17])?.takeIf { it in 1..32767 }?.let { values[17] = it }
        return Sample(
            kind = Metric.WORKOUT,
            start = start,
            end = end,
            value = Wire.integer(f[20]) ?: 0,
            details = values,
        )
    }

    fun file(data: ByteArray, stress: Boolean, window: LongRange): List<Sample> {
        if (data.isEmpty()) return emptyList()
        val rows = ArrayList<Sample>()
        if (stress) {
            if (data.size < 48 || number(data, 10, 2) != 3L) throw BandError.Unsupported()
            var p = 48
            while (p <= data.size - 66) {
                val a = number(data, p, 4)
                val b = number(data, p + 4, 4)
                val score = data[p + 12].toInt() and 0xff
                if (a > 0 && b >= a && b > window.first && a <= window.last && score in 1..100) {
                    rows.add(Sample(kind = Metric.STRESS, start = a, end = b, value = score))
                }
                p += 66
            }
            return rows
        }
        if (data.size < 32) throw BandError.Packet()
        val type = number(data, 8, 2)
        var p = 32
        while (p < data.size) {
            if (p + 32 > data.size) break
            val a = number(data, p, 4)
            val b = number(data, p + 4, 4)
            val summary = if ((data[p + 8].toInt() and 0xff) == 1) number(data, p + 10, 2).toInt() else 0
            val detail = number(data, p + 12, 4).toInt()
            val parse = (data[p + 9].toInt() and 0xff) == 2 && type != 2L
            p += 32
            if (p + summary + detail > data.size) throw BandError.Packet()
            val values = HashMap<Int, Long>()
            if (parse) {
                for ((_, group) in Wire.entries(data.copyOfRange(p, p + summary))) {
                    for ((_, item) in Wire.entries(group)) {
                        val f = Wire.fields(item)
                        val id = Wire.integer(f[3])
                        val t = Wire.integer(f[4])
                        val v = summaryNumber(f[5])
                        if (id != null && t != null && t in 1..4 && v != null && v != 0xffffffffL) {
                            values[id] = v
                        }
                    }
                }
            }
            p += summary
            val bed = if (values[700_013_786] != null) values[700_013_298] else null
            var cursor = ((bed ?: values[700_013_686] ?: a) / 60) * 60
            val metrics = mapOf(
                700_013_245 to Metric.SCORE,
                700_013_232 to Metric.EFFICIENCY,
                700_013_635 to Metric.WAKES,
                700_013_878 to Metric.HRV,
                700_013_886 to Metric.BREATHING,
                700_013_580 to Metric.SLEEP_HEART,
                700_013_468 to Metric.SLEEP_OXYGEN,
                700_013_713 to Metric.LATENCY,
                700_013_305 to Metric.HRV_MIN,
                700_013_355 to Metric.HRV_MAX,
                700_013_824 to Metric.HRV_CHANGE,
            )
            val wake = values[700_013_973] ?: values[700_013_156] ?: b
            if (wake in window) {
                for ((id, kind) in metrics) {
                    val v = values[id]?.toInt() ?: continue
                    if (kind in setOf(Metric.SLEEP_OXYGEN, Metric.SCORE, Metric.EFFICIENCY) && v > 100) continue
                    if (kind == Metric.SLEEP_HEART && v !in 20..250) continue
                    if (v == 0 && kind !in setOf(Metric.WAKES, Metric.LATENCY, Metric.HRV_CHANGE, Metric.EFFICIENCY)) {
                        continue
                    }
                    rows.add(Sample(kind = kind, start = wake, end = wake, value = v))
                }
            }
            var i = p
            while (i <= p + detail - 8) {
                // Little-endian u32 duration
                val d = ((data[i].toLong() and 0xff)) or
                    ((data[i + 1].toLong() and 0xff) shl 8) or
                    ((data[i + 2].toLong() and 0xff) shl 16) or
                    ((data[i + 3].toLong() and 0xff) shl 24)
                val stage = data[i + 4].toInt() and 0xff
                if (cursor > 0 && d > 0 && d <= 86400 && d % 60L == 0L && stage > 0) {
                    if (cursor <= window.last && cursor + d > window.first) {
                        rows.add(Sample(kind = Metric.STAGES, start = cursor, end = cursor + d, value = stage))
                    }
                    cursor += d
                }
                i += 8
            }
            p += detail
        }
        return rows
    }
}

class LiveReading {
    val intervals = ArrayList<Int>()

    fun append(f: Map<Int, ByteArray>) {
        if (f[127] != null && Wire.integer(f[127]) != 100_000) throw BandError.Unsupported()
        for ((tag, entry) in Wire.entries(f[130] ?: ByteArray(0))) {
            if (tag != 131) continue
            val beat = Wire.fields(entry)
            val rr = Wire.integer(beat[4])
            val sqi = Wire.integer(beat[5]) ?: 0
            if (rr != null && rr in 250..3000 && sqi > 0) intervals.add(rr)
        }
    }

    fun stressMetrics(): Pair<Int, Float>? {
        if (intervals.size < 40 || intervals.sum() < 35_000) return null
        val sorted = intervals.sorted()
        val median = sorted[sorted.size / 2]
        val kept = intervals.filter { (median * 3 + 3) / 4 <= it && it <= median * 5 / 4 }
        if (kept.size < 20) return null
        val meanRR = kept.sum().toDouble() / kept.size
        val bpm = (60_000.0 / meanRR).roundToInt()
        if (bpm !in 30..220) return null
        var sumSq = 0L
        for (i in 0 until kept.size - 1) {
            val d = (kept[i + 1] - kept[i]).toLong()
            sumSq += d * d
        }
        val rmssd = sqrt(sumSq.toDouble() / (kept.size - 1))
        val score = (125.0 - 24.0 * ln(maxOf(5.0, rmssd))).roundToInt().coerceIn(1, 99)
        return score to meanRR.toFloat()
    }

    fun result(stress: Boolean): Int? {
        if (stress) return stressMetrics()?.first
        if (intervals.size < 20 || intervals.sum() < 12_000) return null
        val sorted = intervals.sorted()
        val median = sorted[sorted.size / 2]
        val kept = intervals.filter { (median * 3 + 3) / 4 <= it && it <= median * 5 / 4 }
        if (kept.size < 8) return null
        val bpm = (60_000.0 * kept.size / kept.sum()).roundToInt()
        return if (bpm in 30..220) bpm else null
    }
}

data class BatteryLevel(val raw: Int) {
    enum class Tone { CRITICAL, LOW, NORMAL }

    val percent: Int = raw.coerceIn(0, 100)
    val fraction: Float = percent / 100f
    val tone: Tone = when {
        percent <= 15 -> Tone.CRITICAL
        percent <= 35 -> Tone.LOW
        else -> Tone.NORMAL
    }
}

class ConnectionSchedule {
    var nextMillis: Long? = null
        private set

    fun takeDue(nowMillis: Long, available: Boolean): Boolean {
        val due = nextMillis ?: return false
        if (!available || nowMillis < due) return false
        nextMillis = nowMillis + 900_000L
        return true
    }

    fun connect(nowMillis: Long) { nextMillis = nowMillis }
    fun disconnect() { nextMillis = null }
}
