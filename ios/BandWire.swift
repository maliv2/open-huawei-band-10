// Huawei BLE framing and GPS service. See NOTICE for protocol attribution.
import Foundation

typealias Bytes = [UInt8]
typealias Fields = [UInt8: Bytes]

enum BandError: Error {
  case packet, authentication, keychain, unsupported
}

// Service 25/03 can carry a button, an absolute level, or both.
enum BandVolume {
  static let maximum: UInt8 = 15

  static func level(_ output: Float) -> UInt8 {
    UInt8((min(1, max(0, output)) * Float(maximum)).rounded())
  }

  static func resolve(session: Float, sessionActive: Bool, slider: Float?) -> UInt8 {
    if sessionActive { return level(session) }
    if let slider { return level(slider) }
    return session > 0 ? level(session) : maximum / 2
  }

  static func confirmed(actual: UInt8, target: UInt8) -> Bool {
    abs(Int(actual) - Int(target)) <= 1
  }

  static func target(_ fields: Fields, current: UInt8) -> UInt8? {
    let button = fields[1]?.last
    guard button != 100 else { return nil }
    if let absolute = fields[2]?.last, absolute <= maximum { return absolute }
    switch button {
    case 5: return min(maximum, current + 1)
    case 6: return current == 0 ? 0 : current - 1
    default: return nil
    }
  }

  static func metadata(_ level: UInt8) -> Bytes {
    [4, 1, maximum, 5, 1, min(level, maximum)]
  }
}

enum Wire {
  static func big<T: FixedWidthInteger>(_ value: T) -> Bytes {
    withUnsafeBytes(of: value.bigEndian) { Array($0) }
  }

  static func integer(_ data: Bytes?) -> Int? {
    guard let data, (1...4).contains(data.count) else { return nil }
    return data.reduce(0) { $0 * 256 + Int($1) }
  }

  static func tlv(_ tag: UInt8, _ value: Bytes) -> Bytes {
    var result = [tag]
    if value.count >= 128 { result.append(UInt8(value.count >> 7) | 128) }
    return result + [UInt8(value.count & 127)] + value
  }

  // Matches iOS link-parameter handshake (0x01/0x33) with phoneType=2 (iOS)
  // so Band 10 initiates BLE SMP bonding, LE HID, ANCS and AMS natively.
  static func linkParams(client: String, pair: Bool, model: String = "iPhone", gcm: Bool = false) -> Bytes {
    var params: Bytes = [
      1, 1, 4,
      2, 1, pair ? 1 : 2,
      3, 1, 2,
      4, 1, 0x12,
    ]
    params += tlv(5, Bytes(client.utf8))
    params += tlv(6, Bytes("FF:FF:FF:FF:FF:CC".utf8))
    params += tlv(7, Bytes((model.isEmpty ? "iPhone" : model).utf8))
    params += [0x0c, 1, 1]
    if gcm { params += [13, 1, 1] }
    return params
  }

  static func fields(_ bytes: Bytes) throws -> Fields {
    return Dictionary(try entries(bytes), uniquingKeysWith: { _, last in last })
  }

  static func entries(_ bytes: Bytes) throws -> [(UInt8, Bytes)] {
    var result = [(UInt8, Bytes)]()
    var input = bytes[...]
    while let tag = input.popFirst() {
      var size = 0
      while true {
        guard let b = input.popFirst(), size < 128 else { throw BandError.packet }
        size = (size << 7) + Int(b & 127)
        if b < 128 { break }
      }
      guard input.count >= size else { throw BandError.packet }
      result.append((tag, Array(input.prefix(size))))
      input = input.dropFirst(size)
    }
    return result
  }

  static func crc(_ data: some Sequence<UInt8>) -> UInt16 {
    var value: UInt16 = 0
    for byte in data {
      value ^= UInt16(byte) << 8
      for _ in 0..<8 {
        value = (value << 1) ^ (value & 0x8000 == 0 ? 0 : 0x1021)
      }
    }
    return value
  }

