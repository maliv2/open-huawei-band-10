import Foundation

#if canImport(Compression)
  import Compression
#endif
#if canImport(FoundationXML)
  import FoundationXML
#endif
#if canImport(CryptoKit)
  import CommonCrypto
  import CryptoKit
#else
  import Crypto
  import _CryptoExtras
#endif

enum Metric: String, Codable, CaseIterable {
  case steps, energy, distance, pulse, oxygen, sleep, stages, stress, score, hrv, breathing,
    efficiency, wakes, workout
  case emotion, resting, sleepHeart, sleepOxygen, latency, hrvMin, hrvMax, hrvChange
  static let overnight: [Metric] = [.score, .sleepHeart, .sleepOxygen, .hrv, .breathing, .efficiency]
  static let summaries: [Metric] = overnight + [.resting]
  static let charts: [Metric] = [.sleep, .pulse, .oxygen, .stress, .steps, .energy, .distance]
  static let healthOrder = charts + summaries
  var cumulative: Bool { [.steps, .energy, .distance].contains(self) }
}

// A display overlay from the paired PC. Raw samples remain the sync and backup source.
struct EnergyEstimate: Codable, Equatable {
  let workout: Int
  let total: Int
  let energy: [String: Int]
  func display(_ rows: [Sample]) -> [Sample] {
    guard (1...100000).contains(total), energy.count <= 1440,
      energy.values.allSatisfy({ (0...65535).contains($0) }),
      rows.contains(where: { !$0.imported && $0.kind == .workout && $0.start == workout })
    else { return rows }
    return rows.map { original in
      guard !original.imported else { return original }
      var row = original
      if row.kind == .workout && row.start == workout {
        row.details[6] = total
      } else if row.kind == .energy, let value = energy[String(row.start)] {
        row.value = value
      } else { return original }
      row.estimated = true
      return row
    }
  }
}

struct Sample: Codable, Identifiable, Equatable {
  var kind: Metric
  var start: Int
  var end: Int
  var value: Int
  var details: [Int: Int] = [:]
  var imported = false
  var estimated: Bool? = nil
  var id: String { "\(imported)-\(kind.rawValue)-\(start)" }
  var date: Date { Date(timeIntervalSince1970: Double(start)) }

  static func merged(_ old: [Sample], _ new: [Sample], overwrite: Bool = true) -> [Sample] {
    var map = Dictionary(old.map { ($0.id, $0) }, uniquingKeysWith: { _, b in b })
    for row in new where overwrite || map[row.id] == nil { map[row.id] = row }
    return map.values.sorted { $0.start == $1.start ? $0.id < $1.id : $0.start < $1.start }
  }

  var knownStage: Bool {
    kind == .sleep ? [6, 7].contains(value) : kind == .stages && (1...5).contains(value)
  }

  // The dashboard retains the portion before midnight only for a continuous night.
  static func today(_ rows: [Sample], day: Date, calendar: Calendar = .current) -> [Sample] {
    var output = daily(rows, day: day, calendar: calendar)
    var cursor = Int(calendar.startOfDay(for: day).timeIntervalSince1970)
    guard output.contains(where: { $0.knownStage && $0.start == cursor }),
      let yesterday = calendar.date(byAdding: .day, value: -1, to: day)
    else { return output }
    var prefix = [Sample]()
    for part in daily(rows, day: yesterday, calendar: calendar).reversed() where part.knownStage {
      guard part.end == cursor else { break }
      prefix.append(part)
      cursor = part.start
    }
    output.insert(contentsOf: prefix.reversed(), at: 0)
    return output
  }

  // Clip display copies to the day. Prefer detailed sleep to basic sleep.
  static func daily(_ rows: [Sample], day: Date, calendar: Calendar = .current) -> [Sample] {
    guard let range = calendar.dateInterval(of: .day, for: day) else { return [] }
    let a = Int(range.start.timeIntervalSince1970)
    let b = Int(range.end.timeIntervalSince1970)
    var result = rows.filter {
      $0.kind != .sleep && $0.kind != .stages && a <= $0.start && $0.start < b
    }
    let sleep = rows.filter {
      $0.knownStage && $0.start < b && $0.end > a && $0.end > $0.start
    }
    var events = [(time: Int, index: Int, entering: Bool)]()
    for (i, row) in sleep.enumerated() {
      events.append((max(a, row.start), i, true))
      events.append((min(b, row.end), i, false))
    }
    var active = Set<Int>()
    var previous = a
    for event in events.sorted(by: { $0.time < $1.time }) {
      if previous < event.time,
        let i = active.max(by: { left, right in
          let x = sleep[left]
          let y = sleep[right]
          return x.kind == y.kind ? x.start < y.start : x.kind == .sleep
        })
      {
        var part = sleep[i]
        part.start = previous
        part.end = event.time
        if let last = result.last, last.kind == part.kind, last.value == part.value,
          last.end == part.start
        {
          result[result.count - 1].end = part.end
        } else {
          result.append(part)
        }
      }
      if event.entering { active.insert(event.index) } else { active.remove(event.index) }
      previous = event.time
    }
    return result.sorted { $0.start < $1.start }
  }

  static func asleep(_ rows: [Sample]) -> Int {
    rows.reduce(0) { sum, row in
      let asleep =
        row.kind == .stages
        ? [1, 2, 3, 5].contains(row.value) : row.kind == .sleep && [6, 7].contains(row.value)
      return sum + (asleep ? row.end - row.start : 0)
    }
  }
}

extension BandDay {
  var samples: [Sample] {
    let metrics: [Int: Metric] = [
      1: .steps, 2: .energy, 3: .distance, 6: .pulse, 8: .oxygen, 9: .resting,
    ]
    return readings.flatMap { bit, values -> [Sample] in
      guard let metric = metrics[bit] else { return [] }
      return values.map { Sample(kind: metric, start: $0.key, end: $0.key + 60, value: $0.value) }
    }
  }
}

enum HealthDecoder {
  static func summaryNumber(_ bytes: Bytes?) -> Int? {
    guard let bytes, (1...8).contains(bytes.count) else { return nil }
    let value = bytes.reduce(UInt64(0)) { ($0 << 8) | UInt64($1) }
    return value <= UInt32.max ? Int(value) : nil
  }
  static func number(_ bytes: Bytes, _ offset: Int, _ length: Int = 4) throws -> Int {
    guard offset >= 0, offset + length <= bytes.count,
      let n = Wire.integer(Array(bytes[offset..<(offset + length)]))
    else { throw BandError.packet }
    return n
  }
  static func sleep(_ data: Bytes, index: Int, window: Range<Int>) throws -> [Sample] {
    guard Wire.integer(try Wire.fields(data)[2]) == index else { throw BandError.packet }
    var rows = [Sample]()
    for (tag, item) in try Wire.entries(data) where tag == 0x83 {
      let f = try Wire.fields(item)
      guard let t = f[5], t.count == 6, let stage = f[4], stage.count == 1 else {
        throw BandError.packet
      }
      let start = try number(t, 0)
      let end = try start + number(t, 4, 2) * 60
      if end > start && end <= Int(UInt32.max) && window.overlaps(start..<end) {
        rows.append(Sample(kind: .sleep, start: start, end: end, value: Int(stage[0])))
      }
    }
    return rows
  }
  static func workoutIDs(_ data: Bytes) throws -> [Int] {
    if data.isEmpty { return [] }
    let fields = try Wire.fields(data)
    let count: Int
    if let raw = fields[2] {
      if raw.isEmpty {
        count = 0
      } else {
        guard let parsed = Wire.integer(raw), parsed <= 1024 else { throw BandError.packet }
        count = parsed
      }
    } else if fields[0x85] == nil {
      return []
    } else {
      throw BandError.packet
    }
    var ids = [Int]()
    for (tag, item) in try Wire.entries(data) where tag == 0x85 {
      guard let n = Wire.integer(try Wire.fields(item)[6]), n <= 65535 else {
        throw BandError.packet
      }
      ids.append(n)
    }
    guard ids.count <= 1024, count == 0 ? ids.isEmpty : !ids.isEmpty else { throw BandError.packet }
    return ids
  }
  static func workout(_ data: Bytes) throws -> Sample {
    let f = try Wire.fields(data)
    guard let start = Wire.integer(f[4]), start > 0 else { throw BandError.packet }
    let end = Wire.integer(f[5]) ?? start
    guard end >= start else { throw BandError.packet }
    var values = [Int: Int]()
    for i in [6, 7, 9, 13, 18] { values[i] = Wire.integer(f[UInt8(i)]) }
    if let hr = f[12], hr.count >= 2, hr[0] > 0 && hr[1] >= hr[0] {
      values[101] = Int(hr[0])
      values[102] = Int(hr[1])
    }
    if let minutes = Wire.integer(f[17]), (1...32767).contains(minutes) { values[17] = minutes }
    return Sample(
      kind: .workout, start: start, end: end, value: Wire.integer(f[20]) ?? 0, details: values)
  }
  static func file(_ data: Bytes, stress: Bool, window: Range<Int>) throws -> [Sample] {
    if data.isEmpty { return [] }
    var rows = [Sample]()
    if stress {
      guard data.count >= 48, try number(data, 10, 2) == 3 else { throw BandError.unsupported }
      for p in stride(from: 48, through: data.count - 66, by: 66) {
        let a = try number(data, p)
        let b = try number(data, p + 4)
        let score = Int(data[p + 12])
        if a > 0 && b >= a && b > window.lowerBound && a < window.upperBound
          && (1...100).contains(score)
        {
          rows.append(Sample(kind: .stress, start: a, end: b, value: score))
        }
      }
      return rows
    }
    guard data.count >= 32 else { throw BandError.packet }
    let type = try number(data, 8, 2)
    var p = 32
    while p < data.count {
      guard p + 32 <= data.count else { break }
      let a = try number(data, p)
      let b = try number(data, p + 4)
      let summary = data[p + 8] == 1 ? try number(data, p + 10, 2) : 0
      let detail = try number(data, p + 12)
      let parse = data[p + 9] == 2 && type != 2
      p += 32
      guard p + summary + detail <= data.count else { throw BandError.packet }
      var values = [Int: Int]()
      if parse {
        for (_, group) in try Wire.entries(Array(data[p..<p + summary])) {
          for (_, item) in try Wire.entries(group) {
            let f = try Wire.fields(item)
            if let id = Wire.integer(f[3]), let t = Wire.integer(f[4]), (1...4).contains(t),
              let v = summaryNumber(f[5]), v != Int(UInt32.max)
            {
              values[id] = v
            }
          }
        }
      }
      p += summary
      let bed = values[700_013_786] != nil ? values[700_013_298] : nil
      var cursor = (bed ?? values[700_013_686] ?? a) / 60 * 60
      let metrics: [Int: Metric] = [
        700_013_245: .score, 700_013_232: .efficiency, 700_013_635: .wakes, 700_013_878: .hrv,
        700_013_886: .breathing,
        700_013_580: .sleepHeart, 700_013_468: .sleepOxygen, 700_013_713: .latency,
        700_013_305: .hrvMin, 700_013_355: .hrvMax, 700_013_824: .hrvChange,
      ]
      let wake = values[700_013_973] ?? values[700_013_156] ?? b
      if window.contains(wake) {
        for (id, kind) in metrics {
          guard let v = values[id] else { continue }
          if [.sleepOxygen, .score, .efficiency].contains(kind) && v > 100 { continue }
          if kind == .sleepHeart && !(20...250).contains(v) { continue }
          if v == 0 && ![Metric.wakes, .latency, .hrvChange, .efficiency].contains(kind) {
            continue
          }
          rows.append(Sample(kind: kind, start: wake, end: wake, value: v))
        }
      }
      for i in stride(from: p, through: p + detail - 8, by: 8) {
        let d = Int(UInt32(try number(data, i)).byteSwapped)
        let stage = Int(data[i + 4])
        guard cursor > 0, d > 0, d <= 86400, d % 60 == 0, stage > 0 else { continue }
        if window.overlaps(cursor..<cursor + d) {
          rows.append(Sample(kind: .stages, start: cursor, end: cursor + d, value: stage))
        }
        cursor += d
      }
      p += detail
    }
    return rows
  }
}

struct Face: Identifiable, Equatable {
  let id: String
  let version: String
  let current: Bool
  let factory: Bool
  var title: String?
  var displayName: String {
    if let title { return title }
    return id.first?.isNumber == true ? label("Unnamed watch face", "Adsız kadran") : id
  }

  // 27/06 returns names keyed by file identifier, independently of inventory order.
  static func namesRequest(_ faces: [Face]) -> Bytes? {
    var items = Bytes()
    for face in faces {
      let name = Bytes(face.id.utf8)
      guard name.count < 16380 else { return nil }
      items += Wire.tlv(131, Wire.tlv(4, name))
      guard items.count < 16384 else { return nil }
    }
    return items.isEmpty ? nil : [1, 1, 1] + Wire.tlv(130, items)
  }

  static func named(_ faces: [Face], entries: Bytes) throws -> [Face] {
    var names = [String: String]()
    for (tag, item) in try Wire.entries(entries) where tag == 131 {
      guard let fields = try? Wire.fields(item),
        let id = String(bytes: fields[4] ?? [], encoding: .utf8),
        let name = String(bytes: fields[5] ?? [], encoding: .utf8)?
          .trimmingCharacters(in: .whitespacesAndNewlines.union(.controlCharacters)),
        !name.isEmpty else { continue }
      names[id] = name
    }
    return faces.map { face in
      var result = face
      result.title = names[face.id]
      return result
    }
  }

