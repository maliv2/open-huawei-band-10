// HiChain ISO exchange shared with src/hichain.rs. Never log pairing or session data.
import Foundation

#if canImport(CryptoKit)
    import CommonCrypto
    import CryptoKit
    import Security
#else
    import Crypto
#endif

extension Array where Element == UInt8 {
    fileprivate var hex: String { map { String(format: "%02X", $0) }.joined() }
}

extension Dictionary where Key == String, Value == Any {
    fileprivate func bytes(_ key: String) throws -> Bytes {
        guard let text = self[key] as? String, text.utf8.count <= 512 else { throw BandError.packet }
        var input = ArraySlice(text.utf8)
        var output = Bytes()
        while !input.isEmpty {
            guard input.count >= 2, let value = UInt8(String(decoding: input.prefix(2), as: UTF8.self), radix: 16)
            else { throw BandError.packet }
            output.append(value)
            input = input.dropFirst(2)
        }
        return output
    }
}

struct BandIdentity: Codable {
    let client: String
    let token: Bytes

    // Beta 39 and earlier stored 16-character client IDs. Keep their keys usable.
    var valid: Bool { [16, 64].contains(client.utf8.count) && token.count == 32 }

    #if canImport(Security)
        private static func query(_ id: UUID) -> [String: Any] {
            [
                kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "BandRoute.HiChain",
                kSecAttrAccount as String: id.uuidString,
            ]
        }

        static func read(_ id: UUID) throws -> BandIdentity? {
            var q = query(id)
            q[kSecReturnData as String] = true
            var item: CFTypeRef?
            let result = SecItemCopyMatching(q as CFDictionary, &item)
            if result == errSecItemNotFound { return nil }
            guard result == errSecSuccess, let data = item as? Data,
                let identity = try? JSONDecoder().decode(Self.self, from: data),
                identity.valid
            else { throw BandError.keychain }
            return identity
        }

        func save(_ id: UUID) throws {
            let data = try JSONEncoder().encode(self)
            let q = Self.query(id)
            let fields: [String: Any] = [
                kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
                kSecValueData as String: data,
            ]
            let status = SecItemUpdate(q as CFDictionary, fields as CFDictionary)
            if status == errSecSuccess { return }
            guard status == errSecItemNotFound else { throw BandError.keychain }
            var add = q
            add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            add[kSecValueData as String] = data
            guard SecItemAdd(add as CFDictionary, nil) == errSecSuccess else { throw BandError.keychain }
        }
    #endif
}

enum Cipher {
    static func random(_ count: Int) throws -> Bytes {
        #if canImport(Security)
            var data = Bytes(repeating: 0, count: count)
            guard SecRandomCopyBytes(kSecRandomDefault, count, &data) == errSecSuccess else {
                throw BandError.authentication
            }
            return data
        #else
            return (0..<count).map { _ in UInt8.random(in: 0...255) }
        #endif
    }

    static func seal(_ data: Bytes, key: Bytes, iv: Bytes, aad: Bytes = []) throws -> Bytes {
        let box = try AES.GCM.seal(
            Data(data), using: SymmetricKey(data: key),
            nonce: AES.GCM.Nonce(data: iv), authenticating: aad)
        return Array(box.ciphertext + box.tag)
    }

    static func open(_ data: Bytes, key: Bytes, iv: Bytes, aad: Bytes = []) throws -> Bytes {
        guard data.count >= 16, [12, 16].contains(iv.count) else { throw BandError.packet }
        let box = try AES.GCM.SealedBox(
            nonce: AES.GCM.Nonce(data: iv),
            ciphertext: data.dropLast(16), tag: data.suffix(16))
        return try Array(AES.GCM.open(box, using: SymmetricKey(data: key), authenticating: aad))
    }

    #if canImport(CommonCrypto)
        static func pin(_ fields: Fields, gcm: Bool) throws -> Bytes {
            let key: Bytes = [
                0x70, 0xfb, 0x6c, 0x24, 0x03, 0x5f, 0xdb, 0x55, 0x2f, 0x38, 0x89, 0x8a, 0xee, 0xde, 0x3f, 0x69,
            ]
            guard let data = fields[1], let iv = fields[2], data.count <= 48, !data.isEmpty else {
                throw BandError.packet
            }
            if gcm { return try open(data, key: key, iv: Array(iv.prefix(12))) }
            guard iv.count >= 16 else { throw BandError.packet }
            var buffer = Bytes(repeating: 0, count: 64)
            var length = 0
            let status = CCCrypt(
                CCOperation(kCCDecrypt), CCAlgorithm(kCCAlgorithmAES), CCOptions(kCCOptionPKCS7Padding),
                key, key.count, iv, data, data.count, &buffer, 64, &length)
            guard status == kCCSuccess else { throw BandError.authentication }
            return Array(buffer.prefix(length))
        }

    #endif

    static func wrap(_ data: Bytes, key: Bytes) throws -> Bytes {
        let iv = try random(16)
        let encrypted = try seal(data, key: key, iv: iv)
        return [0x7c, 1, 1] + Wire.tlv(0x7d, iv) + Wire.tlv(0x7e, encrypted)
    }
}

struct HiChain {
    private static let group = "7B0BC0CBCE474F6C238D9661C63400B797B166EA7849B3A370FC73A9A236E989"
    private let client: String
    private let first: Bool
    private let salt, seed: Bytes
    private let request: UInt64
    private let psk: SymmetricKey
    private var operation: UInt8 { first ? 1 : 2 }
    private var peerSalt = Bytes()
    private var key = Bytes()
    private var challenge = Bytes()
    private var token = Bytes()
    private var step: UInt8 = 1

    static func newClient() throws -> String { try Cipher.random(32).hex }