  static func frames(_ body: Bytes, limit: Int) throws -> [Data] {
    guard (2...16378).contains(body.count), (20...512).contains(limit) else {
      throw BandError.packet
    }
    func frame(_ content: Bytes) -> Data {
      let bytes = [0x5a] + big(UInt16(content.count)) + content
      return Data(bytes + big(crc(bytes)))
    }
    if body.count + 6 <= limit { return [frame([0] + body)] }
    // The iOS sender marks fragmented HiChain requests with bit 2.
    // Replies still use the ordinary 1/2/3 fragment types.
    let flag: UInt8 = body.starts(with: [1, 0x28]) ? 4 : 0
    let size = limit - 7
    return stride(from: 0, to: body.count, by: size).map { offset in
      let kind: UInt8 = offset == 0 ? 1 : (offset + size >= body.count ? 3 : 2)
      return frame(
        [kind | flag, UInt8(truncatingIfNeeded: offset / size)] + body.dropFirst(offset).prefix(size))
    }
  }

  struct Decoder {
    private var pending = Bytes()
    private var partial = Bytes()
    private var index: UInt8 = 0

    mutating func receive(_ data: Data) throws -> [Bytes] {
      pending += data
      var bodies = [Bytes]()
      while pending.count >= 4 {
        let size = Int(pending[1]) * 256 + Int(pending[2]) + 5
        guard pending[0] == 0x5a, (8...16384).contains(size) else { throw BandError.packet }
        if pending.count < size { break }
        let frame = Array(pending.prefix(size))
        pending.removeFirst(size)
        let content = frame.dropLast(2)
        guard big(crc(content)).elementsEqual(frame.suffix(2)) else { throw BandError.packet }
        switch frame[3] {
        case 0:
          partial = []
          bodies.append(Array(content.dropFirst(4)))
        case 1, 5:
          guard frame[4] == 0, size >= 9 else { throw BandError.packet }
          partial = Array(content.dropFirst(5))
          index = 1
        case 2, 3, 6, 7:
          guard !partial.isEmpty, frame[4] == index, partial.count + size - 7 <= 16378 else {
            throw BandError.packet
          }
          partial += content.dropFirst(5)
          index &+= 1
          if frame[3] == 3 || frame[3] == 7 {
            bodies.append(partial)
            partial = []
          }
        default: throw BandError.packet
        }
      }
      return bodies
    }
  }

  static let ok = tlv(0x7f, big(UInt32(100000)))

  static func phoneInfo(_ request: Fields, major: Int) -> Bytes {
    var reply = Bytes()
    for tag in request.keys.sorted() {
      switch tag {
      case 2: reply += tlv(tag, Bytes("Apple".utf8))
      case 4: reply += tlv(tag, Bytes("iPhone".utf8))
      case 8: reply += tlv(tag, Bytes(String(major).utf8))
      case 0x0f: reply += [tag, 1, 5]
      case 0x11: reply += tlv(tag, big(UInt32(1_600_103_320)))
      case 0x10, 0x13...0x16: reply += [tag, 1, 0]
      default: break
      }
    }
    return reply
  }

  struct Fix {
    let time: UInt32
    let latitude, longitude, altitude, speed, bearing, accuracy: Double
  }

  static func gps(_ fix: Fix, since: UInt32, distance: Double, total: Double, mask: UInt8) -> Bytes
  {
    var data = Bytes()
    func number(_ tag: UInt8, _ value: Double) {
      data += tlv(tag, Array(Packets.bytes(value.bitPattern)))
    }
    if mask & 1 != 0 {
      data += tlv(3, big(Int16((0...300).contains(fix.speed) ? fix.speed : 0)))
    }
    if mask & 2 != 0 { data += tlv(4, big(Int32(distance))) }
    if mask & 4 != 0 {
      data += tlv(5, big(Int16((-1000...20000).contains(fix.altitude) ? fix.altitude : 0)))
    }
    if mask & 8 != 0 { data += tlv(6, big(Int32(total))) }
    data += tlv(7, big(since))
    data += tlv(8, big(fix.time))
    if mask & 16 != 0 {
      number(9, fix.latitude)
      number(10, fix.longitude)
    }
    if mask & 64 != 0 { number(13, (0...360).contains(fix.bearing) ? fix.bearing : 0) }
    if mask & 128 != 0 { number(14, fix.accuracy) }
    return tlv(0x81, tlv(0x82, data))
  }
}

// Ordered like src/band/connection.rs. Bind and account switching are never part of setup.
struct BandSetup {
  enum Mode { case session, offline, activate }
  enum Step {
    case product, clock, battery, services, commands, extended, accountSupport, offline
    case settings, agreementSupport, agreement, reverse, wear, gpsSupport, connected
  }
  let mode: Mode
  private(set) var steps: [Step]
  private(set) var capabilities = Bytes()
  private var commands = Bytes()
  private(set) var gpsCommands = Set<UInt8>()
  private(set) var accepted = false

