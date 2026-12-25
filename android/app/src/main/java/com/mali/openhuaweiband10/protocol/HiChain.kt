package com.mali.openhuaweiband10.protocol

import kotlinx.serialization.Serializable
import org.json.JSONObject
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Cipher as JcaCipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec

fun ByteArray.toUpperHex(): String = joinToString("") { "%02X".format(it) }
fun ByteArray.toLowerHex(): String = joinToString("") { "%02x".format(it) }

fun String.hexToBytes(): ByteArray {
    if (length % 2 != 0 || length > 512) throw BandError.Packet()
    val out = ByteArray(length / 2)
    for (i in out.indices) {
        val hi = Character.digit(this[i * 2], 16)
        val lo = Character.digit(this[i * 2 + 1], 16)
        if (hi < 0 || lo < 0) throw BandError.Packet()
        out[i] = ((hi shl 4) or lo).toByte()
    }
    return out
}

@Serializable
data class BandIdentity(
    val client: String,
    val tokenHex: String,
) {
    val token: ByteArray get() = tokenHex.hexToBytes()
    val valid: Boolean get() = (client.toByteArray(Charsets.UTF_8).size in setOf(16, 64)) && tokenHex.length == 64

    companion object {
        fun create(client: String, token: ByteArray): BandIdentity =
            BandIdentity(client = client, tokenHex = token.toUpperHex())
    }
}

object BandCipher {
    private val rng = SecureRandom()

    private val PIN_KEY = byteArrayOf(
        0x70, 0xfb.toByte(), 0x6c, 0x24, 0x03, 0x5f, 0xdb.toByte(), 0x55,
        0x2f, 0x38, 0x89.toByte(), 0x8a.toByte(), 0xee.toByte(), 0xde.toByte(), 0x3f, 0x69
    )

    fun random(count: Int): ByteArray = ByteArray(count).also { rng.nextBytes(it) }

    fun sha256(data: ByteArray): ByteArray = MessageDigest.getInstance("SHA-256").digest(data)

