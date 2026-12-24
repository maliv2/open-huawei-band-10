package com.mali.openhuaweiband10.health

import com.mali.openhuaweiband10.protocol.BandProfile
import java.util.Calendar
import java.util.Locale
import kotlin.math.roundToInt

enum class AIExportRange(val rawValue: String, val days: Int?) {
    DAY1("1d", 1),
    DAYS7("7d", 7),
    DAYS30("30d", 30),
    DAYS90("90d", 90),
    ALL("all", null);

    fun title(turkish: Boolean): String = when (this) {
        DAY1 -> if (turkish) "1 gün" else "1 day"
        DAYS7 -> if (turkish) "7 gün" else "7 days"
        DAYS30 -> if (turkish) "30 gün" else "30 days"
        DAYS90 -> if (turkish) "90 gün" else "90 days"
        ALL -> if (turkish) "Tüm veriler" else "All data"
    }

    fun filename(nowMillis: Long = System.currentTimeMillis()): String {
        val c = Calendar.getInstance().apply { timeInMillis = nowMillis }
        val stamp = String.format(
            Locale.US, "%04d-%02d-%02d",
            c.get(Calendar.YEAR), c.get(Calendar.MONTH) + 1, c.get(Calendar.DAY_OF_MONTH)
        )
        return "health-ai-$rawValue-$stamp.md"
    }
}

data class AIUserContext(
    val ageYears: Int? = null,
    val heightCm: Int? = null,
    val weightKg: Int? = null,
    val gender: String? = null,
    val stepGoal: Int? = null,
) {
    val isEmpty: Boolean
        get() = ageYears == null && heightCm == null && weightKg == null && gender == null && stepGoal == null

    companion object {
        fun from(profile: BandProfile?, stepGoal: Int?, nowMillis: Long = System.currentTimeMillis()): AIUserContext {
            return AIUserContext(
                ageYears = profile?.age(nowMillis)?.takeIf { it in 5..120 },
                heightCm = profile?.height?.takeIf { it in 100..230 },
                weightKg = profile?.weight?.takeIf { it in 30..200 },
                gender = when (profile?.gender) {
                    1 -> "male"
                    2 -> "female"
                    else -> null
                },
                stepGoal = stepGoal?.takeIf { it > 0 },
            )
        }
    }
}

data class AIHealthReport(
    val markdown: String,
    val days: Int,
    val workouts: Int,
    val bytes: Int,
    val truncated: Boolean,
) {
    val data: ByteArray get() = markdown.toByteArray(Charsets.UTF_8)
}

object AIHealthExport {
    const val MAX_BYTES = 900_000

    private class Stats {
        var min = 0.0
        var max = 0.0
        var sum = 0.0
        var count = 0
        fun add(v: Double) {
            if (!v.isFinite()) return
            if (count == 0) {
                min = v; max = v
            } else {
                if (v < min) min = v
                if (v > max) max = v
            }
            sum += v
            count += 1
        }
        val avg: Double? get() = if (count > 0) sum / count else null
    }

    private class DayBucket {
        var steps = 0; var hasSteps = false
        var calories = 0.0; var hasCalories = false; var estimatedEnergy = false
        var distanceMeters = 0.0; var hasDistance = false
        val hr = Stats(); val restingHR = Stats(); val spo2 = Stats(); val stress = Stats()
        val emotions = HashMap<String, Int>()
        var workouts = 0
        var sleepSeconds = 0
        val stages = IntArray(5) // 0:Light, 1:Deep, 2:REM, 3:Awake, 4:Nap
        var sleepBed: Long? = null; var sleepWake: Long? = null
        var sleepScore: Int? = null; var sleepEfficiency: Int? = null
        var sleepLatency: Int? = null; var sleepWakes: Int? = null
        var sleepHR: Int? = null; var sleepHRV: Int? = null
        var sleepHRVMin: Int? = null; var sleepHRVMax: Int? = null
        var sleepSpO2: Int? = null; var sleepBreath: Int? = null

        val hasAny: Boolean
            get() = hasSteps || hasCalories || hasDistance || hr.count > 0 || restingHR.count > 0 ||
                spo2.count > 0 || stress.count > 0 || emotions.isNotEmpty() || workouts > 0 ||
                sleepSeconds > 0 || sleepScore != null || sleepHRV != null
    }

    private class HourBucket {
        var steps = 0; var calories = 0.0
        val hr = Stats(); val spo2 = Stats(); val stress = Stats()
        val hasAny: Boolean get() = steps > 0 || calories > 0 || hr.count > 0 || spo2.count > 0 || stress.count > 0
    }