  init(_ mode: Mode) {
    self.mode = mode
    steps =
      mode == .activate
      ? [.product, .clock, .services, .commands] : [.clock, .battery, .commands]
  }

  func supports(_ bit: Int) -> Bool {
    capabilities.count > bit / 8 && capabilities[bit / 8] & (1 << (bit % 8)) != 0
  }

  func packet(now: Date = Date(), zone: TimeZone = .current) -> (UInt8, UInt8, Bytes)? {
    guard let step = steps.first else { return nil }
    func query(_ service: UInt8, _ ids: Bytes) -> Bytes {
      Wire.tlv(0x81, [2, 1, service] + Wire.tlv(3, ids))
    }
    switch step {
    case .product:
      let tags: Bytes = [1, 2, 7, 10, 17, 18, 22, 26, 29, 30, 31, 32, 33, 34, 35]
      return (1, 7, tags.flatMap { [$0, 0] })
    case .clock:
      let offset = zone.secondsFromGMT(for: now)
      let hour = UInt8(abs(offset) / 3600) | (offset < 0 ? 128 : 0)
      return (
        1, 5,
        Wire.tlv(1, Wire.big(UInt32(now.timeIntervalSince1970))) + [
          2, 2, hour, UInt8(abs(offset) / 60 % 60),
        ]
      )
    case .battery: return (1, 8, [1, 0])
    case .services:
      return (
        1, 2,
        Wire.tlv(
          1,
          Array(UInt8(2)...27) + [
            29, 32, 34, 35, 36, 37, 38, 39, 42, 43, 45, 46, 48, 50, 51, 52, 53,
          ])
      )
    case .commands: return (1, 3, query(1, [0x31, 0x35, 0x37]))
    case .extended: return (1, 0x37, [1, 0])
    case .accountSupport: return (1, 3, query(0x1a, [5, 6]))
    case .offline: return (0x1a, 5, supports(172) ? [1, 1, 0, 3, 1, 1] : [1, 1, 0])
    case .settings: return (1, 0x31, [1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0])
    case .agreementSupport: return (1, 3, query(1, [0x30]))
    case .agreement:
      let stamp = Bytes(String(Int64(now.timeIntervalSince1970 * 1000)).utf8)
      var list = Bytes()
      for name in [
        "software_update_service_statement", "device_information_management",
        "user_license_agreement",
      ] {
        var item = Wire.tlv(3, Bytes(name.utf8)) + [4, 1, 1]
        item += Wire.tlv(5, Bytes("20230508-20230508-0-0".utf8))
        list += Wire.tlv(0x82, item + Wire.tlv(6, stamp))
      }
      return (1, 0x30, Wire.tlv(0x81, list))
    case .reverse: return (1, 0x3f, [1, 9, 0xd5, 0x7f, 0x43, 0x76, 0x80, 0xa0, 0xef, 0x6b, 0x04])
    case .wear: return (1, 0x3d, [1, 0])
    case .gpsSupport: return (1, 3, query(0x18, [4, 6, 7]))
    case .connected: return (1, 0x35, [1, 1, 1])
    }
  }

  // These queries only fetch metadata. Never skip an authorization or a write.
  mutating func skipOptionalRead() -> Bool {
    guard let step = steps.first, [.product, .settings, .wear, .gpsSupport].contains(step) else { return false }
    steps.removeFirst()
    return true
  }

