// Native Huawei Gallery (Album) watch face photo upload (0x27/0x08–0x09 + 0x28/0x01–0x07).
import Foundation

#if canImport(CryptoKit)
  import CryptoKit
#else
  import Crypto
#endif
#if canImport(CoreGraphics) && canImport(ImageIO)
  import CoreGraphics
  import ImageIO
  import UniformTypeIdentifiers
#endif

struct GalleryCrop: Equatable {
  var zoom: Double = 1.0
  var panX: Double = 0.0
  var panY: Double = 0.0

  func clamped() -> GalleryCrop {
    GalleryCrop(
      zoom: min(4.0, max(1.0, zoom)),
      panX: min(1.0, max(-1.0, panX)),
      panY: min(1.0, max(-1.0, panY))
    )
  }

  func cropRect(
    imageWidth: Int, imageHeight: Int, screenWidth: Int = 194, screenHeight: Int = 368
  ) -> (x: Double, y: Double, width: Double, height: Double) {
    let c = clamped()
    let sw = Double(max(imageWidth, 1))
    let sh = Double(max(imageHeight, 1))
    let targetAspect = Double(max(screenWidth, 1)) / Double(max(screenHeight, 1))
    let baseW: Double
    let baseH: Double
    if sw / sh > targetAspect {
      baseW = sh * targetAspect
      baseH = sh
    } else {
      baseW = sw
      baseH = sw / targetAspect
    }
    let cropW = min(sw, max(1.0, baseW / c.zoom))
    let cropH = min(sh, max(1.0, baseH / c.zoom))
    let maxX = max(0.0, (sw - cropW) * 0.5)
    let maxY = max(0.0, (sh - cropH) * 0.5)
    let srcX = min(max(0.0, sw - cropW), max(0.0, maxX * (1.0 + c.panX)))
    let srcY = min(max(0.0, sh - cropH), max(0.0, maxY * (1.0 + c.panY)))
    return (srcX, srcY, cropW, cropH)
  }

  mutating func applyDrag(
    dx: Double, dy: Double, viewWidth: Double, viewHeight: Double,
    imageWidth: Int, imageHeight: Int, screenWidth: Int = 194, screenHeight: Int = 368
  ) {
    let sw = Double(max(imageWidth, 1))
    let sh = Double(max(imageHeight, 1))
    let (_, _, cw, ch) = cropRect(
      imageWidth: imageWidth, imageHeight: imageHeight,
      screenWidth: screenWidth, screenHeight: screenHeight)
    let maxX = max(0.0, (sw - cw) * 0.5)
    let maxY = max(0.0, (sh - ch) * 0.5)
    if maxX > 0.5 {
      panX -= (dx * (cw / max(viewWidth, 1.0))) / maxX
    }
    if maxY > 0.5 {
      panY -= (dy * (ch / max(viewHeight, 1.0))) / maxY
    }
    self = clamped()
  }
}

struct GalleryPhoto {
  let png: Bytes
  let pixels: [UInt32]
  let width: UInt16
  let height: UInt16

  func encodeBin(option: UInt8) -> Bytes {
    GalleryBin.encode(width: width, height: height, pixels: pixels, option: option)
  }
}

enum GalleryBin {
  static let rleMarker32: UInt32 = 0x2345_6789
  static let rleMarker24: UInt32 = 0x0045_6789

  static func encode(width: UInt16, height: UInt16, pixels: [UInt32], option: UInt8) -> Bytes {
    var out = Bytes()
    out.reserveCapacity(8 + pixels.count * 2)
    out.append(0x45)
    out.append(0x23)
    switch option {
    case 2:
      out.append(0x65)
      out.append(0xf5)
    case 1:
      out.append(0x88)
      out.append(0x08)
    default:
      out.append(0x88)
      out.append(0x88)
    }
    appendU16LE(&out, width)
    appendU16LE(&out, height)
    switch option {
    case 2: encodeRLE16(&out, pixels)
    case 1: encodeRLE24(&out, pixels)
    default: encodeRLE32(&out, pixels)
    }
    return out
  }

  static func rgb565(_ pixel: UInt32) -> UInt16 {
    let r = UInt16((pixel >> 19) & 0x1f)
    let g = UInt16((pixel >> 10) & 0x3f)
    let b = UInt16((pixel >> 3) & 0x1f)
    return (r << 11) | (g << 5) | b
  }

  private static func appendU16LE(_ out: inout Bytes, _ value: UInt16) {
    out.append(UInt8(value & 0xff))
    out.append(UInt8((value >> 8) & 0xff))
  }