  static func list(_ bytes: Bytes) throws -> [Face] {
    var faces = [Face]()
    for (tag, item) in try Wire.entries(bytes) where tag == 0x82 {
      let f = try Wire.fields(item)
      guard let name = String(bytes: f[3] ?? [], encoding: .utf8), !name.isEmpty,
        let flags = f[5]?.first
      else { continue }
      faces.append(
        Face(
          id: name, version: String(decoding: f[4] ?? [], as: UTF8.self), current: flags & 1 != 0,
          factory: flags & 2 != 0))
    }
    return faces
  }
  var activate: Bytes {
    let parts = id.split(separator: "_", maxSplits: 1)
    let split = version.isEmpty && parts.count == 2
    let name = split ? String(parts[0]) : id
    let ver = split ? String(parts[1]) : version
    return Wire.tlv(1, Bytes(name.utf8)) + Wire.tlv(2, Bytes(ver.utf8)) + [3, 1, 1]
  }
}

enum Backup {
  static func seal(_ rows: [Sample], key: Data) throws -> Data {
    guard key.count == 32 else { throw BandError.authentication }
    let plain = try JSONEncoder().encode(rows)
    guard let bytes = try AES.GCM.seal(plain, using: SymmetricKey(data: key)).combined else {
      throw BandError.authentication
    }
    return bytes
  }
  static func open(_ data: Data, key: Data) throws -> [Sample] {
    guard key.count == 32 else { throw BandError.authentication }
    let plain = try AES.GCM.open(AES.GCM.SealedBox(combined: data), using: SymmetricKey(data: key))
    return try JSONDecoder().decode([Sample].self, from: plain)
  }
}

final class HuaweiXML: NSObject, XMLParserDelegate {
  private var rows = [Sample]()
  private var health = false
  private let dates: DateFormatter = {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.dateFormat = "yyyy-MM-dd HH:mm:ss Z"
    return f
  }()
  static func read(_ parser: XMLParser) throws -> [Sample] {
    let delegate = HuaweiXML()
    parser.delegate = delegate
    parser.shouldResolveExternalEntities = false
    guard parser.parse(), delegate.health else { throw BandError.packet }
    return delegate.rows
  }
  func parser(
    _ parser: XMLParser, didStartElement elementName: String, namespaceURI: String?,
    qualifiedName qName: String?, attributes a: [String: String]
  ) {
    if elementName == "HealthData" { health = true }
    guard health, ["Record", "Workout"].contains(elementName),
      ((a["sourceName"] ?? "") + " " + (a["device"] ?? "")).lowercased().contains("huawei"),
      let start = dates.date(from: a["startDate"] ?? ""),
      let end = dates.date(from: a["endDate"] ?? ""), end >= start
    else { return }
    var row = Sample(
      kind: .workout, start: Int(start.timeIntervalSince1970), end: Int(end.timeIntervalSince1970),
      value: 0, imported: true)
    if elementName == "Workout" {
      let types = ["Running": 1, "Walking": 2, "Cycling": 3, "Swimming": 6, "Hiking": 11]
      row.value =
        types[
          (a["workoutActivityType"] ?? "").replacingOccurrences(
            of: "HKWorkoutActivityType", with: "")] ?? 0
    } else {
      if a["type"] == "HKCategoryTypeIdentifierSleepAnalysis" {
        let codes = [
          "HKCategoryValueSleepAnalysisAsleepCore": 1, "HKCategoryValueSleepAnalysisAsleepREM": 2,
          "HKCategoryValueSleepAnalysisAsleepDeep": 3, "HKCategoryValueSleepAnalysisAwake": 4,
          "HKCategoryValueSleepAnalysisAsleepUnspecified": 5,
          "HKCategoryValueSleepAnalysisAsleep": 5,
        ]
        if let stage = codes[a["value"] ?? ""] {
          row.kind = .stages
          row.value = stage
          rows.append(row)
        }
        return
      }
      guard let v = Double(a["value"] ?? ""), v.isFinite, v >= 0, v < 10_000_000 else { return }
      let unit = a["unit"] ?? ""
      var scale = 1.0
      switch a["type"] {
      case "HKQuantityTypeIdentifierStepCount": row.kind = .steps
      case "HKQuantityTypeIdentifierRestingHeartRate": row.kind = .resting
      case "HKQuantityTypeIdentifierHeartRate": row.kind = .pulse
      case "HKQuantityTypeIdentifierOxygenSaturation":
        row.kind = .oxygen
        scale = v <= 1 ? 100 : 1
      case "HKQuantityTypeIdentifierDistanceWalkingRunning":
        guard unit == "km" || unit == "m" else { return }
        row.kind = .distance
        scale = unit == "km" ? 1000 : 1
      case "HKQuantityTypeIdentifierActiveEnergyBurned" where unit == "kcal":
        row.kind = .energy
        scale = 1000
      default: return
      }
      row.value = Int((v * scale).rounded())
    }
    rows.append(row)
  }
}

struct BandAlarm: Identifiable, Equatable, Codable {
  var id: UInt8 = 0
  var hour: UInt8 = 7
  var minute: UInt8 = 0
  var days: UInt8 = 0
  var enabled = true
  var name = "Alarm"
  static func list(_ bytes: Bytes) throws -> [BandAlarm] {
    var output = [BandAlarm]()
    for (tag, item) in try Wire.entries(bytes) where tag == 130 {
      let f = try Wire.fields(item)
      if f[5] == nil && (f[4]?.first ?? 0) == 0 { continue }
      guard let time = f[5], time.count == 2, time[0] < 24, time[1] < 60,
        let n = f[3]?.first, (1...5).contains(n), !output.contains(where: { $0.id == n }),
        let name = String(bytes: f[7] ?? [], encoding: .utf8)
      else { throw BandError.packet }
      output.append(
        BandAlarm(
          id: n, hour: time[0], minute: time[1], days: f[6]?.first ?? 0, enabled: f[4] == [1],
          name: name))
    }
    return output.sorted { $0.id < $1.id }
  }
  static func payload(_ rows: [BandAlarm]) -> Bytes {
    var list = Bytes()
    for alarm in rows {
      var item: Bytes = [
        3, 1, alarm.id, 4, 1, alarm.enabled ? 1 : 0, 5, 2, alarm.hour, alarm.minute, 6, 1,
        alarm.days,
      ]
      item += Wire.tlv(7, Bytes(alarm.name.utf8))
      list += Wire.tlv(130, item)
    }
    return Wire.tlv(129, list.isEmpty ? [130, 3, 3, 1, 1] : list)
  }
}

enum PhoneNotification {
  static func payload(_ title: String, _ body: String, id: UInt16) -> Bytes {
    var texts = Bytes()
    for (type, text) in [(UInt8(3), title), (UInt8(1), body)] where !text.isEmpty {
      texts += Wire.tlv(141, [14, 1, type, 15, 1, 2] + Wire.tlv(16, Bytes(text.utf8)))
    }
    var packet = Wire.tlv(1, Wire.big(id)) + [2, 1, 127, 3, 1, 1]
    packet += Wire.tlv(132, Wire.tlv(140, texts))
    return packet + Wire.tlv(17, Bytes("huawei-band-linux".utf8))
  }
}

struct ConnectionSchedule {
  private(set) var next: Date?
  mutating func takeDue(at now: Date, available: Bool) -> Bool {
    guard available, let due = next, now >= due else { return false }
    next = now.addingTimeInterval(900)
    return true
  }
  mutating func connect(at now: Date) { next = now }
  mutating func disconnect() { next = nil }
}

struct City: Codable, Identifiable {
  static func canReuseLocation(_ fix: Date, now: Date) -> Bool {
    let age = now.timeIntervalSince(fix)
    return age >= 0 && age < 12 * 3600
  }

  static func nearby(latitude: Double, longitude: Double) -> City {
    City(id: -1, name: label("My location", "Konumum"), country: nil, admin1: nil,
         latitude: (latitude * 100).rounded() / 100, longitude: (longitude * 100).rounded() / 100)
  }

  func named(_ names: [String?]) -> City {
    for candidate in names {
      guard let name = candidate?.trimmingCharacters(in: .whitespacesAndNewlines),
            !name.isEmpty, name.utf8.count <= 120 else { continue }
      return City(id: id, name: name, country: nil, admin1: nil,
                  latitude: latitude, longitude: longitude)
    }
    return self
  }

  func matches(_ other: City) -> Bool {
    id == other.id && latitude == other.latitude && longitude == other.longitude
  }

  let id: Int
  let name: String
  let country: String?
  let admin1: String?
  let latitude: Double
  let longitude: Double
  var title: String { [name, admin1, country].compactMap { $0 }.joined(separator: ", ") }
}

struct Forecast: Codable {
  struct Current: Codable {
    let time: UInt32
    let temperature_2m: Double
    let weather_code: Int
    var relative_humidity_2m: Double?
    var apparent_temperature: Double?
    var wind_speed_10m: Double?
    var wind_direction_10m: Double?
  }
  struct Hourly: Codable {
    let time: [UInt32]
    let temperature_2m: [Double]
    let weather_code: [Int]
    var uv_index: [Double?]?
    var precipitation_probability: [Double?]?
  }
  struct Daily: Codable {
    let time: [UInt32]
    var sunrise: [UInt32?]?
    var sunset: [UInt32?]?
    let temperature_2m_min: [Double]
    let temperature_2m_max: [Double]
    let weather_code: [Int]
  }
  struct Air: Codable {
    let pm2_5: Double?
    let european_aqi: Double?
  }
  var air: Air?
  var utc_offset_seconds: Int?
  let current: Current
  let hourly: Hourly
  let daily: Daily
  var valid: Bool {
    let n = daily.time.count
    let m = hourly.time.count
    return n > 0 && n == daily.temperature_2m_min.count && n == daily.temperature_2m_max.count
      && n == daily.weather_code.count && m == hourly.temperature_2m.count
      && m == hourly.weather_code.count
  }
  // Verified against Huawei Health's CN weather icon table (0F/06 bit 2) and global fallback.
  func icon(_ code: Int, cn: Bool = true) -> UInt8 {
    switch code {
    case 0: return 0
    case 1, 2: return 1
    case 3: return 2
    case 45, 48: return 18
    case 51, 53, 55, 61: return 7
    case 56, 57, 66, 67: return 19
    case 63, 81: return 8
    case 65: return cn ? 9 : 8
    case 71, 77: return cn ? 14 : 13
    case 73: return 15
    case 75: return cn ? 16 : 15
    case 80: return 3
    case 82: return cn ? 10 : 8
    case 85, 86: return 13
    case 95: return 4
    case 96, 99: return cn ? 5 : 4
    default: return 99
    }
  }
  func temp(_ t: Double) -> UInt8 { UInt8(bitPattern: Int8(max(-127, min(127, t.rounded())))) }

  private func byte(_ value: Double?, max limit: Double) -> UInt8? {
    guard let value, value.isFinite, value >= 0 else { return nil }
    return UInt8(min(limit, value.rounded()))
  }
  private func value(_ array: [Double?]?, _ i: Int) -> Double? {
    guard let array, array.indices.contains(i) else { return nil }
    return array[i]
  }
  var startHour: UInt32 {
    let local = Int(current.time) + (utc_offset_seconds ?? 0)
    return UInt32(clamping: Int(current.time) - ((local % 3600 + 3600) % 3600))
  }
  var uv: UInt8? {
    for i in hourly.time.indices.filter({ hourly.time[$0] >= startHour }).prefix(24) {
      if let n = byte(value(hourly.uv_index, i), max: 15) { return n }
    }
    return nil
  }
  func packets(
    city: String, basic: Int, extended: Int, sky: Int = 0, capabilities: Bytes = [],
    location: City? = nil, updatedAt: UInt32? = nil
  ) throws -> (Bytes, Bytes) {
    let now = try currentPacket(
      city: city, basic: basic, extended: extended, capabilities: capabilities, updatedAt: updatedAt)
    return (now, try forecastPacket(
      basic: basic, extended: extended, sky: sky, capabilities: capabilities, location: location))
  }

  func currentPacket(
    city: String, basic: Int, extended: Int, capabilities: Bytes, updatedAt: UInt32?
  ) throws -> Bytes {
    guard valid, city.utf8.count <= 120 else { throw BandError.packet }
    func has(_ bit: Int) -> Bool {
      capabilities.indices.contains(bit / 8) && (capabilities[bit / 8] & (1 << (bit % 8))) != 0
    }
    let useCnIcons = extended & 4 != 0
    var now = Bytes()
    var conditions: Bytes = basic & 1 != 0 ? [2, 1, icon(current.weather_code, cn: useCnIcons)] : []
    let kmh = current.wind_speed_10m.flatMap {
      $0.isFinite && $0 >= 0 ? Int(min(500, $0.rounded())) : nil
    }
    if basic & 2 != 0 && (kmh != nil || current.wind_direction_10m != nil) {
      let force =
        [1, 6, 12, 20, 29, 39, 50, 62, 75, 89, 103, 118].firstIndex { (kmh ?? 0) < $0 } ?? 12
      var direction: UInt8 = 0
      if let deg = current.wind_direction_10m, (0...360).contains(deg) {
        let n = Int((deg.rounded() / 45).rounded()) % 8
        direction = n == 0 ? 8 : UInt8(n)
      }
      conditions += [3, 2, direction, UInt8(force)]
    }
    if !conditions.isEmpty { now += Wire.tlv(129, conditions) }
    if basic & 8 != 0 {
      let cur = current.temperature_2m.rounded()
      let low = min(daily.temperature_2m_min[0].rounded(), cur)
      let high = max(daily.temperature_2m_max[0].rounded(), cur)
      now += Wire.tlv(133, [6, 1, temp(low), 7, 1, temp(high)])
    }
    // The iOS Band 10 packet carries wind inside 81 only. Air quality,
    // humidity and apparent temperature stay available on the phone.
    if basic & 16 != 0 { now += Wire.tlv(8, Bytes(city.utf8)) }
    if basic & 32 != 0 { now += [9, 1, temp(current.temperature_2m)] }
    if basic & 64 != 0 { now += [10, 1, 0] }
    if extended & 1 != 0 {
      now += Wire.tlv(12, Wire.big(updatedAt ?? current.time))
      now += Wire.tlv(13, [0, 0, 0, 0])
    }
    if has(47), let uv { now += [15, 1, uv] }
    guard !now.isEmpty else { throw BandError.unsupported }
    return now
  }