    init(client: String, secret: Bytes, first: Bool) throws {
        guard (1...32).contains(secret.count) else { throw BandError.authentication }
        self.client = client
        self.first = first
        salt = try Cipher.random(16)
        seed = try Cipher.random(32)
        request = UInt64.random(in: 1...UInt64(Int64.max))
        let material = first ? Array(SHA256.hash(data: Data(secret.hex.utf8))) : secret
        let mac = HMAC<SHA256>.authenticationCode(for: seed, using: SymmetricKey(data: material))
        psk = SymmetricKey(data: Data(mac))
    }

    private func message(_ values: [String: Any]) throws -> Bytes {
        var payload = values
        payload["version"] = ["minVersion": "1.0.0", "currentVersion": "2.0.16"]
        var root: [String: Any] = [
            "authForm": 0, "payload": payload, "groupAndModuleVersion": "2.0.1",
            "message": first ? step : (step | 16),
        ]
        if first {
            let info: [String: Any] = [
                "requestId": String(request), "groupId": Self.group,
                "groupName": "health_group_name", "groupOp": 2, "groupType": 256, "peerDeviceId": client,
                "connDeviceId": client, "appId": "com.huawei.health", "ownerName": "",
            ]
            root.merge(info) { _, new in new }
        } else {
            root["isDeviceLevel"] = false
        }
        let json = try JSONSerialization.data(withJSONObject: root, options: [.sortedKeys])
        return Wire.tlv(1, Array(json) + (client.utf8.count == 64 ? [0] : [])) + [2, 1, operation] + Wire.tlv(3, Wire.big(request))
    }

    func start() throws -> Bytes {
        var values: [String: Any] = [
            "isoSalt": salt.hex, "peerAuthId": Bytes(client.utf8).hex,
            "operationCode": operation, "seed": seed.hex, "peerUserType": 0,
        ]
        if !first {
            values["pkgName"] = "com.huawei.devicegroupmanage"
            values["serviceType"] = Self.group
            values["keyLength"] = 32
        }
        return try message(values)
    }

    private func derive(_ secret: SymmetricKey, _ info: String) -> Bytes {
        let derived = HKDF<SHA256>.deriveKey(
            inputKeyMaterial: secret, salt: salt + peerSalt,
            info: Data(info.utf8), outputByteCount: 32)
        return derived.withUnsafeBytes { Array($0) }
    }

    enum Result {
        case send(Bytes)
        case paired(BandIdentity)
        case session(Bytes)
        case ignore
    }

    static func bondComplete(_ fields: Fields) -> Bool {
        fields[1] == Bytes("com.huawei.health".utf8) && fields[2] == [1]
            && fields[4] == [3] && fields[5] == [1]
    }

    mutating func advance(_ fields: Fields) throws -> Result {
        guard let raw = fields[1] else { throw BandError.authentication }
        let final = step == (first ? 4 : 3)
        var payload = [String: Any]()
        if raw == Bytes("com.huawei.health".utf8) {
            // A second bond event can arrive during the next session exchange.
            guard final, !Self.bondComplete(fields) else { return .ignore }
            if let op = fields[2], op != [operation] { return .ignore }
            guard fields[4]?.count == 1, fields[4] != [0], fields[5] == [0] else { throw BandError.authentication }
        } else {
            let data = Data(raw.prefix { $0 != 0 })
            guard let root = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                (root["errorCode"] as? Int ?? 0) == 0, let number = root["message"] as? Int,
                number & 15 == Int(step) || (final && number & 15 == 4)
            else { throw BandError.authentication }
            payload = root["payload"] as? [String: Any] ?? [:]
        }
        if final {
            if first {
                guard token.count == 32 else { throw BandError.authentication }
                return .paired(BandIdentity(client: client, token: token))
            }
            return .session(derive(SymmetricKey(data: key), "hichain_return_key"))
        }
        let id = Bytes(client.utf8)
        step += 1
        switch step {
        case 2:
            peerSalt = try payload.bytes("isoSalt")
            let peer = try payload.bytes("peerAuthId")
            let proof = try payload.bytes("token")
            guard peerSalt.count == 16, (1...128).contains(peer.count),
                HMAC<SHA256>.isValidAuthenticationCode(
                    proof, authenticating: peerSalt + salt + id + peer, using: psk)
            else { throw BandError.authentication }
            key = derive(psk, "hichain_iso_session_key")
            let mac = HMAC<SHA256>.authenticationCode(for: salt + peerSalt + peer + id, using: psk)
            return .send(try message(["peerAuthId": id.hex, "token": Array(mac).hex]))
        case 3:
            let mac = try payload.bytes("returnCodeMac")
            guard
                HMAC<SHA256>.isValidAuthenticationCode(
                    mac, authenticating: Bytes(repeating: 0, count: 4), using: psk)
            else { throw BandError.authentication }
            if first {
                let nonce = try Cipher.random(12)
                challenge = try Cipher.random(16)
                let encrypted = try Cipher.seal(
                    challenge, key: key, iv: nonce, aad: Bytes("hichain_iso_exchange".utf8))
                return .send(try message(["nonce": nonce.hex, "encData": encrypted.hex]))
            }
        case 4:
            token = try Cipher.open(
                payload.bytes("encAuthToken"), key: key,
                iv: payload.bytes("nonce"), aad: challenge)
            guard token.count == 32 else { throw BandError.authentication }
        default: throw BandError.authentication
        }
        let nonce = try Cipher.random(12)
        let encrypted = try Cipher.seal([0, 0, 0, 0], key: key, iv: nonce, aad: Bytes("hichain_iso_result".utf8))
        return .send(try message(["nonce": nonce.hex, "encResult": encrypted.hex, "operationCode": operation]))
    }
}
