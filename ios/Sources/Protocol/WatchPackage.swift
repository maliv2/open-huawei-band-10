import Foundation

#if canImport(FoundationXML)
  import FoundationXML
#endif
#if canImport(Compression)
  import Compression
#endif
#if canImport(CryptoKit)
  import CryptoKit
#else
  import Crypto
#endif

// Read only the named members. Paths in the ZIP never reach the filesystem.
private struct ThemeZip {
  let bytes: Data
  private func number(_ p: Int, _ length: Int = 4) throws -> Int {
    guard p >= 0, p + length <= bytes.count else { throw BandError.packet }
    return bytes[p..<p + length].reversed().reduce(0) { $0 * 256 + Int($1) }
  }
  func member(_ name: String, limit: Int) throws -> Data {
    guard bytes.count >= 22, bytes.count <= 32 * 1024 * 1024,
      let end = bytes.range(
        of: Data([80, 75, 5, 6]), options: .backwards, in: max(0, bytes.count - 65557)..<bytes.count
      )?.lowerBound,
      try number(end + 20, 2) + end + 22 == bytes.count, try number(end + 4) == 0
    else { throw BandError.packet }
    let n = try number(end + 10, 2)
    var p = try number(end + 16)
    guard n <= 512, try number(end + 12) + p == end else { throw BandError.packet }
    for _ in 0..<n {
      guard try number(p) == 0x0201_4b50 else { throw BandError.packet }
      let length = try number(p + 28, 2)
      let next = try p + 46 + length + number(p + 30, 2) + number(p + 32, 2)
      guard next <= end else { throw BandError.packet }
      defer { p = next }
      guard bytes[p + 46..<p + 46 + length].elementsEqual(name.utf8) else { continue }
      let local = try number(p + 42)
      let method = try number(p + 10, 2)
      let count = try number(p + 24)
      let size = try number(p + 20)
      guard try number(local) == 0x0403_4b50, try number(local + 8, 2) == method,
        try number(p + 8, 2) & 1 == 0, count > 0, count <= limit, size > 0
      else { throw BandError.packet }
      let start = try local + 30 + number(local + 26, 2) + number(local + 28, 2)
      guard start + size <= p else { throw BandError.packet }
      let source = bytes.subdata(in: start..<start + size)
      var result: Data
      if method == 0 && size == count {
        result = source
      } else if method == 8 {
        #if canImport(Compression)
          result = Data(count: count + 1)
          let actual = result.withUnsafeMutableBytes { dst in
            source.withUnsafeBytes { src in
              compression_decode_buffer(
                dst.bindMemory(to: UInt8.self).baseAddress!, count + 1,
                src.bindMemory(to: UInt8.self).baseAddress!, size, nil, COMPRESSION_ZLIB)
            }
          }
          guard actual == count else { throw BandError.packet }
          result.removeLast()
        #else
          throw BandError.unsupported
        #endif
      } else {
        throw BandError.unsupported
      }
      var crc = UInt32.max
      for byte in result { crc = Self.table[Int((crc ^ UInt32(byte)) & 255)] ^ (crc >> 8) }
      guard try number(p + 16) == Int(~crc) else { throw BandError.packet }
      return result
    }
    throw BandError.packet
  }
  static let table: [UInt32] = (0..<256).map { i in
    var x = UInt32(i)
    for _ in 0..<8 { x = x & 1 == 1 ? (x >> 1) ^ 0xedb8_8320 : x >> 1 }
    return x
  }
}

private final class ThemeInfo: NSObject, XMLParserDelegate {
  var title = ""
  var screen = ""
  var element = ""
  var depth = 0
  var found = false
  func parser(
    _ parser: XMLParser, didStartElement name: String, namespaceURI: String?,
    qualifiedName: String?, attributes: [String: String]
  ) {
    if depth == 0 && !["HwTheme", "HnTheme"].contains(name) { parser.abortParsing() }
    if depth == 1 {
      if name == "screen" {
        if found { parser.abortParsing() }
        found = true
      }
      element = name
    }
    depth += 1
  }
  func parser(
    _ parser: XMLParser, didEndElement name: String, namespaceURI: String?, qualifiedName: String?
  ) { depth -= 1 }
  func parser(_ parser: XMLParser, foundCharacters string: String) {
    if depth == 2 && element == "screen" { screen += string }
    if depth == 2 && element == "title" { title += string }
  }
  func parser(_ parser: XMLParser, foundCDATA data: Data) {
    self.parser(parser, foundCharacters: String(decoding: data, as: UTF8.self))
  }
}