  func forecastPacket(
    basic: Int, extended: Int, sky: Int, capabilities: Bytes, location: City?
  ) throws -> Bytes {
    guard valid else { throw BandError.packet }
    // Extended capability bit 192 (byte 24, bit 0) gates hourly rain/UV extras.
    // Band 10 reports bit 192 = false, so 0F/08 sends only 03/04/05 per hour.
    let detailed = capabilities.indices.contains(24) && capabilities[24] & 1 != 0
    let useCnIcons = extended & 4 != 0
    let includeIcons = basic & 1 != 0 || useCnIcons
    var hours = Bytes()
    var days = Bytes()
    let futureHours = hourly.time.indices.filter { hourly.time[$0] > current.time }
    let hourIndices = (futureHours.count >= 24 ? futureHours : hourly.time.indices.filter { hourly.time[$0] >= startHour }).prefix(24)
    for i in hourIndices {
      var h = Wire.tlv(3, Wire.big(hourly.time[i]))
      if includeIcons { h += [4, 1, icon(hourly.weather_code[i], cn: useCnIcons)] }
      if basic & 40 != 0 { h += [5, 1, temp(hourly.temperature_2m[i])] }
      if detailed {
        if let rain = byte(value(hourly.precipitation_probability, i), max: 100) {
          h += [6, 1, rain]
        }
        if let uv = byte(value(hourly.uv_index, i), max: 15) { h += [7, 1, uv] }
      }
      hours += Wire.tlv(130, h)
    }
    func minuteStamp(_ t: UInt32) -> UInt32 { (t / 60) * 60 }
    for i in daily.time.indices.prefix(8) {
      let day = Int(daily.time[i])
      // Huawei Health anchors all eight daily forecast rows to 07:00 local time.
      guard let stamp = UInt32(exactly: day + 7 * 3600) else { throw BandError.packet }
      var d = Wire.tlv(18, Wire.big(stamp))
      if includeIcons { d += [19, 1, icon(daily.weather_code[i], cn: useCnIcons)] }
      if basic & 8 != 0 {
        d += [20, 1, temp(daily.temperature_2m_max[i]), 21, 1, temp(daily.temperature_2m_min[i])]
      }
      if sky & 1 != 0 {
        if let a = daily.sunrise, a.indices.contains(i), let t = a[i], t > 0 {
          d += Wire.tlv(22, Wire.big(minuteStamp(t)))
        }
        if let a = daily.sunset, a.indices.contains(i), let t = a[i], t > 0 {
          d += Wire.tlv(23, Wire.big(minuteStamp(t)))
        }
        if let location {
          let (rise, set) = Lunar.events(day, location)
          if let rise { d += Wire.tlv(26, Wire.big(minuteStamp(rise))) }
          if let set { d += Wire.tlv(27, Wire.big(minuteStamp(set))) }
        }
      }
      if sky & 2 != 0 { d += [30, 1, Lunar.phase(day + 43200)] }
      days += Wire.tlv(145, d)
    }
    return (hours.isEmpty ? [] : Wire.tlv(129, hours)) + Wire.tlv(144, days)
  }
}

// Hourly total sea level, relative to global mean sea level. This includes
// atmospheric effects and is not a nautical tide table.
struct MarineReport: Codable {
  struct Hourly: Codable {
    let time: [Int]
    let sea_level_height_msl: [Double?]
  }
  struct Turn: Equatable {
    let time: Int
    let high: Bool
    let metres: Double
  }

  let latitude: Double
  let longitude: Double
  let hourly: Hourly

  func turns(near city: City, after now: Int, days: Int = 1) -> [Turn] {
    let rad = Double.pi / 180
    let a = pow(sin((latitude - city.latitude) * rad / 2), 2)
      + cos(latitude * rad) * cos(city.latitude * rad)
      * pow(sin((longitude - city.longitude) * rad / 2), 2)
    // Do not substitute a distant offshore cell for an inland city.
    guard (0...1).contains(a), 12742 * asin(sqrt(a)) <= 20 else { return [] }
    let t = hourly.time
    let levels = hourly.sea_level_height_msl
    guard t.count == levels.count, t.count >= 5 else { return [] }
    let span = max(1, days) * 86400
    var result = [Turn]()
    for i in 2..<(t.count - 2) where t[i] >= now && t[i] < now + span {
      // Require two consecutive hours on both sides. Pick the first
      // sample of a flat peak and ignore one-centimetre rounding noise.
      let window = (i-2)...(i+2)
      guard window.allSatisfy({ t[$0] == t[i] + ($0 - i) * 3600 }) else { continue }
      let h = levels[window].compactMap { $0 }
      guard h.count == 5, h.allSatisfy({ $0.isFinite }) else { continue }
      let high = h[2] > h[1] && h[2] >= h[3] && h[2] == h.max()
      let low = h[2] < h[1] && h[2] <= h[3] && h[2] == h.min()
      guard high || low, h.max()! - h.min()! >= 0.0199 else { continue }
      let turn = Turn(time: t[i], high: high, metres: h[2])
      if let previous = result.last, previous.high == high {
        if high ? turn.metres > previous.metres : turn.metres < previous.metres {
          result[result.count - 1] = turn
        }
      } else {
        result.append(turn)
      }
    }
    return result
  }

  // Verified 0F/0B coastal tide TLV:
  // 81 -> 82 -> 84 -> N x 85 { 06:4 BE Unix, 07:1 (1=low,2=high), 08:2 BE Int16 cm } + 03 (<= 60B UTF-8 stationName).
  func tidePacket(station: String, near city: City, from start: Int, days: Int = 8) -> Bytes {
    let points = turns(near: city, after: start, days: days).prefix(40)
    guard !points.isEmpty else { return [0x81, 0] }
    var name = Bytes()
    for scalar in station.unicodeScalars {
      let bytes = scalar.utf8
      guard name.count + bytes.count <= 60 else { break }
      name.append(contentsOf: bytes)
    }
    guard !name.isEmpty else { return [0x81, 0] }
    var entries = Bytes()
    for point in points {
      guard let stamp = UInt32(exactly: point.time) else { continue }
      let cm = Int16(clamping: Int((point.metres * 100).rounded()))
      let height = Wire.big(UInt16(bitPattern: cm))
      let item = Wire.tlv(6, Wire.big(stamp)) + [7, 1, point.high ? 2 : 1] + Wire.tlv(8, height)
      entries += Wire.tlv(0x85, item)
    }
    guard !entries.isEmpty else { return [0x81, 0] }
    let group = Wire.tlv(0x84, entries) + Wire.tlv(3, name)
    return Wire.tlv(0x81, Wire.tlv(0x82, group))
  }
}

// Approximate geocentric elongation using the leading solar and lunar
// longitude terms (Meeus, Astronomical Algorithms, chapters 25 and 47).
enum Lunar {
  private static func elongation(_ time: Double) -> Double {
    let d = time / 86400 - 10957.5
    let rad = Double.pi / 180
    let sun = (357.5291 + 0.98560028 * d) * rad
    let moon = (134.9634 + 13.064993 * d) * rad
    let f = (93.2721 + 13.229350 * d) * rad
    let mean = 297.8502 + 12.19074912 * d
    let twice = 2 * mean * rad
    let solar = 1.9146 * sin(sun) + 0.0200 * sin(2 * sun)
    let lunar = 6.289 * sin(moon) + 1.274 * sin(twice - moon) + 0.658 * sin(twice)
      + 0.214 * sin(2 * moon) - 0.185 * sin(sun) - 0.114 * sin(2 * f)
      + 0.059 * sin(twice - 2 * moon) + 0.057 * sin(twice - sun - moon)
      + 0.053 * sin(twice + moon) + 0.046 * sin(twice - sun)
    let angle = mean + lunar - solar
    return angle - 360 * floor(angle / 360)
  }

  static func details(_ time: Int, offset: Int = 0) -> (illumination: Int, day: Int) {
    let now = Double(time)
    let angle = elongation(now)
    let fraction = (1 - cos(angle * .pi / 180)) / 2
    // The local calendar date containing the last conjunction is day one.
    var start = now - angle / 360 * 29.53058867 * 86400
    for _ in 0..<6 {
      let delta = elongation(start)
      start -= (delta > 180 ? delta - 360 : delta) * 86400 / 12.19
    }
    let today = floor((now + Double(offset)) / 86400)
    let first = floor((start + Double(offset)) / 86400)
    return (Int((fraction * 100).rounded()), min(30, max(1, 1 + Int(today - first))))
  }

  static func phase(_ time: Int) -> UInt8 {
    let degrees = Int(elongation(Double(time)).rounded())
    return UInt8(
      [6, 83, 96, 173, 186, 263, 276, 353].firstIndex { degrees <= $0 }.map { $0 + 1 } ?? 1)
  }
  static func events(_ day: Int, _ city: City) -> (UInt32?, UInt32?) {
    let rad = Double.pi / 180
    let lat = city.latitude * rad
    func altitude(_ time: Int) -> Double {
      let d = Double(time) / 86400 - 10957.5
      let m = (134.963 + 13.064993 * d) * rad
      let f = (93.272 + 13.229350 * d) * rad
      let lon = (218.316 + 13.176396 * d + 6.289 * sin(m)) * rad
      let b = 5.128 * rad * sin(f)
      let eps = (23.4397 - 0.0000004 * d) * rad
      let ra = atan2(sin(lon) * cos(eps) - tan(b) * sin(eps), cos(lon))
      let dec = asin(sin(b) * cos(eps) + cos(b) * sin(eps) * sin(lon))
      let hour = (280.46061837 + 360.98564736629 * d + city.longitude) * rad - ra
      let a = sin(lat) * sin(dec) + cos(lat) * cos(dec) * cos(hour)
      return asin(min(1, max(-1, a))) / rad - 0.125
    }
    func firstCrossing(from start: Int, rising: Bool) -> UInt32? {
      var previous = altitude(start)
      for i in 1...96 {
        let t = start + 900 * i
        let a = altitude(t)
        if (previous < 0) != (a < 0) && (a >= 0) == rising {
          return UInt32(exactly: t - 900 + Int((-previous / (a - previous) * 900).rounded()))
        }
        previous = a
      }
      return nil
    }
    // Huawei Health pairs each day's moonrise with the following moonset
    // (0 < set - rise < 24h), even when moonset falls on the next local date.
    let rise = firstCrossing(from: day, rising: true)
    let set = firstCrossing(from: rise.map(Int.init) ?? day, rising: false)
    return (rise, set)
  }
}
struct LiveReading {
  var intervals = [Int]()
  mutating func append(_ f: Fields) throws {
    guard f[127] == nil || Wire.integer(f[127]) == 100000 else { throw BandError.unsupported }
    for (tag, entry) in try Wire.entries(f[130] ?? []) where tag == 131 {
      let beat = try Wire.fields(entry)
      if let rr = Wire.integer(beat[4]), (250...3000).contains(rr), (Wire.integer(beat[5]) ?? 0) > 0
      {
        intervals.append(rr)
      }
    }
  }
  func stressMetrics() -> (score: Int, meanRR: Float)? {
    guard intervals.count >= 40, intervals.reduce(0, +) >= 35000 else { return nil }
    let median = intervals.sorted()[intervals.count / 2]
    let kept = intervals.filter { (median * 3 + 3) / 4 <= $0 && $0 <= median * 5 / 4 }
    guard kept.count >= 20 else { return nil }
    let meanRR = Double(kept.reduce(0, +)) / Double(kept.count)
    let bpm = Int((60000.0 / meanRR).rounded())
    guard (30...220).contains(bpm) else { return nil }
    let sum = zip(kept, kept.dropFirst()).reduce(0) { $0 + ($1.1 - $1.0) * ($1.1 - $1.0) }
    let rmssd = sqrt(Double(sum) / Double(kept.count - 1))
    let score = max(1, min(99, Int((125 - 24 * log(max(5, rmssd))).rounded())))
    return (score, Float(meanRR))
  }
  func result(stress: Bool) -> Int? {
    if stress { return stressMetrics()?.score }
    guard intervals.count >= 20, intervals.reduce(0, +) >= 12000 else { return nil }
    let median = intervals.sorted()[intervals.count / 2]
    let kept = intervals.filter { (median * 3 + 3) / 4 <= $0 && $0 <= median * 5 / 4 }
    guard kept.count >= 8 else { return nil }
    let bpm = Int((60000.0 * Double(kept.count) / Double(kept.reduce(0, +))).rounded())
    guard (30...220).contains(bpm) else { return nil }
    return bpm
  }
}