    fun hmacSha256(key: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(key, "HmacSHA256"))
        return mac.doFinal(data)
    }

    fun hkdfSha256(ikm: ByteArray, salt: ByteArray, info: ByteArray, outputLen: Int = 32): ByteArray {
        val prk = hmacSha256(if (salt.isEmpty()) ByteArray(32) else salt, ikm)
        val out = ByteArray(outputLen)
        var t = ByteArray(0)
        var offset = 0
        var counter: Byte = 1
        while (offset < outputLen) {
            val input = ByteArray(t.size + info.size + 1)
            System.arraycopy(t, 0, input, 0, t.size)
            System.arraycopy(info, 0, input, t.size, info.size)
            input[input.size - 1] = counter
            t = hmacSha256(prk, input)
            val copy = minOf(t.size, outputLen - offset)
            System.arraycopy(t, 0, out, offset, copy)
            offset += copy
            counter = (counter + 1).toByte()
        }
        return out
    }

    fun seal(data: ByteArray, key: ByteArray, iv: ByteArray, aad: ByteArray = ByteArray(0)): ByteArray {
        val cipher = JcaCipher.getInstance("AES/GCM/NoPadding")
        cipher.init(JcaCipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
        if (aad.isNotEmpty()) cipher.updateAAD(aad)
        return cipher.doFinal(data)
    }

    fun open(data: ByteArray, key: ByteArray, iv: ByteArray, aad: ByteArray = ByteArray(0)): ByteArray {
        if (data.size < 16 || (iv.size != 12 && iv.size != 16)) throw BandError.Packet()
        return try {
            val cipher = JcaCipher.getInstance("AES/GCM/NoPadding")
            cipher.init(JcaCipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
            if (aad.isNotEmpty()) cipher.updateAAD(aad)
            cipher.doFinal(data)
        } catch (e: Exception) {
            throw BandError.Authentication()
        }
    }

    fun pin(fields: Map<Int, ByteArray>, gcm: Boolean): ByteArray {
        val data = fields[1] ?: throw BandError.Packet()
        val iv = fields[2] ?: throw BandError.Packet()
        if (data.size > 48 || data.isEmpty()) throw BandError.Packet()
        if (gcm) {
            if (iv.size < 12) throw BandError.Packet()
            return open(data, PIN_KEY, iv.copyOfRange(0, 12))
        }
        if (iv.size < 16 || data.size % 16 != 0) throw BandError.Packet()
        val padded = try {
            // Legacy Huawei BLE PIN handshake (gcm = false) uses AES-128-CBC with PKCS#7 padding.
            // Decrypt with NoPadding and validate PKCS#7 in constant time to avoid padding-oracle exposure.
            val cipher = JcaCipher.getInstance("AES/CBC/NoPadding")
            cipher.init(JcaCipher.DECRYPT_MODE, SecretKeySpec(PIN_KEY, "AES"), IvParameterSpec(iv.copyOfRange(0, 16)))
            cipher.doFinal(data)
        } catch (e: Exception) {
            throw BandError.Authentication()
        }
        return unpadPkcs7(padded)
    }

    internal fun unpadPkcs7(padded: ByteArray): ByteArray {
        if (padded.isEmpty() || padded.size % 16 != 0) throw BandError.Authentication()
        val pad = padded.last().toInt() and 0xff
        val validLen = pad in 1..16 && pad <= padded.size
        var diff = if (validLen) 0 else 1
        val checkStart = padded.size - 16
        for (i in 0 until 16) {
            val byteVal = padded[checkStart + i].toInt() and 0xff
            val inPad = ((i - (16 - pad)) ushr 31) xor 1
            diff = diff or ((byteVal xor pad) and -inPad)
        }
        if (diff != 0) throw BandError.Authentication()
        return padded.copyOfRange(0, padded.size - pad)
    }

    fun wrap(data: ByteArray, key: ByteArray): ByteArray {
        val iv = random(16)
        val encrypted = seal(data, key, iv)
        return byteArrayOf(0x7c, 1, 1) + Wire.tlv(0x7d, iv) + Wire.tlv(0x7e, encrypted)
    }
}

class HiChain(
    private val client: String,
    secret: ByteArray,
    private val first: Boolean,
) {
    companion object {
        private const val GROUP = "7B0BC0CBCE474F6C238D9661C63400B797B166EA7849B3A370FC73A9A236E989"

        fun newClient(): String = BandCipher.random(32).toUpperHex()

        fun bondComplete(fields: Map<Int, ByteArray>): Boolean {
            return fields[1]?.contentEquals("com.huawei.health".toByteArray(Charsets.UTF_8)) == true &&
                fields[2]?.contentEquals(byteArrayOf(1)) == true &&
                fields[4]?.contentEquals(byteArrayOf(3)) == true &&
                fields[5]?.contentEquals(byteArrayOf(1)) == true
        }
    }

    sealed class Result {
        data class Send(val bytes: ByteArray) : Result()
        data class Paired(val identity: BandIdentity) : Result()
        data class Session(val key: ByteArray) : Result()
        data object Ignore : Result()
    }

    private val salt: ByteArray
    private val seed: ByteArray
    private val request: Long
    private val psk: ByteArray
    private val operation: Int get() = if (first) 1 else 2

    private var peerSalt = ByteArray(0)
    private var key = ByteArray(0)
    private var challenge = ByteArray(0)
    private var token = ByteArray(0)
    private var step = 1

    init {
        if (secret.size !in 1..32) throw BandError.Authentication()
        salt = BandCipher.random(16)
        seed = BandCipher.random(32)
        val r = BandCipher.random(8)
        var req = 0L
        for (b in r) req = (req shl 8) or (b.toLong() and 0xff)
        request = (req and Long.MAX_VALUE).coerceAtLeast(1L)
        val material = if (first) {
            BandCipher.sha256(secret.toUpperHex().toByteArray(Charsets.UTF_8))
        } else {
            secret
        }
        psk = BandCipher.hmacSha256(material, seed)
    }

    private fun message(values: Map<String, Any>): ByteArray {
        val payload = LinkedHashMap<String, Any>()
        payload.putAll(values)
        val version = JSONObject().apply {
            put("currentVersion", "2.0.16")
            put("minVersion", "1.0.0")
        }
        payload["version"] = version

        val rootMap = sortedMapOf<String, Any>()
        rootMap["authForm"] = 0
        rootMap["groupAndModuleVersion"] = "2.0.1"
        rootMap["message"] = if (first) step else (step or 16)
        val payloadJson = JSONObject()
        for (k in payload.keys.sorted()) {
            payloadJson.put(k, payload[k])
        }
        rootMap["payload"] = payloadJson
        if (first) {
            rootMap["appId"] = "com.huawei.health"
            rootMap["connDeviceId"] = client
            rootMap["groupId"] = GROUP
            rootMap["groupName"] = "health_group_name"
            rootMap["groupOp"] = 2
            rootMap["groupType"] = 256
            rootMap["ownerName"] = ""
            rootMap["peerDeviceId"] = client
            rootMap["requestId"] = request.toString()
        } else {
            rootMap["isDeviceLevel"] = false
        }
        val rootJson = JSONObject()
        for ((k, v) in rootMap) {
            rootJson.put(k, v)
        }
        val jsonBytes = rootJson.toString().toByteArray(Charsets.UTF_8)
        val withNull = if (client.toByteArray(Charsets.UTF_8).size == 64) {
            jsonBytes + byteArrayOf(0)
        } else {
            jsonBytes
        }
        return Wire.tlv(1, withNull) +
            byteArrayOf(2, 1, operation.toByte()) +
            Wire.tlv(3, Wire.big64(request))
    }

    fun start(): ByteArray {
        val values = linkedMapOf<String, Any>(
            "isoSalt" to salt.toUpperHex(),
            "operationCode" to operation,
            "peerAuthId" to client.toByteArray(Charsets.UTF_8).toUpperHex(),
            "peerUserType" to 0,
            "seed" to seed.toUpperHex(),
        )
        if (!first) {
            values["keyLength"] = 32
            values["pkgName"] = "com.huawei.devicegroupmanage"
            values["serviceType"] = GROUP
        }
        return message(values)
    }

    private fun derive(secret: ByteArray, info: String): ByteArray {
        return BandCipher.hkdfSha256(secret, salt + peerSalt, info.toByteArray(Charsets.UTF_8), 32)
    }

    fun advance(fields: Map<Int, ByteArray>): Result {
        val raw = fields[1] ?: throw BandError.Authentication()
        val finalStep = step == (if (first) 4 else 3)
        var payload: JSONObject? = null
        val huaweiApp = "com.huawei.health".toByteArray(Charsets.UTF_8)
        if (raw.contentEquals(huaweiApp)) {
            if (!finalStep || bondComplete(fields)) return Result.Ignore
            val op = fields[2]
            if (op != null && !op.contentEquals(byteArrayOf(operation.toByte()))) return Result.Ignore
            val f4 = fields[4]
            val f5 = fields[5]
            if (f4 == null || f4.size != 1 || f4[0].toInt() == 0 || f5?.contentEquals(byteArrayOf(0)) != true) {
                throw BandError.Authentication()
            }
        } else {
            val endIdx = raw.indexOf(0).let { if (it < 0) raw.size else it }
            val text = String(raw, 0, endIdx, Charsets.UTF_8)
            val root = try {
                JSONObject(text)
            } catch (e: Exception) {
                throw BandError.Authentication()
            }
            if (root.optInt("errorCode", 0) != 0) throw BandError.Authentication()
            if (!root.has("message")) throw BandError.Authentication()
            val number = root.getInt("message")
            if ((number and 15) != step && !(finalStep && (number and 15) == 4)) {
                throw BandError.Authentication()
            }
            payload = root.optJSONObject("payload") ?: JSONObject()
        }

        if (finalStep) {
            return if (first) {
                if (token.size != 32) throw BandError.Authentication()
                Result.Paired(BandIdentity.create(client, token))
            } else {
                Result.Session(derive(key, "hichain_return_key"))
            }
        }

        val id = client.toByteArray(Charsets.UTF_8)
        step += 1
        val p = payload ?: throw BandError.Authentication()
        when (step) {
            2 -> {
                peerSalt = p.optString("isoSalt", "").hexToBytes()
                val peer = p.optString("peerAuthId", "").hexToBytes()
                val proof = p.optString("token", "").hexToBytes()
                if (peerSalt.size != 16 || peer.size !in 1..128) throw BandError.Authentication()
                val expected = BandCipher.hmacSha256(psk, peerSalt + salt + id + peer)
                if (!MessageDigest.isEqual(proof, expected)) throw BandError.Authentication()
                key = derive(psk, "hichain_iso_session_key")
                val mac = BandCipher.hmacSha256(psk, salt + peerSalt + peer + id)
                return Result.Send(message(mapOf("peerAuthId" to id.toUpperHex(), "token" to mac.toUpperHex())))
            }
            3 -> {
                val mac = p.optString("returnCodeMac", "").hexToBytes()
                val expected = BandCipher.hmacSha256(psk, ByteArray(4))
                if (!MessageDigest.isEqual(mac, expected)) throw BandError.Authentication()
                if (first) {
                    val nonce = BandCipher.random(12)
                    challenge = BandCipher.random(16)
                    val encrypted = BandCipher.seal(
                        challenge, key, nonce, "hichain_iso_exchange".toByteArray(Charsets.UTF_8)
                    )
                    return Result.Send(message(mapOf("nonce" to nonce.toUpperHex(), "encData" to encrypted.toUpperHex())))
                }
            }
            4 -> {
                val encToken = p.optString("encAuthToken", "").hexToBytes()
                val nonce = p.optString("nonce", "").hexToBytes()
                token = BandCipher.open(encToken, key, nonce, challenge)
                if (token.size != 32) throw BandError.Authentication()
            }
            else -> throw BandError.Authentication()
        }
        val nonce = BandCipher.random(12)
        val encrypted = BandCipher.seal(
            ByteArray(4), key, nonce, "hichain_iso_result".toByteArray(Charsets.UTF_8)
        )
        return Result.Send(
            message(
                mapOf(
                    "nonce" to nonce.toUpperHex(),
                    "encResult" to encrypted.toUpperHex(),
                    "operationCode" to operation,
                )
            )
        )
    }
}
