import Foundation

#if canImport(FoundationXML)
  import FoundationXML
#endif

#if canImport(CryptoKit)
  import CryptoKit
#else
  import Crypto
#endif

func check(_ ok: Bool) { precondition(ok) }

// Rust attaches an isolated loopback stream as stdin/stdout for this fixture.
if CommandLine.arguments.contains("--pc-fixture") {
  let input = FileHandle.standardInput
  let peer = try PCInvite(ProcessInfo.processInfo.environment["BAND_ROUTE_FIXTURE"] ??
    ("BR2:10.0.0.2:5555:" + String(repeating: "1a", count: 32)))
  FileHandle.standardOutput.write(peer.hello)
  let challenge = input.readData(ofLength: 16)
  let sample = Sample(kind: .workout, start: 1700000001, end: 1700000601, value: 2,
                      details: [6: 49,7: 900,101: 78,102: 122])
  if CommandLine.arguments.contains("--manual") {
    let at = Int(Date().timeIntervalSince1970)
    var instant = PCRequest(client: "00000000-0000-0000-0000-000000000001", connected: true, control: true, done: 1, message: "ok")
    instant.liveReading = true
    instant.includeReading(Sample(kind: .pulse, start: at, end: at, value: 81, details: [200: 1]))
    FileHandle.standardOutput.write(try PCWire.seal(instant, key: peer.key, challenge: challenge))
    let size = input.readData(ofLength: 4).reduce(0) { ($0 << 8) | Int($1) }
    let ack = try PCWire.open(input.readData(ofLength: size), key: peer.key, challenge: challenge)
    check(ack.id == 0 && ack.added == 1)
    exit(0)
  }
  let request = PCRequest(client: "00000000-0000-0000-0000-000000000001",from: 1700000000,
                           to: 1700001000,rows: [sample],battery: 98,connected: true,control: true,settings:true,options:["7/22":true],liveReading:false)
  FileHandle.standardOutput.write(try PCWire.seal(request, key: peer.key, challenge: challenge))
  let count = input.readData(ofLength: 4).reduce(0) { $0 * 256 + Int($1) }
  let reply = try PCWire.open(input.readData(ofLength: count), key: peer.key, challenge: challenge)
  check(reply.rows.first?.kind == .energy && reply.rows.first?.value == 2501)
  if ProcessInfo.processInfo.environment["BAND_ROUTE_FIXTURE"] == nil {
    check(reply.estimates?.first?.total == 8 && reply.estimates?.first?.energy["1700000000"] == 6500)
  }
  check(reply.added == 1 && reply.action == "pulse" && reply.id == 1)
  exit(0)
}
do {
  let code = String(repeating:"a",count:64)
  let invite = try PCInvite("BR2:10.0.0.2:443:" + code)
  check(invite.bonjourName == "br2-\(invite.route)")
  check(invite.discoveryProbe == Data("BR2? \(invite.route)\n".utf8))
  check(invite.discoveryReply == Data("BR2! \(invite.route)\n".utf8))
  let moved = invite.withHost("172.16.0.5")
  check(moved?.host == "172.16.0.5" && moved?.route == invite.route && moved?.code == "BR2:172.16.0.5:443:" + code)
  check(invite.withHost("8.8.8.8") == nil)
  check(invite.withHost("127.0.0.1") == nil)
  check((try? PCInvite("BR2:127.0.0.1:443:" + code)) == nil)
  check((try? PCInvite("BR2:8.8.8.8:443:" + code)) == nil)
  check((try? PCInvite("BR2:10.0.0.1:443:00")) == nil)
}

do {
  let raw = [Sample(kind: .workout, start: 100, end: 160, value: 1, details: [6: 50, 7: 100]),
             Sample(kind: .energy, start: 120, end: 180, value: 40000),
             Sample(kind: .energy, start: 120, end: 180, value: 800, imported: true),
             Sample(kind: .energy, start: 180, end: 240, value: 900)]
  let fix = EnergyEstimate(workout: 100, total: 8, energy: ["120": 6500])
  let shown = fix.display(raw)
  check(shown[0].details == [6: 8, 7: 100] && shown[0].estimated == true)
  check(shown[1].value == 6500 && raw[1].value == 40000 && shown[1].estimated == true)
  check(shown[2...] == raw[2...] && fix.display(shown) == shown)
}

check(Wire.crc("123456789".utf8) == 0x31c3)
for limit in [20, 182, 244] {
  for size in [0, 1, 13, 127, 128, 2048, 4096] {
    let payload = Bytes(repeating: 97, count: size)
    let body: Bytes = [1, 0x28] + Wire.tlv(1, payload)
    let frames = try Wire.frames(body, limit: limit)
    var decoder = Wire.Decoder()
    var received = [Bytes]()
    for frame in frames {
      check(frame.count <= limit)
      for byte in frame { received += try decoder.receive(Data([byte])) }
    }
    check(received == [body])
    check(try Wire.fields(Array(received[0].dropFirst(2)))[1] == payload)
  }
}
var bad = try Wire.frames([1, 8, 1, 1, 72], limit: 20)[0]
bad[8] ^= 1
var decoder = Wire.Decoder()
check((try? decoder.receive(bad)) == nil)
check((try? Wire.fields([1, 128, 2, 0])) == nil)

let fix = Wire.Fix(
  time: 1_800_000_000, latitude: 41, longitude: -29, altitude: -3,
  speed: 3.5, bearing: 64, accuracy: 9)
// Compare complete first frames, including encryption and BLE framing.
do {
  let unavailable = Wire.Fix(
    time: fix.time, latitude: fix.latitude, longitude: fix.longitude, altitude: .nan,
    speed: -1, bearing: -1, accuracy: fix.accuracy)
  for point in [fix, unavailable] {
    let packet = Wire.gps(point, since: fix.time - 1, distance: 0, total: 0, mask: 0xdf)
    let inner = try Wire.fields(packet)[0x81]!
    let fields = try Wire.fields(Wire.fields(inner)[0x82]!)
    check(packet.count == 76 && inner.count == 74)
    check(fields.mapValues { $0.count } == [3:2, 4:4, 5:2, 6:4, 7:4, 8:4, 9:8, 10:8, 13:8, 14:8])
    check(fields[3] == [0, point.speed >= 0 ? 3 : 0])
    check(fields[13] == Bytes(Packets.bytes((point.bearing >= 0 ? 64.0 : 0.0).bitPattern)))
    if point.altitude.isNaN { check(fields[5] == [0, 0]) }
    let wrapped = try Cipher.wrap(packet, key: Bytes(repeating: 1, count: 16))
    let frames = try Wire.frames([0x18, 3] + wrapped, limit: 244)
    check(frames.count == 1 && frames[0].count == 123)
  }
}
let gps = Wire.gps(fix, since: fix.time - 1, distance: 5, total: 85, mask: 0x12)
let group = try Wire.fields(gps)[0x81]!
let sample = try Wire.fields(group)[0x82]!
let tags = try Wire.fields(sample)
check(Set(tags.keys) == [4, 7, 8, 9, 10])
check(tags[4] == [0, 0, 0, 5])
check(tags[9] == [0, 0, 0, 0, 0, 128, 68, 64])
check(tags[10] == [0, 0, 0, 0, 0, 0, 61, 192])
let record = Packets.sample(
  time: Double(fix.time), latitude: fix.latitude, longitude: fix.longitude)
check(Packets.decode(record, offset: 0)?.lon == -29)
check(Packets.decode(record, offset: 1) == nil)
check(Packets.packet(record, offset: 0, mtu: 20) == Data([1]) + record)

func hex(_ b: Bytes) -> String { b.map { String(format: "%02X", $0) }.joined() }
func unhex(_ s: String) -> Bytes {
  stride(from: 0, to: s.count, by: 2).map { UInt8(s.dropFirst($0).prefix(2), radix: 16)! }
}
func values(_ request: Bytes) throws -> [String: String] {
  let raw = try Wire.fields(request)[1]!
  let object = try JSONSerialization.jsonObject(with: Data(raw.prefix { $0 != 0 })) as! [String: Any]
  return (object["payload"] as! [String: Any]).compactMapValues { $0 as? String }
}
func reply(_ step: Int, _ payload: [String: String]) throws -> Fields {
  [1: Array(try JSONSerialization.data(withJSONObject: ["message": step, "payload": payload]))]
}

let iosClient = try HiChain.newClient()
check(iosClient.count == 64 && iosClient == iosClient.uppercased())
// Synthetic replay of the two iOS sessions. No captured identifiers or keys.
let pairingLink = Wire.linkParams(client: iosClient, pair: true)
check(try Wire.fields(pairingLink)[2] == [1])
check(try Wire.fields(pairingLink)[5] == Bytes(iosClient.utf8))
check(!BandIdentity(client: String(repeating: "0", count: 63), token: Bytes(repeating: 0, count: 32)).valid)
let bond: Fields = [1: Bytes("com.huawei.health".utf8), 2: [1], 4: [3], 5: [1]]
check(HiChain.bondComplete(bond))
check(!HiChain.bondComplete(bond.merging([5: [0]]) { _, new in new }))
check(!HiChain.bondComplete(bond.merging([2: [2]]) { _, new in new }))
for id in ["0123456789abcdef", iosClient] {
  for first in [true, false] {
    let secret = Bytes(repeating: 42, count: first ? 6 : 32)
    var auth = try HiChain(client: id, secret: secret, first: first)
    let request = try auth.start()
    let fields = try Wire.fields(request)
    check((fields[1]?.last == 0) == (id == iosClient))
    let frames = try Wire.frames([1, 0x28] + request, limit: 244)
    check(frames.first?[3] == 5 && frames.last?[3] == 7)
    check(frames.dropFirst().dropLast().allSatisfy { $0[3] == 6 })
    let start = try values(request)
    check(start["peerAuthId"] == hex(Bytes(id.utf8)))
    let nonce = unhex(start["isoSalt"]!)
    let seed = unhex(start["seed"]!)
    let salt = Bytes(repeating: 1, count: 16)
    let device = Bytes("synthetic band".utf8)
    func mac(_ key: Bytes, _ data: Bytes) -> Bytes {
      Array(HMAC<SHA256>.authenticationCode(for: data, using: SymmetricKey(data: key)))
    }
    let root = first ? Array(SHA256.hash(data: Data(hex(secret).utf8))) : secret
    let psk = mac(root, seed)
    let token = mac(psk, salt + nonce + id.utf8 + device)
    let params = ["isoSalt": hex(salt), "peerAuthId": hex(device), "token": hex(token)]
    var wrong = auth
    check((try? wrong.advance(reply(1, params.merging(["token": "00"]) { _, b in b }))) == nil)
    guard case .ignore = try auth.advance(bond) else { fatalError() }
    guard case .send(let proof) = try auth.advance(reply(1, params)) else { fatalError() }
    check(try values(proof)["token"] == hex(mac(psk, nonce + salt + device + id.utf8)))
    let sig = hex(mac(psk, [0, 0, 0, 0]))
    guard case .send(let step3) = try auth.advance(reply(2, ["returnCodeMac": sig])) else {
      fatalError()
    }
    let key = mac(mac(nonce + salt, psk), Bytes("hichain_iso_session_key".utf8) + [1])
    if first {
      let challenge = try values(step3)
      let aad = try Cipher.open(
        unhex(challenge["encData"]!), key: key, iv: unhex(challenge["nonce"]!),
        aad: Bytes("hichain_iso_exchange".utf8))
      let iv = Bytes(repeating: 9, count: 12)
      let saved = Bytes(repeating: 37, count: 32)
      let enc = try Cipher.seal(saved, key: key, iv: iv, aad: aad)
      guard case .send = try auth.advance(reply(3, ["nonce": hex(iv), "encAuthToken": hex(enc)])),
        case .paired(let identity) = try auth.advance([1: bond[1]!, 2: [1], 4: [1], 5: [0]])
      else { fatalError() }
      check(identity.valid && identity.client == id && identity.token == saved)
    } else {
      guard case .ignore = try auth.advance(bond),
        case .session(let session) = try auth.advance([1: bond[1]!, 2: [2], 4: [2], 5: [0]])
      else { fatalError() }
      check(session == mac(mac(nonce + salt, key), Bytes("hichain_return_key".utf8) + [1]))
      let envelope = try Wire.fields(Cipher.wrap(gps, key: session))
      check(try Cipher.open(envelope[126]!, key: session, iv: envelope[125]!) == gps)
    }
  }
}
print("Framing, GPS, pairing and reconnect checks passed")

