package com.mali.openhuaweiband10

import com.mali.openhuaweiband10.ble.BandNotificationListener
import com.mali.openhuaweiband10.companion.PCInvite
import com.mali.openhuaweiband10.companion.PCReply
import com.mali.openhuaweiband10.companion.PCRequest
import com.mali.openhuaweiband10.companion.PCWire
import com.mali.openhuaweiband10.health.AIExportRange
import com.mali.openhuaweiband10.health.AIHealthExport
import com.mali.openhuaweiband10.health.AIUserContext
import com.mali.openhuaweiband10.health.HealthFile
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.health.Packets
import com.mali.openhuaweiband10.health.Sample
import com.mali.openhuaweiband10.health.WorkoutTrack
import com.mali.openhuaweiband10.protocol.BandAlarm
import com.mali.openhuaweiband10.protocol.BandCipher
import com.mali.openhuaweiband10.protocol.BandError
import com.mali.openhuaweiband10.protocol.BandReply
import com.mali.openhuaweiband10.protocol.BandSetup
import com.mali.openhuaweiband10.protocol.BandVolume
import com.mali.openhuaweiband10.protocol.Find
import com.mali.openhuaweiband10.protocol.GPSControl
import com.mali.openhuaweiband10.protocol.GPSSetup
import com.mali.openhuaweiband10.protocol.GalleryAlbumInfo
import com.mali.openhuaweiband10.protocol.GalleryBackgroundEntry
import com.mali.openhuaweiband10.protocol.GalleryBin
import com.mali.openhuaweiband10.protocol.GalleryCrop
import com.mali.openhuaweiband10.protocol.HiChain
import com.mali.openhuaweiband10.protocol.WeatherEvent
import com.mali.openhuaweiband10.protocol.Wire
import com.mali.openhuaweiband10.protocol.Zones
import com.mali.openhuaweiband10.weather.City
import com.mali.openhuaweiband10.weather.Forecast
import com.mali.openhuaweiband10.weather.Lunar
import com.mali.openhuaweiband10.weather.MarineReport
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class ProtocolAndHealthTest {

    @Test
    fun wireFramingAndDecoderRoundTrip() {
        val body = byteArrayOf(0x01, 0x05) + ByteArray(300) { (it and 0xff).toByte() }
        val frames = Wire.frames(body, limit = 64)
        assertTrue(frames.size > 1)
        val decoder = Wire.Decoder()
        val decoded = ArrayList<ByteArray>()
        for (f in frames) decoded.addAll(decoder.receive(f))
        assertEquals(1, decoded.size)
        assertArrayEquals(body, decoded[0])
    }

    @Test
    fun aesGcm16ByteIvWrapAndOpen() {
        val key = BandCipher.random(32)
        val plain = "Hello Huawei Band 10".toByteArray(Charsets.UTF_8)
        val wrapped = BandCipher.wrap(plain, key)
        val fields = Wire.fields(wrapped)
        val iv = fields[0x7d]!!
        val cipher = fields[0x7e]!!
        assertEquals(16, iv.size)
        val opened = BandCipher.open(cipher, key, iv)
        assertArrayEquals(plain, opened)
    }

    @Test
    fun pinDecryptsBothGcmAndLegacyCbcWithPkcs7Validation() {
        val pinKey = byteArrayOf(
            0x70, 0xfb.toByte(), 0x6c, 0x24, 0x03, 0x5f, 0xdb.toByte(), 0x55,
            0x2f, 0x38, 0x89.toByte(), 0x8a.toByte(), 0xee.toByte(), 0xde.toByte(), 0x3f, 0x69
        )
        val expectedPin = "123456".toByteArray(Charsets.UTF_8)

        // GCM path
        val gcmIv = BandCipher.random(12)
        val gcmCipher = BandCipher.seal(expectedPin, pinKey, gcmIv)
        assertArrayEquals(expectedPin, BandCipher.pin(mapOf(1 to gcmCipher, 2 to gcmIv), gcm = true))

        // Legacy CBC path with PKCS#7 padding
        val cbcIv = BandCipher.random(16)
        val padLen = 16 - (expectedPin.size % 16)
        val padded = expectedPin + ByteArray(padLen) { padLen.toByte() }
        val enc = javax.crypto.Cipher.getInstance("AES/CBC/NoPadding")
        enc.init(
            javax.crypto.Cipher.ENCRYPT_MODE,
            javax.crypto.spec.SecretKeySpec(pinKey, "AES"),
            javax.crypto.spec.IvParameterSpec(cbcIv)
        )
        val cbcCipher = enc.doFinal(padded)
        assertArrayEquals(expectedPin, BandCipher.pin(mapOf(1 to cbcCipher, 2 to cbcIv), gcm = false))

        // Corrupt padding must fail with Authentication error
        val badPadded = expectedPin + ByteArray(padLen) { 0x01 }
        badPadded[badPadded.lastIndex] = 0x02
        val badCipher = enc.doFinal(badPadded)
        try {
            BandCipher.pin(mapOf(1 to badCipher, 2 to cbcIv), gcm = false)
            fail("Expected BandError.Authentication for invalid PKCS#7 padding")
        } catch (_: BandError.Authentication) {
            // expected
        }

        // Non-block-aligned CBC ciphertext must fail with Packet error
        try {
            BandCipher.pin(mapOf(1 to byteArrayOf(1, 2, 3), 2 to cbcIv), gcm = false)
            fail("Expected BandError.Packet for non-block-aligned CBC ciphertext")
        } catch (_: BandError.Packet) {
            // expected
        }
    }

    @Test
    fun hiChainStartProducesValidPacket() {
        val client = HiChain.newClient()
        assertEquals(64, client.length)
        val hc = HiChain(client, BandCipher.random(16), first = true)
        val start = hc.start()
        val fields = Wire.fields(start)
        assertNotNull(fields[1])
        assertArrayEquals(byteArrayOf(1), fields[2])
        assertEquals(8, fields[3]?.size)
    }

    @Test
    fun weatherTidePacketPlaces0x84Before0x03AndHandlesInland() {
        val city = City(1, "Istanbul", "Turkey", null, 41.01, 28.98)
        val base = 1_760_000_000L
        val times = (0 until 24).map { base + it * 3600L }
        val heights = listOf(
            0.10, 0.20, 0.35, 0.50, 0.40, 0.25, 0.10, 0.05, 0.12, 0.28,
            0.45, 0.55, 0.42, 0.22, 0.08, 0.02, 0.15, 0.30, 0.48, 0.52,
            0.38, 0.20, 0.10, 0.05
        )
        val coastal = MarineReport(41.02, 28.99, MarineReport.Hourly(times, heights))
        val pkt = coastal.tidePacket("Istanbul", city, base, days = 2)
        val outer = Wire.fields(pkt)[0x81]!!
        val group = Wire.fields(outer)[0x82]!!
        val entries = Wire.entries(group)
        assertEquals(2, entries.size)
        // CRITICAL INVARIANT: 0x84 MUST come before 0x03
        assertEquals(0x84, entries[0].first)
        assertEquals(0x03, entries[1].first)

        // Inland city (> 20 km away) must emit [0x81, 0x00]
        val inlandCity = City(2, "Ankara", "Turkey", null, 39.93, 32.86)
        assertArrayEquals(byteArrayOf(0x81.toByte(), 0), coastal.tidePacket("Ankara", inlandCity, base, days = 2))
    }

    @Test
    fun weatherEventParsesAllRefreshTriggers() {
        assertEquals(WeatherEvent.REFRESH, WeatherEvent.parse(mapOf(1 to byteArrayOf(1))))
        assertEquals(WeatherEvent.REFRESH, WeatherEvent.parse(mapOf(1 to byteArrayOf(2))))
        assertEquals(WeatherEvent.REFRESH, WeatherEvent.parse(mapOf(127 to Wire.big32(0x186aaL))))
        assertEquals(WeatherEvent.IGNORE, WeatherEvent.parse(mapOf(127 to Wire.big32(100_000L))))
    }

    @Test
    fun weatherForecastCurrentAndDailyPackets() {
        val base = 1_760_000_000L
        val forecast = Forecast(
            current = Forecast.Current(base, 22.4, 65, 60.0, 21.0, 12.0, 180.0),
            hourly = Forecast.Hourly(
                time = (0 until 24).map { base + it * 3600L },
                temperature_2m = List(24) { 20.0 + it * 0.2 },
                weather_code = List(24) { 0 },
                uv_index = List(24) { 5.0 },
                precipitation_probability = List(24) { 10.0 },
            ),
            daily = Forecast.Daily(
                time = (0 until 8).map { base + it * 86400L },
                sunrise = List(8) { base + 21600L },
                sunset = List(8) { base + 64800L },
                temperature_2m_min = List(8) { 15.0 },
                temperature_2m_max = List(8) { 26.0 },
                weather_code = List(8) { 1 },
            ),
            utc_offset_seconds = 10800,
        )
        assertEquals(9.toByte(), forecast.icon(65, cn = true))
        assertEquals(8.toByte(), forecast.icon(65, cn = false))
        val caps = ByteArray(25).apply { this[5] = 0x80.toByte() } // bit 47 = UV supported, bit 192 = false
        val cur = forecast.currentPacket("Istanbul", 0xff, 0x0f, caps, base)
        val curFields = Wire.fields(cur)
        assertEquals(5, Wire.integer(curFields[15]))
        val city = City(1, "Istanbul", null, null, 41.01, 28.98)
        val fut = forecast.forecastPacket(0xff, 0x0f, 3, caps, city)
        val futFields = Wire.fields(fut)
        assertNotNull(futFields[0x81])
        assertNotNull(futFields[0x90])
        val (illum, day) = Lunar.details(base, 10800)
        assertTrue(illum in 0..100)
        assertTrue(day in 1..30)
    }

    @Test
    fun galleryBinAndAlbumRoundTrip() {
        val pixels = IntArray(16) { 0xffff0000.toInt() }
        val rle16 = GalleryBin.encode(4, 4, pixels, 2)
        assertEquals(0x45, rle16[0].toInt() and 0xff)
        assertEquals(0x23, rle16[1].toInt() and 0xff)
        assertEquals(0x65, rle16[2].toInt() and 0xff)
        assertEquals(0xf5, rle16[3].toInt() and 0xff)

        val crop = GalleryCrop(zoom = 2.0, panX = 0.25, panY = -0.25)
        val rect = crop.cropRect(1000, 1000)
        assertTrue(rect.width > 0 && rect.height > 0)

        val info = GalleryAlbumInfo(
            maxImages = 5,
            backgrounds = listOf(GalleryBackgroundEntry(index = 1, name = "bg_01.png")),
        )
        assertTrue(info.encode().isNotEmpty())
    }

    @Test
    fun healthFilePlainAndEncryptedRoundTrip() {
        val rows = listOf(
            Sample(Metric.STEPS, 1_760_000_000L, 1_760_000_060L, 120),
            Sample(Metric.WORKOUT, 1_760_001_000L, 1_760_002_800L, 1, mapOf(6 to 240, 7 to 3200)),
        )
        for (fmt in HealthFile.entries) {
            val plain = fmt.encode(rows)
            assertNull(fmt.encryptedPayload(plain))
            assertEquals(rows, fmt.decode(plain))

            val encrypted = fmt.encode(rows, password = "test-password-123")
            assertNotNull(fmt.encryptedPayload(encrypted))
            assertEquals(rows, fmt.decode(encrypted, password = "test-password-123"))
        }
    }

    @Test
    fun aiHealthExportProducesCompactMarkdown() {
        val base = 1_760_000_000L
        val rows = listOf(
            Sample(Metric.STEPS, base, base + 60, 8500),
            Sample(Metric.PULSE, base + 120, base + 180, 72),
            Sample(Metric.STAGES, base - 25000, base - 10000, 3), // Deep
            Sample(Metric.STAGES, base - 10000, base - 3000, 2), // REM
            Sample(Metric.SCORE, base, base, 88),
        )
        val report = AIHealthExport.build(
            rows = rows,
            range = AIExportRange.DAYS7,
            context = AIUserContext(ageYears = 28, heightCm = 178, weightKg = 74, gender = "male", stepGoal = 10000),
            nowMillis = base * 1000L,
            turkish = true,
        )
        assertTrue(report.days >= 1)
        assertTrue(report.bytes < AIHealthExport.MAX_BYTES)
        assertTrue(report.markdown.contains("Yapay Zeka"))
        assertTrue(report.markdown.contains("8500"))
    }

    @Test
    fun pcInviteAndWireValidation() {
        val keyHex = "11".repeat(32)
        val invite = PCInvite("BR2:192.168.1.42:53318:$keyHex")
        assertEquals("192.168.1.42", invite.host)
        assertEquals(53318, invite.port)
        try {
            PCInvite("BR2:8.8.8.8:53318:$keyHex")
            fail("Public IP must be rejected")
        } catch (_: BandError.Packet) {
            // expected
        }
        val challenge = BandCipher.random(16)
        val req = PCRequest(client = "test-client", battery = 80, connected = true)
        val sealed = PCWire.seal(req, invite.key, challenge)
        assertTrue(sealed.size > 32)
        // Verify explicitNulls = false so Rust serde_json accepts non-optional bools (e.g. background)
        val body = sealed.copyOfRange(4, sealed.size)
        val plainJson = String(
            BandCipher.open(body.copyOfRange(12, body.size), invite.key, body.copyOfRange(0, 12), challenge + byteArrayOf(0)),
            Charsets.UTF_8,
        )
        assertTrue("PCRequest JSON must omit null fields for Rust serde compatibility: $plainJson", !plainJson.contains(":null"))

        assertEquals("BR2? ${invite.route}\n", String(invite.discoveryProbe, Charsets.UTF_8))
        assertEquals("BR2! ${invite.route}\n", String(invite.discoveryReply, Charsets.UTF_8))
        val moved = invite.withHost("192.168.1.99")
        assertNotNull(moved)
        assertEquals("192.168.1.99", moved!!.host)
        assertEquals(invite.route, moved.route)
        assertEquals("BR2:192.168.1.99:53318:$keyHex", moved.code)
        assertTrue(invite.withHost("8.8.8.8") == null)
    }

    @Test
    fun alarmsAndZonesEncoding() {
        val alarms = listOf(BandAlarm(id = 1, hour = 7, minute = 30, days = 0x1f, enabled = true, name = "Work"))
        val payload = BandAlarm.payload(alarms)
        val decoded = BandAlarm.list(Wire.fields(payload)[129]!!)
        assertEquals(alarms, decoded)

        val zones = Zones.forAge(30)
        assertTrue(zones.valid)
        assertTrue(zones.p2pTrackPayload().size > 64)
        assertTrue(zones.payload(extended = true).isNotEmpty())
    }

    @Test
    fun healthFileDetectHandlesOpaqueSafUris() {
        val rows = listOf(Sample(Metric.STEPS, 1_760_000_000L, 1_760_000_060L, 42))
        val plainCsv = HealthFile.CSV.encode(rows)
        val encCsv = HealthFile.CSV.encode(rows, password = "secret")
        val plainJson = HealthFile.JSON.encode(rows)
        val encJson = HealthFile.JSON.encode(rows, password = "secret")

        assertEquals(HealthFile.CSV, HealthFile.detect("12345", "application/octet-stream", plainCsv))
        assertEquals(HealthFile.CSV, HealthFile.detect("12345", "text/plain", encCsv))
        assertEquals(HealthFile.JSON, HealthFile.detect("12345", "application/octet-stream", plainJson))
        assertEquals(HealthFile.JSON, HealthFile.detect("12345", "application/octet-stream", encJson))
    }

    @Test
    fun bandReplyAllowsPlaintextFindPhoneAndMusicButBlocksGpsControl() {
        val dummyKey = ByteArray(16) { it.toByte() }
        val find11 = BandReply.decode(byteArrayOf(11, 1, 1, 1, 1), dummyKey, null)
        assertTrue(find11 is BandReply.Fields)
        assertEquals(true, Find.phone(11, (find11 as BandReply.Fields).fields))

        val find11Stop2 = BandReply.decode(byteArrayOf(11, 1, 1, 1, 2), dummyKey, null)
        assertTrue(find11Stop2 is BandReply.Fields)
        assertEquals(false, Find.phone(11, (find11Stop2 as BandReply.Fields).fields))

        val musicStatus = BandReply.decode(byteArrayOf(0x25, 1), dummyKey, null)
        assertTrue(musicStatus is BandReply.Fields)

        val musicControl = BandReply.decode(byteArrayOf(0x25, 3, 1, 1, 1), dummyKey, null)
        assertTrue(musicControl is BandReply.Fields)

        val plainGpsStart = BandReply.decode(byteArrayOf(0x18, 2, 1, 1, 1), dummyKey, null)
        assertEquals(BandReply.Ignored, plainGpsStart)

        // Android phoneInfo must report Android (0x0f=1), never iOS (5)
        val req = Wire.fields(byteArrayOf(2, 0, 4, 0, 8, 0, 0x0f, 0, 0x10, 0, 0x11, 0))
        val infoReply = Wire.fields(Wire.phoneInfo(req, major = "14"))
        assertTrue("0x0f must be 1 (Android)", infoReply[0x0f]?.contentEquals(byteArrayOf(1)) == true)
        assertEquals("14", String(infoReply[8]!!, Charsets.UTF_8))
    }

    @Test
    fun gpsPacketsAndWorkoutTrack() {
        val p1 = Packets.sample(1000.0, 41.0082, 28.9784)
        val p2 = Packets.sample(1010.0, 41.0085, 28.9784)
        val track = WorkoutTrack(p1 + p2, listOf(0), emptySet(), 990L..1020L)
        assertEquals(2, track.fixes.size)
        assertEquals(10, track.seconds)
        assertTrue(track.meters > 25.0 && track.meters < 45.0)
    }

    @Test
    fun notificationFilterExcludesMatchingApps() {
        val excluded = "WhatsApp, com.instagram.android; Telegram\nSpotify"
        assertTrue(!BandNotificationListener.shouldForward("WhatsApp", "com.whatsapp", excluded))
        assertTrue(!BandNotificationListener.shouldForward("Instagram", "com.instagram.android", excluded))
        assertTrue(!BandNotificationListener.shouldForward("Telegram X", "org.thunderdog.challegram", excluded))
        assertTrue(!BandNotificationListener.shouldForward("Spotify", "com.spotify.music", excluded))
        assertTrue(BandNotificationListener.shouldForward("Gmail", "com.google.android.gm", excluded))
        assertTrue(BandNotificationListener.shouldForward("Anything", "com.example.app", ""))
    }

    @Test
    fun bandVolumeControlsAndMetadata() {
        assertEquals(0, BandVolume.level(0f))
        assertEquals(15, BandVolume.level(1f))
        assertEquals(8, BandVolume.level(0.5f))
        assertEquals(null, BandVolume.target(mapOf(1 to byteArrayOf(100)), 7))
        assertEquals(8, BandVolume.target(mapOf(1 to byteArrayOf(5)), 7))
        assertEquals(6, BandVolume.target(mapOf(1 to byteArrayOf(6)), 7))
        assertEquals(0, BandVolume.target(mapOf(1 to byteArrayOf(6)), 0))
        assertEquals(12, BandVolume.target(mapOf(2 to byteArrayOf(12)), 7))
        val meta = Wire.fields(BandVolume.metadata(9))
        assertEquals(15, Wire.integer(meta[4]))
        assertEquals(9, Wire.integer(meta[5]))
    }

    @Test
    fun findPhoneAndFindBandProtocol() {
        val findBandStart = Wire.fields(Find.payload(true))
        assertEquals(null, Find.phone(55, findBandStart))

        val findPhone55Start = Wire.tlv(1, "hw.unitedevice.findphone".toByteArray(Charsets.UTF_8)) +
            Wire.tlv(131, Wire.tlv(132, byteArrayOf(6, 1, 2)))
        assertEquals(true, Find.phone(55, Wire.fields(findPhone55Start)))

        val findPhone55Stop = Wire.tlv(1, "hw.unitedevice.findphone".toByteArray(Charsets.UTF_8)) +
            Wire.tlv(131, Wire.tlv(132, byteArrayOf(6, 1, 1)))
        assertEquals(false, Find.phone(55, Wire.fields(findPhone55Stop)))

        assertEquals(true, Find.phone(11, mapOf(1 to byteArrayOf(1))))
        assertEquals(false, Find.phone(11, mapOf(1 to byteArrayOf(0))))
        assertEquals(false, Find.phone(11, mapOf(1 to byteArrayOf(2))))
        assertEquals(null, Find.phone(11, mapOf(127 to Wire.big32(0x186a3L))))
    }

    @Test
    fun gpsSetupControlAndWeatherEvents() {
        assertEquals(GPSControl.START, GPSControl.parse(2, mapOf(1 to byteArrayOf(1))))
        assertEquals(GPSControl.STOP, GPSControl.parse(2, mapOf(1 to byteArrayOf(0))))
        assertEquals(GPSControl.STOP, GPSControl.parse(8, mapOf(1 to byteArrayOf(0))))
        assertEquals(GPSControl.IGNORE, GPSControl.parse(2, mapOf(127 to Wire.big32(100_000L))))

        val setup = GPSSetup()
        assertNotNull(setup.start(setOf(4, 6, 7)))
        assertTrue(setup.expects(4))
        val w4 = setup.receive(4, mapOf(127 to Wire.big32(100_000L)), nowSec = 1_760_000_000L, location = 38.48 to 28.13)
        assertEquals(listOf(7), w4.map { it.first })
        assertTrue(setup.expects(7))
        val w6 = setup.receive(6, mapOf(1 to byteArrayOf(2)), nowSec = 1_760_000_000L, location = 38.48 to 28.13)
        assertEquals(listOf(6, 7), w6.map { it.first })
        assertEquals(emptyList<Pair<Int, ByteArray>>(), setup.receive(7, mapOf(127 to Wire.big32(100_000L))))

        assertEquals(WeatherEvent.REFRESH, WeatherEvent.parse(mapOf(127 to Wire.big32(0x186aaL))))
        assertEquals(WeatherEvent.REFRESH, WeatherEvent.parse(mapOf(1 to byteArrayOf(2))))
        assertEquals(WeatherEvent.IGNORE, WeatherEvent.parse(mapOf(127 to Wire.big32(100_000L))))
        assertEquals(WeatherEvent.ACKNOWLEDGE, WeatherEvent.parse(mapOf(1 to byteArrayOf(3))))
    }
}