struct BandProfile: Codable, Equatable {
  static let localAccount = "profile.default"
  static func account(_ id: String) -> String { "profile." + id }
  var height: UInt8 = 170
  var weight: UInt8 = 70
  var birth: Date = Date()
  var gender: UInt8 = 0
  static func pairing(height: String, weight: String, birth: Date, gender: UInt8, now: Date = Date()) -> BandProfile? {
    guard let h = UInt8(height), (100...230).contains(h),
      let w = UInt8(weight), (30...200).contains(w), [1, 2].contains(gender) else { return nil }
    let profile = BandProfile(height: h, weight: w, birth: birth, gender: gender)
    guard let data = try? profile.packet(now: now), data[8] >= 5 else { return nil }
    return profile
  }
  func packet(now: Date = Date(), capabilities: Bytes = []) throws -> Bytes {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = .current
    let components = calendar.dateComponents([.year, .month, .day], from: birth)
    guard let age = calendar.dateComponents([.year], from: calendar.startOfDay(for: birth), to: calendar.startOfDay(for: now)).year,
      (1...120).contains(age), let y = components.year, let m = components.month,
      let d = components.day
    else { throw BandError.packet }
    var bytes: Bytes = [1, 1, height, 2, 1, weight, 3, 1, UInt8(age)]
    bytes += Wire.tlv(4, Wire.big(UInt32(y * 65536 + m * 256 + d)))
    if gender != 0 { bytes += [5, 1, gender] }
    bytes += [
      6, 1, UInt8((Float(height) * 0.42).rounded()), 7, 1, UInt8((Float(height) * 0.83).rounded()),
    ]
    // Huawei extended capability 0xB3 adds hundredths of a kg alongside whole kg.
    if capabilities.indices.contains(0xB3 / 8), capabilities[0xB3 / 8] & 0x08 != 0 {
      bytes += Wire.tlv(0x0B, Wire.big(UInt32(weight) * 100))
    }
    return bytes
  }
}

struct Zones: Codable {
  var limits: Bytes = [95, 114, 133, 152, 171, 190]
  var warning = true
  var threshold: UInt8 = 180
  static let defaultRestHR: UInt8 = 60

  static func forAge(_ age: Int) -> Zones {
    let clampedAge = min(max(age, 5), 120)
    let maxHR = UInt8(min(max(220 - clampedAge, 100), 220))
    func pct(_ p: Int) -> UInt8 { UInt8((Int(maxHR) * p + 50) / 100) }
    return Zones(
      limits: [pct(50), pct(60), pct(70), pct(80), pct(90), maxHR],
      warning: true,
      threshold: maxHR)
  }

  static func supportsP2PTrack(_ capabilities: Bytes) -> Bool {
    capabilities.indices.contains(6) && (capabilities[6] & 0x40) != 0
  }

  static func saved(for id: String?) -> Zones? {
    guard let id, let data = UserDefaults.standard.data(forKey: "zones." + id),
      let config = try? JSONDecoder().decode(Zones.self, from: data), config.valid
    else { return nil }
    return config
  }

  static func isCustom(for id: String?) -> Bool {
    guard let id else { return false }
    return UserDefaults.standard.bool(forKey: "zonesCustom." + id)
  }

  @MainActor static func ageFromProfile(for id: String?) -> Int? {
    let profile = id.flatMap {
      try? BandProfile.loadPreferred(
        for: $0, fallbackID: UserDefaults.standard.string(forKey: "band"))
    } ?? (try? BandProfile.loadLocal())
    guard let profile else { return nil }
    let cal = Calendar(identifier: .gregorian)
    let years = cal.dateComponents(
      [.year], from: cal.startOfDay(for: profile.birth), to: cal.startOfDay(for: Date())
    ).year
    guard let years, (5...120).contains(years) else { return nil }
    return years
  }

  @MainActor static func effective(for id: String?) -> Zones {
    if isCustom(for: id), let saved = saved(for: id) { return saved }
    if let age = ageFromProfile(for: id) { return forAge(age) }
    return Zones()
  }

  var valid: Bool {
    limits.count == 6 && limits[0] >= 40 && limits[5] <= 220
      && zip(limits, limits.dropFirst()).allSatisfy { $0 < $1 } && (100...220).contains(threshold)
  }

  private static func hrrThresholds(maxHR: UInt8, restHR: UInt8) -> (UInt8, [UInt8]) {
    let rest = min(restHR, maxHR > 10 ? maxHR - 10 : 0)
    let reserve = Int(maxHR) - Int(rest)
    func pct(_ p: Int) -> UInt8 { UInt8(min(219, Int(rest) + (reserve * p + 50) / 100)) }
    return (rest, [pct(59), pct(74), pct(84), pct(88), pct(95)])
  }

  private static func lthrThresholds(maxHR: UInt8, restHR: UInt8) -> (UInt8, [UInt8]) {
    let rest = min(restHR, maxHR > 10 ? maxHR - 10 : 0)
    let reserve = Int(maxHR) - Int(rest)
    let lthr = min(219, Int(rest) + (reserve * 85 + 50) / 100)
    func pct(_ p: Int) -> UInt8 { UInt8(min(219, (lthr * p + 50) / 100)) }
    return (UInt8(lthr), [pct(102), pct(97), pct(89), pct(80), pct(67)])
  }

  private func sportShifted(_ correction: UInt8) -> [UInt8] {
    var out = [UInt8]()
    for (i, v) in limits.enumerated() {
      let shifted = v > correction ? v - correction : 0
      let floorVal: UInt8 = i == 0 ? 40 : out[i - 1] + 1
      let ceilingVal: UInt8 = i == 5 ? 220 : 219
      out.append(min(ceilingVal, max(floorVal, shifted)))
    }
    return out
  }

  func payload(extended: Bool) throws -> Bytes {
    guard valid else { throw BandError.packet }
    var f: Bytes = [8, 1, warning ? 1 : 0, 9, 1, threshold]
    for (i, n) in limits.enumerated() { f += [UInt8(i + 2), 1, n] }
    f += [11, 1, limits[5]]
    if extended {
      let (rest, hrr) = Self.hrrThresholds(maxHR: limits[5], restHR: Self.defaultRestHR)
      for (i, n) in hrr.enumerated() { f += [UInt8(0x0d + i), 1, n] }
      f += [10, 1, 0, 12, 1, rest]
    }
    return Wire.tlv(129, f)
  }

  func p2pTrackData(messageID: UInt32 = 1) throws -> Bytes {
    guard valid else { throw BandError.packet }
    var tlv = Bytes()
    let warnEn: UInt8 = warning ? 1 : 0
    for (i, n) in limits.enumerated() { tlv += [UInt8(i + 2), 1, n] }
    tlv += [0x08, 1, warnEn, 0x09, 1, threshold, 0x0a, 1, 0, 0x0b, 1, limits[5]]
    let (rest, hrr) = Self.hrrThresholds(maxHR: limits[5], restHR: Self.defaultRestHR)
    tlv += [0x0c, 1, rest]
    for (i, n) in hrr.enumerated() { tlv += [UInt8(0x0d + i), 1, n] }
    let (lthr, lthrZones) = Self.lthrThresholds(maxHR: limits[5], restHR: Self.defaultRestHR)
    tlv += [0x3f, 1, lthr]
    for (i, n) in lthrZones.enumerated() { tlv += [UInt8(0x40 + i), 1, n] }
    for (correction, base) in [(UInt8(6), UInt8(0x12)), (UInt8(10), UInt8(0x21)), (UInt8(5), UInt8(0x30))] {
      let shifted = sportShifted(correction)
      let (sRest, sHrr) = Self.hrrThresholds(maxHR: shifted[5], restHR: Self.defaultRestHR)
      tlv += [base, 1, warnEn, base + 1, 1, 0, base + 2, 1, threshold]
      for (i, n) in shifted.enumerated() { tlv += [base + 3 + UInt8(i), 1, n] }
      tlv += [base + 9, 1, sRest]
      for (i, n) in sHrr.enumerated() { tlv += [base + 10 + UInt8(i), 1, n] }
    }
    func le32(_ v: UInt32) -> Bytes {
      [UInt8(v & 0xff), UInt8((v >> 8) & 0xff), UInt8((v >> 16) & 0xff), UInt8((v >> 24) & 0xff)]
    }
    let total = UInt32(36 + tlv.count)
    return le32(2) + le32(1) + le32(total) + le32(0) + le32(messageID) + Bytes(repeating: 0, count: 16) + tlv
  }

  func p2pTrackPayload(seq: UInt16 = 1) throws -> Bytes {
    let data = try p2pTrackData(messageID: UInt32(seq))
    return [1, 1, 2, 2, 2, UInt8(seq >> 8), UInt8(seq & 0xff)]
      + Wire.tlv(3, Bytes("hw.unitedevice.track".utf8))
      + Wire.tlv(4, Bytes("hw.watch.health.p2p".utf8))
      + Wire.tlv(5, Bytes("UniteDeviceManagement".utf8))
      + Wire.tlv(6, Bytes("SystemApp".utf8))
      + Wire.tlv(7, data)
  }
}

enum Find {
  static func payload(_ start: Bool) -> Bytes {
    let names =
      Wire.tlv(1, Bytes("hw.unitedevice.finddevice".utf8)) + Wire.tlv(2, Bytes("findDevice".utf8))
    let item = Wire.tlv(5, Wire.big(UInt32(900_100_002))) + [6, 1, start ? 2 : 1]
    return names + Wire.tlv(131, Wire.tlv(132, item))
  }

  static func phone(_ service: UInt8, _ f: Fields) -> Bool? {
    if service == 11 { return f[1] == [1] ? true : (f[1] == [0] || f[1] == [2]) ? false : nil }
    guard service == 55,
      [1, 2].contains(where: {
        String(decoding: f[$0] ?? [], as: UTF8.self).lowercased().contains("findphone")
      })
    else { return nil }
    if let list = try? Wire.fields(f[131] ?? []), let item = try? Wire.fields(list[132] ?? []),
      let action = item[6]?.first
    {
      return action == 2
    }
    return true
  }
}

enum Emotions {
  static let service = Bytes("hw.watch.health.filesync".utf8)
  static let source = Bytes("hw.unitedevice.datadictionarysync".utf8)
  static func page(_ data: Bytes) throws -> ([Sample], UInt64) {
    guard data.first == 1 else { throw BandError.packet }
    let body = Array(data.dropFirst())
    let fields = try Wire.fields(body)
    guard fields[1] == [1], Wire.integer(fields[2]) == 500031 else { throw BandError.packet }
    func unsigned(_ bytes: Bytes?) -> UInt64? {
      guard let bytes, !bytes.isEmpty, bytes.count <= 8 else { return nil }
      return bytes.reduce(0) { $0 << 8 | UInt64($1) }
    }
    var newest: UInt64 = 0
    var rows = [Sample]()
    for (tag, group) in try Wire.entries(body) where tag == 131 {
      for (t, item) in try Wire.entries(group) where t == 132 {
        let f = try Wire.fields(item)
        guard let start = unsigned(f[5]), start > 0 else { continue }
        let end = max(start, unsigned(f[6]) ?? start)
        newest = max(newest, end, unsigned(f[12]) ?? 0)
        for (key, values) in try Wire.entries(item) where key == 135 {
          for (i, v) in try Wire.entries(values) where i == 136 {
            let dict = try Wire.fields(v)
            guard unsigned(dict[9]) == 500_031_195, let bytes = dict[10] ?? dict[11],
              let raw = unsigned(bytes)
            else { continue }
            let value = bytes.count == 8 ? Double(bitPattern: raw) : Double(raw)
            guard value.isFinite, value >= 1, value <= 255 else { continue }
            rows.append(
              Sample(
                kind: .emotion, start: Int(start / 1000), end: Int(end / 1000),
                value: Int(value.rounded())))
          }
        }
      }
    }
    return (rows, newest)
  }
}

extension Sample {
  var workoutSeconds: Int {
    [details[18], details[9]].compactMap { $0 }.first { $0 > 0 } ?? max(0, end - start)
  }

  // Active duration may exclude pauses. Use wall time for all sensor streams.
  var workoutWindow: Range<Int> {
    start..<(end > start ? end : start + workoutSeconds)
  }

  func workoutReadings(_ samples: [Sample]) -> [Sample] {
    let window = workoutWindow
    return samples.filter { $0.imported == imported && window.contains($0.start) }
  }

  static func minutes(_ readings: [Sample], kind: Metric) -> [Sample] {
    let groups = Dictionary(grouping: readings.filter { $0.kind == kind }) { $0.start / 60 }
    return groups.map { minute, rows in
      let value = Double(rows.reduce(0) { $0 + $1.value }) / (kind.cumulative ? 1 : Double(rows.count))
      return Sample(
        kind: kind, start: minute * 60, end: minute * 60 + 60, value: Int(value.rounded()))
    }.sorted { $0.start < $1.start }
  }
  static func zoneTimes(_ minutes: [Sample], workout: Sample, limits: Bytes) -> [Int] {
    var zones = [Int](repeating: 0, count: 5)
    for point in minutes {
      if let i = limits.prefix(5).lastIndex(where: { Int($0) <= point.value }) {
        zones[i] += max(0, min(point.end, workout.workoutWindow.upperBound) - max(point.start, workout.start))
      }
    }
    return zones
  }
}

struct BandSnapshot: Codable {
  var date = Date()
  var alarms: [BandAlarm]
  var face: String?
  var faceTitle: String?
  var switches: [String: Bool]
  var goal: Int?
  var zones: Zones?
  func addingMissing(to current: [BandAlarm]) throws -> [BandAlarm] {
    var rows = current
    for var alarm in alarms {
      guard
        !rows.contains(where: {
          $0.hour == alarm.hour && $0.minute == alarm.minute && $0.days == alarm.days
        })
      else { continue }
      guard let id = (UInt8(1)...5).first(where: { i in !rows.contains { $0.id == i } }) else {
        throw BandError.unsupported
      }
      alarm.id = id
      rows.append(alarm)
    }
    return rows.sorted { $0.id < $1.id }
  }
}

extension Sample {
  // Never substitute a moving pulse or sleep average for a resting pulse.
  static func latest(_ kind: Metric, rows: [Sample], now: Date) -> Sample? {
    guard [.pulse, .resting, .stress, .oxygen, .emotion].contains(kind) else { return nil }
    let end = Int(now.timeIntervalSince1970)
    let recent: (Sample) -> Bool = {
      $0.kind == kind && $0.start <= end && $0.start >= end - 7 * 86400
    }
    return rows.last { recent($0) && !$0.imported }
      ?? (kind == .resting ? rows.last(where: recent) : nil)
  }
}