  private static func appendU24LE(_ out: inout Bytes, _ value: UInt32) {
    out.append(UInt8(value & 0xff))
    out.append(UInt8((value >> 8) & 0xff))
    out.append(UInt8((value >> 16) & 0xff))
  }

  private static func appendU32LE(_ out: inout Bytes, _ value: UInt32) {
    out.append(UInt8(value & 0xff))
    out.append(UInt8((value >> 8) & 0xff))
    out.append(UInt8((value >> 16) & 0xff))
    out.append(UInt8((value >> 24) & 0xff))
  }

  private static func emitRLE16Even(_ out: inout Bytes, _ pixel: UInt32, _ count: Int) {
    let c565 = rgb565(pixel)
    if count < 8 {
      for _ in 0..<count { appendU16LE(&out, c565) }
    } else {
      appendU32LE(&out, rleMarker32)
      appendU16LE(&out, c565)
      appendU16LE(&out, c565)
      appendU32LE(&out, UInt32(count / 2))
    }
  }

  private static func encodeRLE16(_ out: inout Bytes, _ pixels: [UInt32]) {
    var i = 0
    var run = 1
    while i < pixels.count {
      if i + 1 == pixels.count || pixels[i] != pixels[i + 1] {
        if run == 1 {
          appendU16LE(&out, rgb565(pixels[i]))
          let next = i + 1 < pixels.count ? pixels[i + 1] : 0
          appendU16LE(&out, rgb565(next))
          i += 1
        } else if run >= 2 && run % 2 != 0 {
          emitRLE16Even(&out, pixels[i], run - 1)
          run = 1
          continue
        } else {
          emitRLE16Even(&out, pixels[i], run)
        }
        run = 1
      } else {
        run += 1
      }
      i += 1
    }
  }

  private static func encodeRLE24(_ out: inout Bytes, _ pixels: [UInt32]) {
    var run = 1
    for i in 0..<pixels.count {
      if i + 1 == pixels.count
        || (pixels[i] & 0x00ff_ffff) != (pixels[i + 1] & 0x00ff_ffff)
      {
        let p = pixels[i] & 0x00ff_ffff
        if run >= 4 || p == rleMarker24 {
          appendU24LE(&out, rleMarker24)
          appendU24LE(&out, p)
          appendU24LE(&out, UInt32(run))
        } else {
          for _ in 0..<run { appendU24LE(&out, p) }
        }
        run = 1
      } else {
        run += 1
      }
    }
  }

  private static func encodeRLE32(_ out: inout Bytes, _ pixels: [UInt32]) {
    var run = 1
    for i in 0..<pixels.count {
      if i + 1 == pixels.count || pixels[i] != pixels[i + 1] {
        if run >= 4 || pixels[i] == rleMarker32 {
          appendU32LE(&out, rleMarker32)
          appendU32LE(&out, pixels[i])
          appendU32LE(&out, UInt32(run))
        } else {
          for _ in 0..<run { appendU32LE(&out, pixels[i]) }
        }
        run = 1
      } else {
        run += 1
      }
    }
  }
}

struct GalleryBackgroundEntry: Equatable {
  var index: UInt8
  var name: String
  var portPositionIndex: UInt8 = 0xff
  var portraitMode: UInt8 = 0xff
  var timeStyleIndex: UInt8 = 0xff
  var timeColor: String = ""
  var backgroundColor: String = ""
  var timeSizeIndex: UInt8 = 0xff
}

struct GalleryDataItem: Equatable {
  var container: UInt8
  var option: UInt8
}

struct GalleryAlbumInfo: Equatable {
  var maxImages: UInt8 = 5
  var imageType: UInt8 = 2
  var imageOption: UInt8 = 0
  var positionIndex: UInt8 = 0xff
  var styleIndex: UInt8 = 0xff
  var valueTypeIndex: UInt8 = 0xff
  var wristSwitch: UInt8 = 0xff
  var styleApplyAll: UInt8 = 0xff
  var backgrounds: [GalleryBackgroundEntry] = []
  var dataList: [GalleryDataItem] = []
  var optionSelected: [UInt8] = []

  private static func byte(_ f: Fields, _ tag: UInt8, default fallback: UInt8) -> UInt8 {
    f[tag]?.last ?? fallback
  }

  private static func string(_ f: Fields, _ tag: UInt8) -> String {
    guard let raw = f[tag] else { return "" }
    return String(bytes: raw, encoding: .utf8) ?? ""
  }

