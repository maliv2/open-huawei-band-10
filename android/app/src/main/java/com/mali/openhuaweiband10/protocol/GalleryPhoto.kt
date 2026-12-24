package com.mali.openhuaweiband10.protocol

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import androidx.exifinterface.media.ExifInterface
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import kotlin.math.roundToInt

data class GalleryCrop(
    val zoom: Double = 1.0,
    val panX: Double = 0.0,
    val panY: Double = 0.0,
) {
    data class CropRect(val x: Double, val y: Double, val width: Double, val height: Double)

    fun clamped(): GalleryCrop = GalleryCrop(
        zoom = zoom.coerceIn(1.0, 4.0),
        panX = panX.coerceIn(-1.0, 1.0),
        panY = panY.coerceIn(-1.0, 1.0),
    )

    fun cropRect(
        imageWidth: Int,
        imageHeight: Int,
        screenWidth: Int = 194,
        screenHeight: Int = 368,
    ): CropRect {
        val c = clamped()
        val sw = maxOf(imageWidth, 1).toDouble()
        val sh = maxOf(imageHeight, 1).toDouble()
        val targetAspect = maxOf(screenWidth, 1).toDouble() / maxOf(screenHeight, 1).toDouble()
        val baseW: Double
        val baseH: Double
        if (sw / sh > targetAspect) {
            baseW = sh * targetAspect
            baseH = sh
        } else {
            baseW = sw
            baseH = sw / targetAspect
        }
        val cropW = minOf(sw, maxOf(1.0, baseW / c.zoom))
        val cropH = minOf(sh, maxOf(1.0, baseH / c.zoom))
        val maxX = maxOf(0.0, (sw - cropW) * 0.5)
        val maxY = maxOf(0.0, (sh - cropH) * 0.5)
        val srcX = (maxX * (1.0 + c.panX)).coerceIn(0.0, maxOf(0.0, sw - cropW))
        val srcY = (maxY * (1.0 + c.panY)).coerceIn(0.0, maxOf(0.0, sh - cropH))
        return CropRect(srcX, srcY, cropW, cropH)
    }

    fun applyDrag(
        dx: Double,
        dy: Double,
        viewWidth: Double,
        viewHeight: Double,
        imageWidth: Int,
        imageHeight: Int,
        screenWidth: Int = 194,
        screenHeight: Int = 368,
    ): GalleryCrop {
        val sw = maxOf(imageWidth, 1).toDouble()
        val sh = maxOf(imageHeight, 1).toDouble()
        val rect = cropRect(imageWidth, imageHeight, screenWidth, screenHeight)
        val maxX = maxOf(0.0, (sw - rect.width) * 0.5)
        val maxY = maxOf(0.0, (sh - rect.height) * 0.5)
        var nx = panX
        var ny = panY
        if (maxX > 0.5) nx -= (dx * (rect.width / maxOf(viewWidth, 1.0))) / maxX
        if (maxY > 0.5) ny -= (dy * (rect.height / maxOf(viewHeight, 1.0))) / maxY
        return copy(panX = nx, panY = ny).clamped()
    }
}

class GalleryPhoto(
    val png: ByteArray,
    val pixels: IntArray,
    val width: Int,
    val height: Int,
) {
    fun encodeBin(option: Int): ByteArray = GalleryBin.encode(width, height, pixels, option)
}

object GalleryBin {
    const val RLE_MARKER_32: Int = 0x2345_6789
    const val RLE_MARKER_24: Int = 0x0045_6789

    fun encode(width: Int, height: Int, pixels: IntArray, option: Int): ByteArray {
        val out = ByteArrayOutputStream(8 + pixels.size * 2)
        out.write(0x45)
        out.write(0x23)
        when (option) {
            2 -> {
                out.write(0x65)
                out.write(0xf5)
            }
            1 -> {
                out.write(0x88)
                out.write(0x08)
            }
            else -> {
                out.write(0x88)
                out.write(0x88)
            }
        }
        appendU16LE(out, width)
        appendU16LE(out, height)
        when (option) {
            2 -> encodeRLE16(out, pixels)
            1 -> encodeRLE24(out, pixels)
            else -> encodeRLE32(out, pixels)
        }
        return out.toByteArray()
    }

    fun rgb565(pixel: Int): Int {
        val r = (pixel ushr 19) and 0x1f
        val g = (pixel ushr 10) and 0x3f
        val b = (pixel ushr 3) and 0x1f
        return (r shl 11) or (g shl 5) or b
    }