@MainActor extension BandProfile {
  func save(for id: String) throws {
    let data = try JSONEncoder().encode(self)
    try PrivateItem.save(data, account: Self.account(id))
    try PrivateItem.save(data, account: Self.localAccount)
  }

  func saveLocal() throws {
    try PrivateItem.save(JSONEncoder().encode(self), account: Self.localAccount)
  }

  static func load(for id: String) throws -> BandProfile? {
    guard let data = try PrivateItem.read(account(id)) else { return nil }
    return try JSONDecoder().decode(Self.self, from: data)
  }

  static func loadLocal() throws -> BandProfile? {
    guard let data = try PrivateItem.read(localAccount) else { return nil }
    return try JSONDecoder().decode(Self.self, from: data)
  }

  static func loadPreferred(for id: String? = nil, fallbackID: String? = nil) throws -> BandProfile? {
    if let id, let saved = try load(for: id) { return saved }
    if let shared = try loadLocal() { return shared }
    if let fallbackID, fallbackID != id, let legacy = try load(for: fallbackID) { return legacy }
    return nil
  }
}

enum HealthFile: String {
  case json, csv

  // Bound the input before JSON, CSV or base64 decoding. A file provider can
  // return short reads or change its size after selection.
  static let transferLimit = 128 * 1024 * 1024
  static func read(_ url: URL, limit: Int = transferLimit) throws -> Data {
    let file = try FileHandle(forReadingFrom: url)
    defer { try? file.close() }
    var data = Data()
    while let chunk = try file.read(upToCount: min(65_536, limit - data.count + 1)), !chunk.isEmpty {
      guard chunk.count <= limit - data.count else { throw BandError.packet }
      data.append(chunk)
    }
    guard !data.isEmpty else { throw BandError.packet }
    return data
  }

  private static let columns = "metric,start_unix,end_unix,value,imported"
  private static let marker = "openband10_encrypted_v1"

  private func key(_ password: String, salt: Data) throws -> SymmetricKey {
    guard !password.isEmpty, salt.count == 16 else { throw BandError.authentication }
    let bytes = Array(password.precomposedStringWithCanonicalMapping.utf8)
    #if canImport(CommonCrypto)
      var output = [UInt8](repeating: 0, count: 32)
      let status = CCKeyDerivationPBKDF(
        CCPBKDFAlgorithm(kCCPBKDF2), bytes.map { Int8(bitPattern: $0) }, bytes.count,
        Array(salt), salt.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), 600_000, &output, 32)
      guard status == kCCSuccess else { throw BandError.authentication }
      return SymmetricKey(data: output)
    #else
      return try KDF.Insecure.PBKDF2.deriveKey(from: bytes, salt: salt, using: .sha256,
        outputByteCount: 32, rounds: 600_000)
    #endif
  }

  func encode(_ rows: [Sample], password: String? = nil) throws -> Data {
    let plain: Data
    switch self {
    case .json: plain = try JSONEncoder().encode(rows)
    case .csv:
      var text = Self.columns + ",details_base64,estimated\n"
      for row in rows {
        let details = row.details.isEmpty ? "" : try JSONEncoder().encode(row.details).base64EncodedString()
        text += "\(row.kind.rawValue),\(row.start),\(row.end),\(row.value),\(row.imported),\(details),\(row.estimated?.description ?? "")\n"
      }
      plain = Data(text.utf8)
    }
    guard let password else { return plain }
    let salt = SymmetricKey(size: .bits128).withUnsafeBytes { Data($0) }
    let box = try AES.GCM.seal(plain, using: key(password, salt: salt), authenticating: Data(rawValue.utf8))
    guard let sealed = box.combined else { throw BandError.authentication }
    let payload = (salt + sealed).base64EncodedString()
    if self == .json { return try JSONEncoder().encode([Self.marker: payload]) }
    return Data((Self.marker + "\n" + payload + "\n").utf8)
  }

  func encryptedPayload(_ data: Data) throws -> Data? {
    let payload: String
    switch self {
    case .json:
      guard data.first(where: { ![9, 10, 13, 32].contains($0) }) == 123 else { return nil }
      guard let value = try JSONDecoder().decode([String: String].self, from: data)[Self.marker]
      else { throw BandError.packet }
      payload = value
    case .csv:
      guard data.starts(with: Self.marker.utf8) else { return nil }
      let lines = String(decoding: data, as: UTF8.self).split(whereSeparator: \.isNewline)
      guard lines.count == 2, lines[0] == Self.marker else { throw BandError.packet }
      payload = String(lines[1])
    }
    guard let bytes = Data(base64Encoded: payload), bytes.count >= 44 else { throw BandError.packet }
    return bytes
  }

  func decode(_ data: Data, password: String? = nil) throws -> [Sample] {
    let plain: Data
    if let payload = try encryptedPayload(data) {
      guard let password else { throw BandError.authentication }
      plain = try AES.GCM.open(AES.GCM.SealedBox(combined: payload.dropFirst(16)),
        using: key(password, salt: payload.prefix(16)), authenticating: Data(rawValue.utf8))
    } else {
      plain = data
    }
    let rows: [Sample]
    switch self {
    case .json: rows = try JSONDecoder().decode([Sample].self, from: plain)
    case .csv:
      let lines = String(decoding: plain, as: UTF8.self).split(whereSeparator: \.isNewline)
      guard let header = lines.first else { throw BandError.packet }
      let legacy = header == Self.columns
      guard legacy || header == Self.columns + ",details_base64,estimated" else { throw BandError.packet }
      rows = try lines.dropFirst().map { line in
        let fields = line.split(separator: ",", omittingEmptySubsequences: false).map(String.init)
        guard fields.count == (legacy ? 5 : 7), let kind = Metric(rawValue: fields[0]),
          let start = Int(fields[1]), let end = Int(fields[2]), let value = Int(fields[3]),
          let imported = Bool(fields[4]) else { throw BandError.packet }
        var row = Sample(kind: kind, start: start, end: end, value: value, imported: imported)
        if !legacy {
          if !fields[5].isEmpty {
            guard let bytes = Data(base64Encoded: fields[5]) else { throw BandError.packet }
            row.details = try JSONDecoder().decode([Int: Int].self, from: bytes)
          }
          if !fields[6].isEmpty {
            guard let estimated = Bool(fields[6]) else { throw BandError.packet }
            row.estimated = estimated
          }
        }
        return row
      }
    }
    guard rows.allSatisfy({ row in
      (0...253402300799).contains(row.start) && (row.start...253402300799).contains(row.end)
        && Int32(exactly: row.value) != nil && row.details.values.allSatisfy { Int32(exactly: $0) != nil }
    }) else { throw BandError.packet }
    return rows
  }
}

struct BatteryLevel: Equatable {
  enum Tone: Equatable { case critical, low, normal }

  let percent: UInt8

  init(_ raw: UInt8) {
    self.percent = min(raw, 100)
  }

  var fraction: Double {
    Double(percent) / 100.0
  }

  var tone: Tone {
    if percent <= 15 { return .critical }
    if percent <= 35 { return .low }
    return .normal
  }

  func fillWidth(maxWidth: Double = 21.0, minimum: Double = 2.0) -> Double {
    guard percent > 0, maxWidth > 0 else { return 0 }
    return min(maxWidth, max(minimum, maxWidth * fraction))
  }
}

enum AIExportRange: String, CaseIterable, Identifiable {
  case day1 = "1d"
  case days7 = "7d"
  case days30 = "30d"
  case days90 = "90d"
  case all = "all"

  var id: String { rawValue }

  var days: Int? {
    switch self {
    case .day1: return 1
    case .days7: return 7
    case .days30: return 30
    case .days90: return 90
    case .all: return nil
    }
  }

  func title(turkish: Bool) -> String {
    switch (self, turkish) {
    case (.day1, false): return "1 day"
    case (.day1, true): return "1 gün"
    case (.days7, false): return "7 days"
    case (.days7, true): return "7 gün"
    case (.days30, false): return "30 days"
    case (.days30, true): return "30 gün"
    case (.days90, false): return "90 days"
    case (.days90, true): return "90 gün"
    case (.all, false): return "All data"
    case (.all, true): return "Tüm veriler"
    }
  }

  func filename(now: Date = Date(), calendar: Calendar = .current) -> String {
    let c = calendar.dateComponents([.year, .month, .day], from: now)
    let stamp = String(format: "%04d-%02d-%02d", c.year ?? 2026, c.month ?? 1, c.day ?? 1)
    return "health-ai-\(rawValue)-\(stamp).md"
  }
}

struct AIUserContext: Equatable {
  var ageYears: Int?
  var heightCm: Int?
  var weightKg: Int?
  var gender: String?  // "male" or "female"
  var stepGoal: Int?

  var isEmpty: Bool {
    ageYears == nil && heightCm == nil && weightKg == nil && gender == nil && stepGoal == nil
  }

  static func from(profile: BandProfile?, stepGoal: Int?, now: Date = Date(), calendar: Calendar = .current) -> AIUserContext {
    var ctx = AIUserContext()
    if let p = profile {
      if (100...230).contains(p.height) { ctx.heightCm = Int(p.height) }
      if (30...200).contains(p.weight) { ctx.weightKg = Int(p.weight) }
      if let age = calendar.dateComponents([.year], from: calendar.startOfDay(for: p.birth), to: calendar.startOfDay(for: now)).year,
        (5...120).contains(age)
      {
        ctx.ageYears = age
      }
      if p.gender == 1 { ctx.gender = "male" }
      else if p.gender == 2 { ctx.gender = "female" }
    }
    if let g = stepGoal, g > 0 { ctx.stepGoal = g }
    return ctx
  }
}

struct AIHealthReport: Equatable {
  let markdown: String
  let days: Int
  let workouts: Int
  let bytes: Int
  let truncated: Bool

  var data: Data { Data(markdown.utf8) }
}

enum AIHealthExport {
  /// Hard ceiling well below 1 MB (1,000,000 bytes) so AI chat upload limits never reject the file.
  static let maxBytes = 900_000

  private struct Stats {
    var min = 0.0
    var max = 0.0
    var sum = 0.0
    var count = 0
    mutating func add(_ v: Double) {
      guard v.isFinite else { return }
      if count == 0 {
        min = v
        max = v
      } else {
        if v < min { min = v }
        if v > max { max = v }
      }
      sum += v
      count += 1
    }
    var avg: Double? { count > 0 ? sum / Double(count) : nil }
  }

  private struct DayBucket {
    var steps = 0
    var hasSteps = false
    var calories = 0.0
    var hasCalories = false
    var estimatedEnergy = false
    var distanceMeters = 0.0
    var hasDistance = false
    var hr = Stats()
    var restingHR = Stats()
    var spo2 = Stats()
    var stress = Stats()
    var emotions: [String: Int] = [:]
    var workouts = 0
    var sleepSeconds = 0
    // 0: Light, 1: Deep, 2: REM, 3: Awake, 4: Nap
    var stages = [0, 0, 0, 0, 0]
    var sleepBed: Int?
    var sleepWake: Int?
    var sleepScore: Int?
    var sleepEfficiency: Int?
    var sleepLatency: Int?
    var sleepWakes: Int?
    var sleepHR: Int?
    var sleepHRV: Int?
    var sleepHRVMin: Int?
    var sleepHRVMax: Int?
    var sleepSpO2: Int?
    var sleepBreath: Int?

    var hasAny: Bool {
      hasSteps || hasCalories || hasDistance || hr.count > 0 || restingHR.count > 0
        || spo2.count > 0 || stress.count > 0 || !emotions.isEmpty || workouts > 0
        || sleepSeconds > 0 || sleepScore != nil || sleepHRV != nil
    }
  }

  private struct HourBucket {
    var steps = 0
    var calories = 0.0
    var hr = Stats()
    var spo2 = Stats()
    var stress = Stats()
    var hasAny: Bool {
      steps > 0 || calories > 0 || hr.count > 0 || spo2.count > 0 || stress.count > 0
    }
  }

  private static func pick(_ turkish: Bool, _ en: String, _ tr: String) -> String {
    turkish ? tr : en
  }

  private static func formatDuration(_ seconds: Int, turkish: Bool) -> String {
    let mins = (max(0, seconds) + 30) / 60
    let h = mins / 60
    let m = mins % 60
    if turkish {
      return h > 0 ? String(format: "%d sa %02d dk", h, m) : "\(m) dk"
    }
    return h > 0 ? String(format: "%dh %02dm", h, m) : "\(m)m"
  }

  private static func dayKey(_ date: Date, calendar: Calendar) -> String {
    let c = calendar.dateComponents([.year, .month, .day], from: date)
    return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
  }

  private static func hhmm(_ ts: Int, calendar: Calendar) -> String {
    let c = calendar.dateComponents([.hour, .minute], from: Date(timeIntervalSince1970: Double(ts)))
    return String(format: "%02d:%02d", c.hour ?? 0, c.minute ?? 0)
  }

  private static func dateTime(_ ts: Int, calendar: Calendar) -> String {
    let d = Date(timeIntervalSince1970: Double(ts))
    let c = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: d)
    return String(format: "%04d-%02d-%02d %02d:%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0, c.hour ?? 0, c.minute ?? 0)
  }

  private static func emotionText(_ value: Int, turkish: Bool) -> String {
    switch value {
    case 1: return pick(turkish, "Unpleasant", "Olumsuz")
    case 2: return pick(turkish, "Calm", "Sakin")
    case 3: return pick(turkish, "Pleasant", "Olumlu")
    default: return "#\(value)"
    }
  }

