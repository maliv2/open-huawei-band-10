package com.mali.openhuaweiband10.protocol

import org.xmlpull.v1.XmlPullParser
import org.xmlpull.v1.XmlPullParserFactory
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.StringReader
import java.util.zip.CRC32
import java.util.zip.Inflater

private class ThemeZip(private val bytes: ByteArray) {
    private fun number(p: Int, length: Int = 4): Int {
        if (p < 0 || p + length > bytes.size) throw BandError.Packet()
        var acc = 0
        for (i in (p + length - 1) downTo p) {
            acc = (acc shl 8) or (bytes[i].toInt() and 0xff)
        }
        return acc
    }

    fun member(name: String, limit: Int): ByteArray {
        if (bytes.size < 22 || bytes.size > 32 * 1024 * 1024) throw BandError.Packet()
        var end = -1
        val searchStart = maxOf(0, bytes.size - 65557)
        for (i in bytes.size - 22 downTo searchStart) {
            if (bytes[i].toInt() == 80 && bytes[i + 1].toInt() == 75 &&
                bytes[i + 2].toInt() == 5 && bytes[i + 3].toInt() == 6
            ) {
                end = i
                break
            }
        }
        if (end < 0) throw BandError.Packet()
        if (number(end + 20, 2) + end + 22 != bytes.size || number(end + 4) != 0) throw BandError.Packet()
        val n = number(end + 10, 2)
        var p = number(end + 16)
        if (n > 512 || number(end + 12) + p != end) throw BandError.Packet()
        val targetBytes = name.toByteArray(Charsets.UTF_8)
        repeat(n) {
            if (number(p) != 0x0201_4b50) throw BandError.Packet()
            val length = number(p + 28, 2)
            val next = p + 46 + length + number(p + 30, 2) + number(p + 32, 2)
            if (next > end) throw BandError.Packet()
            val matches = length == targetBytes.size &&
                bytes.copyOfRange(p + 46, p + 46 + length).contentEquals(targetBytes)
            val cur = p
            p = next
            if (!matches) return@repeat
            val local = number(cur + 42)
            val method = number(cur + 10, 2)
            val count = number(cur + 24)
            val size = number(cur + 20)
            if (number(local) != 0x0403_4b50 || number(local + 8, 2) != method ||
                (number(cur + 8, 2) and 1) != 0 || count <= 0 || count > limit || size <= 0
            ) throw BandError.Packet()
            val start = local + 30 + number(local + 26, 2) + number(local + 28, 2)
            if (start + size > cur) throw BandError.Packet()
            val source = bytes.copyOfRange(start, start + size)
            val result = when {
                method == 0 && size == count -> source
                method == 8 -> inflateRaw(source, count)
                else -> throw BandError.Unsupported()
            }
            val crc = CRC32().apply { update(result) }.value
            val expectedCrc = number(cur + 16).toLong() and 0xffffffffL
            if (crc != expectedCrc) throw BandError.Packet()
            return result
        }
        throw BandError.Packet()
    }

    private fun inflateRaw(source: ByteArray, expectedSize: Int): ByteArray {
        val inflater = Inflater(true)
        try {
            inflater.setInput(source)
            val out = ByteArrayOutputStream(expectedSize)
            val buf = ByteArray(8192)
            while (!inflater.finished()) {
                val read = inflater.inflate(buf)
                if (read == 0) {
                    if (inflater.needsInput() || inflater.needsDictionary()) break
                } else {
                    if (out.size() + read > expectedSize) throw BandError.Packet()
                    out.write(buf, 0, read)
                }
            }
            val result = out.toByteArray()
            if (result.size != expectedSize) throw BandError.Packet()
            return result
        } finally {
            inflater.end()
        }
    }
}

class WatchPackage(bytes: ByteArray) {
    val title: String
    val data: ByteArray
    val cover: ByteArray?

    init {
        val zip = ThemeZip(bytes)
        val xmlBytes = zip.member("description.xml", limit = 131_072)
        val text = String(xmlBytes, Charsets.UTF_8)
        if (text.contains("<!DOCTYPE") || text.contains('\u0000')) throw BandError.Packet()

        val factory = XmlPullParserFactory.newInstance().apply {
            isNamespaceAware = false
        }
        val parser = factory.newPullParser()
        parser.setInput(StringReader(text))
        var depth = 0
        var element = ""
        var foundScreen = false
        val titleSb = StringBuilder()
        val screenSb = StringBuilder()
        var event = parser.eventType
        while (event != XmlPullParser.END_DOCUMENT) {
            when (event) {
                XmlPullParser.START_TAG -> {
                    val name = parser.name
                    if (depth == 0 && name != "HwTheme" && name != "HnTheme") throw BandError.Packet()
                    if (depth == 1) {
                        if (name == "screen") {
                            if (foundScreen) throw BandError.Packet()
                            foundScreen = true
                        }
                        element = name
                    }
                    depth += 1
                }
                XmlPullParser.END_TAG -> depth -= 1
                XmlPullParser.TEXT, XmlPullParser.CDSECT -> {
                    if (depth == 2 && element == "screen") screenSb.append(parser.text)
                    if (depth == 2 && element == "title") titleSb.append(parser.text)
                }
            }
            event = parser.next()
        }
        val screen = screenSb.toString().trim().uppercase()
        if (depth != 0 || screen !in setOf("HWHD07", "HNHD02", "368*194", "194X368", "194×368")) {
            throw BandError.Unsupported()
        }
        title = titleSb.toString().trim().take(80)
        val raw = zip.member("com.huawei.watchface", limit = 16 * 1024 * 1024)
        val payload = if (raw.size >= 2 && raw[0].toInt() == 80 && raw[1].toInt() == 75) {
            ThemeZip(raw).member("watchface.bin", limit = 16 * 1024 * 1024)
        } else {
            raw
        }
        if (payload.size < 4) throw BandError.Packet()
        data = payload
        cover = listOf("jpg", "png", "jpeg").firstNotNullOfOrNull { ext ->
            runCatching { zip.member("preview/cover.$ext", limit = 4_194_304) }.getOrNull()
        }
    }
}