struct WatchPackage {
  let title: String
  let data: Bytes
  let cover: Data?
  init(_ bytes: Data) throws {
    let zip = ThemeZip(bytes: bytes)
    let xml = try zip.member("description.xml", limit: 131072)
    guard let text = String(data: xml, encoding: .utf8), !text.contains("<!DOCTYPE"),
      !text.contains("\0")
    else { throw BandError.packet }
    let parser = XMLParser(data: xml)
    let info = ThemeInfo()
    parser.delegate = info
    parser.shouldResolveExternalEntities = false
    guard parser.parse(), info.depth == 0,
      ["HWHD07", "HNHD02", "368*194", "194X368", "194×368"].contains(
        info.screen.trimmingCharacters(in: .whitespacesAndNewlines).uppercased())
    else { throw BandError.unsupported }
    title = String(info.title.trimmingCharacters(in: .whitespacesAndNewlines).prefix(80))
    let raw = try zip.member("com.huawei.watchface", limit: 16 * 1024 * 1024)
    let payload =
      raw.starts(with: [80, 75])
      ? try ThemeZip(bytes: raw).member("watchface.bin", limit: 16 * 1024 * 1024) : raw
    guard payload.count >= 4 else { throw BandError.packet }
    data = Bytes(payload)
    cover =
      ["jpg", "png", "jpeg"].lazy.compactMap {
        try? zip.member("preview/cover." + $0, limit: 4_194_304)
      }.first
  }
}

struct FaceTransfer {
  let name: Bytes
  let version = Bytes("1.0.0".utf8)
  let data: Bytes
  var file: UInt8?
  var unit = 0
  var sent = 0
  var clear = false
  var completed = false
  var info: Bytes {
    var value = Wire.tlv(1, name + [95] + version) + Wire.tlv(2, Wire.big(UInt32(data.count)))
    value += [3, 1, 1] + Wire.tlv(5, name) + Wire.tlv(6, version)
    return value
  }
  mutating func handle(_ cmd: UInt8, _ f: Fields) throws -> [Bytes] {
    if f[127] != nil, ![0, 100000].contains(Wire.integer(f[127]) ?? -1) {
      throw BandError.unsupported
    }
    if cmd == 0xff {
      guard completed, f[1] == name, f[2] == version else { throw BandError.packet }
      return [Wire.tlv(1, name) + Wire.tlv(2, version) + Wire.ok]
    }
    guard !completed else { throw BandError.packet }
    if let file, f[1] != nil && Wire.integer(f[1]) != Int(file) { throw BandError.packet }
    switch cmd {
    case 2 where file == nil && f[127] != nil: return []
    case 3 where file == nil:
      guard let id = Wire.integer(f[1]), let n = UInt8(exactly: id) else { throw BandError.packet }
      file = n
      return [[1, 1, n] + Wire.tlv(3, Bytes(SHA256.hash(data: Data(data))))]
    case 4 where unit == 0:
      guard let file, let u = Wire.integer(f[5]), (1...16314).contains(u),
        f[9] == nil || f[9] == [0] || f[9] == [1]
      else { throw BandError.packet }
      if f[8] != nil {
        guard let start = Wire.integer(f[8]), start <= data.count else { throw BandError.packet }
        sent = start
      }
      unit = u
      clear = f[9] == [1]
      return [Wire.ok + [1, 1, file] + (clear ? [9, 1, 1] : [])]
    case 5:
      guard let file, unit > 0, let a = Wire.integer(f[2]), let size = Wire.integer(f[3]), a <= sent
      else { throw BandError.packet }
      let b = min(data.count, a + size)
      guard a < b, b - a <= unit * 256 else { throw BandError.packet }
      var packets = [Bytes]()
      for i in stride(from: a, to: b, by: unit) {
        let prefix = [file, UInt8((i - a) / unit)] + Wire.big(UInt32(i))
        packets.append(prefix + data[i..<min(i + unit, b)])
      }
      sent = max(sent, b)
      return packets
    case 7:
      guard let file, sent == data.count, unit > 0 else { throw BandError.packet }
      completed = true
      return [Wire.ok + [1, 1, file]]
    default: throw BandError.packet
    }
  }
}