    private fun pick(tr: Boolean, en: String, t: String) = if (tr) t else en

    private fun formatDuration(seconds: Int, turkish: Boolean): String {
        val mins = (maxOf(0, seconds) + 30) / 60
        val h = mins / 60
        val m = mins % 60
        return if (turkish) {
            if (h > 0) String.format(Locale.US, "%d sa %02d dk", h, m) else "$m dk"
        } else {
            if (h > 0) String.format(Locale.US, "%dh %02dm", h, m) else "${m}m"
        }
    }

    private fun startOfDay(millis: Long, cal: Calendar): Long {
        val c = (cal.clone() as Calendar).apply {
            timeInMillis = millis
            set(Calendar.HOUR_OF_DAY, 0); set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0); set(Calendar.MILLISECOND, 0)
        }
        return c.timeInMillis
    }

    private fun dayKey(millis: Long, cal: Calendar): String {
        val c = (cal.clone() as Calendar).apply { timeInMillis = millis }
        return String.format(Locale.US, "%04d-%02d-%02d", c.get(Calendar.YEAR), c.get(Calendar.MONTH) + 1, c.get(Calendar.DAY_OF_MONTH))
    }

    private fun hhmm(tsSec: Long, cal: Calendar): String {
        val c = (cal.clone() as Calendar).apply { timeInMillis = tsSec * 1000 }
        return String.format(Locale.US, "%02d:%02d", c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE))
    }

    private fun dateTime(tsSec: Long, cal: Calendar): String {
        val c = (cal.clone() as Calendar).apply { timeInMillis = tsSec * 1000 }
        return String.format(
            Locale.US, "%04d-%02d-%02d %02d:%02d",
            c.get(Calendar.YEAR), c.get(Calendar.MONTH) + 1, c.get(Calendar.DAY_OF_MONTH),
            c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE)
        )
    }

    private fun stageIndex(row: Sample): Int? = when {
        (row.kind == Metric.SLEEP && row.value == 6) || (row.kind == Metric.STAGES && row.value == 1) -> 0
        (row.kind == Metric.SLEEP && row.value == 7) || (row.kind == Metric.STAGES && row.value == 3) -> 1
        row.kind == Metric.STAGES && row.value == 2 -> 2
        row.kind == Metric.STAGES && row.value == 4 -> 3
        row.kind == Metric.STAGES && row.value == 5 -> 4
        else -> null
    }

    fun build(
        rows: List<Sample>,
        range: AIExportRange,
        context: AIUserContext = AIUserContext(),
        nowMillis: Long = System.currentTimeMillis(),
        turkish: Boolean,
        calendar: Calendar = Calendar.getInstance(),
    ): AIHealthReport {
        val todayStart = startOfDay(nowMillis, calendar)
        val latestMillis = rows.maxOfOrNull { it.start * 1000L } ?: nowMillis
        val anchorStart = minOf(todayStart, startOfDay(latestMillis, calendar))
        val startBound = range.days?.let { n ->
            (calendar.clone() as Calendar).apply {
                timeInMillis = anchorStart
                add(Calendar.DAY_OF_MONTH, -(n - 1))
            }.timeInMillis
        }
        val anchorEnd = (calendar.clone() as Calendar).apply {
            timeInMillis = anchorStart
            add(Calendar.DAY_OF_MONTH, 1)
        }.timeInMillis

        fun inRange(ds: Long) = startBound == null || (ds in startBound until anchorEnd)

        val nativeDays = HashSet<String>()
        for (row in rows) {
            if (row.imported) continue
            val ds = startOfDay(row.start * 1000L, calendar)
            if (inRange(ds)) nativeDays.add(dayKey(ds, calendar))
        }

        val dayDates = HashMap<String, Long>()
        val buckets = HashMap<String, DayBucket>()
        val workouts = ArrayList<Sample>()
        val hourly = Array(24) { HourBucket() }
        val anchorKey = dayKey(anchorStart, calendar)

        for (row in rows) {
            val ds = startOfDay(row.start * 1000L, calendar)
            if (!inRange(ds)) continue
            val key = dayKey(ds, calendar)
            if (row.imported && key in nativeDays) continue
            dayDates[key] = ds
            val b = buckets.getOrPut(key) { DayBucket() }
            val c = (calendar.clone() as Calendar).apply { timeInMillis = row.start * 1000L }
            val hour = c.get(Calendar.HOUR_OF_DAY)
            val isSingleDay = range == AIExportRange.DAY1 && key == anchorKey

            when (row.kind) {
                Metric.STEPS -> if (row.value >= 0) {
                    b.steps += row.value; b.hasSteps = true
                    if (isSingleDay && hour in 0..23) hourly[hour].steps += row.value
                }
                Metric.ENERGY -> if (row.value >= 0) {
                    val kcal = row.value / 1000.0
                    b.calories += kcal; b.hasCalories = true
                    if (row.estimated == true) b.estimatedEnergy = true
                    if (isSingleDay && hour in 0..23) hourly[hour].calories += kcal
                }
                Metric.DISTANCE -> if (row.value >= 0) {
                    b.distanceMeters += row.value; b.hasDistance = true
                }
                Metric.PULSE -> if (row.value in 20..250) {
                    b.hr.add(row.value.toDouble())
                    if (isSingleDay && hour in 0..23) hourly[hour].hr.add(row.value.toDouble())
                }
                Metric.RESTING -> if (row.value in 20..250) b.restingHR.add(row.value.toDouble())
                Metric.OXYGEN -> if (row.value in 1..100) {
                    b.spo2.add(row.value.toDouble())
                    if (isSingleDay && hour in 0..23) hourly[hour].spo2.add(row.value.toDouble())
                }
                Metric.STRESS -> if (row.value in 1..100) {
                    b.stress.add(row.value.toDouble())
                    if (isSingleDay && hour in 0..23) hourly[hour].stress.add(row.value.toDouble())
                }
                Metric.EMOTION -> {
                    val e = when (row.value) {
                        1 -> pick(turkish, "Unpleasant", "Olumsuz")
                        2 -> pick(turkish, "Calm", "Sakin")
                        3 -> pick(turkish, "Pleasant", "Olumlu")
                        else -> "#${row.value}"
                    }
                    b.emotions[e] = (b.emotions[e] ?: 0) + 1
                }
                Metric.SCORE -> if (row.value in 1..100) b.sleepScore = row.value
                Metric.EFFICIENCY -> if (row.value in 0..100) b.sleepEfficiency = row.value
                Metric.LATENCY -> if (row.value >= 0) b.sleepLatency = row.value
                Metric.WAKES -> if (row.value >= 0) b.sleepWakes = row.value
                Metric.SLEEP_HEART -> if (row.value in 20..250) b.sleepHR = row.value
                Metric.HRV -> if (row.value > 0) b.sleepHRV = row.value
                Metric.HRV_MIN -> if (row.value > 0) b.sleepHRVMin = row.value
                Metric.HRV_MAX -> if (row.value > 0) b.sleepHRVMax = row.value
                Metric.SLEEP_OXYGEN -> if (row.value in 1..100) b.sleepSpO2 = row.value
                Metric.BREATHING -> if (row.value > 0) b.sleepBreath = row.value
                Metric.WORKOUT -> { b.workouts += 1; workouts.add(row) }
                Metric.SLEEP, Metric.STAGES, Metric.HRV_CHANGE -> {}
            }
        }

        for (row in rows) {
            if (!row.knownStage) continue
            val ds = startOfDay(maxOf(row.start, row.end - 1) * 1000L, calendar)
            if (inRange(ds)) {
                val key = dayKey(ds, calendar)
                if (!dayDates.containsKey(key)) dayDates[key] = ds
            }
        }

        val sleepSource = rows.filter { it.knownStage }
        for ((key, ds) in dayDates) {
            val preferNative = key in nativeDays
            val filtered = if (preferNative) sleepSource.filter { !it.imported } else sleepSource
            val todaySamples = Sample.today(filtered, ds, calendar).filter { it.knownStage }
            if (todaySamples.isEmpty()) continue
            val b = buckets.getOrPut(key) { DayBucket() }
            b.stages.fill(0)
            for (s in todaySamples) {
                val idx = stageIndex(s) ?: continue
                if (s.end > s.start) b.stages[idx] += (s.end - s.start).toInt()
            }
            b.sleepSeconds = b.stages.sum() - b.stages[3]
            b.sleepBed = todaySamples.first().start
            b.sleepWake = todaySamples.last().end
        }

        val sortedKeys = buckets.keys.filter { buckets[it]?.hasAny == true }.sorted()
        workouts.sortBy { it.start }

        val header = StringBuilder(promptText(turkish))
        val periodStr = if (sortedKeys.isNotEmpty()) {
            if (sortedKeys.first() == sortedKeys.last()) sortedKeys.first() else "${sortedKeys.first()} – ${sortedKeys.last()}"
        } else pick(turkish, "No records", "Kayıt yok")

        header.append("\n## ${pick(turkish, "Report Overview", "Rapor Özeti")}\n\n")
        header.append("- **${pick(turkish, "Range", "Aralık")}**: ${range.title(turkish)} ($periodStr)\n")
        header.append("- **${pick(turkish, "Days with data", "Veri bulunan gün")}**: ${sortedKeys.size}\n")
        header.append("- **${pick(turkish, "Workouts", "Antrenman")}**: ${workouts.size}\n")
        header.append("- **${pick(turkish, "Device", "Cihaz")}**: HUAWEI Band 10\n")

        if (!context.isEmpty) {
            val parts = ArrayList<String>()
            context.ageYears?.let { parts.add(if (turkish) "Yaş: $it" else "Age: $it") }
            context.heightCm?.let { parts.add(if (turkish) "Boy: $it cm" else "Height: $it cm") }
            context.weightKg?.let { parts.add(if (turkish) "Kilo: $it kg" else "Weight: $it kg") }
            context.gender?.let { g ->
                val gl = if (g == "male") pick(turkish, "Male", "Erkek") else pick(turkish, "Female", "Kadın")
                parts.add(if (turkish) "Cinsiyet: $gl" else "Sex: $gl")
            }
            context.stepGoal?.let { parts.add(if (turkish) "Adım hedefi: $it" else "Step goal: $it") }
            header.append("- **${pick(turkish, "Profile", "Profil")}**: ${parts.joinToString(" · ")}\n")
        }

        if (sortedKeys.isEmpty()) {
            header.append("\n${pick(turkish, "No health records were found for this range.", "Bu aralıkta sağlık kaydı bulunamadı.")}\n")
            val md = header.toString()
            return AIHealthReport(md, 0, 0, md.toByteArray(Charsets.UTF_8).size, false)
        }

        header.append(periodAverages(sortedKeys, buckets, context.stepGoal, turkish))
        val dailyHeader = "\n## ${pick(turkish, "Daily Summary", "Günlük Özet")}\n\n" +
            pick(
                turkish,
                "| Date | Steps | kcal | km | Sleep (Deep/REM/Light/Awake/Nap) | Score/Eff | Sleep HR/HRV/SpO₂ | Rest HR | HR min–avg–max | SpO₂ min–avg | Stress avg/max | Workouts |",
                "| Tarih | Adım | kcal | km | Uyku (Derin/REM/Hafif/Uyanık/Şek.) | Puan/Ver. | Uyku KAH/HRV/SpO₂ | Dinl. KAH | Nabız min–ort–maks | SpO₂ min–ort | Stres ort/maks | Antr. |"
            ) + "\n|---|---:|---:|---:|---|---|---|---|---|---|---|---:|\n"

        val dailyRows = sortedKeys.map { k -> formatDailyRow(k, buckets.getValue(k), turkish) }
        val sleepSection = recentSleepDetails(sortedKeys, buckets, turkish, calendar)
        val workoutHeader = "\n## ${pick(turkish, "Workouts", "Antrenmanlar")}\n\n"
        val workoutRows = workouts.map { formatWorkoutRow(it, turkish, calendar) }
        val hourlySection = if (range == AIExportRange.DAY1) hourlyBreakdown(hourly, turkish) else ""

        fun assemble(includeDetails: Boolean, dRows: List<String>, wRows: List<String>, note: String?): String {
            val sb = StringBuilder(header)
            if (note != null) sb.append("\n> $note\n")
            if (dRows.isNotEmpty()) {
                sb.append(dailyHeader)
                for (r in dRows) sb.append(r)
            }
            if (includeDetails) sb.append(sleepSection).append(hourlySection)
            if (wRows.isNotEmpty()) {
                sb.append(workoutHeader)
                for (r in wRows) sb.append(r)
            }
            return sb.toString()
        }

        val full = assemble(true, dailyRows, workoutRows, null)
        val fullBytes = full.toByteArray(Charsets.UTF_8).size
        if (fullBytes <= MAX_BYTES) {
            return AIHealthReport(full, sortedKeys.size, workouts.size, fullBytes, false)
        }

        val note1 = pick(
            turkish,
            "Note: Some older workouts and extra details were omitted to stay under the 1 MB AI upload limit.",
            "Not: 1 MB yapay zeka yükleme sınırının altında kalmak için bazı eski antrenmanlar ve ek detaylar kısaltıldı."
        )
        val step1 = assemble(false, dailyRows, workoutRows.takeLast(100), note1)
        val step1Bytes = step1.toByteArray(Charsets.UTF_8).size
        if (step1Bytes <= MAX_BYTES) {
            return AIHealthReport(step1, sortedKeys.size, workouts.size, step1Bytes, true)
        }

        val reserve = header.toString().toByteArray(Charsets.UTF_8).size + dailyHeader.toByteArray(Charsets.UTF_8).size + 300
        val budget = maxOf(0, MAX_BYTES - reserve)
        var kept = 0
        var keptCount = 0
        for (row in dailyRows.asReversed()) {
            val len = row.toByteArray(Charsets.UTF_8).size
            if (kept + len > budget) break
            kept += len
            keptCount += 1
        }
        val omitted = maxOf(0, dailyRows.size - keptCount)
        val note2 = if (turkish) {
            "Not: 1 MB yapay zeka yükleme sınırının altında kalmak için en eski $omitted günlük satır ve bazı detaylar kısaltıldı."
        } else {
            "Note: $omitted oldest daily rows and some details were omitted to stay under the 1 MB AI upload limit."
        }
        val out = assemble(false, dailyRows.drop(omitted), emptyList(), note2)
        val outBytes = out.toByteArray(Charsets.UTF_8)
        val finalMd = if (outBytes.size > MAX_BYTES) String(outBytes, 0, MAX_BYTES, Charsets.UTF_8) else out
        return AIHealthReport(finalMd, sortedKeys.size, workouts.size, finalMd.toByteArray(Charsets.UTF_8).size, true)
    }

    private fun promptText(turkish: Boolean): String = if (turkish) {
        """
        # Yapay Zeka Analizi İçin Sağlık Verisi Raporu

        ## Yapay Zeka İçin Talimat
        Sen yardımcı bir sağlık, uyku ve fitness veri analistisin. Aşağıdaki giyilebilir cihaz sağlık verilerini (HUAWEI Band 10 ile kaydedilmiş) incele ve kullanıcı başka bir dil istemedikçe Türkçe olarak anlaşılır, yapılandırılmış ve uygulanabilir bir rapor hazırla:

        1. **Genel Özet**: Bu dönemdeki öne çıkan bulgular, güçlü yönler ve dikkat edilmesi gereken noktalar.
        2. **Uyku ve Toparlanma**: Uyku süresi, düzenliliği, uyku evreleri (Derin, REM, Hafif, Uyanık, Şekerleme), TruSleep puanı, uyku verimliliği ile varsa uykuda nabız, HRV, SpO₂ ve solunum hızını değerlendir.
        3. **Nabız, SpO₂ ve Stres**: Dinlenme nabzı eğilimleri, günlük nabız aralığı, kandaki oksijen dengesi, stres düzeyi ve duygu durumu örüntülerini yorumla.
        4. **Aktivite ve Antrenmanlar**: Günlük adım sayısı, adım hedefi durumu, aktif kalori, mesafe, antrenman sıklığı, yoğunluk ve toparlanma süresini incele.
        5. **Uygulanabilir Öneriler**: Doğrudan aşağıdaki verilere dayanarak uyku, hareket, toparlanma ve stres yönetimi için 3–5 somut ve gerçekçi öneri sun.
        6. **Eksik Veriler ve Uyarı**: Eksik günleri, yarım kayıtları veya tahmini kalori değerlerini tahmin yürütmeden kısaca belirt. Giyilebilir cihaz verilerinin bilgilendirme amaçlı olduğunu, tıbbi tanı yerine geçmediğini ve sürekli anormal değerlerde doktora danışılması gerektiğini hatırlat.

        """.trimIndent() + "\n"
    } else {
        """
        # Health Data Report for AI Analysis

        ## Instructions for AI
        You are a helpful health, sleep, and fitness data analyst. Analyze the wearable health data below (recorded by a HUAWEI Band 10) and provide a clear, structured, actionable report in English (unless the user asks for another language):

        1. **Overall Summary**: Key highlights, strengths, and areas that need attention during this period.
        2. **Sleep & Recovery**: Evaluate sleep duration, regularity, sleep stages (Deep, REM, Light, Awake, Nap), TruSleep score, efficiency, overnight heart rate, HRV, SpO₂, and breathing rate if present.
        3. **Heart Rate, SpO₂ & Stress**: Comment on resting heart rate trends, daily heart rate range, blood oxygen stability, stress levels, and emotional state patterns.
        4. **Activity & Workouts**: Assess daily steps, step goal progress, active calories, distance, workout frequency, intensity, and recovery time.
        5. **Actionable Recommendations**: Give 3–5 concrete, realistic suggestions for sleep, activity, recovery, and stress management based specifically on the numbers below.
        6. **Data Gaps & Caveats**: Briefly note missing days, partial recordings, or estimated calorie values instead of guessing. Remind the user that wearable metrics are informational and not a medical diagnosis; suggest consulting a doctor for persistent abnormal readings.

        """.trimIndent() + "\n"
    }

    private fun periodAverages(keys: List<String>, buckets: Map<String, DayBucket>, stepGoal: Int?, turkish: Boolean): String {
        val steps = Stats(); var goalDays = 0
        val calories = Stats(); val distance = Stats()
        val sleep = Stats(); val deep = Stats(); val rem = Stats()
        val score = Stats(); val hrv = Stats()
        val restingHR = Stats(); val hr = Stats(); val spo2 = Stats(); val stress = Stats()
        var anyEstimated = false

        for (k in keys) {
            val b = buckets[k] ?: continue
            if (b.hasSteps) {
                steps.add(b.steps.toDouble())
                if (stepGoal != null && b.steps >= stepGoal) goalDays += 1
            }
            if (b.hasCalories) {
                calories.add(b.calories)
                if (b.estimatedEnergy) anyEstimated = true
            }
            if (b.hasDistance) distance.add(b.distanceMeters / 1000.0)
            if (b.sleepSeconds > 0) {
                sleep.add(b.sleepSeconds.toDouble())
                if (b.stages[1] > 0) deep.add(b.stages[1].toDouble())
                if (b.stages[2] > 0) rem.add(b.stages[2].toDouble())
            }
            b.sleepScore?.let { score.add(it.toDouble()) }
            b.sleepHRV?.let { hrv.add(it.toDouble()) }
            b.restingHR.avg?.let { restingHR.add(it) }
            b.hr.avg?.let { hr.add(it) }
            b.spo2.avg?.let { spo2.add(it) }
            b.stress.avg?.let { stress.add(it) }
        }

        val out = StringBuilder("\n## ${pick(turkish, "Period Averages", "Dönem Ortalamaları")}\n\n")
        steps.avg?.let { avg ->
            var line = String.format(
                Locale.US, "- **%s**: %.0f / %s (%s: %.0f, %s: %.0f)",
                pick(turkish, "Steps", "Adım"), avg, pick(turkish, "day", "gün"),
                pick(turkish, "min", "min"), steps.min, pick(turkish, "max", "maks"), steps.max
            )
            if (stepGoal != null) {
                line += " · ${pick(turkish, "Goal met", "Hedef tutan gün")}: $goalDays/${steps.count} ($stepGoal)"
            }
            out.append(line).append('\n')
        }
        calories.avg?.let { avg ->
            val est = if (anyEstimated) pick(turkish, " (includes estimated values)", " (tahmini değerler içerir)") else ""
            out.append(String.format(Locale.US, "- **%s**: %.0f kcal / %s%s\n", pick(turkish, "Active calories", "Aktif kalori"), avg, pick(turkish, "day", "gün"), est))
        }
        distance.avg?.let { avg ->
            out.append(String.format(Locale.US, "- **%s**: %.2f km / %s\n", pick(turkish, "Distance", "Mesafe"), avg, pick(turkish, "day", "gün")))
        }
        sleep.avg?.let { avg ->
            var line = "- **${pick(turkish, "Sleep", "Uyku")}**: ${formatDuration(avg.roundToInt(), turkish)} (${pick(turkish, "min", "min")}: ${formatDuration(sleep.min.roundToInt(), turkish)}, ${pick(turkish, "max", "maks")}: ${formatDuration(sleep.max.roundToInt(), turkish)})"
            deep.avg?.let { line += " · ${pick(turkish, "Deep", "Derin")}: ${formatDuration(it.roundToInt(), turkish)}" }
            rem.avg?.let { line += " · REM: ${formatDuration(it.roundToInt(), turkish)}" }
            score.avg?.let { line += String.format(Locale.US, " · %s: %.0f", pick(turkish, "Score", "Puan"), it) }
            hrv.avg?.let { line += String.format(Locale.US, " · HRV: %.0f ms", it) }
            out.append(line).append('\n')
        }
        restingHR.avg?.let { avg ->
            out.append(String.format(Locale.US, "- **%s**: %.0f %s (%.0f–%.0f)\n", pick(turkish, "Resting heart rate", "Dinlenme nabzı"), avg, pick(turkish, "bpm", "atım/dk"), restingHR.min, restingHR.max))
        }
        hr.avg?.let { avg ->
            out.append(String.format(Locale.US, "- **%s**: %.0f %s (%s: %.0f–%.0f)\n", pick(turkish, "Daily average heart rate", "Günlük ortalama nabız"), avg, pick(turkish, "bpm", "atım/dk"), pick(turkish, "daily avg range", "günlük ort. aralığı"), hr.min, hr.max))
        }
        spo2.avg?.let { avg ->
            out.append(String.format(Locale.US, "- **SpO₂**: %.1f%% (%.0f–%.0f%%)\n", avg, spo2.min, spo2.max))
        }
        stress.avg?.let { avg ->
            out.append(String.format(Locale.US, "- **%s**: %.0f/100 (%.0f–%.0f)\n", pick(turkish, "Stress", "Stres"), avg, stress.min, stress.max))
        }
        return out.toString()
    }

    private fun formatDailyRow(date: String, b: DayBucket, turkish: Boolean): String {
        val steps = if (b.hasSteps) b.steps.toString() else "-"
        val kcal = if (b.hasCalories) String.format(Locale.US, if (b.estimatedEnergy) "~%.0f" else "%.0f", b.calories) else "-"
        val km = if (b.hasDistance) String.format(Locale.US, "%.2f", b.distanceMeters / 1000.0) else "-"
        val sleep = if (b.sleepSeconds > 0) {
            val total = formatDuration(b.sleepSeconds, turkish)
            val d = (b.stages[1] + 30) / 60
            val r = (b.stages[2] + 30) / 60
            val l = (b.stages[0] + 30) / 60
            val w = (b.stages[3] + 30) / 60
            val n = (b.stages[4] + 30) / 60
            if (d > 0 || r > 0 || w > 0 || n > 0) "$total ($d/$r/$l/$w/${n}m)" else total
        } else "-"
        val scoreEff = when {
            b.sleepScore != null && b.sleepEfficiency != null -> "${b.sleepScore}/${b.sleepEfficiency}%"
            b.sleepScore != null -> "${b.sleepScore}/-"
            b.sleepEfficiency != null -> "-/${b.sleepEfficiency}%"
            else -> "-"
        }
        val sleepBio = if (b.sleepHR != null || b.sleepHRV != null || b.sleepSpO2 != null) {
            "${b.sleepHR?.toString() ?: "-"}/${b.sleepHRV?.let { "${it}ms" } ?: "-"}/${b.sleepSpO2?.let { "$it%" } ?: "-"}"
        } else "-"
        val restHR = b.restingHR.avg?.let { String.format(Locale.US, "%.0f", it) } ?: "-"
        val hr = if (b.hr.count > 0) String.format(Locale.US, "%.0f–%.0f–%.0f", b.hr.min, b.hr.avg ?: 0.0, b.hr.max) else "-"
        val spo2 = if (b.spo2.count > 0) String.format(Locale.US, "%.0f–%.0f%%", b.spo2.min, b.spo2.avg ?: 0.0) else "-"
        val stress = if (b.stress.count > 0) String.format(Locale.US, "%.0f/%.0f", b.stress.avg ?: 0.0, b.stress.max) else "-"
        val workouts = if (b.workouts > 0) b.workouts.toString() else "-"
        return "| $date | $steps | $kcal | $km | $sleep | $scoreEff | $sleepBio | $restHR | $hr | $spo2 | $stress | $workouts |\n"
    }

    private fun recentSleepDetails(keys: List<String>, buckets: Map<String, DayBucket>, turkish: Boolean, cal: Calendar): String {
        val nights = keys.asReversed().filter { k ->
            val b = buckets[k] ?: return@filter false
            b.sleepSeconds > 0 || b.sleepScore != null
        }.take(7).asReversed()
        if (nights.isEmpty()) return ""
        val out = StringBuilder("\n## ${pick(turkish, "Recent Sleep Details", "Son Uyku Detayları")}\n\n")
        for (k in nights) {
            val b = buckets[k] ?: continue
            val parts = ArrayList<String>()
            if (b.sleepBed != null && b.sleepWake != null) {
                parts.add("${hhmm(b.sleepBed!!, cal)}–${hhmm(b.sleepWake!!, cal)}")
            }
            if (b.sleepSeconds > 0) {
                parts.add(formatDuration(b.sleepSeconds, turkish))
                val totalF = b.sleepSeconds.toDouble()
                val deepPct = (b.stages[1] / totalF * 100.0).roundToInt()
                val remPct = (b.stages[2] / totalF * 100.0).roundToInt()
                val lightPct = (b.stages[0] / totalF * 100.0).roundToInt()
                parts.add(if (turkish) "Derin %$deepPct / REM %$remPct / Hafif %$lightPct" else "Deep $deepPct% / REM $remPct% / Light $lightPct%")
                if (b.stages[3] > 0) parts.add("${pick(turkish, "Awake", "Uyanık")}: ${formatDuration(b.stages[3], turkish)}")
                if (b.stages[4] > 0) parts.add("${pick(turkish, "Nap", "Şekerleme")}: ${formatDuration(b.stages[4], turkish)}")
            }
            b.sleepScore?.let { parts.add("${pick(turkish, "Score", "Puan")}: $it") }
            b.sleepEfficiency?.let { parts.add("${pick(turkish, "Efficiency", "Verimlilik")}: $it%") }
            b.sleepLatency?.let { parts.add("${pick(turkish, "Latency", "Uykuya dalma")}: $it ${pick(turkish, "min", "dk")}") }
            b.sleepWakes?.let { parts.add("${pick(turkish, "Wakes", "Uyanma")}: $it") }
            b.sleepHR?.let { parts.add("${pick(turkish, "Sleep HR", "Uyku KAH")}: $it ${pick(turkish, "bpm", "atım/dk")}") }
            b.sleepHRV?.let {
                var s = "HRV: $it ms"
                if (b.sleepHRVMin != null && b.sleepHRVMax != null) {
                    s += " (${pick(turkish, "baseline", "referans")}: ${b.sleepHRVMin}–${b.sleepHRVMax} ms)"
                }
                parts.add(s)
            }
            b.sleepSpO2?.let { parts.add("SpO₂: $it%") }
            b.sleepBreath?.let { parts.add("${pick(turkish, "Breathing", "Solunum")}: $it/${pick(turkish, "min", "dk")}") }
            out.append("- **$k**: ${parts.joinToString(" · ")}\n")
        }
        return out.toString()
    }

    private fun formatWorkoutRow(w: Sample, turkish: Boolean, cal: Calendar): String {
        val seconds = w.workoutSeconds
        val parts = ArrayList<String>()
        parts.add(w.workoutName)
        parts.add(formatDuration(seconds, turkish))
        w.details[7]?.takeIf { it > 0 }?.let { m ->
            parts.add(String.format(Locale.US, "%.2f km", m / 1000.0))
            if (seconds > 0) {
                val pace = seconds * 1000 / m
                parts.add(String.format(Locale.US, "%d:%02d / km", pace / 60, pace % 60))
            }
        }
        w.details[6]?.takeIf { it > 0 }?.let { kcal ->
            parts.add(if (w.estimated == true) "~$kcal kcal" else "$kcal kcal")
        }
        val lo = w.details[101]; val hi = w.details[102]
        if (lo != null && hi != null && lo > 0 && hi >= lo) {
            parts.add("${pick(turkish, "HR", "Nabız")} $lo–$hi ${pick(turkish, "bpm", "atım/dk")}")
        }
        w.details[13]?.takeIf { it > 0 }?.let { parts.add("${pick(turkish, "Load", "Yük")} $it") }
        w.details[17]?.takeIf { it > 0 }?.let { parts.add("${pick(turkish, "Recovery", "Toparlanma")} $it ${pick(turkish, "min", "dk")}") }
        val src = if (w.imported) " [Apple Health]" else ""
        return "- **${dateTime(w.start, cal)}**: ${parts.joinToString(" · ")}$src\n"
    }

    private fun hourlyBreakdown(hourly: Array<HourBucket>, turkish: Boolean): String {
        if (hourly.none { it.hasAny }) return ""
        val out = StringBuilder("\n## ${pick(turkish, "Hourly Breakdown", "Saatlik Dağılım")}\n\n")
        out.append(
            pick(
                turkish,
                "| Hour | Steps | kcal | HR min–avg–max | SpO₂ min–avg | Stress avg |",
                "| Saat | Adım | kcal | Nabız min–ort–maks | SpO₂ min–ort | Stres ort |"
            )
        ).append("\n|---|---:|---:|---|---|---:|\n")
        for ((h, b) in hourly.withIndex()) {
            if (!b.hasAny) continue
            val st = if (b.steps > 0) b.steps.toString() else "-"
            val kc = if (b.calories > 0) String.format(Locale.US, "%.0f", b.calories) else "-"
            val hr = if (b.hr.count > 0) String.format(Locale.US, "%.0f–%.0f–%.0f", b.hr.min, b.hr.avg ?: 0.0, b.hr.max) else "-"
            val o2 = if (b.spo2.count > 0) String.format(Locale.US, "%.0f–%.0f%%", b.spo2.min, b.spo2.avg ?: 0.0) else "-"
            val strV = b.stress.avg?.let { String.format(Locale.US, "%.0f", it) } ?: "-"
            out.append(String.format(Locale.US, "| %02d:00 | %s | %s | %s | %s | %s |\n", h, st, kc, hr, o2, strV))
        }
        return out.toString()
    }
}