func setupSequence(_ mode: BandSetup.Mode, rejectOffline: Bool = false, rejectGPS: Bool = false) throws -> [Int] {
  var flow = BandSetup(mode)
  var ids = [Int]()
  let success = try Wire.fields(Wire.ok)
  while let (service, command, payload) = flow.packet() {
    let id = Int(service) * 256 + Int(command)
    ids.append(id)
    check(id != 0x1a06 && ids.count < 20)
    var reply = success
    switch id {
    case 0x103:
      let query = try Wire.fields(Wire.fields(payload)[0x81]!)
      let candidates = query[3]!
      if query[2] == [24] && rejectGPS {
        reply = [127: Wire.big(UInt32(0x186a3))]
        break
      }
      reply[0x81] =
        Wire.tlv(2, query[2]!) + Wire.tlv(4, Bytes(repeating: 1, count: candidates.count))
    case 0x137:
      var bits = Bytes(repeating: 0, count: 23)
      bits[13] = 32
      bits[22] = 64
      reply[1] = bits
    case 0x13f:
      check(hex(payload).lowercased() == "0109d57f437680a0ef6b04")
    case 0x1a05:
      check(payload == [1, 1, 0])
      reply[2] = [rejectOffline ? 1 : 0]
    case 0x130:
      check(mode == .activate)
      let items = try Wire.fields(payload)[0x81]!
      for item in [
        "software_update_service_statement", "device_information_management",
        "user_license_agreement",
      ] {
        check(Data(items).range(of: Data(item.utf8)) != nil)
      }
    default: break
    }
    try flow.advance(reply)
  }
  check(flow.gpsCommands == (!rejectGPS ? [4, 6, 7] : []))
  check(flow.accepted == (mode == .activate))
  return ids
}
check(
  try setupSequence(.activate) == [
    0x107, 0x105, 0x102, 0x103, 0x131, 0x137, 0x13f, 0x103, 0x1a05, 0x103, 0x130, 0x108, 0x13d,
    0x103, 0x135,
  ])
check(
  try setupSequence(.offline) == [0x105, 0x108, 0x103, 0x137, 0x103, 0x1a05, 0x131, 0x13f, 0x13d, 0x103, 0x135])
check(try setupSequence(.offline, rejectGPS: true).last == 0x135)
check(try setupSequence(.session) == [0x105, 0x108, 0x103, 0x137, 0x131, 0x13f, 0x13d, 0x103, 0x135])
do {
  _ = try setupSequence(.activate, rejectOffline: true)
  fatalError()
} catch BandError.authentication {}
print("Account-free setup, refusal and session checks passed")
var batch = GPSBatch(options: [3: [2], 4: [2]])
check(try batch.add(gps) == nil)
check(try batch.add(gps) == Wire.tlv(0x81, group + group))
check(batch.count == 0)
var single = GPSBatch()
check(try single.add(gps) == gps)

// Beta 2 discarded a plaintext 01/07 and treated every battery error as expired.
var activation = BandSetup(.activate)
let replyKey = Bytes(repeating: 42, count: 32)
let expired = Wire.tlv(127, Wire.big(UInt32(100004)))
let product: Bytes = [1, 7, 2, 1, 10]
check(try BandReply.decode(product, key: replyKey, setup: activation) == .fields([2: [10]]))
check(try BandReply.decode(product, key: replyKey, setup: nil) == .ignored)
check(try BandReply.decode([1, 7] + expired, key: replyKey, setup: activation) == .expired)
check(try BandReply.decode([1, 8] + expired, key: replyKey, setup: nil) == .expired)
check(try BandReply.decode([1, 8, 127, 1, 9], key: replyKey, setup: nil) == .fields([127: [9]]))
check(
  try BandReply.decode(
    [1, 7] + Cipher.wrap(expired, key: replyKey), key: replyKey, setup: activation)
    == .fields(try Wire.fields(expired)))
check(try BandReply.decode([0x18, 2, 1, 1, 1], key: replyKey, setup: activation) == .ignored)
check(try BandReply.decode([0x25, 3, 1, 1, 1], key: replyKey, setup: activation) == .ignored)
check(
  try BandReply.decode(
    [0x18, 2] + Cipher.wrap([1, 1, 1], key: replyKey), key: replyKey, setup: nil)
    == .fields([1: [1]]))
check((try? BandReply.decode([1, 7, 0x7d, 0], key: replyKey, setup: activation)) == nil)
check(activation.skipOptionalRead())
check(activation.steps.first == .clock)
check(!activation.skipOptionalRead())
print("Product response, timeout, session rejection and event filtering passed")

do {
  let requested: Bytes = [2, 4, 8, 15, 16, 17, 19, 20, 21, 22]
  let phone = try Wire.fields(Wire.phoneInfo(try Wire.fields(requested.flatMap { [$0, 0] }), major: 17))
  check(phone.keys.sorted() == requested && phone[15] == [5])
  for tag: UInt8 in [16, 19, 20, 21] { check(phone[tag] == [0]) }
  check(Wire.phoneInfo([99: []], major: 17).isEmpty)
  var setup = GPSSetup()
  check(setup.start([6, 7]) == nil)
  check(try BandReply.decode([24, 6, 1, 1, 2], key: replyKey, setup: nil) == .ignored)
  check(setup.receive(6, [1: [2]]).map { $0.0 } == [6])
  check(setup.start([4, 6, 7]) == [1, 8] + Bytes(repeating: 1, count: 8) + [2, 1, 1])
  let ok = try Wire.fields(Wire.ok)
  check(try BandReply.decode([24, 4] + Wire.ok, key: replyKey, setup: nil, gpsSetup: setup) == .fields(ok))
  let first = setup.receive(4, ok, now: Date(timeIntervalSince1970: 100))
  check(first.map { $0.0 } == [7] && first[0].1.count == 26)
  check(try Wire.fields(first[0].1).mapValues { $0.count } == [1:4, 2:8, 3:8])
  check(try Wire.fields(first[0].1)[1] == [0, 0, 0, 100])
  check(setup.receive(6, [1: [1]]).isEmpty)
  let second = setup.receive(6, [1: [2]])
  check(second.map { $0.0 } == [6, 7] && second[0].1 == Wire.ok)
  check(setup.receive(6, [1: [2]]).map { $0.0 } == [6])
  check(setup.pendingUpdates == 2)
  for _ in 0..<2 { check(setup.receive(7, ok).isEmpty) }
  check(!setup.expects(7))
  _ = setup.start([4, 6, 7])
  check(setup.receive(6, [1: [2]]).map { $0.0 } == [6])
  check(setup.receive(4, ok).map { $0.0 } == [7, 7])
  _ = setup.start([4, 6, 7])
  check(setup.receive(4, [127: [1]]).isEmpty)
  check(setup.receive(6, [1: [2]]).map { $0.0 } == [6])
  check(GPSControl.parse(2, [1: [1]]) == .start)
  check(GPSControl.parse(8, [1: [1]]) == .ignore)
  for cmd: UInt8 in [2, 8] { check(GPSControl.parse(cmd, [1: [0]]) == .stop) }
  let end = [24, 3] + Wire.tlv(127, Wire.big(UInt32(0x1e465)))
  check(try BandReply.decode(end, key: replyKey, setup: nil, awaitingGPS: true) == .ignored)
  check(try BandReply.decode(end, key: replyKey, setup: nil, closingGPS: true)
    == .fields([127: Wire.big(UInt32(0x1e465))]))
}
let gpsAck = [0x18, 3] + Wire.ok
check(try BandReply.decode(gpsAck, key: replyKey, setup: nil) == .ignored)
check(try BandReply.decode(gpsAck, key: replyKey, setup: nil, awaitingGPS: true)
  == .fields([127: Wire.big(UInt32(100000))]))
for body in [[0x18, 2] + Wire.ok, [0x18, 2, 1, 1, 1], gpsAck + [1, 1, 1], [0x18, 3] + expired] {
  check(try BandReply.decode(body, key: replyKey, setup: nil, awaitingGPS: true) == .ignored)
}
do {
  for requested in [false, true] {
    check(WorkoutLocationAccess.unknown.action(upgradeRequested: requested) == .requestWhenInUse)
    check(WorkoutLocationAccess.blocked.action(upgradeRequested: requested) == .settings)
    check(WorkoutLocationAccess.approximate.action(upgradeRequested: requested) == .settings)
    check(WorkoutLocationAccess.always.action(upgradeRequested: requested) == .none)
  }
  check(WorkoutLocationAccess.whenInUse.action(upgradeRequested: false) == .requestAlways)
  check(WorkoutLocationAccess.whenInUse.action(upgradeRequested: true) == .settings)
  var events = GPSTrace()
  events.location(.start, background: true)
  events.location(.update, background: true)
  events.location(.fix, background: false)
  events.location(.stop, background: false)
  check(events.lines.map { String($0.drop(while: { $0 != " " })) } == [
    " GPS BG START", " GPS BG FIRST UPDATE", " GPS FG FIRST FIX", " GPS FG STOP",
  ])
  for _ in 0..<40 { events.record(24, 3, outgoing: true, encrypted: true) }
  check(events.lines.count == 32 && events.lines.first!.hasSuffix("GPS BG START"))
}
var trace = GPSTrace()
trace.record(7, 11, outgoing: false, encrypted: true)
check(trace.lines.isEmpty)
trace.record(1, 0x10, outgoing: true, encrypted: true)
trace.record(0x18, 2, outgoing: false, encrypted: false, ignored: true)
trace.record(0x18, 3, outgoing: true, encrypted: true, firstFrameBytes: 123)
check(trace.lines.last!.hasSuffix("→ 18/03 ENC 123 B"))
for _ in 0..<50 { trace.record(0x18, 3, outgoing: false, encrypted: true, code: 100000) }
check(trace.lines.count == 32 && trace.lines.first!.hasSuffix("→ 01/10 ENC"))
check(trace.lines[1].hasSuffix("← 18/02 CLR ×") && trace.lines.last!.hasSuffix("ENC 000186A0"))

