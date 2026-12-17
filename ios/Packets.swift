import Foundation

enum Packets {
  static func bytes<T: FixedWidthInteger>(_ value: T) -> Data {
    withUnsafeBytes(of: value.littleEndian) { Data($0) }
  }

  static func sample(time: TimeInterval, latitude: Double, longitude: Double) -> Data {
    bytes(UInt32(time)) + bytes(Int32((latitude * 1e7).rounded()))
      + bytes(Int32((longitude * 1e7).rounded()))
  }

  static func packet(_ data: Data, offset: Int, mtu: Int) -> Data? {
    let count = min(156, mtu - 1, data.count - offset) / 12 * 12
    guard count > 0 else { return nil }
    return Data([1]) + data[offset..<(offset + count)]
  }
}

extension Packets {
  static func decode(_ data: Data, offset: Int) -> (time: UInt32, lat: Double, lon: Double)? {
    guard offset >= 0, offset <= data.count - 12 else { return nil }
    func word(_ index: Int) -> UInt32 {
      data.withUnsafeBytes { raw in
        UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: offset + index, as: UInt32.self))
      }
    }
    let lat = Double(Int32(bitPattern: word(4))) / 1e7
    let lon = Double(Int32(bitPattern: word(8))) / 1e7
    guard abs(lat) <= 90, abs(lon) <= 180 else { return nil }
    return (word(0), lat, lon)
  }
}

// Older recorders stored offsets but no activity duration. Only remove complete,
// readable ranges. Preserve all points when the boundary information is invalid.
struct RouteCleanup {
  var data = Data()
  var starts = [Int]()
  var breaks = [Int]()
  static func compact(_ source: Data, starts: [Int], breaks: [Int]) -> RouteCleanup? {
    let count = source.count / 12
    guard source.count % 12 == 0, !starts.isEmpty,
      starts.allSatisfy({ (0...count).contains($0) }),
      starts == starts.sorted(), breaks.allSatisfy({ (0...count).contains($0) })
    else { return nil }
    let edges = Set(starts + [0, count]).sorted()
    var out = RouteCleanup()
    for (a, b) in zip(edges, edges.dropFirst()) {
      guard let first = Packets.decode(source, offset: a * 12),
        let last = Packets.decode(source, offset: (b - 1) * 12),
        last.time >= first.time
      else { return nil }
      if last.time - first.time < 60 && a >= starts[0] { continue }
      let base = out.data.count / 12
      out.starts.append(base)
      out.breaks += breaks.filter { $0 > a && $0 < b }.map { base + ($0 - a) }
      out.data.append(source[(a * 12)..<(b * 12)])
    }
    return out
  }
}

struct RouteBuffer {
  private var pending = Data()
  private var lastSecond: UInt32?
  mutating func append(_ point: Data, elapsed: Double) -> Data {
    guard let time = Packets.decode(point, offset: 0)?.time,
      lastSecond.map({ time > $0 }) ?? true
    else { return Data() }
    lastSecond = time
    pending.append(point)
    return drain(elapsed: elapsed)
  }
  mutating func drain(elapsed: Double) -> Data {
    guard elapsed >= 60 else { return Data() }
    defer { pending = Data() }
    return pending
  }
}

// The PC needs the original append-only file. Index each recording independently
// so pauses, reconnects and a clock change between sessions never join two paths.
struct WorkoutTrack {
  struct Fix {
    let time: Int
    let latitude: Double
    let longitude: Double
  }
  struct Speed: Identifiable {
    let id: Int
    var meters = 0.0
    var seconds = 0
    var kmh: Double { meters * 3.6 / Double(seconds) }
  }

  private(set) var fixes = [Fix]()
  private(set) var gaps = Set<Int>()
  private(set) var meters = 0.0
  private(set) var seconds = 0
  private(set) var speeds = [Speed]()

  init(data: Data, starts: [Int], breaks: Set<Int>, window: Range<Int>,
       distance: (Fix, Fix) -> Double) {
    let count = data.count / 12
    let edges = Set(starts.filter { $0 > 0 && $0 < count } + [0, count]).sorted()
    for (first, end) in zip(edges, edges.dropFirst()) {
      if let a = Packets.decode(data, offset: first * 12),
         let b = Packets.decode(data, offset: (end - 1) * 12),
         a.time <= b.time, Int(b.time) < window.lowerBound || Int(a.time) >= window.upperBound {
        continue
      }
      var previous: Fix?
      for i in first..<end {
        guard let sample = Packets.decode(data, offset: i * 12),
          window.contains(Int(sample.time)) else {
          previous = nil
          continue
        }
        let point = Fix(time: Int(sample.time), latitude: sample.lat, longitude: sample.lon)
        defer { previous = point; fixes.append(point) }
        guard let last = previous, !breaks.contains(i) else {
          if !fixes.isEmpty { gaps.insert(fixes.count) }
          continue
        }
        let elapsed = point.time - last.time
        let length = distance(last, point)
        guard (1...60).contains(elapsed), length <= Double(elapsed) * 40 else {
          gaps.insert(fixes.count)
          continue
        }
        seconds += elapsed
        meters += length
        let minute = window.lowerBound + (last.time - window.lowerBound) / 60 * 60
        if speeds.last?.id != minute { speeds.append(Speed(id: minute)) }
        speeds[speeds.count - 1].meters += length
        speeds[speeds.count - 1].seconds += elapsed
      }
    }
  }
}
