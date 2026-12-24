package com.mali.openhuaweiband10.health

import com.mali.openhuaweiband10.protocol.BandCipher
import com.mali.openhuaweiband10.protocol.BandError
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.io.InputStream
import java.text.Normalizer
import java.util.Base64
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.PBEKeySpec

class HealthArchive(private val baseDir: File) {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private val mutex = Mutex()
    private var cache: List<Sample>? = null

    private val _rows = MutableStateFlow<List<Sample>>(emptyList())
    val rows: StateFlow<List<Sample>> = _rows.asStateFlow()

    private val _displayRows = MutableStateFlow<List<Sample>>(emptyList())
    val displayRows: StateFlow<List<Sample>> = _displayRows.asStateFlow()

    private val _error = MutableStateFlow(false)
    val error: StateFlow<Boolean> = _error.asStateFlow()

    private val healthDir: File get() = File(baseDir, "Health").apply { mkdirs() }
    private val dataFile: File get() = File(healthDir, "v1.json")
    private val estimateFile: File get() = File(healthDir, "energy-estimate.json")

    suspend fun load() {
        merge(emptyList())
    }

    suspend fun setEstimate(value: EnergyEstimate?) = withContext(Dispatchers.IO) {
        mutex.withLock {
            if (value != null) {
                val encoded = json.encodeToString(value).toByteArray(Charsets.UTF_8)
                if (estimateFile.exists() && estimateFile.readBytes().contentEquals(encoded)) return@withLock
                atomicWrite(estimateFile, encoded)
            } else if (estimateFile.exists()) {
                estimateFile.delete()
            } else return@withLock
            val current = _rows.value
            _displayRows.value = value?.display(current) ?: current
        }
    }

    suspend fun merge(additions: List<Sample>, overwrite: Boolean = true) = withContext(Dispatchers.IO) {
        mutex.withLock {
            try {
                if (cache == null) {
                    cache = if (dataFile.exists()) {
                        json.decodeFromString<List<Sample>>(dataFile.readText(Charsets.UTF_8))
                    } else emptyList()
                }
                if (additions.isNotEmpty()) {
                    val updated = Sample.merged(cache ?: emptyList(), additions, overwrite)
                    atomicWrite(dataFile, json.encodeToString(updated).toByteArray(Charsets.UTF_8))
                    cache = updated
                }
                val current = cache ?: emptyList()
                _rows.value = current
                val estimate = if (estimateFile.exists()) {
                    runCatching { json.decodeFromString<EnergyEstimate>(estimateFile.readText(Charsets.UTF_8)) }.getOrNull()
                } else null
                _displayRows.value = estimate?.display(current) ?: current
                _error.value = false
            } catch (e: Exception) {
                _error.value = true
                throw e
            }
        }
    }

    private fun atomicWrite(target: File, data: ByteArray) {
        target.parentFile?.mkdirs()
        val tmp = File(target.parentFile, target.name + ".tmp")
        tmp.writeBytes(data)
        if (!tmp.renameTo(target)) {
            target.writeBytes(data)
            tmp.delete()
        }
    }
}

enum class HealthFile(val ext: String) {
    JSON("json"),
    CSV("csv");

    companion object {
        const val TRANSFER_LIMIT = 128 * 1024 * 1024
        private const val COLUMNS = "metric,start_unix,end_unix,value,imported"
        private const val MARKER = "openband10_encrypted_v1"
        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

        fun fromExtension(ext: String): HealthFile? = entries.firstOrNull { it.ext.equals(ext, ignoreCase = true) }

        fun detect(displayName: String, mime: String, data: ByteArray): HealthFile {
            if (displayName.endsWith(".csv", ignoreCase = true) || mime.contains("csv", ignoreCase = true)) {
                return CSV
            }
            if (displayName.endsWith(".json", ignoreCase = true) || mime.contains("json", ignoreCase = true)) {
                return JSON
            }
            val first = data.firstOrNull { it !in setOf(9.toByte(), 10.toByte(), 13.toByte(), 32.toByte()) }
            if (first == '['.code.toByte() || first == '{'.code.toByte()) return JSON
            val head = String(data.copyOfRange(0, minOf(data.size, 64)), Charsets.UTF_8)
            if (head.startsWith(COLUMNS) || head.startsWith(MARKER)) return CSV
            return JSON
        }

        fun readBounded(stream: InputStream, limit: Int = TRANSFER_LIMIT): ByteArray {
            val out = java.io.ByteArrayOutputStream()
            val buf = ByteArray(65_536)
            var total = 0
            while (true) {
                val n = stream.read(buf)
                if (n < 0) break
                total += n
                if (total > limit) throw BandError.Packet()
                out.write(buf, 0, n)
            }
            val data = out.toByteArray()
            if (data.isEmpty()) throw BandError.Packet()
            return data
        }
    }