do {
  var busy = GPSTrace()
  for _ in 0..<16 { busy.record(1, 0x10, outgoing: false, encrypted: true, tags: [17, 15]) }
  for cmd: UInt8 in [2, 8, 1] { busy.record(0x18, cmd, outgoing: false, encrypted: true) }
  for _ in 0..<100 { busy.record(0x18, 3, outgoing: true, encrypted: true) }
  check(busy.lines.count == 32 && busy.lines.first!.hasSuffix("[0F,11]"))
  check(busy.lines[16].contains("18/02") && busy.lines[17].contains("18/08"))
  check(busy.lines[18].contains("18/01") && busy.lines.last!.contains("18/03"))
  for _ in 0..<40 { busy.record(0x18, 2, outgoing: false, encrypted: true) }
  check(busy.lines.count == 32 && busy.lines.allSatisfy { $0.contains("18/02") })
}
do {
  let cal = Calendar(identifier: .gregorian)
  let birth = cal.date(from: DateComponents(year: 1990, month: 5, day: 15, hour: 22))!
  let now = cal.date(from: DateComponents(year: 2026, month: 5, day: 15, hour: 8))!
  let profile = BandProfile(height: 180, weight: 75, birth: birth, gender: 1)
  check(BandProfile.pairing(height: "", weight: "75", birth: birth, gender: 1, now: now) == nil)
  check(BandProfile.pairing(height: "180", weight: "75", birth: now, gender: 1, now: now) == nil)
  check(BandProfile.pairing(height: "180", weight: "75", birth: birth, gender: 0, now: now) == nil)
  check(BandProfile.pairing(height: "180", weight: "75", birth: birth, gender: 1, now: now) != nil)
  try profile.save(for: "first")
  check(try BandProfile.load(for: "first") == profile)
  check(try BandProfile.load(for: "other") == nil)
  check(try BandProfile.loadLocal() == profile)
  check(try BandProfile.loadPreferred(for: "other") == profile)
  var changed = profile
  changed.weight = 74
  try changed.save(for: "first")
  check(try BandProfile.load(for: "first") == changed)
  check(try BandProfile.loadLocal() == changed)
  var localOnly = changed
  localOnly.height = 182
  try localOnly.saveLocal()
  check(try BandProfile.loadPreferred(for: "first") == changed)
  check(try BandProfile.loadPreferred(for: "second") == localOnly)
  let basic = try profile.packet(now: now)
  check(basic == [1,1,180,2,1,75,3,1,36,4,4,7,198,5,15,5,1,1,6,1,76,7,1,149])
  let prefix = Bytes(repeating: 0, count: 22)
  check(try profile.packet(now: now, capabilities: prefix + [4]) == basic)
  check(try profile.packet(now: now, capabilities: prefix + [8]) == basic + [11,4,0,0,29,76])
}

func sampleMinute(_ offset: UInt8, _ features: Bytes) -> Bytes {
  Wire.tlv(0x84, [5, 1, offset] + Wire.tlv(6, features))
}
var day = BandDay(start: 1000, end: 1090)
check(day.request?.2 == [129, 7, 2, 1, 7, 3, 2, 10, 11])
check((try? day.accept([129: [2, 1, 7, 4, 2, 1, 0]])) == nil)
try day.accept([129: [2, 1, 7, 4, 2, 1, 1]])
check(day.request?.1 == 10 && day.request?.0 == 7)
check((try? day.accept([2: [0, 145]])) == nil)
try day.accept([129: [2, 2, 0, 1]])
check(day.request?.2 == [129, 4, 2, 2, 0, 0])
let header: Bytes = [2, 2, 0, 0, 3, 4, 0, 0, 3, 232]
check((try? day.accept([129: [2, 2, 0, 1] + Array(header.dropFirst(4))])) == nil)
check((try? day.accept([129: header + sampleMinute(0, [0x82, 1, 1])])) == nil)
let minuteA = sampleMinute(0, [0x0e, 0, 100, 1, 88, 0, 61])
let minuteB = sampleMinute(1, [0xc2, 3, 0, 42, 70, 98, 60])
let outside = sampleMinute(2, [2, 0, 99])
let activityBody = Wire.tlv(129, header + minuteA + minuteB + minuteA + outside)
let encryptedDay = try Cipher.wrap(activityBody, key: replyKey)
guard
  case .fields(let dayFields) = try BandReply.decode(
    [7, 11] + encryptedDay, key: replyKey, setup: nil)
else { fatalError() }
try day.accept(dayFields)
check(day.request == nil && day.steps == 142 && day.calories == 344 && day.meters == 61)
check(day.pulse == 70 && day.oxygen == 98)
check(try BandReply.decode([7, 11] + activityBody, key: replyKey, setup: nil) == .ignored)
print("GPS diagnostics and encrypted daily activity checks passed")

var capture = BandCapture.idle
check(!capture.update(enabled: true, confirmed: false))
check(capture == .idle)
check(capture.update(enabled: true, confirmed: true))
check(!capture.update(enabled: true, confirmed: false))
check(!capture.update(enabled: false, confirmed: false))
check(!capture.update(enabled: false, confirmed: false))
check(capture == .idle)
check(!capture.update(enabled: true, confirmed: false))
check(capture.update(enabled: true, confirmed: true))
check(!capture.update(enabled: false, confirmed: false))
check(!capture.update(enabled: true, confirmed: false))
check(capture == .idle)

do {
  let a = Sample(kind: .sleep, start: 100, end: 500, value: 6)
  let b = Sample(kind: .stages, start: 200, end: 300, value: 4)
  let c = Sample(kind: .sleep, start: 100, end: 500, value: 7)
  var utc = Calendar(identifier: .gregorian)
  utc.timeZone = TimeZone(secondsFromGMT: 0)!
  let clipped = Sample.daily([a, b], day: a.date, calendar: utc)
  check(clipped.map(\.value) == [6, 4, 6] && Sample.asleep(clipped) == 300)
  check(Sample.merged([a], [c]) == [c] && Sample.merged([a], [c], overwrite: false) == [a])
  let secret = Data(repeating: 36, count: 32)
  let encrypted = try Backup.seal(day.samples + [a, b], key: secret)
  check(try Backup.open(encrypted, key: secret) == day.samples + [a, b])
  check((try? Backup.open(encrypted, key: Data(repeating: 2, count: 32))) == nil)
  var damaged = encrypted
  damaged[12] ^= 1
  check((try? Backup.open(damaged, key: secret)) == nil)
  let xml = """
    <HealthData>
    <Record type="HKQuantityTypeIdentifierStepCount" sourceName="Other" value="30" startDate="2024-05-02 12:00:00 +0000" endDate="2024-05-02 12:00:30 +0000"/>
    <Record type="HKQuantityTypeIdentifierStepCount" sourceName="Huawei" value="32" startDate="2024-05-02 12:00:00 +0000" endDate="2024-05-02 12:00:30 +0000"/>
    </HealthData>
    """
  let imported = try HuaweiXML.read(XMLParser(data: Data(xml.utf8)))
  check(imported.count == 1 && imported[0].imported && imported[0].value == 32)
  let alarm = BandAlarm(id: 1, hour: 12, minute: 39, days: 31, name: "Test")
  check(try BandAlarm.list(Wire.fields(BandAlarm.payload([alarm]))[129]!) == [alarm])
  check((try? BandAlarm.list([130, 7, 3, 1, 1, 5, 2, 24, 12])) == nil)
  let faces = try Face.list(Wire.tlv(130, Wire.tlv(3, Bytes("face_2".utf8)) + [5, 1, 3]))
  check(faces.count == 1 && faces[0].current && faces[0].factory)
  check(try Wire.fields(faces[0].activate)[2] == Bytes("2".utf8))
  let numeric = Face(id: "12345_2", version: "", current: false, factory: false)
  let names = Wire.tlv(131, Wire.tlv(4, Bytes(numeric.id.utf8)) + Wire.tlv(5, Bytes("  Gökyüzü ".utf8)))
  let named = try Face.named(faces + [numeric], entries: names)
  check(named[0].displayName == "face_2" && named[1].displayName == "Gökyüzü")
  check(named[1].activate == numeric.activate && numeric.displayName != numeric.id)
  check(Face.namesRequest([]) == nil)
  let notification = try Wire.fields(PhoneNotification.payload("a", "b", id: 1))
  check(try Wire.entries(Wire.fields(notification[132]!)[140]!).count == 2)
  var sequence = Bytes(repeating: 0, count: 72)
  sequence[3 + 32] = 120
  sequence[15 + 32] = 8
  sequence[64] = 60
  sequence[68] = 2
  check(
    try HealthDecoder.file(sequence, stress: false, window: 0..<200) == [
      Sample(kind: .stages, start: 120, end: 180, value: 2)
    ])
  check(
    (try? HealthDecoder.file(Array(sequence.dropLast()), stress: false, window: 0..<200)) == nil)
  check((try? HealthDecoder.workoutIDs([2, 1, 1])) == nil)
  var reading = LiveReading()
  try reading.append([130: [131, 7, 4, 2, 3, 32, 5, 1, 0]])
  check(reading.intervals.isEmpty)
  reading.intervals = Array(repeating: 900, count: 40)
  check(reading.result(stress: true) != nil)
  let metrics = reading.stressMetrics()
  check(metrics != nil && metrics!.meanRR == 900)
  let stressPayload = BandSetting.stressCalibration(score: 38, meanRR: 850, timestamp: 1_700_000_000)
  let stressFields = try Wire.fields(stressPayload)
  check(stressFields[1] == [1] && stressFields[2] == [38] && stressFields[3]?.count == 48)
  check(Wire.integer(stressFields[4]) == 1_700_000_000)
  let decodedFeatures = stride(from: 0, to: 48, by: 4).map { offset -> Float in
    let bytes = stressFields[3]!
    let bits =
      (UInt32(bytes[offset]) << 24) | (UInt32(bytes[offset + 1]) << 16)
      | (UInt32(bytes[offset + 2]) << 8) | UInt32(bytes[offset + 3])
    return Float(bitPattern: bits)
  }
  check((0...600).contains(decodedFeatures[0]) && (0...20).contains(decodedFeatures[1]))
  check((0...1000).contains(decodedFeatures[2]) && (0...100).contains(decodedFeatures[3]))
  check((0...200).contains(decodedFeatures[4]) && decodedFeatures[5] == 850)
  check((0...2).contains(decodedFeatures[6]) && decodedFeatures[10] == 0 && decodedFeatures[11] == 0)
  check((800...1000).contains(BandSetting.stressBaseline[5]))
  for restingRR in [1000.0, 1034.5, 1132.1] {
    let baseS0 = (45.0 - 1.0) * 7.0 / 98.0
    let s0 = max(
      0.0, min(7.0, baseS0 + ((restingRR - Double(BandSetting.stressBaseline[5])) / 130.6149) * -0.8153))
    check((s0 * 98.0 / 7.0 + 1.0).rounded() > 15.0)
  }
  let forecast = Forecast(
    current: .init(time: 1, temperature_2m: -3, weather_code: 71),
    hourly: .init(time: [2], temperature_2m: [0], weather_code: [0]),
    daily: .init(time: [1], temperature_2m_min: [-5], temperature_2m_max: [0], weather_code: [1]))
  let weather = try forecast.packets(city: "Example", basic: 32, extended: 0)
  check(try Wire.fields(weather.0) == [9: [253]])
  check((try? forecast.packets(city: "Example", basic: 0, extended: 0)) == nil)
}
try await simulatedSync()
print(
  "Capture, archive, sleep, workouts, live measurement, weather, settings and simulated sync checks passed"
)