  private static func workoutTitle(_ code: Int, turkish: Bool) -> String {
    switch code {
    case 1: return pick(turkish, "Outdoor run", "Açık alan koşusu")
    case 2: return pick(turkish, "Walk", "Yürüyüş")
    case 3: return pick(turkish, "Cycling", "Bisiklet")
    case 4: return pick(turkish, "Treadmill", "Koşu bandı")
    case 5: return pick(turkish, "Indoor cycling", "İç mekan bisikleti")
    case 6: return pick(turkish, "Pool swim", "Havuz yüzmesi")
    case 7: return pick(turkish, "Open water", "Açık su")
    case 11: return pick(turkish, "Hike", "Doğa yürüyüşü")
    case 16: return pick(turkish, "Free training", "Serbest antrenman")
    case 20: return pick(turkish, "Elliptical", "Eliptik")
    case 21: return pick(turkish, "Rowing", "Kürek")
    default: return pick(turkish, "Workout", "Antrenman")
    }
  }

  private static func stageIndex(_ row: Sample) -> Int? {
    switch (row.kind, row.value) {
    case (.sleep, 6), (.stages, 1): return 0  // Light
    case (.sleep, 7), (.stages, 3): return 1  // Deep
    case (.stages, 2): return 2  // REM
    case (.stages, 4): return 3  // Awake
    case (.stages, 5): return 4  // Nap
    default: return nil
    }
  }

  static func build(
    rows: [Sample],
    range: AIExportRange,
    context: AIUserContext = AIUserContext(),
    now: Date = Date(),
    turkish: Bool,
    calendar: Calendar = .current
  ) -> AIHealthReport {
    let todayStart = calendar.startOfDay(for: now)
    let latestDate = rows.map(\.date).max() ?? now
    let latestDayStart = calendar.startOfDay(for: latestDate)
    let anchorStart = min(todayStart, latestDayStart)
    let startBound: Date? = range.days.flatMap { n in
      calendar.date(byAdding: .day, value: -(n - 1), to: anchorStart)
    }
    let anchorEnd = calendar.date(byAdding: .day, value: 1, to: anchorStart) ?? now

    func inRange(_ dayStart: Date) -> Bool {
      if let s = startBound {
        return dayStart >= s && dayStart < anchorEnd
      }
      return true
    }

    // Track native days so imported copies do not double-count.
    var nativeDays = Set<String>()
    for row in rows where !row.imported {
      let ds = calendar.startOfDay(for: row.date)
      if inRange(ds) {
        nativeDays.insert(dayKey(ds, calendar: calendar))
      }
    }

    var dayDates: [String: Date] = [:]
    var buckets: [String: DayBucket] = [:]
    var workouts: [Sample] = []
    var hourly = Array(repeating: HourBucket(), count: 24)
    let anchorKey = dayKey(anchorStart, calendar: calendar)

    for row in rows {
      let ds = calendar.startOfDay(for: row.date)
      guard inRange(ds) else { continue }
      let key = dayKey(ds, calendar: calendar)
      if row.imported && nativeDays.contains(key) { continue }
      dayDates[key] = ds
      var b = buckets[key] ?? DayBucket()
      let hour = calendar.component(.hour, from: row.date)
      let isSingleDayTarget = (range == .day1 && key == anchorKey)

      switch row.kind {
      case .steps:
        if row.value >= 0 {
          b.steps += row.value
          b.hasSteps = true
          if isSingleDayTarget, (0..<24).contains(hour) { hourly[hour].steps += row.value }
        }
      case .energy:
        if row.value >= 0 {
          let kcal = Double(row.value) / 1000.0
          b.calories += kcal
          b.hasCalories = true
          if row.estimated == true { b.estimatedEnergy = true }
          if isSingleDayTarget, (0..<24).contains(hour) { hourly[hour].calories += kcal }
        }
      case .distance:
        if row.value >= 0 {
          b.distanceMeters += Double(row.value)
          b.hasDistance = true
        }
      case .pulse:
        if (20...250).contains(row.value) {
          b.hr.add(Double(row.value))
          if isSingleDayTarget, (0..<24).contains(hour) { hourly[hour].hr.add(Double(row.value)) }
        }
      case .resting:
        if (20...250).contains(row.value) { b.restingHR.add(Double(row.value)) }
      case .oxygen:
        if (1...100).contains(row.value) {
          b.spo2.add(Double(row.value))
          if isSingleDayTarget, (0..<24).contains(hour) { hourly[hour].spo2.add(Double(row.value)) }
        }
      case .stress:
        if (1...100).contains(row.value) {
          b.stress.add(Double(row.value))
          if isSingleDayTarget, (0..<24).contains(hour) { hourly[hour].stress.add(Double(row.value)) }
        }
      case .emotion:
        let e = emotionText(row.value, turkish: turkish)
        b.emotions[e, default: 0] += 1
      case .score:
        if (1...100).contains(row.value) { b.sleepScore = row.value }
      case .efficiency:
        if (0...100).contains(row.value) { b.sleepEfficiency = row.value }
      case .latency:
        if row.value >= 0 { b.sleepLatency = row.value }
      case .wakes:
        if row.value >= 0 { b.sleepWakes = row.value }
      case .sleepHeart:
        if (20...250).contains(row.value) { b.sleepHR = row.value }
      case .hrv:
        if row.value > 0 { b.sleepHRV = row.value }
      case .hrvMin:
        if row.value > 0 { b.sleepHRVMin = row.value }
      case .hrvMax:
        if row.value > 0 { b.sleepHRVMax = row.value }
      case .sleepOxygen:
        if (1...100).contains(row.value) { b.sleepSpO2 = row.value }
      case .breathing:
        if row.value > 0 { b.sleepBreath = row.value }
      case .workout:
        b.workouts += 1
        workouts.append(row)
      case .sleep, .stages, .hrvChange:
        break
      }
      buckets[key] = b
    }

    // Collect sleep days (including days that only have sleep ending on that day).
    for row in rows where row.knownStage {
      let ds = calendar.startOfDay(for: Date(timeIntervalSince1970: Double(max(row.start, row.end - 1))))
      if inRange(ds) {
        let key = dayKey(ds, calendar: calendar)
        if dayDates[key] == nil { dayDates[key] = ds }
      }
    }

    let sleepSourceRows = rows.filter { $0.knownStage }
    for (key, ds) in dayDates {
      let preferNative = nativeDays.contains(key)
      let filtered = sleepSourceRows.filter { preferNative ? !$0.imported : true }
      let todaySamples = Sample.today(filtered, day: ds, calendar: calendar).filter(\.knownStage)
      guard !todaySamples.isEmpty else { continue }
      var b = buckets[key] ?? DayBucket()
      b.stages = [0, 0, 0, 0, 0]
      for s in todaySamples {
        if let idx = stageIndex(s), s.end > s.start {
          b.stages[idx] += s.end - s.start
        }
      }
      b.sleepSeconds = b.stages.reduce(0, +) - b.stages[3]
      b.sleepBed = todaySamples.first?.start
      b.sleepWake = todaySamples.last?.end
      buckets[key] = b
    }

    let sortedKeys = buckets.keys.filter { buckets[$0]?.hasAny == true }.sorted()
    workouts.sort { $0.start < $1.start }

    var header = promptText(turkish: turkish)
    let periodStr: String
    if let first = sortedKeys.first, let last = sortedKeys.last {
      periodStr = first == last ? first : "\(first) – \(last)"
    } else {
      periodStr = pick(turkish, "No records", "Kayıt yok")
    }

    header += "\n## \(pick(turkish, "Report Overview", "Rapor Özeti"))\n\n"
    header += "- **\(pick(turkish, "Range", "Aralık"))**: \(range.title(turkish: turkish)) (\(periodStr))\n"
    header += "- **\(pick(turkish, "Days with data", "Veri bulunan gün"))**: \(sortedKeys.count)\n"
    header += "- **\(pick(turkish, "Workouts", "Antrenman"))**: \(workouts.count)\n"
    header += "- **\(pick(turkish, "Device", "Cihaz"))**: HUAWEI Band 10\n"

    if !context.isEmpty {
      var parts: [String] = []
      if let age = context.ageYears { parts.append(turkish ? "Yaş: \(age)" : "Age: \(age)") }
      if let h = context.heightCm { parts.append(turkish ? "Boy: \(h) cm" : "Height: \(h) cm") }
      if let w = context.weightKg { parts.append(turkish ? "Kilo: \(w) kg" : "Weight: \(w) kg") }
      if let g = context.gender {
        let gl = g == "male" ? pick(turkish, "Male", "Erkek") : pick(turkish, "Female", "Kadın")
        parts.append(turkish ? "Cinsiyet: \(gl)" : "Sex: \(gl)")
      }
      if let goal = context.stepGoal {
        parts.append(turkish ? "Adım hedefi: \(goal)" : "Step goal: \(goal)")
      }
      header += "- **\(pick(turkish, "Profile", "Profil"))**: \(parts.joined(separator: " · "))\n"
    }

    if sortedKeys.isEmpty {
      header += "\n\(pick(turkish, "No health records were found for this range.", "Bu aralıkta sağlık kaydı bulunamadı."))\n"
      return AIHealthReport(markdown: header, days: 0, workouts: 0, bytes: header.utf8.count, truncated: false)
    }

    header += periodAverages(keys: sortedKeys, buckets: buckets, stepGoal: context.stepGoal, turkish: turkish)

    let monthlySection = sortedKeys.count > 60
      ? monthlyOverview(keys: sortedKeys, buckets: buckets, turkish: turkish)
      : ""

    let dailyHeader =
      "\n## \(pick(turkish, "Daily Summary", "Günlük Özet"))\n\n"
      + pick(
        turkish,
        "| Date | Steps | kcal | km | Sleep (Deep/REM/Light/Awake/Nap) | Score/Eff | Sleep HR/HRV/SpO₂ | Rest HR | HR min–avg–max | SpO₂ min–avg | Stress avg/max | Workouts |",
        "| Tarih | Adım | kcal | km | Uyku (Derin/REM/Hafif/Uyanık/Şek.) | Puan/Ver. | Uyku KAH/HRV/SpO₂ | Dinl. KAH | Nabız min–ort–maks | SpO₂ min–ort | Stres ort/maks | Antr. |"
      )
      + "\n|---|---:|---:|---:|---|---|---|---|---|---|---|---:|\n"

    let dailyRows = sortedKeys.map { k in
      formatDailyRow(date: k, b: buckets[k]!, turkish: turkish)
    }

    let sleepSection = recentSleepDetails(keys: sortedKeys, buckets: buckets, turkish: turkish, calendar: calendar)
    let workoutHeader = "\n## \(pick(turkish, "Workouts", "Antrenmanlar"))\n\n"
    let workoutRows = workouts.map { formatWorkoutRow($0, turkish: turkish, calendar: calendar) }
    let hourlySection = range == .day1 ? hourlyBreakdown(hourly, turkish: turkish) : ""

    let (markdown, truncated) = assembleWithinLimit(
      header: header,
      monthly: monthlySection,
      dailyHeader: dailyHeader,
      dailyRows: dailyRows,
      sleepSection: sleepSection,
      workoutHeader: workoutHeader,
      workoutRows: workoutRows,
      hourlySection: hourlySection,
      turkish: turkish
    )

    return AIHealthReport(
      markdown: markdown,
      days: sortedKeys.count,
      workouts: workouts.count,
      bytes: markdown.utf8.count,
      truncated: truncated
    )
  }

  private static func promptText(turkish: Bool) -> String {
    if turkish {
      return """
      # Yapay Zeka Analizi İçin Sağlık Verisi Raporu

      ## Yapay Zeka İçin Talimat
      Sen yardımcı bir sağlık, uyku ve fitness veri analistisin. Aşağıdaki giyilebilir cihaz sağlık verilerini (HUAWEI Band 10 ile kaydedilmiş) incele ve kullanıcı başka bir dil istemedikçe Türkçe olarak anlaşılır, yapılandırılmış ve uygulanabilir bir rapor hazırla:

      1. **Genel Özet**: Bu dönemdeki öne çıkan bulgular, güçlü yönler ve dikkat edilmesi gereken noktalar.
      2. **Uyku ve Toparlanma**: Uyku süresi, düzenliliği, uyku evreleri (Derin, REM, Hafif, Uyanık, Şekerleme), TruSleep puanı, uyku verimliliği ile varsa uykuda nabız, HRV, SpO₂ ve solunum hızını değerlendir.
      3. **Nabız, SpO₂ ve Stres**: Dinlenme nabzı eğilimleri, günlük nabız aralığı, kandaki oksijen dengesi, stres düzeyi ve duygu durumu örüntülerini yorumla.
      4. **Aktivite ve Antrenmanlar**: Günlük adım sayısı, adım hedefi durumu, aktif kalori, mesafe, antrenman sıklığı, yoğunluk ve toparlanma süresini incele.
      5. **Uygulanabilir Öneriler**: Doğrudan aşağıdaki verilere dayanarak uyku, hareket, toparlanma ve stres yönetimi için 3–5 somut ve gerçekçi öneri sun.
      6. **Eksik Veriler ve Uyarı**: Eksik günleri, yarım kayıtları veya tahmini kalori değerlerini tahmin yürütmeden kısaca belirt. Giyilebilir cihaz verilerinin bilgilendirme amaçlı olduğunu, tıbbi tanı yerine geçmediğini ve sürekli anormal değerlerde doktora danışılması gerektiğini hatırlat.

      """
    }
    return """
    # Health Data Report for AI Analysis

    ## Instructions for AI
    You are a helpful health, sleep, and fitness data analyst. Analyze the wearable health data below (recorded by a HUAWEI Band 10) and provide a clear, structured, actionable report in English (unless the user asks for another language):

    1. **Overall Summary**: Key highlights, strengths, and areas that need attention during this period.
    2. **Sleep & Recovery**: Evaluate sleep duration, regularity, sleep stages (Deep, REM, Light, Awake, Nap), TruSleep score, efficiency, overnight heart rate, HRV, SpO₂, and breathing rate if present.
    3. **Heart Rate, SpO₂ & Stress**: Comment on resting heart rate trends, daily heart rate range, blood oxygen stability, stress levels, and emotional state patterns.
    4. **Activity & Workouts**: Assess daily steps, step goal progress, active calories, distance, workout frequency, intensity, and recovery time.
    5. **Actionable Recommendations**: Give 3–5 concrete, realistic suggestions for sleep, activity, recovery, and stress management based specifically on the numbers below.
    6. **Data Gaps & Caveats**: Briefly note missing days, partial recordings, or estimated calorie values instead of guessing. Remind the user that wearable metrics are informational and not a medical diagnosis; suggest consulting a doctor for persistent abnormal readings.

    """
  }