    private fun deriveKey(password: String, salt: ByteArray): ByteArray {
        if (password.isEmpty() || salt.size != 16) throw BandError.Authentication()
        val normalized = Normalizer.normalize(password, Normalizer.Form.NFC)
        val spec = PBEKeySpec(normalized.toCharArray(), salt, 600_000, 256)
        return SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).encoded
    }

    fun encode(rows: List<Sample>, password: String? = null): ByteArray {
        val plain = when (this) {
            JSON -> json.encodeToString(rows).toByteArray(Charsets.UTF_8)
            CSV -> {
                val sb = StringBuilder()
                sb.append(COLUMNS).append(",details_base64,estimated\n")
                val b64 = Base64.getEncoder()
                for (row in rows) {
                    val details = if (row.details.isEmpty()) "" else {
                        b64.encodeToString(json.encodeToString(row.details).toByteArray(Charsets.UTF_8))
                    }
                    sb.append(row.kind.rawValue).append(',')
                        .append(row.start).append(',')
                        .append(row.end).append(',')
                        .append(row.value).append(',')
                        .append(row.imported).append(',')
                        .append(details).append(',')
                        .append(row.estimated?.toString() ?: "")
                        .append('\n')
                }
                sb.toString().toByteArray(Charsets.UTF_8)
            }
        }
        if (password == null) return plain
        val salt = BandCipher.random(16)
        val iv = BandCipher.random(12)
        val sealed = BandCipher.seal(plain, deriveKey(password, salt), iv, ext.toByteArray(Charsets.UTF_8))
        val payload = Base64.getEncoder().encodeToString(salt + iv + sealed)
        return if (this == JSON) {
            json.encodeToString(mapOf(MARKER to payload)).toByteArray(Charsets.UTF_8)
        } else {
            "$MARKER\n$payload\n".toByteArray(Charsets.UTF_8)
        }
    }

    fun encryptedPayload(data: ByteArray): ByteArray? {
        val payload: String = when (this) {
            JSON -> {
                val first = data.firstOrNull { it !in setOf(9.toByte(), 10.toByte(), 13.toByte(), 32.toByte()) }
                if (first != '{'.code.toByte()) return null
                val map = runCatching { json.decodeFromString<Map<String, String>>(String(data, Charsets.UTF_8)) }.getOrNull()
                map?.get(MARKER) ?: throw BandError.Packet()
            }
            CSV -> {
                val prefix = MARKER.toByteArray(Charsets.UTF_8)
                if (data.size < prefix.size || !data.copyOfRange(0, prefix.size).contentEquals(prefix)) return null
                val lines = String(data, Charsets.UTF_8).lines().filter { it.isNotEmpty() }
                if (lines.size != 2 || lines[0] != MARKER) throw BandError.Packet()
                lines[1]
            }
        }
        val decoded = runCatching { Base64.getDecoder().decode(payload) }.getOrNull() ?: throw BandError.Packet()
        if (decoded.size < 44) throw BandError.Packet()
        return decoded
    }

    fun decode(data: ByteArray, password: String? = null): List<Sample> {
        val enc = encryptedPayload(data)
        val plain = if (enc != null) {
            if (password == null) throw BandError.Authentication()
            val salt = enc.copyOfRange(0, 16)
            val iv = enc.copyOfRange(16, 28)
            val cipherText = enc.copyOfRange(28, enc.size)
            BandCipher.open(cipherText, deriveKey(password, salt), iv, ext.toByteArray(Charsets.UTF_8))
        } else data

        val rows: List<Sample> = when (this) {
            JSON -> json.decodeFromString(String(plain, Charsets.UTF_8))
            CSV -> {
                val lines = String(plain, Charsets.UTF_8).lines().filter { it.isNotEmpty() }
                val header = lines.firstOrNull() ?: throw BandError.Packet()
                val legacy = header == COLUMNS
                if (!legacy && header != "$COLUMNS,details_base64,estimated") throw BandError.Packet()
                val b64 = Base64.getDecoder()
                lines.drop(1).map { line ->
                    val fields = line.split(",")
                    if (fields.size != (if (legacy) 5 else 7)) throw BandError.Packet()
                    val kind = Metric.fromRaw(fields[0]) ?: throw BandError.Packet()
                    val start = fields[1].toLongOrNull() ?: throw BandError.Packet()
                    val end = fields[2].toLongOrNull() ?: throw BandError.Packet()
                    val value = fields[3].toIntOrNull() ?: throw BandError.Packet()
                    val imported = fields[4].toBooleanStrictOrNull() ?: throw BandError.Packet()
                    var details = emptyMap<Int, Int>()
                    var estimated: Boolean? = null
                    if (!legacy) {
                        if (fields[5].isNotEmpty()) {
                            details = json.decodeFromString(String(b64.decode(fields[5]), Charsets.UTF_8))
                        }
                        if (fields[6].isNotEmpty()) {
                            estimated = fields[6].toBooleanStrictOrNull() ?: throw BandError.Packet()
                        }
                    }
                    Sample(kind, start, end, value, details, imported, estimated)
                }
            }
        }
        val maxTime = 253_402_300_799L
        if (rows.any { it.start !in 0..maxTime || it.end !in it.start..maxTime }) {
            throw BandError.Packet()
        }
        return rows
    }
}