  mutating func advance(_ f: Fields) throws {
    guard let step = steps.first else { throw BandError.packet }
    let code = Wire.integer(f[127])
    if step == .gpsSupport {
      // A declined or malformed optional query must not block 01/35.
      if (f[127] == nil || code == 100000), let support = try? flags(0x18, 3) {
        gpsCommands = Set(zip(Bytes([4, 6, 7]), support).compactMap { $1 == 0 ? nil : $0 })
      }
      steps.removeFirst()
      return
    }
    guard f[127] == nil || code == 100000 else { throw BandError.unsupported }
    func flags(_ service: UInt8, _ count: Int) throws -> Bytes {
      let reply = try Wire.fields(f[0x81] ?? [])
      guard reply[2] == [service], let result = reply[4], result.count == count else {
        throw BandError.packet
      }
      return result
    }
    switch step {
    case .commands:
      commands = try flags(1, 3)
      guard commands[1] != 0, commands[2] != 0 else { throw BandError.unsupported }
      if mode == .activate && commands[0] != 0 { steps.append(.settings) }
      steps.append(.extended)
    case .extended:
      guard let bits = f[1], !bits.isEmpty else { throw BandError.packet }
      capabilities = bits
      if mode == .activate {
        if supports(182) { steps.append(.reverse) }
        steps += [.accountSupport, .offline, .agreementSupport, .agreement, .battery]
      } else {
        if mode == .offline { steps += [.accountSupport, .offline] }
        if commands[0] != 0 { steps.append(.settings) }
        if supports(182) { steps.append(.reverse) }
      }
      if supports(109) { steps.append(.wear) }
      steps.append(.gpsSupport)
      steps.append(.connected)
    case .accountSupport:
      guard try !flags(0x1a, 2).contains(0) else { throw BandError.unsupported }
    case .offline:
      guard Wire.integer(f[2]) == 0 else { throw BandError.authentication }
    case .agreementSupport:
      guard try flags(1, 1)[0] != 0 else { throw BandError.unsupported }
    case .agreement:
      guard code == 100000 else { throw BandError.authentication }
      accepted = true
    case .connected:
      guard code == 100000 else { throw BandError.authentication }
    default: break
    }
    steps.removeFirst()
  }
}

enum GPSControl {
  case start, stop, ignore

  static func parse(_ command: UInt8, _ fields: Fields) -> GPSControl {
    guard fields[127] == nil else { return .ignore }
    if command == 2 && fields[1] == [1] { return .start }
    if (command == 2 || command == 8) && fields[1] == [0] { return .stop }
    return .ignore
  }
}

// Reconnection GPS setup (18/04, 18/06, 18/07).
// Verified against Huawei Health iOS: 18/07 carries 01:4 BE Unix time,
// 02:8 LE IEEE-754 double latitude, and 03:8 LE IEEE-754 double longitude.
struct GPSSetup {
  private var commands: Set<UInt8> = []
  private var awaitingStart = false
  private var requested = false
  private var accepted = false
  private(set) var pendingUpdates = 0

  mutating func start(_ supported: Set<UInt8>) -> Bytes? {
    self = GPSSetup()
    guard supported.contains(4) else { return nil }
    commands = supported
    awaitingStart = true
    return Wire.tlv(1, Bytes(repeating: 1, count: 8)) + [2, 1, 1]
  }

  func expects(_ cmd: UInt8) -> Bool {
    (cmd == 4 && awaitingStart) || (cmd == 7 && pendingUpdates > 0)
  }

  mutating func update(now: Date = Date(), location: (Double, Double)) -> Bytes? {
    guard accepted, commands.contains(7) else { return nil }
    pendingUpdates += 1
    return Self.locationPayload(now: now, location: location)
  }

  static func locationPayload(now: Date = Date(), location: (Double, Double)? = nil) -> Bytes {
    let stamp = Wire.tlv(1, Wire.big(UInt32(clamping: Int(now.timeIntervalSince1970))))
    func littleDouble(_ value: Double) -> Bytes {
      withUnsafeBytes(of: value.bitPattern.littleEndian) { Array($0) }
    }
    let lat = location.map { $0.0.isFinite && (-90...90).contains($0.0) ? $0.0 : 0 } ?? 0
    let lon = location.map { $0.1.isFinite && (-180...180).contains($0.1) ? $0.1 : 0 } ?? 0
    return stamp + Wire.tlv(2, littleDouble(lat)) + Wire.tlv(3, littleDouble(lon))
  }

  mutating func receive(
    _ cmd: UInt8, _ fields: Fields, now: Date = Date(), location: (Double, Double)? = nil
  ) -> [(UInt8, Bytes)] {
    var writes = [(UInt8, Bytes)]()
    switch cmd {
    case 4 where awaitingStart:
      awaitingStart = false
      accepted = Wire.integer(fields[127]) == 100000
    // An authenticated inbound request itself demonstrates 18/06 support.
    case 6 where fields == [1: [2]]:
      writes.append((6, Wire.ok))
      guard !requested else { return writes }
      requested = true
    case 7 where pendingUpdates > 0 && fields[127] != nil:
      pendingUpdates -= 1
      return []
    default: return []
    }
    guard accepted, commands.contains(7) else { return writes }
    let update = Self.locationPayload(now: now, location: location)
    let count = cmd == 4 && requested ? 2 : 1
    pendingUpdates += count
    return writes + Array(repeating: (7, update), count: count)
  }
}