  private static func periodAverages(keys: [String], buckets: [String: DayBucket], stepGoal: Int?, turkish: Bool) -> String {
    var steps = Stats()
    var goalDays = 0
    var calories = Stats()
    var distance = Stats()
    var sleep = Stats()
    var deep = Stats()
    var rem = Stats()
    var score = Stats()
    var hrv = Stats()
    var restingHR = Stats()
    var hr = Stats()
    var spo2 = Stats()
    var stress = Stats()
    var anyEstimated = false

    for k in keys {
      guard let b = buckets[k] else { continue }
      if b.hasSteps {
        steps.add(Double(b.steps))
        if let g = stepGoal, b.steps >= g { goalDays += 1 }
      }
      if b.hasCalories {
        calories.add(b.calories)
        if b.estimatedEnergy { anyEstimated = true }
      }
      if b.hasDistance { distance.add(b.distanceMeters / 1000.0) }
      if b.sleepSeconds > 0 {
        sleep.add(Double(b.sleepSeconds))
        if b.stages[1] > 0 { deep.add(Double(b.stages[1])) }
        if b.stages[2] > 0 { rem.add(Double(b.stages[2])) }
      }
      if let v = b.sleepScore { score.add(Double(v)) }
      if let v = b.sleepHRV { hrv.add(Double(v)) }
      if let v = b.restingHR.avg { restingHR.add(v) }
      if let v = b.hr.avg { hr.add(v) }
      if let v = b.spo2.avg { spo2.add(v) }
      if let v = b.stress.avg { stress.add(v) }
    }

    var out = "\n## \(pick(turkish, "Period Averages", "Dönem Ortalamaları"))\n\n"
    if let avg = steps.avg {
      var line = String(
        format: "- **%@**: %.0f / %@ (%@: %.0f, %@: %.0f)",
        pick(turkish, "Steps", "Adım"), avg, pick(turkish, "day", "gün"),
        pick(turkish, "min", "min"), steps.min, pick(turkish, "max", "maks"), steps.max
      )
      if let goal = stepGoal {
        line += " · \(pick(turkish, "Goal met", "Hedef tutan gün")): \(goalDays)/\(steps.count) (\(goal))"
      }
      out += line + "\n"
    }
    if let avg = calories.avg {
      let est = anyEstimated ? pick(turkish, " (includes estimated values)", " (tahmini değerler içerir)") : ""
      out += String(format: "- **%@**: %.0f kcal / %@%@\n",
        pick(turkish, "Active calories", "Aktif kalori"), avg, pick(turkish, "day", "gün"), est)
    }
    if let avg = distance.avg {
      out += String(format: "- **%@**: %.2f km / %@\n",
        pick(turkish, "Distance", "Mesafe"), avg, pick(turkish, "day", "gün"))
    }
    if let avg = sleep.avg {
      var line = "- **\(pick(turkish, "Sleep", "Uyku"))**: \(formatDuration(Int(avg.rounded()), turkish: turkish)) (\(pick(turkish, "min", "min")): \(formatDuration(Int(sleep.min.rounded()), turkish: turkish)), \(pick(turkish, "max", "maks")): \(formatDuration(Int(sleep.max.rounded()), turkish: turkish)))"
      if let d = deep.avg { line += " · \(pick(turkish, "Deep", "Derin")): \(formatDuration(Int(d.rounded()), turkish: turkish))" }
      if let r = rem.avg { line += " · REM: \(formatDuration(Int(r.rounded()), turkish: turkish))" }
      if let sc = score.avg { line += String(format: " · %@: %.0f", pick(turkish, "Score", "Puan"), sc) }
      if let h = hrv.avg { line += String(format: " · HRV: %.0f ms", h) }
      out += line + "\n"
    }
    if let avg = restingHR.avg {
      out += String(format: "- **%@**: %.0f %@ (%.0f–%.0f)\n",
        pick(turkish, "Resting heart rate", "Dinlenme nabzı"), avg, pick(turkish, "bpm", "atım/dk"),
        restingHR.min, restingHR.max)
    }
    if let avg = hr.avg {
      out += String(format: "- **%@**: %.0f %@ (%@: %.0f–%.0f)\n",
        pick(turkish, "Daily average heart rate", "Günlük ortalama nabız"), avg, pick(turkish, "bpm", "atım/dk"),
        pick(turkish, "daily avg range", "günlük ort. aralığı"), hr.min, hr.max)
    }
    if let avg = spo2.avg {
      out += String(format: "- **SpO₂**: %.1f%% (%.0f–%.0f%%)\n", avg, spo2.min, spo2.max)
    }
    if let avg = stress.avg {
      out += String(format: "- **%@**: %.0f/100 (%.0f–%.0f)\n",
        pick(turkish, "Stress", "Stres"), avg, stress.min, stress.max)
    }
    return out
  }

  private static func monthlyOverview(keys: [String], buckets: [String: DayBucket], turkish: Bool) -> String {
    struct MonthAgg {
      var days = 0
      var steps = Stats()
      var sleep = Stats()
      var restingHR = Stats()
      var hrv = Stats()
      var stress = Stats()
      var workouts = 0
    }
    var months: [String: MonthAgg] = [:]
    for k in keys {
      guard let b = buckets[k] else { continue }
      let ym = String(k.prefix(7))
      var m = months[ym] ?? MonthAgg()
      m.days += 1
      if b.hasSteps { m.steps.add(Double(b.steps)) }
      if b.sleepSeconds > 0 { m.sleep.add(Double(b.sleepSeconds)) }
      if let v = b.restingHR.avg { m.restingHR.add(v) }
      if let v = b.sleepHRV { m.hrv.add(Double(v)) }
      if let v = b.stress.avg { m.stress.add(v) }
      m.workouts += b.workouts
      months[ym] = m
    }
    var out = "\n## \(pick(turkish, "Monthly Overview", "Aylık Özet"))\n\n"
    out += pick(
      turkish,
      "| Month | Days | Avg Steps | Avg Sleep | Avg Rest HR | Avg HRV | Avg Stress | Workouts |",
      "| Ay | Gün | Ort. Adım | Ort. Uyku | Ort. Dinl. KAH | Ort. HRV | Ort. Stres | Antr. |"
    ) + "\n|---|---:|---:|---|---:|---:|---:|---:|\n"
    for ym in months.keys.sorted() {
      let m = months[ym]!
      let st = m.steps.avg.map { String(format: "%.0f", $0) } ?? "-"
      let sl = m.sleep.avg.map { formatDuration(Int($0.rounded()), turkish: turkish) } ?? "-"
      let rhr = m.restingHR.avg.map { String(format: "%.0f", $0) } ?? "-"
      let hrv = m.hrv.avg.map { String(format: "%.0f ms", $0) } ?? "-"
      let strV = m.stress.avg.map { String(format: "%.0f", $0) } ?? "-"
      out += "| \(ym) | \(m.days) | \(st) | \(sl) | \(rhr) | \(hrv) | \(strV) | \(m.workouts) |\n"
    }
    return out
  }

  private static func formatDailyRow(date: String, b: DayBucket, turkish: Bool) -> String {
    let steps = b.hasSteps ? "\(b.steps)" : "-"
    let kcal = b.hasCalories ? String(format: b.estimatedEnergy ? "~%.0f" : "%.0f", b.calories) : "-"
    let km = b.hasDistance ? String(format: "%.2f", b.distanceMeters / 1000.0) : "-"
    let sleep: String
    if b.sleepSeconds > 0 {
      let total = formatDuration(b.sleepSeconds, turkish: turkish)
      let d = (b.stages[1] + 30) / 60
      let r = (b.stages[2] + 30) / 60
      let l = (b.stages[0] + 30) / 60
      let w = (b.stages[3] + 30) / 60
      let n = (b.stages[4] + 30) / 60
      sleep = (d > 0 || r > 0 || w > 0 || n > 0) ? "\(total) (\(d)/\(r)/\(l)/\(w)/\(n)m)" : total
    } else {
      sleep = "-"
    }
    let scoreEff: String
    switch (b.sleepScore, b.sleepEfficiency) {
    case let (s?, e?): scoreEff = "\(s)/\(e)%"
    case let (s?, nil): scoreEff = "\(s)/-"
    case let (nil, e?): scoreEff = "-/\(e)%"
    case (nil, nil): scoreEff = "-"
    }
    let sleepBio = (b.sleepHR != nil || b.sleepHRV != nil || b.sleepSpO2 != nil)
      ? "\(b.sleepHR.map(String.init) ?? "-")/\(b.sleepHRV.map { "\($0)ms" } ?? "-")/\(b.sleepSpO2.map { "\($0)%" } ?? "-")"
      : "-"
    let restHR = b.restingHR.avg.map { String(format: "%.0f", $0) } ?? "-"
    let hr = b.hr.count > 0 ? String(format: "%.0f–%.0f–%.0f", b.hr.min, b.hr.avg ?? 0, b.hr.max) : "-"
    let spo2 = b.spo2.count > 0 ? String(format: "%.0f–%.0f%%", b.spo2.min, b.spo2.avg ?? 0) : "-"
    let stress = b.stress.count > 0 ? String(format: "%.0f/%.0f", b.stress.avg ?? 0, b.stress.max) : "-"
    let workouts = b.workouts > 0 ? "\(b.workouts)" : "-"
    return "| \(date) | \(steps) | \(kcal) | \(km) | \(sleep) | \(scoreEff) | \(sleepBio) | \(restHR) | \(hr) | \(spo2) | \(stress) | \(workouts) |\n"
  }

  private static func recentSleepDetails(
    keys: [String],
    buckets: [String: DayBucket],
    turkish: Bool,
    calendar: Calendar
  ) -> String {
    let nights = keys.reversed().filter { k in
      guard let b = buckets[k] else { return false }
      return b.sleepSeconds > 0 || b.sleepScore != nil
    }.prefix(7).reversed()
    guard !nights.isEmpty else { return "" }
    var out = "\n## \(pick(turkish, "Recent Sleep Details", "Son Uyku Detayları"))\n\n"
    for k in nights {
      guard let b = buckets[k] else { continue }
      var parts: [String] = []
      if let bed = b.sleepBed, let wake = b.sleepWake {
        parts.append("\(hhmm(bed, calendar: calendar))–\(hhmm(wake, calendar: calendar))")
      }
      if b.sleepSeconds > 0 {
        parts.append(formatDuration(b.sleepSeconds, turkish: turkish))
        let totalF = Double(b.sleepSeconds)
        let deepPct = Int((Double(b.stages[1]) / totalF * 100.0).rounded())
        let remPct = Int((Double(b.stages[2]) / totalF * 100.0).rounded())
        let lightPct = Int((Double(b.stages[0]) / totalF * 100.0).rounded())
        parts.append(turkish
          ? "Derin %\(deepPct) / REM %\(remPct) / Hafif %\(lightPct)"
          : "Deep \(deepPct)% / REM \(remPct)% / Light \(lightPct)%")
        if b.stages[3] > 0 {
          parts.append("\(pick(turkish, "Awake", "Uyanık")): \(formatDuration(b.stages[3], turkish: turkish))")
        }
        if b.stages[4] > 0 {
          parts.append("\(pick(turkish, "Nap", "Şekerleme")): \(formatDuration(b.stages[4], turkish: turkish))")
        }
      }
      if let s = b.sleepScore { parts.append("\(pick(turkish, "Score", "Puan")): \(s)") }
      if let e = b.sleepEfficiency { parts.append("\(pick(turkish, "Efficiency", "Verimlilik")): \(e)%") }
      if let lat = b.sleepLatency { parts.append("\(pick(turkish, "Latency", "Uykuya dalma")): \(lat) \(pick(turkish, "min", "dk"))") }
      if let w = b.sleepWakes { parts.append("\(pick(turkish, "Wakes", "Uyanma")): \(w)") }
      if let hr = b.sleepHR { parts.append("\(pick(turkish, "Sleep HR", "Uyku KAH")): \(hr) \(pick(turkish, "bpm", "atım/dk"))") }
      if let hrv = b.sleepHRV {
        var s = "HRV: \(hrv) ms"
        if let lo = b.sleepHRVMin, let hi = b.sleepHRVMax {
          s += " (\(pick(turkish, "baseline", "referans")): \(lo)–\(hi) ms)"
        }
        parts.append(s)
      }
      if let o2 = b.sleepSpO2 { parts.append("SpO₂: \(o2)%") }
      if let br = b.sleepBreath { parts.append("\(pick(turkish, "Breathing", "Solunum")): \(br)/\(pick(turkish, "min", "dk"))") }
      if !b.emotions.isEmpty {
        let em = b.emotions.keys.sorted().map { key in
          let c = b.emotions[key] ?? 1
          return c > 1 ? "\(key)×\(c)" : key
        }
        parts.append("\(pick(turkish, "Emotion", "Duygu")): \(em.joined(separator: ", "))")
      }
      out += "- **\(k)**: \(parts.joined(separator: " · "))\n"
    }
    return out
  }

