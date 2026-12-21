import Foundation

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
  var warning = false
  var threshold: UInt8 = 180
  var valid: Bool {
    limits.count == 6 && limits[0] >= 40 && limits[5] <= 220
      && zip(limits, limits.dropFirst()).allSatisfy { $0 < $1 } && (100...220).contains(threshold)
  }
  func payload(extended: Bool) throws -> Bytes {
    guard valid else { throw BandError.packet }
    var f: Bytes = [8, 1, warning ? 1 : 0, 9, 1, threshold]
    for (i, n) in limits.enumerated() { f += [UInt8(i + 2), 1, n] }
    f += [11, 1, limits[5]]
    if extended { f += [10, 1, 0] }
    return Wire.tlv(129, f)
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
    if service == 11 { return f[1] == [1] ? true : f[1] == [0] ? false : nil }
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