// Format 2 groups repeated 0x82 samples under a single 0x81 container.
struct GPSBatch {
  let limit: Int
  private(set) var count = 0
  private var samples = Bytes()

  init(options: Fields = [:]) {
    let requested = options[3]?.first == 2 ? Int(options[4]?.first ?? 1) : 1
    limit = min(16, max(1, requested))
  }

  mutating func add(_ point: Bytes) throws -> Bytes? {
    guard let sample = try Wire.fields(point)[0x81], sample.first == 0x82 else {
      throw BandError.packet
    }
    samples += sample
    count += 1
    guard count == limit else { return nil }
    defer {
      count = 0
      samples = []
    }
    return Wire.tlv(0x81, samples)
  }
}

// Match the Linux decoder's clear status handling without letting plaintext
// notifications trigger GPS, music, or unsolicited setup commands.
enum BandReply: Equatable {
  case ignored, expired
  case fields(Fields)

  static func decode(
    _ body: Bytes, key: Bytes, setup: BandSetup?, awaitingGPS: Bool = false,
    closingGPS: Bool = false, gpsSetup: GPSSetup = GPSSetup()
  ) throws -> BandReply {
    guard body.count >= 2 else { throw BandError.packet }
    let service = body[0]
    let cmd = body[1]
    let fields = try Wire.fields(Array(body.dropFirst(2)))
    if let encrypted = fields[0x7e], let iv = fields[0x7d] {
      return .fields(try Wire.fields(Cipher.open(encrypted, key: key, iv: iv)))
    }
    guard fields[0x7e] == nil, fields[0x7d] == nil, fields[0x7c] != [1] else {
      throw BandError.packet
    }
    // Band 10 acknowledges encrypted GPS uploads with a clear success status.
    // Never let a plaintext event start or stop location capture.
    if awaitingGPS && body == [0x18, 3] + Wire.ok { return .fields(fields) }
    if closingGPS && body == [0x18, 3] + Wire.tlv(127, Wire.big(UInt32(0x1e465))) {
      return .fields(fields)
    }
    if service == 0x18 && gpsSetup.expects(cmd) && body.count == 8 && fields[127]?.count == 4 {
      return .fields(fields)
    }
    let expected = setup?.packet()
    let matches = expected?.0 == service && expected?.1 == cmd
    let battery = service == 1 && cmd == 8
    if (matches || battery) && Wire.integer(fields[127]) == 0x186a4 { return .expired }
    let unsolicitedEvent =
      (service == 1 && cmd == 0x10) || (service == 15 && cmd == 4)
      || (service == 11 && cmd == 1) || (service == 55 && cmd == 1)
      || (service == 0x25 && (1...3).contains(cmd))
    guard matches || battery || unsolicitedEvent else {
      return .ignored
    }
    return .fields(fields)
  }
}

enum WorkoutLocationAccess: Equatable {
  case unknown, blocked, approximate, whenInUse, always

  enum Action { case requestWhenInUse, requestAlways, settings, none }

  func action(upgradeRequested: Bool) -> Action {
    switch self {
    case .unknown: return .requestWhenInUse
    case .blocked, .approximate: return .settings
    case .whenInUse: return upgradeRequested ? .settings : .requestAlways
    case .always: return .none
    }
  }
}

// In-memory metadata only. Core Location events share the BLE time origin.
struct GPSTrace {
  private let origin = ProcessInfo.processInfo.systemUptime
  private var entries: [(sample: Bool, line: String)] = []
  var lines: [String] { entries.map(\.line) }
  enum LocationEvent: String {
    case start = "START", update = "FIRST UPDATE", fix = "FIRST FIX", stop = "STOP"
    case error = "ERROR", storage = "WRITE ERROR"
  }

  mutating func location(_ event: LocationEvent, background: Bool) {
    let context = background ? "BG" : "FG"
    append("GPS " + context + " " + event.rawValue, sample: false)
  }