    private fun appendU16LE(out: ByteArrayOutputStream, value: Int) {
        out.write(value and 0xff)
        out.write((value ushr 8) and 0xff)
    }

    private fun appendU24LE(out: ByteArrayOutputStream, value: Int) {
        out.write(value and 0xff)
        out.write((value ushr 8) and 0xff)
        out.write((value ushr 16) and 0xff)
    }

    private fun appendU32LE(out: ByteArrayOutputStream, value: Int) {
        out.write(value and 0xff)
        out.write((value ushr 8) and 0xff)
        out.write((value ushr 16) and 0xff)
        out.write((value ushr 24) and 0xff)
    }

    private fun emitRLE16Even(out: ByteArrayOutputStream, pixel: Int, count: Int) {
        val c565 = rgb565(pixel)
        if (count < 8) {
            repeat(count) { appendU16LE(out, c565) }
        } else {
            appendU32LE(out, RLE_MARKER_32)
            appendU16LE(out, c565)
            appendU16LE(out, c565)
            appendU32LE(out, count / 2)
        }
    }

    private fun encodeRLE16(out: ByteArrayOutputStream, pixels: IntArray) {
        var i = 0
        var run = 1
        while (i < pixels.size) {
            if (i + 1 == pixels.size || pixels[i] != pixels[i + 1]) {
                if (run == 1) {
                    appendU16LE(out, rgb565(pixels[i]))
                    val next = if (i + 1 < pixels.size) pixels[i + 1] else 0
                    appendU16LE(out, rgb565(next))
                    i += 1
                } else if (run >= 2 && run % 2 != 0) {
                    emitRLE16Even(out, pixels[i], run - 1)
                    run = 1
                    continue
                } else {
                    emitRLE16Even(out, pixels[i], run)
                }
                run = 1
            } else {
                run += 1
            }
            i += 1
        }
    }

    private fun encodeRLE24(out: ByteArrayOutputStream, pixels: IntArray) {
        var run = 1
        for (i in pixels.indices) {
            if (i + 1 == pixels.size || (pixels[i] and 0x00ff_ffff) != (pixels[i + 1] and 0x00ff_ffff)) {
                val p = pixels[i] and 0x00ff_ffff
                if (run >= 4 || p == RLE_MARKER_24) {
                    appendU24LE(out, RLE_MARKER_24)
                    appendU24LE(out, p)
                    appendU24LE(out, run)
                } else {
                    repeat(run) { appendU24LE(out, p) }
                }
                run = 1
            } else {
                run += 1
            }
        }
    }

    private fun encodeRLE32(out: ByteArrayOutputStream, pixels: IntArray) {
        var run = 1
        for (i in pixels.indices) {
            if (i + 1 == pixels.size || pixels[i] != pixels[i + 1]) {
                if (run >= 4 || pixels[i] == RLE_MARKER_32) {
                    appendU32LE(out, RLE_MARKER_32)
                    appendU32LE(out, pixels[i])
                    appendU32LE(out, run)
                } else {
                    repeat(run) { appendU32LE(out, pixels[i]) }
                }
                run = 1
            } else {
                run += 1
            }
        }
    }
}

data class GalleryBackgroundEntry(
    val index: Int,
    val name: String,
    val portPositionIndex: Int = 0xff,
    val portraitMode: Int = 0xff,
    val timeStyleIndex: Int = 0xff,
    val timeColor: String = "",
    val backgroundColor: String = "",
    val timeSizeIndex: Int = 0xff,
)

data class GalleryDataItem(
    val container: Int,
    val option: Int,
)