  static func parse(_ plain: Bytes) throws -> GalleryAlbumInfo {
    try parse(fields: Wire.fields(plain))
  }

  static func parse(fields: Fields) throws -> GalleryAlbumInfo {
    if let rawCode = fields[0x7f], let code = Wire.integer(rawCode), code != 100_000 && code != 0 {
      throw SyncFailure.declined(code)
    }
    var backgrounds = [GalleryBackgroundEntry]()
    if let container = fields[0x84] {
      for (tag, item) in try Wire.entries(container) where tag == 0x85 {
        let sub = try Wire.fields(item)
        let name = string(sub, 7)
        if name.isEmpty { continue }
        backgrounds.append(
          GalleryBackgroundEntry(
            index: byte(sub, 6, default: 0xff),
            name: name,
            portPositionIndex: byte(sub, 12, default: 0xff),
            portraitMode: byte(sub, 13, default: 0xff),
            timeStyleIndex: byte(sub, 14, default: 0xff),
            timeColor: string(sub, 15),
            backgroundColor: string(sub, 16),
            timeSizeIndex: byte(sub, 41, default: 0xff)
          ))
      }
    }
    var dataList = [GalleryDataItem]()
    if let container = fields[0x93] {
      for (tag, item) in try Wire.entries(container) where tag == 0x94 {
        let sub = try Wire.fields(item)
        dataList.append(
          GalleryDataItem(
            container: byte(sub, 21, default: 0xff),
            option: byte(sub, 22, default: 0xff)
          ))
      }
    }
    var optionSelected = [UInt8]()
    if let container = fields[0x9f] {
      for (tag, item) in try Wire.entries(container) where tag == 0xa0 {
        let sub = try Wire.fields(item)
        if let val = sub[33]?.last {
          optionSelected.append(val)
        }
      }
    }
    return GalleryAlbumInfo(
      maxImages: byte(fields, 1, default: 5),
      imageType: byte(fields, 3, default: 2),
      imageOption: byte(fields, 11, default: 0),
      positionIndex: byte(fields, 8, default: 0xff),
      styleIndex: byte(fields, 9, default: 0xff),
      valueTypeIndex: byte(fields, 10, default: 0xff),
      wristSwitch: byte(fields, 17, default: 0xff),
      styleApplyAll: byte(fields, 18, default: 0xff),
      backgrounds: backgrounds,
      dataList: dataList,
      optionSelected: optionSelected
    )
  }

  func encode() -> Bytes {
    var out = Bytes()
    if !backgrounds.isEmpty {
      out += Wire.tlv(1, [UInt8(min(backgrounds.count, 255))])
      var list = Bytes()
      for bg in backgrounds {
        var item = Bytes()
        item += Wire.tlv(4, [bg.index])
        item += Wire.tlv(5, Bytes(bg.name.utf8))
        item += Wire.tlv(10, [bg.portPositionIndex])
        item += Wire.tlv(11, [bg.portraitMode])
        item += Wire.tlv(12, [bg.timeStyleIndex])
        item += Wire.tlv(13, Bytes(bg.timeColor.utf8))
        item += Wire.tlv(14, Bytes(bg.backgroundColor.utf8))
        item += Wire.tlv(41, [bg.timeSizeIndex])
        list += Wire.tlv(0x83, item)
      }
      out += Wire.tlv(0x82, list)
    }
    out += Wire.tlv(6, [positionIndex])
    out += Wire.tlv(7, [styleIndex])
    out += Wire.tlv(9, [valueTypeIndex])
    out += Wire.tlv(15, [wristSwitch])
    out += Wire.tlv(16, [styleApplyAll])
    if !dataList.isEmpty {
      var list = Bytes()
      for entry in dataList {
        var item = Bytes()
        item += Wire.tlv(19, [entry.container])
        item += Wire.tlv(20, [entry.option])
        list += Wire.tlv(0x92, item)
      }
      out += Wire.tlv(0x91, list)
    }
    out += Wire.tlv(28, [0xff])
    if optionSelected.count == 2 {
      var list = Bytes()
      for opt in optionSelected {
        list += Wire.tlv(0x9e, Wire.tlv(31, [opt]))
      }
      out += Wire.tlv(0x9d, list)
    }
    return out
  }
}

struct GalleryFileTransfer {
  let name: Bytes
  let fileType: UInt8
  let data: Bytes
  var file: UInt8?
  var unit = 0
  var sent = 0
  var clear = false
  var completed = false