  private static func formatWorkoutRow(_ w: Sample, turkish: Bool, calendar: Calendar) -> String {
    let seconds = w.workoutSeconds
    var parts = [workoutTitle(w.value, turkish: turkish), formatDuration(seconds, turkish: turkish)]
    if let m = w.details[7], m > 0 {
      parts.append(String(format: "%.2f km", Double(m) / 1000.0))
      if seconds > 0 {
        let pace = seconds * 1000 / m
        parts.append(String(format: "%d:%02d / km", pace / 60, pace % 60))
      }
    }
    if let kcal = w.details[6], kcal > 0 {
      parts.append(w.estimated == true ? "~\(kcal) kcal" : "\(kcal) kcal")
    }
    if let lo = w.details[101], let hi = w.details[102], lo > 0, hi >= lo {
      parts.append("\(pick(turkish, "HR", "Nabız")) \(lo)–\(hi) \(pick(turkish, "bpm", "atım/dk"))")
    }
    if let load = w.details[13], load > 0 {
      parts.append("\(pick(turkish, "Load", "Yük")) \(load)")
    }
    if let rec = w.details[17], rec > 0 {
      parts.append("\(pick(turkish, "Recovery", "Toparlanma")) \(rec) \(pick(turkish, "min", "dk"))")
    }
    let src = w.imported ? " [Apple Health]" : ""
    return "- **\(dateTime(w.start, calendar: calendar))**: \(parts.joined(separator: " · "))\(src)\n"
  }

  private static func hourlyBreakdown(_ hourly: [HourBucket], turkish: Bool) -> String {
    guard hourly.contains(where: \.hasAny) else { return "" }
    var out = "\n## \(pick(turkish, "Hourly Breakdown", "Saatlik Dağılım"))\n\n"
    out += pick(
      turkish,
      "| Hour | Steps | kcal | HR min–avg–max | SpO₂ min–avg | Stress avg |",
      "| Saat | Adım | kcal | Nabız min–ort–maks | SpO₂ min–ort | Stres ort |"
    ) + "\n|---|---:|---:|---|---|---:|\n"
    for (h, b) in hourly.enumerated() where b.hasAny {
      let st = b.steps > 0 ? "\(b.steps)" : "-"
      let kc = b.calories > 0 ? String(format: "%.0f", b.calories) : "-"
      let hr = b.hr.count > 0 ? String(format: "%.0f–%.0f–%.0f", b.hr.min, b.hr.avg ?? 0, b.hr.max) : "-"
      let o2 = b.spo2.count > 0 ? String(format: "%.0f–%.0f%%", b.spo2.min, b.spo2.avg ?? 0) : "-"
      let strV = b.stress.avg.map { String(format: "%.0f", $0) } ?? "-"
      out += String(format: "| %02d:00 | %@ | %@ | %@ | %@ | %@ |\n", h, st, kc, hr, o2, strV)
    }
    return out
  }

  private static func assembleWithinLimit(
    header: String,
    monthly: String,
    dailyHeader: String,
    dailyRows: [String],
    sleepSection: String,
    workoutHeader: String,
    workoutRows: [String],
    hourlySection: String,
    turkish: Bool
  ) -> (String, Bool) {
    func build(includeDetails: Bool, daily: ArraySlice<String>, workouts: ArraySlice<String>, note: String?) -> String {
      var s = header + monthly
      if let note { s += "\n> \(note)\n" }
      if !daily.isEmpty {
        s += dailyHeader + daily.joined()
      }
      if includeDetails {
        s += sleepSection + hourlySection
      }
      if !workouts.isEmpty {
        s += workoutHeader + workouts.joined()
      }
      return s
    }

    let full = build(includeDetails: true, daily: dailyRows[...], workouts: workoutRows[...], note: nil)
    if full.utf8.count <= maxBytes { return (full, false) }

    let wStart = max(0, workoutRows.count - 100)
    let step1Note = turkish
      ? "Not: 1 MB yapay zeka yükleme sınırının altında kalmak için bazı eski antrenmanlar ve ek detaylar kısaltıldı."
      : "Note: Some older workouts and extra details were omitted to stay under the 1 MB AI upload limit."
    let step1 = build(includeDetails: false, daily: dailyRows[...], workouts: workoutRows[wStart...], note: step1Note)
    if step1.utf8.count <= maxBytes { return (step1, true) }

    let reserve = header.utf8.count + monthly.utf8.count + dailyHeader.utf8.count + 300
    let budget = max(0, maxBytes - reserve)
    var keptBytes = 0
    var keepCount = 0
    for row in dailyRows.reversed() {
      let len = row.utf8.count
      if keptBytes + len > budget { break }
      keptBytes += len
      keepCount += 1
    }
    let omitted = max(0, dailyRows.count - keepCount)
    let note = turkish
      ? "Not: 1 MB yapay zeka yükleme sınırının altında kalmak için en eski \(omitted) günlük satır ve bazı detaylar kısaltıldı."
      : "Note: \(omitted) oldest daily rows and some details were omitted to stay under the 1 MB AI upload limit."
    var out = build(includeDetails: false, daily: dailyRows[omitted...], workouts: [], note: note)
    if out.utf8.count > maxBytes {
      var bytes = Array(out.utf8.prefix(maxBytes))
      while !bytes.isEmpty, String(bytes: bytes, encoding: .utf8) == nil {
        bytes.removeLast()
      }
      out = String(bytes: bytes, encoding: .utf8) ?? ""
    }
    return (out, true)
  }
}

// Compact binary delta-varint (+ LZFSE on Apple platforms) codec for local health storage.
enum SampleArchiveCodec {
  private static let magic: [UInt8] = [0x48, 0x42, 0x32, 0x00]  // "HB2\0"
  private static let flagRaw: UInt8 = 0
  private static let flagLZFSE: UInt8 = 1
  private static let maxUncompressedBytes = 64 * 1024 * 1024

  private static func appendUVarint(_ out: inout [UInt8], _ value: UInt64) {
    var v = value
    while true {
      let byte = UInt8(v & 0x7f)
      v >>= 7
      if v != 0 {
        out.append(byte | 0x80)
      } else {
        out.append(byte)
        break
      }
    }
  }

  private static func appendSVarint(_ out: inout [UInt8], _ value: Int) {
    let v = Int64(value)
    let zigzag = UInt64(bitPattern: (v << 1) ^ (v >> 63))
    appendUVarint(&out, zigzag)
  }

  private static func readUVarint(_ bytes: [UInt8], _ pos: inout Int) throws -> UInt64 {
    var result: UInt64 = 0
    var shift: UInt64 = 0
    while true {
      guard pos < bytes.count, shift < 64 else { throw BandError.packet }
      let byte = bytes[pos]
      pos += 1
      result |= UInt64(byte & 0x7f) << shift
      if byte & 0x80 == 0 { return result }
      shift += 7
    }
  }

  private static func readSVarint(_ bytes: [UInt8], _ pos: inout Int) throws -> Int {
    let u = try readUVarint(bytes, &pos)
    let signed = Int64(bitPattern: (u >> 1) ^ (0 &- (u & 1)))
    guard let value = Int(exactly: signed) else { throw BandError.packet }
    return value
  }

  private struct GroupKey: Hashable, Comparable {
    let kind: String
    let imported: Bool
    static func < (lhs: GroupKey, rhs: GroupKey) -> Bool {
      lhs.kind == rhs.kind ? (!lhs.imported && rhs.imported) : lhs.kind < rhs.kind
    }
  }

  static func encode(_ samples: [Sample]) -> Data {
    var groups = [GroupKey: [Sample]]()
    for row in samples {
      groups[GroupKey(kind: row.kind.rawValue, imported: row.imported), default: []].append(row)
    }
    var payload = [UInt8]()
    payload.reserveCapacity(samples.count * 6 + 64)
    appendUVarint(&payload, UInt64(groups.count))
    for key in groups.keys.sorted() {
      let rows = groups[key]!.sorted { $0.start < $1.start }
      let kindBytes = Array(key.kind.utf8)
      appendUVarint(&payload, UInt64(kindBytes.count))
      payload.append(contentsOf: kindBytes)
      payload.append(key.imported ? 1 : 0)
      appendUVarint(&payload, UInt64(rows.count))
      var prevStart = 0
      var prevValue = 0
      for row in rows {
        appendSVarint(&payload, row.start - prevStart)
        appendSVarint(&payload, row.end - row.start)
        appendSVarint(&payload, row.value - prevValue)
        var flags: UInt8 = 0
        if !row.details.isEmpty { flags |= 1 }
        if let est = row.estimated {
          flags |= 2
          if est { flags |= 4 }
        }
        payload.append(flags)
        if !row.details.isEmpty {
          appendUVarint(&payload, UInt64(row.details.count))
          for k in row.details.keys.sorted() {
            appendSVarint(&payload, k)
            appendSVarint(&payload, row.details[k]!)
          }
        }
        prevStart = row.start
        prevValue = row.value
      }
    }

    var header = magic
    #if canImport(Compression)
      if payload.count >= 64 {
        var compressed = [UInt8](repeating: 0, count: payload.count)
        let written = payload.withUnsafeBytes { src -> Int in
          compressed.withUnsafeMutableBytes { dst -> Int in
            guard let s = src.baseAddress?.assumingMemoryBound(to: UInt8.self),
              let d = dst.baseAddress?.assumingMemoryBound(to: UInt8.self)
            else { return 0 }
            return compression_encode_buffer(d, payload.count, s, payload.count, nil, COMPRESSION_LZFSE)
          }
        }
        if written > 0 && written < payload.count {
          header.append(flagLZFSE)
          appendUVarint(&header, UInt64(payload.count))
          var out = Data(capacity: header.count + written)
          out.append(contentsOf: header)
          out.append(contentsOf: compressed.prefix(written))
          return out
        }
      }
    #endif
    header.append(flagRaw)
    appendUVarint(&header, UInt64(payload.count))
    var out = Data(capacity: header.count + payload.count)
    out.append(contentsOf: header)
    out.append(contentsOf: payload)
    return out
  }

  static func decode(_ data: Data) throws -> [Sample] {
    let bytes = Array(data)
    guard bytes.count >= 6, Array(bytes[0..<4]) == magic else { throw BandError.packet }
    let compressionFlag = bytes[4]
    var pos = 5
    let rawLenU64 = try readUVarint(bytes, &pos)
    guard rawLenU64 <= UInt64(maxUncompressedBytes), let rawLen = Int(exactly: rawLenU64) else {
      throw BandError.packet
    }
    let body = Array(bytes[pos...])
    let payload: [UInt8]
    switch compressionFlag {
    case flagRaw:
      guard body.count == rawLen else { throw BandError.packet }
      payload = body
    case flagLZFSE:
      #if canImport(Compression)
        if rawLen == 0 {
          guard body.isEmpty else { throw BandError.packet }
          payload = []
        } else {
          var decoded = [UInt8](repeating: 0, count: rawLen)
          let written = body.withUnsafeBytes { src -> Int in
            decoded.withUnsafeMutableBytes { dst -> Int in
              guard let s = src.baseAddress?.assumingMemoryBound(to: UInt8.self),
                let d = dst.baseAddress?.assumingMemoryBound(to: UInt8.self)
              else { return 0 }
              return compression_decode_buffer(d, rawLen, s, body.count, nil, COMPRESSION_LZFSE)
            }
          }
          guard written == rawLen else { throw BandError.packet }
          payload = decoded
        }
      #else
        throw BandError.unsupported
      #endif
    default:
      throw BandError.packet
    }

    var p = 0
    let groupCountU64 = try readUVarint(payload, &p)
    guard groupCountU64 <= 1024 else { throw BandError.packet }
    var rows = [Sample]()
    for _ in 0..<Int(groupCountU64) {
      let kindLenU64 = try readUVarint(payload, &p)
      guard kindLenU64 <= 128, let kindLen = Int(exactly: kindLenU64), p + kindLen <= payload.count
      else { throw BandError.packet }
      guard let kindStr = String(bytes: payload[p..<(p + kindLen)], encoding: .utf8),
        let kind = Metric(rawValue: kindStr)
      else { throw BandError.packet }
      p += kindLen
      guard p < payload.count else { throw BandError.packet }
      let importedByte = payload[p]
      guard importedByte == 0 || importedByte == 1 else { throw BandError.packet }
      let imported = importedByte == 1
      p += 1
      let countU64 = try readUVarint(payload, &p)
      guard countU64 <= 10_000_000 else { throw BandError.packet }
      let count = Int(countU64)
      rows.reserveCapacity(rows.count + count)
      var prevStart = 0
      var prevValue = 0
      for _ in 0..<count {
        let start = prevStart + (try readSVarint(payload, &p))
        let duration = try readSVarint(payload, &p)
        let value = prevValue + (try readSVarint(payload, &p))
        guard p < payload.count else { throw BandError.packet }
        let flags = payload[p]
        p += 1
        var details = [Int: Int]()
        if flags & 1 != 0 {
          let detailCountU64 = try readUVarint(payload, &p)
          guard detailCountU64 <= 256 else { throw BandError.packet }
          for _ in 0..<Int(detailCountU64) {
            let dk = try readSVarint(payload, &p)
            let dv = try readSVarint(payload, &p)
            details[dk] = dv
          }
        }
        let estimated: Bool? = (flags & 2 != 0) ? (flags & 4 != 0) : nil
        rows.append(
          Sample(
            kind: kind, start: start, end: start + duration, value: value,
            details: details, imported: imported, estimated: estimated))
        prevStart = start
        prevValue = value
      }
    }
    guard p == payload.count else { throw BandError.packet }
    return rows.sorted { $0.start == $1.start ? $0.id < $1.id : $0.start < $1.start }
  }
}