data class GalleryAlbumInfo(
    val maxImages: Int = 5,
    val imageType: Int = 2,
    val imageOption: Int = 0,
    val positionIndex: Int = 0xff,
    val styleIndex: Int = 0xff,
    val valueTypeIndex: Int = 0xff,
    val wristSwitch: Int = 0xff,
    val styleApplyAll: Int = 0xff,
    val backgrounds: List<GalleryBackgroundEntry> = emptyList(),
    val dataList: List<GalleryDataItem> = emptyList(),
    val optionSelected: List<Int> = emptyList(),
) {
    fun encode(): ByteArray {
        val out = ByteArrayOutputStream()
        if (backgrounds.isNotEmpty()) {
            out.write(Wire.tlv(1, byteArrayOf(minOf(backgrounds.size, 255).toByte())))
            val list = ByteArrayOutputStream()
            for (bg in backgrounds) {
                val item = ByteArrayOutputStream()
                item.write(Wire.tlv(4, byteArrayOf(bg.index.toByte())))
                item.write(Wire.tlv(5, bg.name.toByteArray(Charsets.UTF_8)))
                item.write(Wire.tlv(10, byteArrayOf(bg.portPositionIndex.toByte())))
                item.write(Wire.tlv(11, byteArrayOf(bg.portraitMode.toByte())))
                item.write(Wire.tlv(12, byteArrayOf(bg.timeStyleIndex.toByte())))
                item.write(Wire.tlv(13, bg.timeColor.toByteArray(Charsets.UTF_8)))
                item.write(Wire.tlv(14, bg.backgroundColor.toByteArray(Charsets.UTF_8)))
                item.write(Wire.tlv(41, byteArrayOf(bg.timeSizeIndex.toByte())))
                list.write(Wire.tlv(0x83, item.toByteArray()))
            }
            out.write(Wire.tlv(0x82, list.toByteArray()))
        }
        out.write(Wire.tlv(6, byteArrayOf(positionIndex.toByte())))
        out.write(Wire.tlv(7, byteArrayOf(styleIndex.toByte())))
        out.write(Wire.tlv(9, byteArrayOf(valueTypeIndex.toByte())))
        out.write(Wire.tlv(15, byteArrayOf(wristSwitch.toByte())))
        out.write(Wire.tlv(16, byteArrayOf(styleApplyAll.toByte())))
        if (dataList.isNotEmpty()) {
            val list = ByteArrayOutputStream()
            for (entry in dataList) {
                val item = Wire.tlv(19, byteArrayOf(entry.container.toByte())) +
                    Wire.tlv(20, byteArrayOf(entry.option.toByte()))
                list.write(Wire.tlv(0x92, item))
            }
            out.write(Wire.tlv(0x91, list.toByteArray()))
        }
        out.write(Wire.tlv(28, byteArrayOf(0xff.toByte())))
        if (optionSelected.size == 2) {
            val list = ByteArrayOutputStream()
            for (opt in optionSelected) {
                list.write(Wire.tlv(0x9e, Wire.tlv(31, byteArrayOf(opt.toByte()))))
            }
            out.write(Wire.tlv(0x9d, list.toByteArray()))
        }
        return out.toByteArray()
    }

    companion object {
        private fun byteVal(f: Map<Int, ByteArray>, tag: Int, fallback: Int): Int =
            f[tag]?.lastOrNull()?.toInt()?.and(0xff) ?: fallback

        private fun stringVal(f: Map<Int, ByteArray>, tag: Int): String =
            f[tag]?.let { String(it, Charsets.UTF_8) } ?: ""

        fun parse(plain: ByteArray): GalleryAlbumInfo = parse(Wire.fields(plain))

        fun parse(fields: Map<Int, ByteArray>): GalleryAlbumInfo {
            val rawCode = fields[0x7f]
            if (rawCode != null) {
                val code = Wire.integer(rawCode)
                if (code != null && code != 100_000 && code != 0) throw SyncFailure.Declined(code)
            }
            val backgrounds = ArrayList<GalleryBackgroundEntry>()
            fields[0x84]?.let { container ->
                for ((tag, item) in Wire.entries(container)) {
                    if (tag != 0x85) continue
                    val sub = Wire.fields(item)
                    val name = stringVal(sub, 7)
                    if (name.isEmpty()) continue
                    backgrounds.add(
                        GalleryBackgroundEntry(
                            index = byteVal(sub, 6, 0xff),
                            name = name,
                            portPositionIndex = byteVal(sub, 12, 0xff),
                            portraitMode = byteVal(sub, 13, 0xff),
                            timeStyleIndex = byteVal(sub, 14, 0xff),
                            timeColor = stringVal(sub, 15),
                            backgroundColor = stringVal(sub, 16),
                            timeSizeIndex = byteVal(sub, 41, 0xff),
                        )
                    )
                }
            }
            val dataList = ArrayList<GalleryDataItem>()
            fields[0x93]?.let { container ->
                for ((tag, item) in Wire.entries(container)) {
                    if (tag != 0x94) continue
                    val sub = Wire.fields(item)
                    dataList.add(GalleryDataItem(byteVal(sub, 21, 0xff), byteVal(sub, 22, 0xff)))
                }
            }
            val optionSelected = ArrayList<Int>()
            fields[0x9f]?.let { container ->
                for ((tag, item) in Wire.entries(container)) {
                    if (tag != 0xa0) continue
                    val sub = Wire.fields(item)
                    sub[33]?.lastOrNull()?.let { optionSelected.add(it.toInt() and 0xff) }
                }
            }
            return GalleryAlbumInfo(
                maxImages = byteVal(fields, 1, 5),
                imageType = byteVal(fields, 3, 2),
                imageOption = byteVal(fields, 11, 0),
                positionIndex = byteVal(fields, 8, 0xff),
                styleIndex = byteVal(fields, 9, 0xff),
                valueTypeIndex = byteVal(fields, 10, 0xff),
                wristSwitch = byteVal(fields, 17, 0xff),
                styleApplyAll = byteVal(fields, 18, 0xff),
                backgrounds = backgrounds,
                dataList = dataList,
                optionSelected = optionSelected,
            )
        }
    }
}