do {
  let package = try WatchPackage(Data(contentsOf: URL(fileURLWithPath: "valid.hwt")))
  check(package.data == Bytes(0..<64) && package.title == "Test")
  check((try? WatchPackage(Data(contentsOf: URL(fileURLWithPath: "other.hwt")))) == nil)
  var transfer = FaceTransfer(name: [50, 51], data: package.data)
  check((try? transfer.handle(7, [:])) == nil)
  check(try transfer.handle(3, [1: [1]]).count == 1)
  check((try? transfer.handle(4, [5: [0]])) == nil)
  check(try transfer.handle(4, [5: [16], 9: [1]]).count == 1 && transfer.clear)
  check((try? transfer.handle(5, [2: [1], 3: [16]])) == nil)
  check((try? transfer.handle(5, [1: [2], 2: [0], 3: [16]])) == nil)
  let packets = try transfer.handle(5, [1: [1], 2: [0], 3: [64]])
  check(packets.count == 4 && packets.flatMap { $0.dropFirst(6) } == package.data)
  check(try transfer.handle(7, [1: [1]]).count == 1)
  check((try? transfer.handle(255, [1: [51], 2: transfer.version])) == nil)
  check(try transfer.handle(255, [1: transfer.name, 2: transfer.version]).count == 1)
  var zones = Zones()
  let extInner = try Wire.fields(Wire.fields(zones.payload(extended: true))[129]!)
  check(extInner[10] == [0] && extInner[12] == [60] && extInner[13] == [137] && extInner[17] == [184])
  let age30 = Zones.forAge(30)
  check(age30.limits == [95, 114, 133, 152, 171, 190] && age30.threshold == 190)
  var trackCaps = Bytes(repeating: 0, count: 8)
  check(!Zones.supportsP2PTrack(trackCaps))
  trackCaps[6] = 0x40
  check(Zones.supportsP2PTrack(trackCaps))
  let p2pFields = try Wire.fields(age30.p2pTrackPayload())
  check(p2pFields[1] == [2] && p2pFields[2] == [0, 1])
  check(p2pFields[3] == Bytes("hw.unitedevice.track".utf8))
  check(p2pFields[4] == Bytes("hw.watch.health.p2p".utf8))
  check(p2pFields[5] == Bytes("UniteDeviceManagement".utf8))
  check(p2pFields[6] == Bytes("SystemApp".utf8))
  let trackData = p2pFields[7] ?? []
  check(trackData.count > 36 && Array(trackData[0..<8]) == [2, 0, 0, 0, 1, 0, 0, 0])
  let trackTlv = try Wire.fields(Array(trackData.dropFirst(36)))
  check(trackTlv[2] == [95] && trackTlv[7] == [190] && trackTlv[12] == [60])
  check(trackTlv[0x1a] == [184] && trackTlv[0x29] == [180] && trackTlv[0x38] == [185] && trackTlv[0x3f] != nil)
  zones.limits[1] = 40
  check((try? zones.payload(extended: false)) == nil)
  check((try? zones.p2pTrackPayload()) == nil)
  do {
    let zid = "zones-test-\(UUID().uuidString)"
    defer {
      UserDefaults.standard.removeObject(forKey: "zones." + zid)
      UserDefaults.standard.removeObject(forKey: "zonesCustom." + zid)
    }
    var customZones = Zones(limits: [80, 100, 120, 140, 160, 185], warning: true, threshold: 175)
    UserDefaults.standard.set(try JSONEncoder().encode(customZones), forKey: "zones." + zid)
    UserDefaults.standard.set(false, forKey: "zonesCustom." + zid)
    check(Zones.effective(for: zid).limits != customZones.limits)
    UserDefaults.standard.set(true, forKey: "zonesCustom." + zid)
    check(Zones.effective(for: zid).limits == customZones.limits)
    customZones.limits[0] = 85
    check(customZones.valid)
  }
  check(Find.phone(11, [1: [1]]) == true && Find.phone(11, [1: [0]]) == false && Find.phone(11, [1: [2]]) == false)
  check(try Find.phone(55, Wire.fields(Find.payload(true))) == nil)
  let dictionary =
    Wire.tlv(9, Wire.big(UInt32(500_031_195))) + Wire.tlv(10, Wire.big(3.0.bitPattern))
  let entry = Wire.tlv(5, Wire.big(UInt64(120000))) + Wire.tlv(135, Wire.tlv(136, dictionary))
  let page = try Emotions.page(
    [1, 1, 1, 1, 2, 3, 7, 161, 63] + Wire.tlv(131, Wire.tlv(132, entry)))
  check(page.0.first?.value == 3 && page.1 == 120000)
}
print("Watch package, upload windows, zones, find commands and emotion checks passed")
do {
  let workout = Sample(kind: .workout, start: 75, end: 160, value: 2)
  let readings = [
    Sample(kind: .pulse, start: 80, end: 81, value: 100),
    Sample(kind: .pulse, start: 90, end: 91, value: 110),
    Sample(kind: .pulse, start: 145, end: 146, value: 158),
  ]
  let minute = Sample.minutes(readings, kind: .pulse)
  check(minute.map(\.value) == [105, 158])
  check(Sample.zoneTimes(minute, workout: workout, limits: Zones().limits) == [45, 0, 0, 40, 0])
}
do {
  let existing = BandAlarm(id: 1, hour: 7, minute: 30, days: 31, name: "Existing")
  let other = BandAlarm(id: 1, hour: 6, minute: 30, days: 31, name: "Other")
  let snapshot = BandSnapshot(
    alarms: [existing, other], face: nil, switches: [:], goal: nil, zones: nil)
  let updated = try snapshot.addingMissing(to: [existing])
  check(updated.count == 2 && updated[0] == existing && updated[1].id == 2)
  check(try snapshot.addingMissing(to: updated) == updated)
}
print("Workout minute aggregation, zone durations and non-destructive alarm restore passed")

do {
  check(day.samples.first { $0.kind == .resting }?.value == 60)
  check(try OperationReply.payload(7, 11, encryptedDay, key: replyKey) == activityBody)
  let live = Wire.tlv(130, Wire.tlv(131, [4, 2, 3, 32, 5, 1, 1]))
  check(try OperationReply.payload(25, 5, live, key: replyKey) == live)
  check(try OperationReply.payload(25, 1, Wire.ok, key: replyKey) == Wire.ok)
  check((try? OperationReply.payload(24, 2, [1, 1, 1], key: replyKey)) == nil)
  check((try? OperationReply.payload(37, 3, [1, 1, 1], key: replyKey)) == nil)
  check(try OperationReply.payload(7, 23, Wire.ok, key: replyKey).isEmpty)
  check((try? OperationReply.payload(7, 23, [124, 1, 1] + Wire.ok, key: replyKey)) == nil)
  check(
    (try? OperationReply.payload(32, 9, Wire.tlv(127, Wire.big(UInt32(100005))), key: replyKey))
      == nil)
  check((try? OperationReply.payload(32, 9, [1, 2, 3], key: replyKey)) == nil)
  check((try? OperationReply.payload(7, 99, Wire.ok, key: replyKey)) == nil)
  check((try? OperationReply.payload(25, 5, [124, 1, 1] + live, key: replyKey)) == nil)
  var corrupted = try Cipher.wrap(live, key: replyKey)
  corrupted[corrupted.count - 1] ^= 1
  check((try? OperationReply.payload(25, 5, corrupted, key: replyKey)) == nil)
  var window = DownloadWindow(id: 8, start: 4, length: 4)
  try window.add([8, 0, 0, 0, 6, 0, 3, 4])
  try window.add([8, 0, 0, 0, 6, 0, 3, 4])
  check(window.remaining == 2 && window.complete == nil)
  check((try? window.add([8, 0, 0, 0, 6, 0, 2, 4])) == nil)
  check((try? window.add([8, 0, 0, 0, 7, 0, 3, 4])) == nil)
  try window.add([8, 0, 0, 0, 4, 0, 1, 2])
  check(window.complete == [1, 2, 3, 4])
  var cal = Calendar(identifier: .gregorian)
  cal.timeZone = TimeZone(secondsFromGMT: 0)!
  let time = Date(timeIntervalSince1970: 100000)
  let unknown = Sample(kind: .sleep, start: 97000, end: 97060, value: 1)
  let night = Sample(kind: .stages, start: 85800, end: 87000, value: 2)
  let separate = Sample(kind: .sleep, start: 75000, end: 76000, value: 6)
  check(Sample.daily([unknown], day: time, calendar: cal).isEmpty)
  check(Sample.asleep(Sample.daily([night], day: time, calendar: cal)) == 600)
  check(Sample.asleep(Sample.today([separate, night, unknown], day: time, calendar: cal)) == 1200)
  let pulse = Sample(kind: .pulse, start: 90000, end: 90060, value: 74)
  let resting = Sample(kind: .resting, start: 80000, end: 80060, value: 58)
  check(Sample.latest(.resting, rows: [pulse], now: time) == nil)
  check(Sample.latest(.resting, rows: [resting, pulse], now: time) == resting)
  check(Sample.latest(.resting, rows: [resting], now: time.addingTimeInterval(7 * 86400)) == nil)
  check(HealthDecoder.summaryNumber(Wire.big(UInt64(85800))) == 85800)
  let fields =
    Wire.tlv(3, Wire.big(UInt32(700_013_686))) + [4, 1, 4] + Wire.tlv(5, Wire.big(UInt64(85800)))
  let summary = Wire.tlv(129, Wire.tlv(130, fields))
  var file = Bytes(repeating: 0, count: 64)
  file[40] = 1
  file[41] = 2
  file[43] = UInt8(summary.count)
  file[47] = 8
  file += summary + [176, 4, 0, 0, 2, 0, 0, 0]
  check(try HealthDecoder.file(file, stress: false, window: 80000..<100000) == [night])
}
print(
  "Resting pulse, matched replies, file windows, extended TruSleep and overnight display passed")

do {
  func position(_ t: Double) -> Data { Packets.sample(time: t, latitude: 1, longitude: 1) }
  var buffer = RouteBuffer()
  check(buffer.append(position(100), elapsed: 0).isEmpty)
  check(buffer.append(position(100), elapsed: 0.95).isEmpty)
  check(buffer.append(position(159), elapsed: 59).isEmpty)
  check(buffer.drain(elapsed: 59.99).isEmpty)
  check(buffer.drain(elapsed: 60) == position(100) + position(159))
  check(buffer.drain(elapsed: 70).isEmpty)
  let old = [100, 159, 200, 240, 260, 270, 300, 400].reduce(Data()) { $0 + position(Double($1)) }
  let clean = RouteCleanup.compact(old, starts: [0, 2, 5, 6, 8], breaks: [1, 3, 7])
  check(
    clean?.data == position(200) + position(240) + position(260) + position(300) + position(400))
  check(clean?.starts == [0, 3] && clean?.breaks == [1, 4])
  check(RouteCleanup.compact(old, starts: [0, 8, 2], breaks: []) == nil)
  check(RouteCleanup.compact(old.dropLast(), starts: [0, 2], breaks: []) == nil)
  check(RouteCleanup.compact(old, starts: [], breaks: []) == nil)
}
print("GPS buffering, duplicate seconds, short routes and offset remapping passed")