  mutating func record(
    _ service: UInt8, _ cmd: UInt8, outgoing: Bool, encrypted: Bool,
    code: Int? = nil, ignored: Bool = false, firstFrameBytes: Int? = nil, tags: [UInt8] = []
  ) {
    guard service == 0x18 || (service == 1 && [0x10, 0x3f].contains(cmd)) else { return }
    let result = code.map { String(format: " %08X", UInt32($0)) } ?? ""
    let size = firstFrameBytes.map { " \($0) B" } ?? ""
    let keys = tags.sorted().map { String(format: "%02X", $0) }.joined(separator: ",")
    let fields = keys.isEmpty ? "" : " [\(keys)]"
    let id = String(format: "%02X/%02X", service, cmd)
    let line =
      (outgoing ? "→ " : "← ") + id
      + (encrypted ? " ENC" : " CLR") + result + size + fields + (ignored ? " ×" : "")
    append(line, sample: service == 0x18 && cmd == 3)
  }

  private mutating func append(_ line: String, sample: Bool) {
    let seconds = ProcessInfo.processInfo.systemUptime - origin
    // Keep the latest exchange even when phone info fills the initial rows.
    if entries.count == 32 {
      let old = entries.dropLast(8)
      entries.remove(at: old.firstIndex(where: { $0.sample }) ?? 0)
    }
    entries.append((sample, String(format: "+%.1fs ", seconds) + line))
  }
}

// Mirror download_health and fitness::records. Keep minute samples distinct even
// when the firmware repeats a packet boundary or sends several 84 tags.
struct BandDay {
  let start: UInt32
  let end: UInt32
  private(set) var index = 0
  private(set) var count: Int?
  private var supported = false
  private(set) var readings = [Int: [Int: Int]]()

  init(start: UInt32, end: UInt32) {
    self.start = start
    self.end = end
  }

  var request: (UInt8, UInt8, Bytes)? {
    if !supported { return (1, 3, Wire.tlv(0x81, [2, 1, 7, 3, 2, 10, 11])) }
    guard let count else {
      return (7, 10, [0x81, 0] + Wire.tlv(3, Wire.big(start)) + Wire.tlv(4, Wire.big(end)))
    }
    guard index < count else { return nil }
    return (7, 11, Wire.tlv(0x81, Wire.tlv(2, Wire.big(UInt16(index)))))
  }

  mutating func accept(_ fields: Fields) throws {
    guard fields[127] == nil || Wire.integer(fields[127]) == 100000 else {
      throw BandError.unsupported
    }
    let container = fields[0x81]
    let nested = try container.map(Wire.fields) ?? fields
    if !supported {
      guard nested[2] == [7], let flags = nested[4], flags.count == 2, !flags.contains(0)
      else { throw BandError.unsupported }
      supported = true
      return
    }
    guard nested[2]?.count == 2, let number = Wire.integer(nested[2]) else {
      throw BandError.packet
    }
    if count == nil {
      guard number <= 144 else { throw BandError.packet }
      count = number
      return
    }
    guard request != nil, number == index, let container, nested[3]?.count == 4,
      let base = Wire.integer(nested[3])
    else { throw BandError.packet }
    for (tag, data) in try Wire.entries(container) where tag == 0x84 {
      let item = try Wire.fields(data)
      guard item[5]?.count == 1, let offset = Wire.integer(item[5]), let features = item[6]
      else { throw BandError.packet }
      let time = base + offset * 60
      guard time >= Int(start), time <= Int(end) else { continue }
      var bytes = features[...]
      guard let first = bytes.popFirst() else { throw BandError.packet }
      var mask = Int(first & 127)
      if first & 128 != 0 {
        guard let extra = bytes.popFirst() else { throw BandError.packet }
        mask |= Int(extra) << 8
      }
      for bit in 0..<16 where mask & (1 << bit) != 0 {
        let width = bit < 5 ? 2 : 1
        guard bytes.count >= width, let value = Wire.integer(Array(bytes.prefix(width)))
        else { throw BandError.packet }
        bytes = bytes.dropFirst(width)
        if [1, 2, 3].contains(bit) || ([6, 9].contains(bit) && (20...250).contains(value))
          || (bit == 8 && (1...100).contains(value))
        {
          readings[bit, default: [:]][time] = value
        }
      }
    }
    index += 1
  }

  private func sum(_ bit: Int) -> Int? { readings[bit]?.values.reduce(0, +) }
  private func latest(_ bit: Int) -> Int? { readings[bit]?.max { $0.key < $1.key }?.value }
  var steps: Int? { sum(1) }
  var calories: Int? { sum(2) }
  var meters: Int? { sum(3) }
  var pulse: Int? { latest(6) }
  var oxygen: Int? { latest(8) }
  var empty: Bool { readings.isEmpty }
}