class GalleryFileTransfer(
    val name: ByteArray,
    val fileType: Int,
    val data: ByteArray,
) {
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
        get() = Wire.tlv(1, name) + Wire.tlv(2, Wire.big32(data.size.toLong())) + Wire.tlv(3, byteArrayOf(fileType.toByte()))

    fun handle(cmd: Int, f: Map<Int, ByteArray>): List<ByteArray> {
        val raw = f[127]
        if (raw != null) {
            val code = Wire.integer(raw)
            if (code != null && code != 0 && code != 100_000) throw SyncFailure.Declined(code)
        }
        if (cmd == 8 || completed) throw BandError.Packet()
        val existingFile = file
        if (existingFile != null && f[1] != null && Wire.integer(f[1]) != existingFile) throw BandError.Packet()
        return when {
            cmd == 2 && existingFile == null -> emptyList()
            cmd == 3 && unit == 0 -> {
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

class GallerySourceImage(
    val title: String,
    val bitmap: Bitmap,
) {
    fun render(screenWidth: Int = 194, screenHeight: Int = 368, crop: GalleryCrop): GalleryPhoto {
        if (screenWidth !in 1..2048 || screenHeight !in 1..2048) throw BandError.Unsupported()
        val rect = crop.cropRect(bitmap.width, bitmap.height, screenWidth, screenHeight)
        val x = rect.x.roundToInt().coerceIn(0, maxOf(0, bitmap.width - 1))
        val y = rect.y.roundToInt().coerceIn(0, maxOf(0, bitmap.height - 1))
        val w = rect.width.roundToInt().coerceIn(1, bitmap.width - x)
        val h = rect.height.roundToInt().coerceIn(1, bitmap.height - y)

        val outBmp = Bitmap.createBitmap(screenWidth, screenHeight, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(outBmp)
        canvas.drawColor(Color.BLACK)
        val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
        canvas.drawBitmap(bitmap, Rect(x, y, x + w, y + h), Rect(0, 0, screenWidth, screenHeight), paint)

        val rawPixels = IntArray(screenWidth * screenHeight)
        outBmp.getPixels(rawPixels, 0, screenWidth, 0, 0, screenWidth, screenHeight)
        for (i in rawPixels.indices) {
            rawPixels[i] = rawPixels[i] or (0xff shl 24)
        }
        val pngOut = ByteArrayOutputStream()
        if (!outBmp.compress(Bitmap.CompressFormat.PNG, 100, pngOut)) throw BandError.Packet()
        outBmp.recycle()
        return GalleryPhoto(pngOut.toByteArray(), rawPixels, screenWidth, screenHeight)
    }

    companion object {
        fun decode(data: ByteArray, title: String): GallerySourceImage {
            if (data.isEmpty() || data.size > 32 * 1024 * 1024) throw BandError.Packet()
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(data, 0, data.size, bounds)
            var sampleSize = 1
            val maxDim = maxOf(bounds.outWidth, bounds.outHeight)
            while (maxDim / sampleSize > 2048) sampleSize *= 2
            val opts = BitmapFactory.Options().apply { inSampleSize = sampleSize }
            val decoded = BitmapFactory.decodeByteArray(data, 0, data.size, opts) ?: throw BandError.Packet()
            val orientation = runCatching {
                ExifInterface(ByteArrayInputStream(data)).getAttributeInt(
                    ExifInterface.TAG_ORIENTATION,
                    ExifInterface.ORIENTATION_NORMAL,
                )
            }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
            val rotated = applyExifOrientation(decoded, orientation)
            return GallerySourceImage(title, rotated)
        }

        private fun applyExifOrientation(bmp: Bitmap, orientation: Int): Bitmap {
            val matrix = Matrix()
            when (orientation) {
                ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
                ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
                ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
                ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.preScale(-1f, 1f)
                ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.preScale(1f, -1f)
                else -> return bmp
            }
            val result = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, matrix, true)
            if (result != bmp) bmp.recycle()
            return result
        }
    }
}