check(try OperationReply.payload(12, 1, Wire.ok, key: replyKey).isEmpty)
check(
  (try? OperationReply.payload(12, 1, Wire.tlv(127, Wire.big(UInt32(100005))), key: replyKey))
    == nil)
check(
  try OperationReply.payload(1, 26, Cipher.wrap(Wire.ok, key: replyKey), key: replyKey) == Wire.ok)
print("Display status, rejection, wrist selection and no-signal messages passed")

do {
  let request = Wire.tlv(127, Wire.big(UInt32(0x186aa)))
  for payload in [request, try Cipher.wrap(request, key: replyKey), [1, 1, 1], [1, 1, 2]] {
    guard
      case .fields(let fields) = try BandReply.decode([15, 4] + payload, key: replyKey, setup: nil)
    else { preconditionFailure() }
    check(WeatherEvent.parse(fields) == .refresh)
  }
  check(WeatherEvent.parse([:]) == .acknowledge)
  check(WeatherEvent.ack == Wire.ok)
  check(WeatherEvent.parse(try Wire.fields(WeatherEvent.ack)) == .ignore)
  check(try BandReply.decode([24, 2, 1, 1, 1], key: replyKey, setup: nil) == .ignored)
  check(!BandSetting.all.contains { $0.id == "1/12" || $0.id == "1/27" })
  check(BandSetting.all.count == 8)
  check(Lunar.phase(947_182_440) == 1 && Lunar.phase(947_182_440 + 1_275_720) == 5)
  let city = City(
    id: 1, name: "Example", country: nil, admin1: nil, latitude: 41.01, longitude: 28.97)
  let day: UInt32 = 1_759_968_000
  let f = Forecast(
    air: .init(pm2_5: 8.3, european_aqi: 42), utc_offset_seconds: 0,
    current: .init(
      time: day + 1800, temperature_2m: 1, weather_code: 0, relative_humidity_2m: 75,
      apparent_temperature: -3, wind_speed_10m: 19, wind_direction_10m: 90),
    hourly: .init(
      time: [day, day + 3600], temperature_2m: [1, 2], weather_code: [0, 1], uv_index: [4.8, nil],
      precipitation_probability: [23, nil]),
    daily: .init(
      time: [day], sunrise: [day + 20000], sunset: [day + 63000], temperature_2m_min: [-3],
      temperature_2m_max: [5], weather_code: [1]))
  // Verify complete CN (0F/06 bit 2) and global weather icon mapping from mkz.java / mld.java.
  for (wmo, cn, global) in [
    (0, UInt8(0), UInt8(0)), (1, 1, 1), (2, 1, 1), (3, 2, 2), (45, 18, 18), (48, 18, 18),
    (51, 7, 7), (53, 7, 7), (55, 7, 7), (56, 19, 19), (57, 19, 19), (61, 7, 7), (63, 8, 8),
    (65, 9, 8), (66, 19, 19), (67, 19, 19), (71, 14, 13), (73, 15, 15), (75, 16, 15),
    (77, 14, 13), (80, 3, 3), (81, 8, 8), (82, 10, 8), (85, 13, 13), (86, 13, 13),
    (95, 4, 4), (96, 5, 4), (99, 5, 4), (999, 99, 99),
  ] {
    check(f.icon(wmo, cn: true) == cn && f.icon(wmo, cn: false) == global)
  }
  // Verify currentPacket clamps daily [low, high] around current temp, clamps UV <= 15,
  // and gates tag 02 on basic bit 0 even when extended == 0.
  let extreme = Forecast(
    air: nil, utc_offset_seconds: 0,
    current: .init(time: day + 1800, temperature_2m: 12, weather_code: 65),
    hourly: .init(time: [day], temperature_2m: [12], weather_code: [65], uv_index: [18.0]),
    daily: .init(
      time: [day], sunrise: nil, sunset: nil, temperature_2m_min: [15], temperature_2m_max: [10],
      weather_code: [65]))
  var band10Caps = Bytes(repeating: 0, count: 25)
  band10Caps[5] = 128
  let extremeNow = try Wire.fields(
    extreme.currentPacket(
      city: city.name, basic: 0x39, extended: 0, capabilities: band10Caps, updatedAt: nil))
  check(try Wire.fields(extremeNow[129]!)[2] == [8])
  check(try Wire.fields(extremeNow[133]!)[6] == [12] && Wire.fields(extremeNow[133]!)[7] == [12])
  check(extremeNow[15] == [15])
  let full = try f.packets(
    city: city.name, basic: 255, extended: 15, sky: 3, capabilities: band10Caps, location: city)
  let n = try Wire.fields(full.0)
  check(n[15] == [5] && n[3] == nil)
  check(try Wire.fields(n[129]!)[3] == [2, 3])
  check(try Wire.entries(full.0).map { $0.0 } == [129, 133, 8, 9, 10, 12, 13, 15])
  check(f.air?.european_aqi == 42 && f.current.relative_humidity_2m == 75)
  let future = try Wire.fields(full.1)
  let hours = try Wire.entries(future[129]!)
  check(hours.count == 2)
  let h = try Wire.fields(hours[0].1)
  check(h[6] == nil && h[7] == nil && h[3] == Wire.big(day))
  var bit192Caps = band10Caps
  bit192Caps[24] = 1
  let extendedPacket = try f.forecastPacket(
    basic: 255, extended: 15, sky: 3, capabilities: bit192Caps, location: city)
  let extendedHours = try Wire.entries(Wire.fields(extendedPacket)[129]!)
  let extendedHour = try Wire.fields(extendedHours[0].1)
  check(extendedHour[6] == [23] && extendedHour[7] == [5])
  check(try Wire.fields(hours[1].1)[7] == nil)
  let d = try Wire.fields(Wire.fields(future[144]!)[145]!)
  check(
    d[18] == Wire.big(day + 7 * 3600) && d[22] == Wire.big(((day + 20000) / 60) * 60)
      && d[23] == Wire.big(((day + 63000) / 60) * 60))
  check(d[30] == [Lunar.phase(Int(day) + 43200)] && d[26] != nil && d[27] != nil)
  let reduced = try f.packets(city: city.name, basic: 32, extended: 0)
  check(try Wire.fields(reduced.0) == [9: [1]])
  let limited = try Wire.fields(Wire.fields(Wire.fields(reduced.1)[144]!)[145]!)
  check(limited.count == 1)
  let target = DirectBand()
  target.deviceCapabilities = band10Caps
  _ = target.gpsSetup.start([4, 6, 7])
  _ = target.gpsSetup.receive(4, try Wire.fields(Wire.ok))
  target.respond = { service, cmd, data in
    if service == 1 && cmd == 3 {
      let candidates = try Wire.fields(Wire.fields(data)[129]!)
      check(candidates[3] == [1, 2, 5, 6, 8, 9, 10, 11])
      return [(3, Wire.tlv(129, [2, 1, 15] + Wire.tlv(4, [1, 1, 1, 1, 1, 1, 1, 1])))]
    }
    if service == 0x18 && cmd == 7 { return [] }
    guard service == 15 else { throw BandError.packet }
    if [2, 6, 10].contains(cmd) {
      check(data == [1, 0])
      let envelope = try Cipher.wrap(data, key: replyKey)
      check(try Wire.frames([service, cmd] + envelope, limit: 244)[0].count == 49)
    }
    switch cmd {
    case 5: check(data == [1, 1, 0])
    case 9: check(data == [1, 1, 3])
    case 2: return [(2, [1, 1, 255])]
    case 6: return [(6, [1, 2, 0, 15])]
    case 10: return [(10, [1, 4, 0, 0, 0, 3])]
    case 1: check(data == full.0)
    case 8: check(data == full.1)
    case 11: check(data == [129, 0])
    default: throw BandError.packet
    }
    return [(cmd, Wire.ok)]
  }
  for i in 0..<3 {
    target.sent = []
    await target.weather(f, city: city)?.value
    check(target.progress.contains("Forecast sent"))
    let setup: Bytes = i == 0 ? [9, 5] : []
    check(target.sent.filter { $0.0 == 15 }.map { $0.1 } == setup + [2, 6, 10, 1, 8, 11])
    // Verify 18/07 coordinates follow immediately after 0F/01.
    let sentPairs = target.sent.map { "\($0.0)/\($0.1)" }
    let idx01 = sentPairs.firstIndex(of: "15/1")!
    check(sentPairs[idx01 + 1] == "24/7")
    check(target.sent.count == (i == 0 ? 10 : 7))
    check(target.weatherPacketDetails.contains("1A+1B+1E 1/1"))
  }
  let success = target.respond
  target.weatherCommands = nil
  target.sent = []
  target.respond = { service, cmd, data in
    if service == 15 && cmd == 9 { return [(cmd, Wire.tlv(127, Wire.big(UInt32(100005))))] }
    return try success(service, cmd, data)
  }
  await target.weather(f, city: city)?.value
  check(target.sent.map { $0.1 } == [3, 9, 5, 2, 6, 10, 1, 7, 8, 11])
  check(target.progress.contains("Forecast sent") && target.weatherPacketDetails.contains("0F/09 · —"))
  target.respond = { service, cmd, data in
    if cmd == 8 { return [(cmd, Wire.tlv(127, Wire.big(UInt32(100005))))] }
    return try success(service, cmd, data)
  }
  target.sent = []
  await target.weather(f, city: city)?.value
  check(target.progress.contains("Declined") && target.sent.map { $0.1 } == [2, 6, 10, 1, 7, 8])
  target.sent = []
  target.weatherCommands = nil
  target.gpsSetup = GPSSetup()
  target.respond = { service, cmd, _ in
    if service == 1 && cmd == 3 {
      return [(3, Wire.tlv(129, [2, 1, 15] + Wire.tlv(4, [1, 1, 0, 0, 0, 0])))]
    }
    if service == 15 && cmd == 2 { return [(2, [1, 1, 32])] }
    if service == 15 && cmd == 1 { return [(1, Wire.ok)] }
    throw BandError.packet
  }
  await target.weather(f, city: city)?.value
  check(target.progress.contains("Current weather sent"))
  check(target.sent.filter { $0.0 == 15 }.map { $0.1 } == [9, 2, 1])
}
do {
  // USNO primary phases for December 2026, and day nine in UTC+3.
  check(Lunar.details(1796777520).illumination <= 1)
  check(abs(Lunar.details(1797486120).illumination - 50) <= 1)
  check(Lunar.details(1798075680).illumination >= 99)
  check(abs(Lunar.details(1798657140).illumination - 50) <= 1)
  check(Lunar.details(1797458400, offset: 10800).day == 9)
  check(Lunar.details(1797458400, offset: 0).day == 8)
  let city = City.nearby(latitude: 50.82, longitude: -0.14)
  let times = (0..<10).map { $0 * 3600 }
  let levels: [Double?] = [0, 1, 2, 2, 1, 0, -1, 0, 1, 2]
  let sea = MarineReport(latitude: 50.79, longitude: -0.12,
                         hourly: .init(time: times, sea_level_height_msl: levels))
  let turns = sea.turns(near: city, after: 0)
  check(turns.map { $0.time } == [7200, 21600] && turns.map { $0.high } == [true, false])
  check(sea.turns(near: city, after: 9000).count == 1)
  check(sea.turns(near: .nearby(latitude: 52, longitude: 0), after: 0).isEmpty)
  let missing = MarineReport(latitude: 50.79, longitude: -0.12,
    hourly: .init(time: times, sea_level_height_msl: [0, 1, 2, 2, nil, 0, -1, 0, 1, 2]))
  check(missing.turns(near: city, after: 0).isEmpty)

  // Match the decrypted Band 10 0F/08 schema on eight complete days.
  let base = 1797465600
  let start = (0..<31).map { base + $0 * 86400 }.first { start in
    (0..<8).allSatisfy { i in
      let (rise, set) = Lunar.events(start + i * 86400, city)
      return rise != nil && set != nil
    }
  }!
  let days = (0..<8).map { UInt32(start + $0 * 86400) }
  let forecast = Forecast(
    current: .init(time: days[0], temperature_2m: 10, weather_code: 1),
    hourly: .init(time: (0..<24).map { UInt32(start + $0 * 3600) },
      temperature_2m: Array(repeating: 10, count: 24), weather_code: Array(repeating: 1, count: 24),
      uv_index: Array(repeating: 1, count: 24)),
    daily: .init(time: days, sunrise: days.map { $0 + 20000 }, sunset: days.map { $0 + 60000 },
      temperature_2m_min: Array(repeating: 5, count: 8), temperature_2m_max: Array(repeating: 12, count: 8),
      weather_code: Array(repeating: 1, count: 8)))
  var band10Caps = Bytes(repeating: 0, count: 25)
  band10Caps[5] = 0x80
  let packet = try forecast.forecastPacket(
    basic: 255, extended: 15, sky: 3, capabilities: band10Caps, location: city)
  check(packet.count == 694)
  let outer = try Wire.fields(packet)
  check(outer[129]?.count == 336 && outer[144]?.count == 352)
  for (tag, daily) in try Wire.entries(outer[144]!) {
    check(tag == 145 && daily.count == 42)
    check(try Wire.entries(daily).map { $0.0 } == [18, 19, 20, 21, 22, 23, 26, 27, 30])
    let df = try Wire.fields(daily)
    let mr = Wire.integer(df[26])!, ms = Wire.integer(df[27])!
    check(ms > mr && ms - mr < 86400)
  }

  // Verified 0F/0B coastal tide TLV encoding: 0x84 (tides) BEFORE 0x03 (<= 60B UTF-8 station name).
  let tide = sea.tidePacket(station: "Brighton", near: city, from: 0, days: 2)
  let tOuter = try Wire.fields(tide)
  let tGroup = try Wire.fields(tOuter[0x81]!)
  check(try Wire.entries(tGroup[0x82]!).map { $0.0 } == [0x84, 3])
  let tStation = try Wire.fields(tGroup[0x82]!)
  check(tStation[3] == Bytes("Brighton".utf8))
  let tEntries = try Wire.entries(tStation[0x84]!)
  check(tEntries.count == 2)
  let firstTide = try Wire.fields(tEntries[0].1)
  let secondTide = try Wire.fields(tEntries[1].1)
  check(firstTide[6] == Wire.big(UInt32(7200)) && firstTide[7] == [2] && firstTide[8] == [0x00, 0xC8])
  check(secondTide[6] == Wire.big(UInt32(21600)) && secondTide[7] == [1] && secondTide[8] == [0xFF, 0x9C])
  let longName = String(repeating: "ğ", count: 40)
  let clippedTide = sea.tidePacket(station: longName, near: city, from: 0, days: 2)
  let clippedStation = try Wire.fields(try Wire.fields(try Wire.fields(clippedTide)[0x81]!)[0x82]!)
  check(clippedStation[3]!.count == 60 && String(bytes: clippedStation[3]!, encoding: .utf8) != nil)
  check(sea.tidePacket(station: "Inland", near: .nearby(latitude: 52, longitude: 0), from: 0) == [0x81, 0])

  // Verified 18/07 little-endian double latitude and longitude encoding.
  let locPayload = GPSSetup.locationPayload(now: Date(timeIntervalSince1970: 1797480000), location: (48.65, -2.02))
  let lf = try Wire.fields(locPayload)
  check(lf[1] == Wire.big(UInt32(1797480000)) && lf[2]?.count == 8 && lf[3]?.count == 8)
  let latBits = lf[2]!.withUnsafeBytes { $0.load(as: UInt64.self) }
  let lonBits = lf[3]!.withUnsafeBytes { $0.load(as: UInt64.self) }
  check(abs(Double(bitPattern: UInt64(littleEndian: latBits)) - 48.65) < 1e-9)
  check(abs(Double(bitPattern: UInt64(littleEndian: lonBits)) - (-2.02)) < 1e-9)
  var locSetup = GPSSetup()
  _ = locSetup.start([4, 6, 7])
  _ = locSetup.receive(4, try Wire.fields(Wire.ok), location: (38.48, 28.14))
  check(locSetup.update(location: (48.65, -2.02)) != nil && locSetup.pendingUpdates == 2)
}
print("Weather refresh, capabilities, air quality, UV, solar and lunar fields passed")