// Only authenticated 18/02 events from the confirmed band drive capture.
enum BandCapture: Equatable {
  case idle, active
  mutating func update(enabled: Bool, confirmed: Bool) -> Bool {
    if !enabled {
      self = .idle
      return false
    }
    guard self == .idle, confirmed else { return false }
    self = .active
    return true
  }
}

// Only used for a matching, outstanding operation on the authenticated peripheral.
// Unsolicited GPS, media and pairing events still go through BandReply.
enum OperationReply {
  static func payload(_ service: UInt8, _ cmd: UInt8, _ bytes: Bytes, key: Bytes) throws -> Bytes {
    let fields = try? Wire.fields(bytes)
    if let cipher = fields?[126], let iv = fields?[125] {
      return try Cipher.open(cipher, key: key, iv: iv)
    }
    if service == 44 && cmd == 5 {
      // A file block starts with the file ID and byte offset, not a TLV.
      guard bytes.count > 6 else { throw BandError.packet }
      return bytes
    }
    guard let fields, fields[126] == nil, fields[125] == nil, fields[124] != [1] else {
      throw BandError.packet
    }
    switch (service, cmd) {
    case (12, 1), (1, 4), (1, 26), (1, 5), (1, 9), (1, 11), (1, 12), (1, 27),
      (7, 1), (7, 2), (7, 7), (7, 19), (7, 22), (7, 23), (7, 29), (7, 33), (7, 34), (7, 36), (7, 37),
      (2, 1), (2, 4), (2, 8), (11, 3), (32, 9), (8, 1), (15, 1), (15, 5), (15, 8), (15, 9), (15, 11), (15, 12), (39, 3):
      // A clear write reply can end the wait but cannot authenticate a setting.
      // Keep explicit rejections. Only an encrypted acknowledgment can confirm it.
      if service == 15 && cmd == 9 && Wire.integer(fields[127]) == 0x186a3 { return [] }
      if service == 39 && cmd == 3 && Wire.integer(fields[127]) == 0 { return [] }
      if fields[127] != nil && Wire.integer(fields[127]) != 100000 {
        throw SyncFailure.declined(Wire.integer(fields[127]) ?? 0)
      }
      return []
    case (15, 10), (15, 2), (15, 6), (39, 6), (39, 8), (39, 9), (40, 1...8),
      (1, 3), (1, 49), (1, 53), (1, 55), (7, 10...13),
      (23, 7...8), (25, 1), (25, 5),
      (44, 1), (44, 3), (44, 7), (52, 1), (8, 3), (39, 1), (39, 2):
      return bytes
    default:
      if let code = Wire.integer(fields[127]), code != 100000 && code != 0 {
        throw SyncFailure.declined(code)
      }
      throw BandError.packet
    }
  }
}

struct DownloadWindow {
  let id: UInt8
  let start: Int
  private var bytes: Bytes
  private var present: [Bool]
  private(set) var remaining: Int
  init(id: UInt8, start: Int, length: Int) {
    self.id = id
    self.start = start
    bytes = Bytes(repeating: 0, count: length)
    present = [Bool](repeating: false, count: length)
    remaining = length
  }
  mutating func add(_ block: Bytes) throws {
    guard block.count > 6, block[0] == id else { throw BandError.packet }
    let offset = try HealthDecoder.number(block, 1) - start
    guard offset >= 0, offset + block.count - 6 <= bytes.count else { throw BandError.packet }
    for (i, byte) in block.dropFirst(6).enumerated() {
      let at = offset + i
      if present[at] {
        guard bytes[at] == byte else { throw BandError.packet }
      } else {
        bytes[at] = byte
        present[at] = true
        remaining -= 1
      }
    }
  }
  var complete: Bytes? { remaining == 0 ? bytes : nil }
}

enum WeatherEvent: Equatable {
  case refresh, acknowledge, ignore
  static func parse(_ fields: Fields) -> WeatherEvent {
    if Wire.integer(fields[127]) == 0x186aa { return .refresh }
    if fields[1] == [1] || fields[1] == [2] { return .refresh }
    if Wire.integer(fields[1]) == 100000 || Wire.integer(fields[127]) == 100000 { return .ignore }
    return .acknowledge
  }
  static var ack: Bytes { Wire.ok }
}