class FaceTransfer(
    val name: ByteArray,
    val data: ByteArray,
) {
    val version: ByteArray = "1.0.0".toByteArray(Charsets.UTF_8)
    var file: Int? = null
        private set
    var unit: Int = 0
        private set
    var sent: Int = 0
        private set
    var clear: Boolean = false
        private set
    var completed: Boolean = false
        private set

    val info: ByteArray
        get() = Wire.tlv(1, name + byteArrayOf(95) + version) +
            Wire.tlv(2, Wire.big32(data.size.toLong())) +
            byteArrayOf(3, 1, 1) +
            Wire.tlv(5, name) +
            Wire.tlv(6, version)

    fun handle(cmd: Int, f: Map<Int, ByteArray>): List<ByteArray> {
        if (f[127] != null && Wire.integer(f[127]) !in setOf(0, 100_000)) {
            throw BandError.Unsupported()
        }
        if (cmd == 0xff) {
            if (!completed || f[1]?.contentEquals(name) != true || f[2]?.contentEquals(version) != true) {
                throw BandError.Packet()
            }
            return listOf(Wire.tlv(1, name) + Wire.tlv(2, version) + Wire.ok)
        }
        if (completed) throw BandError.Packet()
        val existingFile = file
        if (existingFile != null && f[1] != null && Wire.integer(f[1]) != existingFile) {
            throw BandError.Packet()
        }
        return when {
            cmd == 2 && existingFile == null && f[127] != null -> emptyList()
            cmd == 3 && existingFile == null -> {
                val id = Wire.integer(f[1]) ?: throw BandError.Packet()
                if (id !in 0..255) throw BandError.Packet()
                file = id
                listOf(byteArrayOf(1, 1, id.toByte()) + Wire.tlv(3, BandCipher.sha256(data)))
            }
            cmd == 4 && unit == 0 -> {
                val fileId = existingFile ?: throw BandError.Packet()
                val u = Wire.integer(f[5]) ?: throw BandError.Packet()
                val f9 = f[9]
                if (u !in 1..16314 || (f9 != null && !f9.contentEquals(byteArrayOf(0)) && !f9.contentEquals(byteArrayOf(1)))) {
                    throw BandError.Packet()
                }
                if (f[8] != null) {
                    val start = Wire.integer(f[8]) ?: throw BandError.Packet()
                    if (start < 0 || start > data.size) throw BandError.Packet()
                    sent = start
                }
                unit = u
                clear = f9?.contentEquals(byteArrayOf(1)) == true
                listOf(Wire.ok + byteArrayOf(1, 1, fileId.toByte()) + if (clear) byteArrayOf(9, 1, 1) else ByteArray(0))
            }
            cmd == 5 -> {
                val fileId = existingFile ?: throw BandError.Packet()
                val a = Wire.integer(f[2]) ?: throw BandError.Packet()
                val size = Wire.integer(f[3]) ?: throw BandError.Packet()
                if (unit <= 0 || a < 0 || a > sent) throw BandError.Packet()
                val b = minOf(data.size, a + size)
                if (a >= b || b - a > unit * 256) throw BandError.Packet()
                val packets = ArrayList<ByteArray>()
                var i = a
                while (i < b) {
                    val seq = ((i - a) / unit) and 0xff
                    val prefix = byteArrayOf(fileId.toByte(), seq.toByte()) + Wire.big32(i.toLong())
                    packets.add(prefix + data.copyOfRange(i, minOf(i + unit, b)))
                    i += unit
                }
                sent = maxOf(sent, b)
                packets
            }
            cmd == 7 -> {
                val fileId = existingFile ?: throw BandError.Packet()
                if (sent != data.size || unit <= 0) throw BandError.Packet()
                completed = true
                listOf(Wire.ok + byteArrayOf(1, 1, fileId.toByte()))
            }
            else -> throw BandError.Packet()
        }
    }
}