do {
  let old = #"{"current":{"time":3600,"temperature_2m":3,"weather_code":1},"hourly":{"time":[3600],"temperature_2m":[4],"weather_code":[0]},"daily":{"time":[0],"temperature_2m_min":[2],"temperature_2m_max":[6],"weather_code":[1]}}"#
  let f = try JSONDecoder().decode(Forecast.self,from:Data(old.utf8))
  check(f.valid && f.uv == nil && f.air == nil && f.daily.sunrise == nil)
  let now = try f.packets(city:"Test",basic:32,extended:1,updatedAt:3750).0
  let nowFields = try Wire.fields(now)
  check(nowFields[12] == Wire.big(UInt32(3750)) && nowFields[13] == [0, 0, 0, 0])
  var gps = BandCapture.idle
  for _ in 1...3 {
    check(gps.update(enabled:true,confirmed:true))
    check(!gps.update(enabled:true,confirmed:true) && gps == .active)
    check(!gps.update(enabled:false,confirmed:true) && gps == .idle)
  }
}
print("Legacy weather cache, refresh time and independent automatic GPS starts passed")

do {
  let start = Date(timeIntervalSince1970: 10000)
  var schedule = ConnectionSchedule()
  check(!schedule.takeDue(at: start, available: true))
  schedule.connect(at: start)
  check(schedule.takeDue(at: start, available: true))
  check(!schedule.takeDue(at: start.addingTimeInterval(899), available: true))
  check(schedule.takeDue(at: start.addingTimeInterval(900), available: true))
  check(!schedule.takeDue(at: start.addingTimeInterval(1800), available: false))
  check(schedule.takeDue(at: start.addingTimeInterval(5000), available: true))
  check(!schedule.takeDue(at: start.addingTimeInterval(5001), available: true))
  schedule.disconnect()
  check(!schedule.takeDue(at: start.addingTimeInterval(6000), available: true))
  check(City.canReuseLocation(start, now: start.addingTimeInterval(8 * 3600)))
  check(!City.canReuseLocation(start, now: start.addingTimeInterval(12 * 3600)))
  check(!City.canReuseLocation(start, now: start.addingTimeInterval(-1)))
  let here = City.nearby(latitude: 1.23456, longitude: -2.34567)
  check(here.named([nil, "  ", "Buca", "İzmir"]).name == "Buca")
  check(here.named([String(repeating: "ü", count: 61), "İzmir"]).name == "İzmir")
  check(here.latitude == 1.23 && here.longitude == -2.35)
  check(!here.matches(City.nearby(latitude: 2, longitude: -2.35)))
  print("Connection schedule and weather location tests passed")
}

do {
  let pair = PCPair(code: "BR2:10.0.0.2:53317:" + String(repeating: "ab", count: 32), client: UUID())
  let restored = try JSONDecoder().decode(PCPair.self, from: JSONEncoder().encode(pair))
  check(restored.client == pair.client && restored.code == pair.code)
  let instant = Sample(kind: .pulse, start: 1700000001, end: 1700000001, value: 81, details: [200: 1])
  var immediate = PCRequest(client: pair.client.uuidString, done: 42, message: "ok")
  immediate.liveReading = true
  immediate.includeReading(instant)
  check(immediate.rows == [instant] && immediate.from == instant.start && immediate.to == instant.start + 1)
  check(immediate.done == 42 && immediate.liveReading == true && immediate.gps == nil)
  var clock = PCSchedule()
  let now = Date()
  check(clock.take(now, forced: false))
  check(!clock.take(now.addingTimeInterval(899), forced: false))
  check(clock.take(now.addingTimeInterval(900), forced: false))
  check(clock.take(now.addingTimeInterval(901), forced: true))
}

do {
  for level in UInt8(0)...15 {
    check(BandVolume.level(Float(level) / 15) == level)
    check(BandVolume.target([1: [5]], current: level) == min(15, level + 1))
    check(BandVolume.target([1: [6]], current: level) == (level == 0 ? 0 : level - 1))
    check(BandVolume.target([2: [level]], current: 7) == level)
    check(BandVolume.target([1: [5], 2: [level]], current: 7) == level)
    let tags = try Wire.fields(BandVolume.metadata(level))
    check(tags[4] == [15] && tags[5] == [level])
  }
  for button: UInt8 in [1, 2, 3, 4, 100] {
    check(BandVolume.target([1: [button]], current: 7) == nil)
  }
  check(BandVolume.target([1: [100], 2: [9]], current: 7) == nil)
  check(BandVolume.target([2: [255]], current: 7) == nil)
  check(BandVolume.target([1: [6], 2: [255]], current: 7) == 6)
  check(BandVolume.resolve(session: 0.0, sessionActive: true, slider: 0.6) == 0)
  check(BandVolume.resolve(session: 0.5, sessionActive: true, slider: 0.0) == 8)
  check(BandVolume.resolve(session: 0.0, sessionActive: false, slider: 0.6) == 9)
  check(BandVolume.resolve(session: 0.0, sessionActive: false, slider: nil) == 7)
  check(BandVolume.confirmed(actual: 8, target: 8))
  check(BandVolume.confirmed(actual: 7, target: 8))
  check(!BandVolume.confirmed(actual: 6, target: 8))
  let pairParams = try Wire.fields(Wire.linkParams(client: String(repeating: "A", count: 64), pair: true, model: "iPhone", gcm: false))
  check(pairParams[1] == [4] && pairParams[2] == [1] && pairParams[3] == [2] && pairParams[4] == [0x12])
  check(pairParams[5] == Bytes(String(repeating: "A", count: 64).utf8))
  check(pairParams[6] == Bytes("FF:FF:FF:FF:FF:CC".utf8))
  check(pairParams[7] == Bytes("iPhone".utf8))
  check(pairParams[0x0c] == [1] && pairParams[13] == nil)
  let reconnectParams = try Wire.fields(Wire.linkParams(client: "abc", pair: false, model: "", gcm: true))
  check(reconnectParams[2] == [2] && reconnectParams[3] == [2] && reconnectParams[7] == Bytes("iPhone".utf8) && reconnectParams[13] == [1])
  var authCheck = try HiChain(client: "0123456789abcdef", secret: Bytes(repeating: 7, count: 32), first: false)
  _ = try authCheck.start()
  if case .ignore = try authCheck.advance([1: Bytes("com.huawei.health".utf8), 2: [1], 4: [3], 5: [1]]) {} else { fatalError() }
  print("Music volume buttons, absolute levels, iOS linkParams and feedback passed")
}