  var info: Bytes {
    Wire.tlv(1, name) + Wire.tlv(2, Wire.big(UInt32(data.count))) + Wire.tlv(3, [fileType])
  }

  mutating func handle(_ cmd: UInt8, _ f: Fields) throws -> [Bytes] {
    if let raw = f[127], let code = Wire.integer(raw), code != 0 && code != 100_000 {
      throw SyncFailure.declined(code)
    }
    guard cmd != 8, !completed else { throw BandError.packet }
    if let file, f[1] != nil && Wire.integer(f[1]) != Int(file) { throw BandError.packet }
    switch cmd {
    case 2 where file == nil:
      return []
    case 3 where unit == 0:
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
    default:
      throw BandError.packet
    }
  }
}

#if canImport(CoreGraphics) && canImport(ImageIO)
  struct GallerySourceImage: Identifiable {
    let id = UUID()
    let title: String
    let cgImage: CGImage

    init(data: Data, title: String) throws {
      guard !data.isEmpty, data.count <= 32 * 1024 * 1024,
        let source = CGImageSourceCreateWithData(data as CFData, nil)
      else { throw BandError.packet }
      let options: [CFString: Any] = [
        kCGImageSourceCreateThumbnailFromImageAlways: true,
        kCGImageSourceCreateThumbnailWithTransform: true,
        kCGImageSourceShouldCacheImmediately: true,
        kCGImageSourceThumbnailMaxPixelSize: 2048,
      ]
      guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
      else { throw BandError.packet }
      self.title = title
      self.cgImage = image
    }

    func render(screenWidth: Int = 194, screenHeight: Int = 368, crop: GalleryCrop) throws
      -> GalleryPhoto
    {
      guard screenWidth > 0, screenHeight > 0, screenWidth <= 2048, screenHeight <= 2048 else {
        throw BandError.unsupported
      }
      let rect = crop.cropRect(
        imageWidth: cgImage.width, imageHeight: cgImage.height,
        screenWidth: screenWidth, screenHeight: screenHeight)
      let sw = cgImage.width
      let sh = cgImage.height
      let x = min(max(0, Int(rect.x.rounded())), max(0, sw - 1))
      let y = min(max(0, Int(rect.y.rounded())), max(0, sh - 1))
      let w = min(max(1, Int(rect.width.rounded())), sw - x)
      let h = min(max(1, Int(rect.height.rounded())), sh - y)
      guard let cropped = cgImage.cropping(to: CGRect(x: x, y: y, width: w, height: h)) else {
        throw BandError.packet
      }
      let bytesPerRow = screenWidth * 4
      var raw = Bytes(repeating: 0, count: bytesPerRow * screenHeight)
      let colorSpace = CGColorSpaceCreateDeviceRGB()
      let bitmapInfo =
        CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.noneSkipLast.rawValue
      let rendered: CGImage? = raw.withUnsafeMutableBytes { buf in
        guard let base = buf.baseAddress,
          let ctx = CGContext(
            data: base, width: screenWidth, height: screenHeight,
            bitsPerComponent: 8, bytesPerRow: bytesPerRow,
            space: colorSpace, bitmapInfo: bitmapInfo)
        else { return nil }
        ctx.interpolationQuality = .high
        ctx.setFillColor(red: 0, green: 0, blue: 0, alpha: 1)
        ctx.fill(CGRect(x: 0, y: 0, width: screenWidth, height: screenHeight))
        ctx.draw(cropped, in: CGRect(x: 0, y: 0, width: screenWidth, height: screenHeight))
        return ctx.makeImage()
      }
      guard let outImage = rendered else { throw BandError.packet }
      var pixels = [UInt32]()
      pixels.reserveCapacity(screenWidth * screenHeight)
      for i in stride(from: 0, to: raw.count, by: 4) {
        let r = UInt32(raw[i])
        let g = UInt32(raw[i + 1])
        let b = UInt32(raw[i + 2])
        pixels.append(0xff00_0000 | (r << 16) | (g << 8) | b)
      }
      let pngData = NSMutableData()
      guard
        let dest = CGImageDestinationCreateWithData(
          pngData as CFMutableData, UTType.png.identifier as CFString, 1, nil)
      else { throw BandError.packet }
      CGImageDestinationAddImage(dest, outImage, nil)
      guard CGImageDestinationFinalize(dest) else { throw BandError.packet }
      return GalleryPhoto(
        png: Bytes(pngData as Data),
        pixels: pixels,
        width: UInt16(screenWidth),
        height: UInt16(screenHeight)
      )
    }
  }
#endif