do {
  check(Set(Metric.healthOrder) == Set(Metric.allCases).subtracting([.workout, .stages, .emotion, .wakes, .hrvMin, .hrvMax, .hrvChange, .latency]))
  check(Set(Metric.healthOrder).count == Metric.healthOrder.count)
  let walk = Sample(kind: .workout, start: 600, end: 5100, value: 2)
  check(walk.workoutSeconds == 75 * 60)
  var paused = walk
  paused.details[18] = 3600
  check(paused.workoutSeconds == 3600 && paused.workoutWindow == walk.workoutWindow)
  paused.end = paused.start
  check(paused.workoutWindow == 600..<4200)
  let rows = [
    Sample(kind: .pulse, start: 600, end: 600, value: 80),
    Sample(kind: .pulse, start: 630, end: 630, value: 100),
    Sample(kind: .steps, start: 640, end: 640, value: 28),
    Sample(kind: .steps, start: 650, end: 650, value: 12),
    Sample(kind: .pulse, start: 650, end: 650, value: 150, imported: true),
    Sample(kind: .pulse, start: 5100, end: 5100, value: 150),
  ]
  let readings = walk.workoutReadings(rows)
  check(readings.count == 4)
  check(Sample.minutes(readings, kind: .pulse).first?.value == 90)
  check(Sample.minutes(readings, kind: .steps).first?.value == 40)
  var data = Data()
  for second in [500, 599, 600, 610, 620, 630, 640, 650, 5099, 5100, 5110] {
    data.append(Packets.sample(time: Double(second), latitude: 40, longitude: 29))
  }
  let track = WorkoutTrack(data: data, starts: [0, 2, 5, 9], breaks: [7], window: walk.workoutWindow) { _,_ in 10 }
  check(track.fixes.map(\.time) == [600, 610, 620, 630, 640, 650, 5099])
  check(track.gaps == [3, 5, 6] && track.meters == 30 && track.seconds == 30)
  check(track.speeds.count == 1 && track.speeds.first?.kmh == 3.6)
  let next = WorkoutTrack(data: data, starts: [0, 2, 5, 9], breaks: [], window: 5100..<5200) { _,_ in 10 }
  check(next.fixes.map(\.time) == [5100, 5110])
}
print("Profile persistence, named faces, health order and workout boundaries passed")

do {
  let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: url) }
  let bytes = Data(repeating: 42, count: 65_537)
  try bytes.write(to: url)
  check(try HealthFile.read(url, limit: bytes.count) == bytes)
  check((try? HealthFile.read(url, limit: bytes.count - 1)) == nil)
  try Data().write(to: url)
  check((try? HealthFile.read(url)) == nil)
  check(Set(Metric.charts).isDisjoint(with: Metric.summaries))
  let samples = [Sample(kind: .workout, start: 100, end: 200, value: 3, details: [18: 90]),
    Sample(kind: .pulse, start: 300, end: 300, value: 70, imported: true)]
  for format in [HealthFile.csv, .json] {
    check(try format.decode(format.encode(samples)) == samples)
    let file = try format.encode(samples, password: "örnek🔒")
    check(try format.decode(file, password: "örnek🔒") == samples)
    check((try? format.decode(file, password: "wrong")) == nil)
    check((try? format.decode(file)) == nil)
    var damaged = file
    let offset = file.count - 10
    damaged[offset] = damaged[offset] == 65 ? 66 : 65
    check((try? format.decode(damaged, password: "örnek🔒")) == nil)
    check((try? format.encode(samples, password: "")) == nil)
  }
  let header = "metric,start_unix,end_unix,value,imported\r\n"
  check(try HealthFile.csv.decode(Data((header + "pulse,300,300,70,true\r\n").utf8)) == [samples[1]])
  check((try? HealthFile.csv.decode(Data((header + "pulse,300,200,70,true").utf8))) == nil)
  print("Health file round trips and summaries passed")
}

do {
  let zero = BatteryLevel(0)
  check(zero.percent == 0 && zero.fraction == 0 && zero.fillWidth() == 0 && zero.tone == .critical)
  let one = BatteryLevel(1)
  check(one.percent == 1 && one.fillWidth() == 2.0 && one.tone == .critical)
  check(BatteryLevel(15).tone == .critical)
  check(BatteryLevel(16).tone == .low && BatteryLevel(35).tone == .low)
  let sample = BatteryLevel(23)
  check(sample.percent == 23 && sample.tone == .low && abs(sample.fillWidth() - 4.83) < 0.01)
  check(BatteryLevel(36).tone == .normal)
  let full = BatteryLevel(100)
  check(full.percent == 100 && full.fraction == 1.0 && full.fillWidth() == 21.0 && full.tone == .normal)
  let over = BatteryLevel(150)
  check(over.percent == 100 && over.fraction == 1.0 && over.fillWidth() == 21.0 && over.tone == .normal)
  print("Battery indicator levels passed")
}

do {
  // Gallery RLE .bin roundtrip across all 3 formats (option 0, 1, 2).
  let pixels: [UInt32] =
    Array(repeating: 0xffff_0000, count: 10)
    + [0xff00_ff00, 0xff00_00ff, 0xff12_3456]
    + Array(repeating: 0xffab_cdef, count: 9)
    + [GalleryBin.rleMarker32, 0xff00_0000]
  let width: UInt16 = 6
  let height: UInt16 = 4
  check(pixels.count == Int(width) * Int(height))

  let b32 = GalleryBin.encode(width: width, height: height, pixels: pixels, option: 0)
  check(Array(b32.prefix(8)) == [0x45, 0x23, 0x88, 0x88, 6, 0, 4, 0])
  var dec32 = [UInt32]()
  var pos = 8
  while pos < b32.count {
    let v = UInt32(b32[pos]) | (UInt32(b32[pos + 1]) << 8)
      | (UInt32(b32[pos + 2]) << 16) | (UInt32(b32[pos + 3]) << 24)
    pos += 4
    if v == GalleryBin.rleMarker32 {
      let px = UInt32(b32[pos]) | (UInt32(b32[pos + 1]) << 8)
        | (UInt32(b32[pos + 2]) << 16) | (UInt32(b32[pos + 3]) << 24)
      let cnt = Int(UInt32(b32[pos + 4]) | (UInt32(b32[pos + 5]) << 8)
        | (UInt32(b32[pos + 6]) << 16) | (UInt32(b32[pos + 7]) << 24))
      pos += 8
      dec32.append(contentsOf: repeatElement(px, count: cnt))
    } else {
      dec32.append(v)
    }
  }
  check(dec32 == pixels)

  let b24 = GalleryBin.encode(width: width, height: height, pixels: pixels, option: 1)
  check(Array(b24.prefix(8)) == [0x45, 0x23, 0x88, 0x08, 6, 0, 4, 0])
  var dec24 = [UInt32]()
  pos = 8
  while pos < b24.count {
    let v = UInt32(b24[pos]) | (UInt32(b24[pos + 1]) << 8) | (UInt32(b24[pos + 2]) << 16)
    pos += 3
    if v == GalleryBin.rleMarker24 {
      let px = UInt32(b24[pos]) | (UInt32(b24[pos + 1]) << 8) | (UInt32(b24[pos + 2]) << 16)
      let cnt = Int(UInt32(b24[pos + 3]) | (UInt32(b24[pos + 4]) << 8) | (UInt32(b24[pos + 5]) << 16))
      pos += 6
      dec24.append(contentsOf: repeatElement(px, count: cnt))
    } else {
      dec24.append(v)
    }
  }
  check(dec24 == pixels.map { $0 & 0x00ff_ffff })

  let b16 = GalleryBin.encode(width: width, height: height, pixels: pixels, option: 2)
  check(Array(b16.prefix(8)) == [0x45, 0x23, 0x65, 0xf5, 6, 0, 4, 0])
  var dec16 = [UInt16]()
  pos = 8
  while pos < b16.count {
    let v = UInt32(b16[pos]) | (UInt32(b16[pos + 1]) << 8)
      | (UInt32(b16[pos + 2]) << 16) | (UInt32(b16[pos + 3]) << 24)
    pos += 4
    if v == GalleryBin.rleMarker32 {
      let c1 = UInt16(b16[pos]) | (UInt16(b16[pos + 1]) << 8)
      let c2 = UInt16(b16[pos + 2]) | (UInt16(b16[pos + 3]) << 8)
      let pairs = Int(UInt32(b16[pos + 4]) | (UInt32(b16[pos + 5]) << 8)
        | (UInt32(b16[pos + 6]) << 16) | (UInt32(b16[pos + 7]) << 24))
      pos += 8
      for _ in 0..<pairs {
        dec16.append(c1)
        dec16.append(c2)
      }
    } else {
      dec16.append(UInt16(v & 0xffff))
      dec16.append(UInt16((v >> 16) & 0xffff))
    }
  }
  check(dec16 == pixels.map { GalleryBin.rgb565($0) })

  // AlbumInfo TLV parse + encode.
  let item =
    Wire.tlv(6, [1])
    + Wire.tlv(7, Bytes("old.png".utf8))
    + Wire.tlv(12, [2])
    + Wire.tlv(13, [0])
    + Wire.tlv(14, [3])
    + Wire.tlv(15, Bytes("FFFFFF".utf8))
    + Wire.tlv(16, Bytes("000000".utf8))
    + Wire.tlv(41, [1])
  let queryPlain =
    Wire.tlv(1, [5]) + Wire.tlv(3, [2]) + Wire.tlv(11, [2])
    + Wire.tlv(8, [1]) + Wire.tlv(9, [2]) + Wire.tlv(10, [3])
    + Wire.tlv(17, [1]) + Wire.tlv(18, [0])
    + Wire.tlv(0x84, Wire.tlv(0x85, item))
  let info = try GalleryAlbumInfo.parse(queryPlain)
  check(info.maxImages == 5 && info.imageType == 2 && info.imageOption == 2)
  check(info.backgrounds.count == 1 && info.backgrounds[0].name == "old.png")
  let encoded = try Wire.fields(info.encode())
  check(encoded[1] == [1] && encoded[6] == [1] && encoded[28] == [0xff])
  let bgItems = try Wire.entries(encoded[0x82]!)
  check(bgItems.count == 1 && bgItems[0].0 == 0x83)
  let bgFields = try Wire.fields(bgItems[0].1)
  check(bgFields[5] == Bytes("old.png".utf8) && bgFields[13] == Bytes("FFFFFF".utf8))

  // Crop & drag math.
  var crop = GalleryCrop()
  let center = crop.cropRect(imageWidth: 400, imageHeight: 200, screenWidth: 100, screenHeight: 200)
  check(abs(center.x - 150) < 0.01 && abs(center.y) < 0.01 && abs(center.width - 100) < 0.01)
  crop.applyDrag(dx: 150, dy: 0, viewWidth: 100, viewHeight: 200, imageWidth: 400, imageHeight: 200, screenWidth: 100, screenHeight: 200)
  check(abs(crop.panX - (-1.0)) < 0.01)
  let left = crop.cropRect(imageWidth: 400, imageHeight: 200, screenWidth: 100, screenHeight: 200)
  check(abs(left.x) < 0.01)

  // End-to-end device-initiated Gallery upload simulation (with early 0x28/0x01).
  let photo = GalleryPhoto(png: [137, 80, 78, 71], pixels: pixels, width: width, height: height)
  let expectedBin = photo.encodeBin(option: 2)
  let runGallery = Task { @MainActor in
    let band = DirectBand()
    var received = Bytes()
    var fileSize = 0
    band.respondFramed = { service, cmd, data in
      switch (service, cmd) {
      case (39, 8):
        return [(39, 8, queryPlain)]
      case (39, 9):
        let f = try Wire.fields(data)
        let bg = try Wire.fields(Wire.entries(f[0x82]!)[0].1)
        check(bg[5] == Bytes("bg_test.png".utf8))
        let req = Wire.tlv(1, Bytes("bg_test.png".utf8)) + Wire.tlv(2, [3]) + Wire.tlv(5, [2])
        // Return 0x27/0x09 response AND early 0x28/0x01 request together.
        return [(39, 9, Wire.ok + Wire.tlv(8, [1])), (40, 1, req)]
      case (40, 1):
        let f = try Wire.fields(data)
        check(Wire.integer(f[0x7f]) == 100_000)
        return []
      case (40, 2):
        let f = try Wire.fields(data)
        check(f[3] == [3] && f[5] == nil && f[6] == nil)
        fileSize = Wire.integer(f[2]) ?? 0
        check(fileSize == expectedBin.count)
        return [(40, 2, Wire.ok), (40, 3, Wire.tlv(1, [7]))]
      case (40, 3):
        let f = try Wire.fields(data)
        check(f[1] == [7] && f[3]?.count == 32)
        return [(40, 4, Wire.tlv(1, [7]) + Wire.tlv(5, Wire.big(UInt16(16))) + Wire.tlv(9, [0]))]
      case (40, 4):
        return [(40, 5, Wire.tlv(1, [7]) + Wire.tlv(2, Wire.big(UInt32(0))) + Wire.tlv(3, Wire.big(UInt32(fileSize))))]
      case (40, 6):
        received.append(contentsOf: data.dropFirst(6))
        if received.count == fileSize {
          return [(40, 7, Wire.tlv(1, [7]))]
        }
        return []
      case (40, 7):
        return []
      default:
        throw BandError.packet
      }
    }
    let job = BandSync(band)
    band.operation = job
    try await job.installGallery(photo, fileName: "bg_test.png")
    check(received == expectedBin)
  }
  try await runGallery.value
  let dummyKey = Bytes(repeating: 9, count: 16)
  for (svc, cmd): (UInt8, UInt8) in [(39, 8), (39, 9), (40, 1), (40, 2), (40, 3), (40, 4), (40, 5), (40, 7)] {
    check(try OperationReply.payload(svc, cmd, Wire.ok, key: dummyKey) == Wire.ok)
  }
  // Empty workout count replies (fresh / zero-workout band) should return [] instead of 17/07 error.
  check(try HealthDecoder.workoutIDs([]) == [])
  check(try HealthDecoder.workoutIDs([2, 0]) == [])
  check(try HealthDecoder.workoutIDs([2, 2, 0, 0]) == [])
  check((try? HealthDecoder.workoutIDs([2, 1, 1])) == nil)
  let runEmptyWorkouts = Task { @MainActor in
    for reply: Bytes in [[], [129, 0], [2, 1, 0], Wire.ok] {
      let band = DirectBand()
      band.respond = { service, cmd, _ in
        if service == 1 && cmd == 3 { return [(3, Wire.tlv(129, [2, 1, 23, 4, 2, 1, 1]))] }
        if service == 23 && cmd == 7 { return [(7, reply)] }
        throw BandError.packet
      }
      let job = BandSync(band)
      band.operation = job
      check(try await job.download(.workouts).isEmpty)
    }
  }
  try await runEmptyWorkouts.value
  print("Gallery wallpaper RLE, crop and device-initiated upload checks passed")
}

do {
  var cal = Calendar(identifier: .gregorian)
  cal.timeZone = TimeZone(secondsFromGMT: 0)!
  let noon = cal.date(from: DateComponents(year: 2026, month: 6, day: 15, hour: 12))!
  let noonTs = Int(noon.timeIntervalSince1970)
  let bedTs = noonTs - 13 * 3600  // 23:00 previous day
  let samples: [Sample] = [
    Sample(kind: .steps, start: noonTs, end: noonTs + 60, value: 7350),
    Sample(kind: .energy, start: noonTs, end: noonTs + 60, value: 312_000),
    Sample(kind: .distance, start: noonTs, end: noonTs + 60, value: 5200),
    Sample(kind: .pulse, start: noonTs, end: noonTs, value: 71),
    Sample(kind: .pulse, start: noonTs + 60, end: noonTs + 60, value: 98),
    Sample(kind: .resting, start: noonTs, end: noonTs, value: 57),
    Sample(kind: .oxygen, start: noonTs, end: noonTs, value: 98),
    Sample(kind: .stress, start: noonTs, end: noonTs + 60, value: 31),
    Sample(kind: .emotion, start: noonTs, end: noonTs, value: 3),
    Sample(kind: .stages, start: bedTs, end: bedTs + 7200, value: 3),  // Deep 2h
    Sample(kind: .stages, start: bedTs + 7200, end: bedTs + 14400, value: 2),  // REM 2h
    Sample(kind: .stages, start: bedTs + 14400, end: bedTs + 25200, value: 1),  // Light 3h
    Sample(kind: .score, start: bedTs + 25200, end: bedTs + 25200, value: 86),
    Sample(kind: .hrv, start: bedTs + 25200, end: bedTs + 25200, value: 54),
    Sample(kind: .sleepHeart, start: bedTs + 25200, end: bedTs + 25200, value: 55),
    Sample(kind: .sleepOxygen, start: bedTs + 25200, end: bedTs + 25200, value: 97),
    Sample(
      kind: .workout, start: noonTs + 3600, end: noonTs + 5400, value: 1,
      details: [6: 320, 7: 5000, 101: 132, 102: 168, 13: 45, 17: 24]),
  ]
  let ctx = AIUserContext(ageYears: 31, heightCm: 178, weightKg: 74, gender: "male", stepGoal: 8000)

  let en = AIHealthExport.build(rows: samples, range: .day1, context: ctx, now: noon, turkish: false, calendar: cal)
  check(en.days == 1 && en.workouts == 1 && !en.truncated && en.bytes < AIHealthExport.maxBytes)
  check(en.markdown.contains("## Instructions for AI"))
  check(en.markdown.contains("Hourly Breakdown"))
  check(en.markdown.contains("7350"))
  check(en.markdown.contains("54ms"))
  check(en.markdown.contains("Outdoor run"))
  check(en.markdown.contains("5.00 km"))

  let tr = AIHealthExport.build(rows: samples, range: .day1, context: ctx, now: noon, turkish: true, calendar: cal)
  check(tr.days == 1 && tr.workouts == 1 && !tr.truncated && tr.bytes < AIHealthExport.maxBytes)
  check(tr.markdown.contains("## Yapay Zeka İçin Talimat"))
  check(tr.markdown.contains("Saatlik Dağılım"))
  check(tr.markdown.contains("Yaş: 31"))
  check(tr.markdown.contains("Açık alan koşusu"))

  // Stress test: 12,000 days (~32 years) must stay strictly under 900 KB (< 1 MB limit).
  var huge: [Sample] = []
  huge.reserveCapacity(24_000)
  for d in 0..<12_000 {
    let ts = noonTs - d * 86_400
    huge.append(Sample(kind: .steps, start: ts, end: ts + 60, value: 8500))
    huge.append(Sample(kind: .workout, start: ts + 3600, end: ts + 5400, value: 1, details: [6: 300, 7: 5000]))
  }
  let capped = AIHealthExport.build(rows: huge, range: .all, now: noon, turkish: false, calendar: cal)
  check(capped.truncated && capped.bytes <= AIHealthExport.maxBytes)
  check(capped.markdown.contains("1 MB AI upload limit"))
  print("AI health export checks passed")
}

// Compact binary local archive codec checks.
do {
  var rows = [Sample]()
  let base = 1_795_000_000
  for i in 0..<2000 {
    let t = base + i * 60
    rows.append(Sample(kind: .pulse, start: t, end: t, value: 65 + (i % 25)))
    rows.append(Sample(kind: .steps, start: t, end: t + 60, value: (i % 3) * 12))
    rows.append(Sample(kind: .energy, start: t, end: t + 60, value: 120 + (i % 40)))
  }
  rows.append(
    Sample(
      kind: .workout, start: base + 3600, end: base + 5400, value: 1,
      details: [6: 310, 7: 4800, 101: 128, 102: 162], imported: false, estimated: true))
  rows.append(
    Sample(kind: .oxygen, start: base + 7200, end: base + 7200, value: 98, imported: true, estimated: false))

  let expected = Sample.merged([], rows)
  let jsonBytes = try JSONEncoder().encode(expected).count
  let compact = SampleArchiveCodec.encode(expected)
  check(compact.count * 10 < jsonBytes)
  let decoded = try SampleArchiveCodec.decode(compact)
  check(decoded == expected)

  // Empty archive round-trip.
  check(try SampleArchiveCodec.decode(SampleArchiveCodec.encode([])) == [])

  // Corrupt/truncated payloads must fail cleanly.
  check((try? SampleArchiveCodec.decode(Data())) == nil)
  check((try? SampleArchiveCodec.decode(Data([0x48, 0x42, 0x32, 0x00, 0x00]))) == nil)
  check((try? SampleArchiveCodec.decode(compact.dropLast())) == nil)
  print("Sample archive codec checks passed (JSON \(jsonBytes) B -> compact \(compact.count) B)")
}

do {
  let expected: [(String, String)] = [
    ("en", "ltr"), ("tr", "ltr"), ("de", "ltr"), ("es", "ltr"), ("fr", "ltr"), ("it", "ltr"),
    ("pt", "ltr"), ("ru", "ltr"), ("zh", "ltr"), ("ja", "ltr"), ("ko", "ltr"), ("ar", "rtl"),
  ]
  let langs = Localization.availableLanguages
  let prev = UserDefaults.standard.string(forKey: "language")
  defer {
    if let prev { UserDefaults.standard.set(prev, forKey: "language") }
    else { UserDefaults.standard.removeObject(forKey: "language") }
  }
  for (code, dir) in expected {
    let info = langs.first { $0.code == code }
    check(info != nil)
    check(info?.direction == dir)
    UserDefaults.standard.set(code, forKey: "language")
    check(Localization.currentCode == code)
    check(!label("Today").isEmpty)
    check(!label("theme.Light").isEmpty)
    let formatted = label("No reply on port {0}. Check Local Network permission and the PC session.", 53317)
    check(formatted.contains("53317"))
    check(!formatted.contains("{0}"))
  }
  print("Shared locales checks passed (\(langs.count) languages)")
}
